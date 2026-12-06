//! Chunked attachment upload (`v4/attachment/{begin,chunk,commit,abort}`), pure and synchronous.
//!
//! Wire contract is the original's (`transport.ts` `v4Attachment*Schema`): base64 chunks inside
//! JSON (no full-data RPC), decoded chunk <= 512 KiB, <= 64 chunks, <= 20 MiB total, whole-payload
//! `sha256:<hex>` checksum verified at commit. `begin` is idempotent so a client can resume:
//! re-beginning a staging upload with identical params returns the next expected chunk, and a
//! committed upload returns `state:"committed"` with its `ref`.
//! Server limits (from `limits`): 16 concurrent uploads, 64 MiB staged bytes, 5 min TTL.
//! Uploads are scoped to the connection that began them and dropped when it closes.
//! Committed blobs are kept in memory keyed by `ref`; with `UploadStore::with_dir` (or `REEV_ATTACH_DIR`,
//! see `from_env`) committed blobs and in-flight staging are also persisted on disk so they survive a
//! hub restart: staging resumes (a re-`begin` with identical params adopts the on-disk chunks, whatever the
//! new connection id) and committed blobs live until `blob_ttl_ms` after commit (default 24 h).
use crate::binary::base64_decode;
use crate::limits::{
    ATTACHMENT_CHUNK_MAX_BYTES, ATTACHMENT_MAX_BYTES, ATTACHMENT_UPLOAD_MAX_CHUNKS,
    ATTACHMENT_UPLOAD_MAX_CONCURRENT, ATTACHMENT_UPLOAD_MAX_STAGED_BYTES, ATTACHMENT_UPLOAD_TTL_MS,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub type Fault = (&'static str, String);
fn f(code: &'static str, m: &str) -> Fault {
    (code, m.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginParams {
    pub upload_id: String,
    pub session_id: String,
    pub file_name: String,
    pub mime: String,
    pub total_bytes: u64,
    pub total_chunks: u64,
    pub checksum: String,
}

struct Upload {
    p: BeginParams,
    next: u64,
    buf: Vec<u8>,
    last_touch: Instant,
}

#[derive(Debug, Clone)]
pub struct Committed {
    pub session_id: String,
    pub file_name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

#[derive(Default)]
pub struct UploadStore {
    staging: HashMap<(u64, String), Upload>,
    committed: HashMap<(u64, String), String>,
    blobs: HashMap<String, Committed>,
    staged_bytes: usize,
    serial: u64,
    dir: Option<std::path::PathBuf>,
    blob_ttl_ms: u64,
}

pub const DEFAULT_BLOB_TTL_MS: u64 = 24 * 3600 * 1000;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
fn key_hash(session: &str, upload_id: &str) -> String {
    Sha256::digest(format!("{session}\0{upload_id}").as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Directory tag for a ref's materialized copy: `sha256(ref)[..4]`. Derived from the ref alone, which is what
/// lets the sweep decide reachability from a transcript scan without an index, and lets a copy outlive its blob.
pub fn materialized_tag(r: &str) -> String {
    Sha256::digest(r.as_bytes()).iter().take(4).map(|b| format!("{b:02x}")).collect()
}

/// What one sweep of the materialized copies did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterializedSweep {
    /// Copy directories removed because no transcript mentions their ref.
    pub removed: u64,
    /// Copy directories kept because a transcript still references them.
    pub kept: u64,
    /// Copy directories kept because they are newer than the grace period: a turn may have materialized a file
    /// that has not been written to the transcript yet.
    pub held: u64,
    /// Bytes reclaimed.
    pub bytes: u64,
}

/// Copies younger than this are never swept, referenced or not. Reachability is the rule; this is the floor under
/// it, for the one case reachability cannot see: a turn that has materialized a file this second and has not
/// written the message that mentions it yet. One hour costs nothing in disk terms and removes a whole class of
/// "the attachment vanished mid-turn" failures.
pub const MATERIALIZED_GRACE_MS: u64 = 3600 * 1000;

/// Remove materialized copies that nothing references. `referenced` holds the refs the live sessions' transcripts
/// mention; each is mapped to its directory tag. A copy is kept while a transcript still mentions its ref, which
/// is the rule that fixes both halves at once: the disk stops growing with copies nobody can open, and an old
/// transcript keeps its attachment view because its ref is still in it. Copies younger than `grace_ms` are held
/// back regardless, so a turn in flight cannot lose a file it has not recorded yet.
pub fn sweep_materialized(dir: &std::path::Path, referenced: &std::collections::HashSet<String>, grace_ms: u64, now: u64) -> MaterializedSweep {
    let mut rep = MaterializedSweep::default();
    let keep: std::collections::HashSet<String> = referenced.iter().map(|r| materialized_tag(r)).collect();
    let Ok(rd) = std::fs::read_dir(dir.join("files")) else { return rep };
    for ent in rd.flatten() {
        let path = ent.path();
        if !path.is_dir() {
            continue;
        }
        let tag = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        if keep.contains(&tag) {
            rep.kept += 1;
            continue;
        }
        let newest = std::fs::read_dir(&path)
            .ok()
            .map(|r| {
                r.flatten()
                    .filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok()))
                    .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        if now.saturating_sub(newest) < grace_ms {
            rep.held += 1;
            continue;
        }
        let mut bytes = 0u64;
        if let Ok(inner) = std::fs::read_dir(&path) {
            for f in inner.flatten() {
                bytes += f.metadata().map(|m| m.len()).unwrap_or(0);
                let _ = std::fs::remove_file(f.path());
            }
        }
        if std::fs::remove_dir(&path).is_ok() {
            rep.removed += 1;
            rep.bytes += bytes;
        }
    }
    rep
}
fn write_atomic(path: &std::path::Path, data: &[u8]) {
    let tmp = path.with_extension("tmp");
    if let Err(e) = std::fs::write(&tmp, data) {
        log::warn!("REEV_ATTACHMENT_WRITE path={} stage=write err={e}", path.display());
        return;
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        log::warn!("REEV_ATTACHMENT_WRITE path={} stage=rename err={e}", path.display());
        let _ = std::fs::remove_file(&tmp);
    }
}

fn valid_upload_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 128
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || b"._:-".contains(c))
}

fn valid_mime(s: &str) -> bool {
    let ok = |p: &str| {
        let b = p.as_bytes();
        !b.is_empty()
            && b[0].is_ascii_alphanumeric()
            && b.iter()
                .all(|c| c.is_ascii_alphanumeric() || b"!#$&^_.+-".contains(c))
    };
    s.len() >= 3
        && s.len() <= 255
        && s.split_once('/')
            .map_or(false, |(a, b)| ok(a) && ok(b) && !b.contains('/'))
}

fn valid_checksum(s: &str) -> bool {
    s.strip_prefix("sha256:").map_or(false, |h| {
        h.len() == 64
            && h.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    })
}

impl UploadStore {
    /// Disk-backed store from `REEV_ATTACH_DIR` (in-memory only when unset). TTL: `REEV_ATTACH_TTL_SECS`.
    pub fn from_env() -> Self {
        match std::env::var_os("REEV_ATTACH_DIR") {
            Some(d) => {
                let ttl = std::env::var("REEV_ATTACH_TTL_SECS")
                    .ok()
                    .and_then(|v| v.parse::<u64>().ok())
                    .map_or(DEFAULT_BLOB_TTL_MS, |s| s * 1000);
                Self::with_dir(d.into(), ttl)
            }
            None => Self::default(),
        }
    }
    /// Persisted store: loads unexpired committed blobs, drops expired ones and stale staging files.
    pub fn with_dir(dir: std::path::PathBuf, blob_ttl_ms: u64) -> Self {
        let mut s = Self { dir: Some(dir.clone()), blob_ttl_ms, ..Self::default() };
        let _ = std::fs::create_dir_all(dir.join("blobs"));
        let _ = std::fs::create_dir_all(dir.join("staging"));
        s.sweep_disk();
        if let Ok(rd) = std::fs::read_dir(dir.join("blobs")) {
            for ent in rd.flatten() {
                let path = ent.path();
                if path.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                let Some(m) = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
                    // An unreadable sidecar is an attachment the transcript still names and the store will not
                    // hold. Dropping it silently is how that becomes "the app lost my file" with no trace.
                    log::warn!("REEV_ATTACHMENT_LOAD path={} reason=unreadable-meta", path.display());
                    continue;
                };
                let r = m["ref"].as_str().unwrap_or("").to_string();
                let Some(bytes) = std::fs::read(path.with_extension("bin")).ok() else {
                    log::warn!("REEV_ATTACHMENT_LOAD ref={r} path={} reason=missing-bin", path.display());
                    continue;
                };
                if m["size"].as_u64() != Some(bytes.len() as u64) {
                    log::warn!("REEV_ATTACHMENT_LOAD ref={r} declared={:?} actual={} reason=size-mismatch", m["size"].as_u64(), bytes.len());
                    continue;
                }
                if r.is_empty() {
                    log::warn!("REEV_ATTACHMENT_LOAD path={} reason=empty-ref", path.display());
                    continue;
                }
                if let Some(n) = r.rsplit('_').next().and_then(|x| x.parse::<u64>().ok()) {
                    s.serial = s.serial.max(n);
                }
                s.blobs.insert(r.to_string(), Committed {
                    session_id: m["sessionId"].as_str().unwrap_or("").into(),
                    file_name: m["fileName"].as_str().unwrap_or("").into(),
                    mime: m["mime"].as_str().unwrap_or("").into(),
                    bytes,
                });
            }
        }
        s
    }
    /// Delete expired committed blobs and idle staging files on disk (and expired blobs in memory).
    pub fn sweep_disk(&mut self) {
        let Some(dir) = self.dir.clone() else { return };
        let now = now_ms();
        for (sub, ttl) in [("blobs", self.blob_ttl_ms), ("staging", ATTACHMENT_UPLOAD_TTL_MS)] {
            let Ok(rd) = std::fs::read_dir(dir.join(sub)) else { continue };
            for ent in rd.flatten() {
                let path = ent.path();
                if path.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                let meta = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
                let at = meta.as_ref().and_then(|m| m["touched"].as_u64().or(m["created"].as_u64()));
                if at.map_or(true, |a| now.saturating_sub(a) >= ttl) {
                    if let Some(r) = meta.as_ref().and_then(|m| m["ref"].as_str()) {
                        self.blobs.remove(r);
                    }
                    let _ = std::fs::remove_file(&path);
                    let _ = std::fs::remove_file(path.with_extension("bin"));
                }
            }
        }
    }
    fn stage_path(&self, session: &str, upload_id: &str) -> Option<std::path::PathBuf> {
        self.dir.as_ref().map(|d| d.join("staging").join(key_hash(session, upload_id)))
    }
    fn persist_staging(&self, u: &Upload) {
        let Some(base) = self.stage_path(&u.p.session_id, &u.p.upload_id) else { return };
        write_atomic(&base.with_extension("bin"), &u.buf);
        let m = json!({"uploadId": u.p.upload_id, "sessionId": u.p.session_id, "fileName": u.p.file_name, "mime": u.p.mime,
            "totalBytes": u.p.total_bytes, "totalChunks": u.p.total_chunks, "checksum": u.p.checksum,
            "next": u.next, "len": u.buf.len(), "touched": now_ms()});
        write_atomic(&base.with_extension("json"), m.to_string().as_bytes());
    }
    fn remove_staging_file(&self, session: &str, upload_id: &str) {
        if let Some(b) = self.stage_path(session, upload_id) {
            let _ = std::fs::remove_file(b.with_extension("json"));
            let _ = std::fs::remove_file(b.with_extension("bin"));
        }
    }
    /// Staging left on disk by a previous hub run (or connection) with identical params.
    fn load_staging(&self, p: &BeginParams, now: Instant) -> Option<Upload> {
        let base = self.stage_path(&p.session_id, &p.upload_id)?;
        let m: Value = serde_json::from_str(&std::fs::read_to_string(base.with_extension("json")).ok()?).ok()?;
        let same = m["uploadId"] == p.upload_id.as_str() && m["sessionId"] == p.session_id.as_str() && m["fileName"] == p.file_name.as_str()
            && m["mime"] == p.mime.as_str() && m["totalBytes"] == p.total_bytes && m["totalChunks"] == p.total_chunks && m["checksum"] == p.checksum.as_str();
        let buf = std::fs::read(base.with_extension("bin")).ok()?;
        if !same || m["len"].as_u64() != Some(buf.len() as u64) || now_ms().saturating_sub(m["touched"].as_u64()?) >= ATTACHMENT_UPLOAD_TTL_MS {
            return None;
        }
        Some(Upload { p: p.clone(), next: m["next"].as_u64()?, buf, last_touch: now })
    }
    /// A blob committed (possibly by an earlier connection / hub run) from the same upload.
    fn find_committed(&self, p: &BeginParams) -> Option<String> {
        let d = self.dir.as_ref()?;
        let m: Value = serde_json::from_str(&std::fs::read_to_string(d.join("blobs").join(format!("by_{}.json", key_hash(&p.session_id, &p.upload_id)))).ok()?).ok()?;
        let r = m["ref"].as_str()?;
        (m["checksum"] == p.checksum.as_str() && self.blobs.contains_key(r)).then(|| r.to_string())
    }

    /// Test-harness observability: (totalBytes, hex sha256) of a staging upload.
    pub fn staged_meta(&self, conn: u64, upload_id: &str) -> Option<(u64, String)> {
        self.staging.get(&(conn, upload_id.to_string())).map(|u| {
            (u.p.total_bytes, u.p.checksum.trim_start_matches("sha256:").to_string())
        })
    }
    pub fn staged_bytes(&self) -> usize {
        self.staged_bytes
    }
    pub fn active(&self) -> usize {
        self.staging.len()
    }
    pub fn blob(&self, r: &str) -> Option<&Committed> {
        self.blobs.get(r)
    }
    /// Write a committed blob to `<dir>/files/<sha8>/<file name>` and return the absolute path (the
    /// model's Read tool can open it). Idempotent for the same ref. `None` for an unknown/expired ref.
    pub fn materialize(&self, r: &str, dir: &std::path::Path) -> Option<std::path::PathBuf> {
        let Some(b) = self.blobs.get(r) else {
            // The in-memory blob is gone (expired, or dropped at load because its .bin was unreadable), but
            // the copy an earlier turn wrote to files/<tag>/ is still on disk and is the same bytes. Handing
            // back that copy keeps a transcript's attachment openable instead of offering a file it cannot
            // read - the tag is derived from the ref alone, so the directory is findable without the blob.
            return self.materialized_copy(r, dir);
        };
        let tag = materialized_tag(r);
        let name: String = b.file_name.chars().map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') { c } else { '_' }).collect();
        let name = name.trim_matches(|c| c == '.' || c == ' ');
        let name = if name.is_empty() { "attachment" } else { name };
        let d = dir.join("files").join(tag);
        std::fs::create_dir_all(&d).ok()?;
        let path = d.join(name);
        if !path.is_file() || std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0) != b.bytes.len() as u64 {
            std::fs::write(&path, &b.bytes).ok()?;
        }
        Some(path)
    }

    /// The copy a previous `materialize` wrote for `r`, if it is still on disk. The directory tag is
    /// `Sha256(ref)[..4]`, which needs nothing but the ref, so this works after the blob itself is gone.
    fn materialized_copy(&self, r: &str, dir: &std::path::Path) -> Option<std::path::PathBuf> {
        let tag = materialized_tag(r);
        let d = dir.join("files").join(&tag);
        let mut found: Vec<std::path::PathBuf> = std::fs::read_dir(&d)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|x| x.to_str()) != Some("tmp"))
            .collect();
        found.sort();
        match found.len() {
            0 => None,
            1 => {
                log::info!("REEV_ATTACHMENT_FALLBACK ref={r} path={} reason=blob-gone-copy-on-disk", found[0].display());
                Some(found.remove(0))
            }
            // More than one file under one tag means the name sanitizer collapsed two names; picking one
            // would be a guess, so say so and let the caller report the ref as unresolved.
            n => {
                log::warn!("REEV_ATTACHMENT_FALLBACK ref={r} dir={} reason=ambiguous-copy count={n}", d.display());
                None
            }
        }
    }

    /// Drop uploads idle longer than the TTL.
    pub fn expire(&mut self, now: Instant) {
        let ttl = Duration::from_millis(ATTACHMENT_UPLOAD_TTL_MS);
        let dead: Vec<_> = self
            .staging
            .iter()
            .filter(|(_, u)| now.duration_since(u.last_touch) >= ttl)
            .map(|(k, _)| k.clone())
            .collect();
        for k in dead {
            self.remove(&k);
        }
    }
    fn remove(&mut self, k: &(u64, String)) {
        if let Some(u) = self.staging.remove(k) {
            self.staged_bytes -= u.buf.len();
            self.remove_staging_file(&u.p.session_id, &u.p.upload_id);
        }
    }
    /// Drop in-memory staging only (connection closed): the disk copy stays so the client can resume.
    fn forget(&mut self, k: &(u64, String)) {
        if let Some(u) = self.staging.remove(k) {
            self.staged_bytes -= u.buf.len();
        }
    }
    /// Connection closed: abort everything it staged.
    pub fn drop_connection(&mut self, conn: u64) {
        let ks: Vec<_> = self
            .staging
            .keys()
            .filter(|(c, _)| *c == conn)
            .cloned()
            .collect();
        for k in ks {
            self.forget(&k);
        }
        self.committed.retain(|(c, _), _| *c != conn);
    }

    pub fn begin(&mut self, conn: u64, p: BeginParams, now: Instant) -> Result<Value, Fault> {
        self.expire(now);
        if !valid_upload_id(&p.upload_id) {
            return Err(f("proto.invalidPayload", "uploadId"));
        }
        if p.session_id.is_empty()
            || p.file_name.is_empty()
            || p.file_name.len() > 255
            || p.file_name.contains(['\0', '\r', '\n'])
        {
            return Err(f("proto.invalidPayload", "sessionId/fileName"));
        }
        if !valid_mime(&p.mime) || !valid_checksum(&p.checksum) {
            return Err(f("proto.invalidPayload", "mime/checksum"));
        }
        if p.total_bytes > ATTACHMENT_MAX_BYTES as u64
            || p.total_chunks > ATTACHMENT_UPLOAD_MAX_CHUNKS as u64
        {
            return Err(f("proto.payloadTooLarge", "upload exceeds limits"));
        }
        if (p.total_bytes == 0) != (p.total_chunks == 0) {
            return Err(f(
                "proto.invalidPayload",
                "zero-byte upload must declare zero chunks",
            ));
        }
        if p.total_bytes > p.total_chunks * ATTACHMENT_CHUNK_MAX_BYTES as u64 {
            return Err(f(
                "proto.invalidPayload",
                "totalBytes cannot fit in totalChunks",
            ));
        }
        let key = (conn, p.upload_id.clone());
        if let Some(r) = self.committed.get(&key) {
            return Ok(
                json!({"uploadId": p.upload_id, "state": "committed", "nextChunkIndex": p.total_chunks, "ref": r}),
            );
        }
        if let Some(u) = self.staging.get_mut(&key) {
            if u.p != p {
                return Err(f(
                    "fault.attachment.uploadConflict",
                    "uploadId reused with different parameters",
                ));
            }
            u.last_touch = now;
            return Ok(
                json!({"uploadId": p.upload_id, "state": "staging", "nextChunkIndex": u.next}),
            );
        }
        if let Some(r) = self.find_committed(&p) {
            self.committed.insert(key, r.clone());
            return Ok(json!({"uploadId": p.upload_id, "state": "committed", "nextChunkIndex": p.total_chunks, "ref": r}));
        }
        if self.staging.len() < ATTACHMENT_UPLOAD_MAX_CONCURRENT
            && self.staged_bytes + p.total_bytes as usize <= ATTACHMENT_UPLOAD_MAX_STAGED_BYTES
        {
            if let Some(u) = self.load_staging(&p, now) {
                let next = u.next;
                self.staged_bytes += u.buf.len();
                self.staging.insert(key, u);
                return Ok(json!({"uploadId": p.upload_id, "state": "staging", "nextChunkIndex": next}));
            }
        }
        if self.staging.len() >= ATTACHMENT_UPLOAD_MAX_CONCURRENT {
            return Err(f(
                "fault.attachment.tooManyUploads",
                "too many concurrent uploads",
            ));
        }
        let id = p.upload_id.clone();
        self.staging.insert(
            key,
            Upload {
                p,
                next: 0,
                buf: vec![],
                last_touch: now,
            },
        );
        Ok(json!({"uploadId": id, "state": "staging", "nextChunkIndex": 0}))
    }

    pub fn chunk(
        &mut self,
        conn: u64,
        upload_id: &str,
        session_id: &str,
        index: u64,
        data_b64: &str,
        now: Instant,
    ) -> Result<Value, Fault> {
        self.expire(now);
        let key = (conn, upload_id.to_string());
        let staged = self.staged_bytes;
        let u = self.staging.get_mut(&key).ok_or_else(|| {
            f(
                "fault.attachment.uploadNotFound",
                "unknown or expired upload",
            )
        })?;
        if u.p.session_id != session_id {
            return Err(f("fault.attachment.uploadNotFound", "session mismatch"));
        }
        let data = if data_b64.is_empty() {
            vec![]
        } else {
            base64_decode(data_b64).ok_or_else(|| f("proto.invalidPayload", "invalid base64"))?
        };
        if data.len() > ATTACHMENT_CHUNK_MAX_BYTES {
            return Err(f(
                "proto.payloadTooLarge",
                "attachment chunk exceeds decoded byte limit",
            ));
        }
        if index < u.next {
            u.last_touch = now; // retransmit of an already-stored chunk: idempotent
            return Ok(json!({"uploadId": upload_id, "nextChunkIndex": u.next}));
        }
        if index >= u.p.total_chunks {
            return Err(f(
                "fault.attachment.chunkOutOfRange",
                "chunkIndex >= totalChunks",
            ));
        }
        if index > u.next {
            return Err(f(
                "fault.attachment.chunkOutOfOrder",
                "chunks must be sent in order",
            ));
        }
        if u.buf.len() + data.len() > u.p.total_bytes as usize {
            return Err(f(
                "fault.attachment.sizeMismatch",
                "chunk data exceeds declared totalBytes",
            ));
        }
        if staged + data.len() > ATTACHMENT_UPLOAD_MAX_STAGED_BYTES {
            return Err(f(
                "fault.attachment.stagedBytesExceeded",
                "server staging budget exhausted",
            ));
        }
        u.buf.extend_from_slice(&data);
        u.next += 1;
        u.last_touch = now;
        self.staged_bytes += data.len();
        let nx = u.next;
        let u = &self.staging[&key];
        self.persist_staging(u);
        Ok(json!({"uploadId": upload_id, "nextChunkIndex": nx}))
    }

    pub fn commit(
        &mut self,
        conn: u64,
        upload_id: &str,
        session_id: &str,
        now: Instant,
    ) -> Result<Value, Fault> {
        self.expire(now);
        let key = (conn, upload_id.to_string());
        if let Some(r) = self.committed.get(&key) {
            return Ok(json!({"ref": r}));
        }
        let u = self.staging.get(&key).ok_or_else(|| {
            f(
                "fault.attachment.uploadNotFound",
                "unknown or expired upload",
            )
        })?;
        if u.p.session_id != session_id {
            return Err(f("fault.attachment.uploadNotFound", "session mismatch"));
        }
        if u.next != u.p.total_chunks || u.buf.len() as u64 != u.p.total_bytes {
            return Err(f("fault.attachment.incomplete", "upload is missing chunks"));
        }
        let hex: String = Sha256::digest(&u.buf)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if format!("sha256:{hex}") != u.p.checksum {
            return Err(f(
                "fault.attachment.checksumMismatch",
                "sha256 does not match",
            ));
        }
        let u = self.staging.remove(&key).unwrap();
        self.staged_bytes -= u.buf.len();
        self.serial += 1;
        let r = format!("att_{}_{}", &hex[..16], self.serial);
        self.remove_staging_file(&u.p.session_id, &u.p.upload_id);
        if let Some(d) = self.dir.clone() {
            let b = d.join("blobs").join(&r);
            write_atomic(&b.with_extension("bin"), &u.buf);
            let m = json!({"ref": r, "sessionId": u.p.session_id, "fileName": u.p.file_name, "mime": u.p.mime,
                "size": u.buf.len(), "checksum": u.p.checksum, "created": now_ms()});
            write_atomic(&b.with_extension("json"), m.to_string().as_bytes());
            let idx = json!({"ref": r, "checksum": u.p.checksum, "created": now_ms()});
            write_atomic(&d.join("blobs").join(format!("by_{}.json", key_hash(&u.p.session_id, &u.p.upload_id))), idx.to_string().as_bytes());
        }
        self.blobs.insert(
            r.clone(),
            Committed {
                session_id: u.p.session_id,
                file_name: u.p.file_name,
                mime: u.p.mime,
                bytes: u.buf,
            },
        );
        self.committed.insert(key, r.clone());
        Ok(json!({"ref": r}))
    }

    /// `v4/attachment/status`: where a (possibly interrupted) upload stands, so a client on a flaky
    /// link resumes at the missing chunk instead of restarting. Looks at this connection's staging,
    /// then staging left on disk by an earlier connection or hub run, then a committed blob.
    /// `receivedChunks` is the contiguous received prefix `[0, nextChunkIndex)` (chunks are strictly sequential).
    pub fn status(&self, conn: u64, upload_id: &str, session_id: &str) -> Result<Value, Fault> {
        if !valid_upload_id(upload_id) || session_id.is_empty() {
            return Err(f("proto.invalidPayload", "uploadId/sessionId"));
        }
        let key = (conn, upload_id.to_string());
        let staging = |next: u64, total: u64, bytes: usize| {
            json!({"uploadId": upload_id, "state": "staging", "totalChunks": total, "nextChunkIndex": next,
                   "receivedChunks": (0..next).collect::<Vec<u64>>(), "receivedBytes": bytes})
        };
        if let Some(u) = self.staging.get(&key).filter(|u| u.p.session_id == session_id) {
            return Ok(staging(u.next, u.p.total_chunks, u.buf.len()));
        }
        if let Some(r) = self.committed.get(&key) {
            return Ok(json!({"uploadId": upload_id, "state": "committed", "ref": r}));
        }
        if let Some(base) = self.stage_path(session_id, upload_id) {
            if let Some(m) = std::fs::read_to_string(base.with_extension("json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
                let len = m["len"].as_u64().unwrap_or(0);
                let fresh = m["touched"].as_u64().map_or(false, |t| now_ms().saturating_sub(t) < ATTACHMENT_UPLOAD_TTL_MS);
                if fresh && m["sessionId"] == session_id && std::fs::metadata(base.with_extension("bin")).map_or(false, |x| x.len() == len) {
                    return Ok(staging(m["next"].as_u64().unwrap_or(0), m["totalChunks"].as_u64().unwrap_or(0), len as usize));
                }
            }
        }
        if let Some(d) = self.dir.as_ref() {
            let by = d.join("blobs").join(format!("by_{}.json", key_hash(session_id, upload_id)));
            if let Some(r) = std::fs::read_to_string(by).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|m| m["ref"].as_str().map(String::from)) {
                if self.blobs.contains_key(&r) {
                    return Ok(json!({"uploadId": upload_id, "state": "committed", "ref": r}));
                }
            }
        }
        Err(f("fault.attachment.uploadNotFound", "no such upload"))
    }

    pub fn abort(&mut self, conn: u64, upload_id: &str, session_id: &str) -> Value {
        let key = (conn, upload_id.to_string());
        if self
            .staging
            .get(&key)
            .map_or(false, |u| u.p.session_id == session_id)
        {
            self.remove(&key);
        }
        json!({})
    }
}

/// v4 attachment refs on a command payload become real files the engine can read: each committed
/// upload ref is replaced by the absolute path `materialize` wrote, so the engine's `map_attachments`
/// turns it into `[Attachment: <path>]`.
///
/// `sendText` carries them at `/payload/attachments`; `createSession` at `/payload/firstInput/attachments`
/// (v4 `createSession.firstInput.attachments`, `attachment-ref.ts`). Returns the refs that resolved to
/// nothing so the caller decides: `sendText` keeps the original's drop, `createSession` rejects - a first
/// input that silently lost its file is a turn the user cannot see was wrong.
/// A ref that is already an existing absolute path is not a loss (a client that resolved it itself).
pub fn materialize_command_refs(raw: &mut Value, up: &UploadStore, dir: &std::path::Path) -> Vec<String> {
    let ptr = match raw.get("type").and_then(Value::as_str) {
        Some("sendText") => "/payload/attachments",
        Some("createSession") => "/payload/firstInput/attachments",
        _ => return vec![],
    };
    let mut missing = vec![];
    let Some(atts) = raw.pointer_mut(ptr).and_then(Value::as_array_mut) else { return missing };
    for a in atts.iter_mut() {
        let r = a.get("ref").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(path) = up.materialize(&r, dir) {
            a["ref"] = json!(path.to_string_lossy());
            if a.get("bytes").is_none() {
                a["bytes"] = json!(up.blob(&r).map(|b| b.bytes.len()).unwrap_or(0));
            }
        } else {
            let p = std::path::Path::new(&r);
            if !(p.is_absolute() && p.is_file()) {
                missing.push(r);
            }
        }
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::binary::base64_encode;

    fn sha(b: &[u8]) -> String {
        let h: String = Sha256::digest(b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect();
        format!("sha256:{h}")
    }
    fn bp(id: &str, data: &[u8], chunks: u64) -> BeginParams {
        BeginParams {
            upload_id: id.into(),
            session_id: "s1".into(),
            file_name: "a.txt".into(),
            mime: "text/plain".into(),
            total_bytes: data.len() as u64,
            total_chunks: chunks,
            checksum: sha(data),
        }
    }

    #[test]
    fn create_session_attachment_refs_become_paths_and_unknown_refs_are_reported() {
        let dir = std::env::temp_dir().join(format!("reev-att-cmd-test-{}", std::process::id()));
        let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
        let t = Instant::now();
        let data = b"hello";
        s.begin(1, bp("u9", data, 1), t).unwrap();
        s.chunk(1, "u9", "s1", 0, &base64_encode(data), t).unwrap();
        let rf = s.commit(1, "u9", "s1", t).unwrap()["ref"].as_str().unwrap().to_string();

        let out = dir.join("out");
        // v4 createSession carries the refs under firstInput, not at the payload root.
        let mut raw = json!({"type": "createSession", "payload": {"firstInput": {"text": "hi",
            "attachments": [{"ref": rf, "fileName": "a.txt", "mime": "text/plain"}]}}});
        let missing = materialize_command_refs(&mut raw, &s, &out);
        assert!(missing.is_empty());
        let p = raw.pointer("/payload/firstInput/attachments/0/ref").unwrap().as_str().unwrap().to_string();
        assert!(std::path::Path::new(&p).is_absolute());
        assert_eq!(std::fs::read(&p).unwrap(), data);
        assert_eq!(*raw.pointer("/payload/firstInput/attachments/0/bytes").unwrap(), json!(5));

        // sendText keeps its own pointer; an unknown ref is reported rather than vanishing.
        let mut send = json!({"type": "sendText", "payload": {"text": "x", "attachments": [{"ref": "u-nope"}]}});
        assert_eq!(materialize_command_refs(&mut send, &s, &out), vec!["u-nope".to_string()]);
        // A ref that is already an existing absolute path is not a loss (client resolved it itself).
        let mut again = json!({"type": "createSession", "payload": {"firstInput": {"attachments": [{"ref": p.clone()}]}}});
        assert!(materialize_command_refs(&mut again, &s, &out).is_empty());
    }

    #[test]
    fn happy_path_resume_and_idempotent_commit() {
        let mut s = UploadStore::default();
        let t = Instant::now();
        let data = b"hello world";
        assert_eq!(
            s.begin(1, bp("u1", data, 2), t).unwrap()["nextChunkIndex"],
            0
        );
        assert_eq!(
            s.chunk(1, "u1", "s1", 0, &base64_encode(&data[..5]), t)
                .unwrap()["nextChunkIndex"],
            1
        );
        // resume: begin again tells where to continue; retransmit of chunk 0 is a no-op
        assert_eq!(
            s.begin(1, bp("u1", data, 2), t).unwrap()["nextChunkIndex"],
            1
        );
        assert_eq!(
            s.chunk(1, "u1", "s1", 0, &base64_encode(&data[..5]), t)
                .unwrap()["nextChunkIndex"],
            1
        );
        assert_eq!(
            s.chunk(1, "u1", "s1", 1, &base64_encode(&data[5..]), t)
                .unwrap()["nextChunkIndex"],
            2
        );
        let r = s.commit(1, "u1", "s1", t).unwrap();
        let rf = r["ref"].as_str().unwrap().to_string();
        assert_eq!(s.blob(&rf).unwrap().bytes, data);
        assert_eq!(s.staged_bytes(), 0);
        assert_eq!(s.commit(1, "u1", "s1", t).unwrap()["ref"], rf.as_str());
        let again = s.begin(1, bp("u1", data, 2), t).unwrap();
        assert_eq!(
            (again["state"].as_str(), again["ref"].as_str()),
            (Some("committed"), Some(rf.as_str()))
        );
    }

    #[test]
    fn rejects_bad_inputs() {
        let mut s = UploadStore::default();
        let t = Instant::now();
        let d = b"abc";
        assert_eq!(
            s.begin(1, bp("-bad", d, 1), t).err().unwrap().0,
            "proto.invalidPayload"
        );
        let mut z = bp("z", d, 0);
        z.total_chunks = 0;
        assert_eq!(
            s.begin(1, z, t).err().unwrap().0,
            "proto.invalidPayload",
            "bytes without chunks"
        );
        let mut big = bp("big", d, 1);
        big.total_bytes = ATTACHMENT_MAX_BYTES as u64 + 1;
        assert_eq!(s.begin(1, big, t).err().unwrap().0, "proto.payloadTooLarge");
        s.begin(1, bp("u", d, 2), t).unwrap();
        assert_eq!(
            s.begin(1, bp("u", b"abcd", 2), t).err().unwrap().0,
            "fault.attachment.uploadConflict"
        );
        assert_eq!(
            s.chunk(1, "u", "s1", 1, &base64_encode(d), t)
                .err()
                .unwrap()
                .0,
            "fault.attachment.chunkOutOfOrder"
        );
        assert_eq!(
            s.chunk(1, "u", "s1", 0, "!!!!", t).err().unwrap().0,
            "proto.invalidPayload"
        );
        assert_eq!(
            s.chunk(1, "u", "other", 0, &base64_encode(d), t)
                .err()
                .unwrap()
                .0,
            "fault.attachment.uploadNotFound"
        );
        assert_eq!(
            s.chunk(2, "u", "s1", 0, &base64_encode(d), t)
                .err()
                .unwrap()
                .0,
            "fault.attachment.uploadNotFound",
            "scoped to connection"
        );
        s.chunk(1, "u", "s1", 0, &base64_encode(d), t).unwrap();
        assert_eq!(
            s.commit(1, "u", "s1", t).err().unwrap().0,
            "fault.attachment.incomplete"
        );
    }

    #[test]
    fn checksum_mismatch_and_zero_byte_upload() {
        let mut s = UploadStore::default();
        let t = Instant::now();
        let mut p = bp("c", b"abc", 1);
        p.checksum = sha(b"xyz");
        s.begin(1, p, t).unwrap();
        s.chunk(1, "c", "s1", 0, &base64_encode(b"abc"), t).unwrap();
        assert_eq!(
            s.commit(1, "c", "s1", t).err().unwrap().0,
            "fault.attachment.checksumMismatch"
        );
        s.begin(1, bp("e", b"", 0), t).unwrap();
        assert!(s.commit(1, "e", "s1", t).unwrap()["ref"].is_string());
    }

    #[test]
    fn limits_concurrency_ttl_abort_and_connection_drop() {
        let mut s = UploadStore::default();
        let t = Instant::now();
        for i in 0..ATTACHMENT_UPLOAD_MAX_CONCURRENT {
            s.begin(1, bp(&format!("u{i}"), b"abc", 1), t).unwrap();
        }
        assert_eq!(
            s.begin(1, bp("extra", b"abc", 1), t).err().unwrap().0,
            "fault.attachment.tooManyUploads"
        );
        s.abort(1, "u0", "s1");
        s.begin(1, bp("extra", b"abc", 1), t).unwrap();
        s.drop_connection(1);
        assert_eq!(s.active(), 0);
        s.begin(2, bp("t", b"abc", 1), t).unwrap();
        s.chunk(2, "t", "s1", 0, &base64_encode(b"abc"), t).unwrap();
        assert_eq!(s.staged_bytes(), 3);
        let later = t + Duration::from_millis(ATTACHMENT_UPLOAD_TTL_MS + 1);
        assert_eq!(
            s.chunk(2, "t", "s1", 0, &base64_encode(b"abc"), later)
                .err()
                .unwrap()
                .0,
            "fault.attachment.uploadNotFound"
        );
        assert_eq!(s.staged_bytes(), 0, "expired upload frees its staged bytes");
    }

    #[test]
    fn staged_budget_is_enforced() {
        let mut s = UploadStore::default();
        let t = Instant::now();
        let chunk = vec![7u8; ATTACHMENT_CHUNK_MAX_BYTES];
        let c64 = base64_encode(&chunk);
        let per = ATTACHMENT_MAX_BYTES / ATTACHMENT_CHUNK_MAX_BYTES; // 40 chunks = 20 MiB
        let mut full = vec![];
        for _ in 0..per {
            full.extend_from_slice(&chunk);
        }
        // three 20 MiB uploads = 60 MiB staged; the fourth gets 4 MiB then hits the 64 MiB budget
        for u in 0..4 {
            s.begin(1, bp(&format!("u{u}"), &full, per as u64), t)
                .unwrap();
        }
        for u in 0..3 {
            for i in 0..per {
                s.chunk(1, &format!("u{u}"), "s1", i as u64, &c64, t)
                    .unwrap();
            }
        }
        for i in 0..8 {
            s.chunk(1, "u3", "s1", i, &c64, t).unwrap();
        }
        assert_eq!(s.staged_bytes(), ATTACHMENT_UPLOAD_MAX_STAGED_BYTES);
        assert_eq!(
            s.chunk(1, "u3", "s1", 8, &c64, t).err().unwrap().0,
            "fault.attachment.stagedBytesExceeded"
        );
        s.abort(1, "u3", "s1");
        assert_eq!(
            s.staged_bytes(),
            3 * ATTACHMENT_MAX_BYTES,
            "abort frees the budget"
        );
    }

    fn tmpdir(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("reev-att-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn staging_resumes_after_restart_on_a_new_connection() {
        let dir = tmpdir("resume");
        let t = Instant::now();
        let data = b"hello world";
        {
            let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
            s.begin(1, bp("u1", data, 2), t).unwrap();
            s.chunk(1, "u1", "s1", 0, &base64_encode(&data[..5]), t).unwrap();
        } // hub dies
        let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
        let b = s.begin(7, bp("u1", data, 2), t).unwrap();
        assert_eq!((b["state"].as_str(), b["nextChunkIndex"].as_u64()), (Some("staging"), Some(1)));
        assert_eq!(s.staged_bytes(), 5);
        // different params must not adopt the old chunks
        let mut other = bp("u1", b"zzz", 1);
        other.session_id = "s1".into();
        assert_eq!(s.begin(8, other, t).unwrap()["nextChunkIndex"], 0);
        s.abort(8, "u1", "s1");
        s.chunk(7, "u1", "s1", 1, &base64_encode(&data[5..]), t).unwrap();
        let rf = s.commit(7, "u1", "s1", t).unwrap()["ref"].as_str().unwrap().to_string();
        assert!(std::fs::read_dir(dir.join("staging")).unwrap().next().is_none(), "staging cleaned on commit");
        assert_eq!(s.blob(&rf).unwrap().bytes, data);
    }

    #[test]
    fn committed_blob_survives_restart_and_is_found_by_rebegin() {
        let dir = tmpdir("commit");
        let t = Instant::now();
        let data = b"abc";
        let rf = {
            let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
            s.begin(1, bp("u", data, 1), t).unwrap();
            s.chunk(1, "u", "s1", 0, &base64_encode(data), t).unwrap();
            s.commit(1, "u", "s1", t).unwrap()["ref"].as_str().unwrap().to_string()
        };
        let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
        assert_eq!(s.blob(&rf).unwrap().bytes, data);
        assert_eq!(s.blob(&rf).unwrap().file_name, "a.txt");
        let b = s.begin(5, bp("u", data, 1), t).unwrap();
        assert_eq!((b["state"].as_str(), b["ref"].as_str()), (Some("committed"), Some(rf.as_str())));
        // refs stay unique after restart
        s.begin(5, bp("v", b"xyz", 1), t).unwrap();
        s.chunk(5, "v", "s1", 0, &base64_encode(b"xyz"), t).unwrap();
        assert_ne!(s.commit(5, "v", "s1", t).unwrap()["ref"].as_str().unwrap(), rf);
    }

    fn store_with_blob(dir: &std::path::Path, r: &str, bytes: &[u8]) -> UploadStore {
        let mut s = UploadStore::with_dir(dir.to_path_buf(), DEFAULT_BLOB_TTL_MS);
        s.blobs.insert(
            r.to_string(),
            Committed { session_id: "s1".into(), file_name: "a.txt".into(), mime: "text/plain".into(), bytes: bytes.to_vec() },
        );
        s
    }

    #[test]
    fn a_materialized_copy_still_opens_after_the_blob_is_gone() {
        let dir = tmpdir("fallback-copy");
        let mut s = store_with_blob(&dir, "att_fallback", b"the bytes the user attached");
        let first = s.materialize("att_fallback", &dir).expect("first materialize writes the copy");
        assert!(first.is_file());

        // the blob expires out of memory (TTL, or a restart that could not read its .bin) - the copy stays
        s.blobs.remove("att_fallback");
        let again = s.materialize("att_fallback", &dir).expect("the copy on disk is still readable");
        assert_eq!(again, first);
        assert_eq!(std::fs::read(&again).unwrap(), b"the bytes the user attached");
    }

    #[test]
    fn no_blob_and_no_copy_is_still_a_miss_rather_than_a_guess() {
        let dir = tmpdir("fallback-miss");
        let mut s = store_with_blob(&dir, "att_gone", b"x");
        s.blobs.remove("att_gone");
        assert!(s.materialize("att_gone", &dir).is_none(), "nothing on disk and nothing in memory is a real miss");

        // and a ref whose copy directory holds two files is ambiguous, not a coin flip
        let tag: String = Sha256::digest(b"att_two").iter().take(4).map(|x| format!("{x:02x}")).collect();
        let d = dir.join("files").join(&tag);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), b"1").unwrap();
        std::fs::write(d.join("b.txt"), b"2").unwrap();
        assert!(s.materialize("att_two", &dir).is_none(), "two copies under one tag must not be guessed between");
    }

    #[test]
    fn expired_blobs_are_dropped_on_load() {
        let dir = tmpdir("ttl");
        let t = Instant::now();
        let rf = {
            let mut s = UploadStore::with_dir(dir.clone(), 1);
            s.begin(1, bp("u", b"abc", 1), t).unwrap();
            s.chunk(1, "u", "s1", 0, &base64_encode(b"abc"), t).unwrap();
            s.commit(1, "u", "s1", t).unwrap()["ref"].as_str().unwrap().to_string()
        };
        std::thread::sleep(Duration::from_millis(5));
        let s = UploadStore::with_dir(dir.clone(), 1);
        assert!(s.blob(&rf).is_none());
        assert!(std::fs::read_dir(dir.join("blobs")).unwrap().next().is_none());
    }

    #[test]
    fn status_reports_received_prefix_across_restart_and_after_commit() {
        let dir = tmpdir("status");
        let t = Instant::now();
        let data = b"hello world";
        {
            let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
            assert_eq!(s.status(1, "u1", "s1").unwrap_err().0, "fault.attachment.uploadNotFound");
            s.begin(1, bp("u1", data, 2), t).unwrap();
            let st = s.status(1, "u1", "s1").unwrap();
            assert_eq!((st["nextChunkIndex"].as_u64(), st["receivedChunks"].clone()), (Some(0), json!([])));
            s.chunk(1, "u1", "s1", 0, &base64_encode(&data[..5]), t).unwrap();
            let st = s.status(1, "u1", "s1").unwrap();
            assert_eq!((st["state"].as_str(), st["receivedChunks"].clone(), st["receivedBytes"].as_u64()), (Some("staging"), json!([0]), Some(5)));
            // another session cannot see it
            assert!(s.status(1, "u1", "other").is_err());
        } // hub dies
        let mut s = UploadStore::with_dir(dir.clone(), DEFAULT_BLOB_TTL_MS);
        let st = s.status(9, "u1", "s1").unwrap();
        assert_eq!((st["state"].as_str(), st["nextChunkIndex"].as_u64(), st["totalChunks"].as_u64()), (Some("staging"), Some(1), Some(2)));
        s.begin(9, bp("u1", data, 2), t).unwrap();
        s.chunk(9, "u1", "s1", 1, &base64_encode(&data[5..]), t).unwrap();
        let rf = s.commit(9, "u1", "s1", t).unwrap()["ref"].as_str().unwrap().to_string();
        let st = s.status(9, "u1", "s1").unwrap();
        assert_eq!((st["state"].as_str(), st["ref"].as_str()), (Some("committed"), Some(rf.as_str())));
        assert_eq!(ATTACHMENT_UPLOAD_TTL_MS, 30 * 60_000);
    }
}

#[cfg(test)]
mod materialized_sweep_tests {
    use super::*;
    use std::collections::HashSet;

    fn copy(dir: &std::path::Path, r: &str, name: &str, bytes: &[u8]) {
        let d = dir.join("files").join(materialized_tag(r));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(name), bytes).unwrap();
    }

    fn tag_dir(dir: &std::path::Path, r: &str) -> std::path::PathBuf {
        dir.join("files").join(materialized_tag(r))
    }

    /// The case the grace period exists for: a copy that no transcript mentions yet survives the pass, and the
    /// same copy is deleted once it is older than the grace period and still unreferenced. Both directions,
    /// because a grace period tested only in the "keeps it" direction is not tested at all.
    #[test]
    fn a_copy_no_transcript_mentions_survives_the_grace_period_and_not_after_it() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        let now = now_ms();
        copy(dir, "att_aaaa000000000000_1", "photo.png", b"x");
        let mut referenced: HashSet<String> = HashSet::new();
        referenced.insert("att_bbbb000000000000_2".to_string());
        copy(dir, "att_bbbb000000000000_2", "kept.pdf", b"yy");

        // Fresh copy, no reference: held, not deleted.
        let rep = sweep_materialized(dir, &referenced, MATERIALIZED_GRACE_MS, now);
        assert_eq!((rep.removed, rep.held, rep.kept), (0, 1, 1), "fresh unreferenced copy is held: {rep:?}");
        assert!(tag_dir(dir, "att_aaaa000000000000_1").is_dir(), "the in-flight copy is still on disk");

        // Same copy, past the grace period, still unreferenced: deleted.
        let later = now + MATERIALIZED_GRACE_MS + 1;
        let rep = sweep_materialized(dir, &referenced, MATERIALIZED_GRACE_MS, later);
        assert_eq!((rep.removed, rep.held, rep.kept), (1, 0, 1), "past the grace period it goes: {rep:?}");
        assert!(!tag_dir(dir, "att_aaaa000000000000_1").exists(), "unreferenced and old: removed");
        assert!(tag_dir(dir, "att_bbbb000000000000_2").is_dir(), "a referenced copy stays, whatever its age");
        assert!(rep.bytes > 0, "the report says how much it reclaimed");
    }

    #[test]
    fn a_copy_older_than_the_grace_period_but_referenced_is_never_removed() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path();
        copy(dir, "att_cccc000000000000_3", "old.png", b"zzz");
        let mut referenced: HashSet<String> = HashSet::new();
        referenced.insert("att_cccc000000000000_3".to_string());
        let rep = sweep_materialized(dir, &referenced, MATERIALIZED_GRACE_MS, now_ms() + 10 * MATERIALIZED_GRACE_MS);
        assert_eq!((rep.removed, rep.kept), (0, 1), "{rep:?}");
        assert!(tag_dir(dir, "att_cccc000000000000_3").is_dir());
    }
}
