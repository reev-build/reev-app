//! Rewind snapshot store.
//!
//! Layout under the store dir:
//!   objects/<2 hex>/<62 hex>   file bytes named by sha256 (dedup; written tmp + rename; verified on restore)
//!   tmp/                       in-flight writes (swept by prune)
//!   index.sqlite               snapshots + entries + objects (WAL)
//! A snapshot is "state of these paths before the edit". Calls with the same (session_id, turn_id) merge into one
//! snapshot and the first record of a path wins, so a multi-edit turn restores to its true starting state.
pub mod secrets;
pub mod summary;
mod gitx;
mod manifest;
pub mod review;

pub use secrets::*;
pub use summary::*;
pub use review::*;

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("path escapes workspace root or contains '..': {0}")]
    Escape(String),
    #[error("snapshot {0} not found")]
    NotFound(i64),
    #[error("git: {0}")]
    Git(String),
    #[error("no recorded turn {0}")]
    NoSuchTurn(String),
    #[error("turn has no changed file {0}")]
    NoSuchFile(String),
    #[error("unavailable: {0}")]
    Unavailable(String),
}
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Config {
    pub retention_days: u32,
    /// Cap on the sum of distinct object sizes; oldest snapshots are dropped first.
    pub max_bytes: u64,
    /// Larger files are recorded as skipped, not stored.
    pub max_file_bytes: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self { retention_days: 30, max_bytes: 512 * 1024 * 1024, max_file_bytes: 8 * 1024 * 1024 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SnapshotId(pub i64);

pub struct SnapshotRequest<'a> {
    pub session_id: &'a str,
    pub turn_id: &'a str,
    pub workspace_root: &'a Path,
    pub paths: &'a [PathBuf],
    pub label: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotOutcome {
    pub id: SnapshotId,
    /// Paths newly recorded by this call (already-recorded paths of the same turn are not repeated).
    pub recorded: Vec<String>,
    pub skipped: Vec<Skipped>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub id: SnapshotId,
    pub session_id: String,
    pub turn_id: String,
    pub workspace_root: String,
    pub ts_ms: i64,
    pub label: Option<String>,
    pub files: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryInfo {
    pub path: String,
    /// Before state: File (bytes stored), Absent (tombstone: restore deletes), Skipped (NOT captured, restore cannot undo).
    pub state: EntryState,
    pub hash: Option<String>,
    pub size: u64,
    pub mode: Option<u32>,
    /// Why a Skipped entry was not captured.
    pub reason: Option<String>,
    /// State right after the edit, if `record_after_edit` ran: hash, or None + after_recorded for "deleted".
    pub after_recorded: bool,
    pub after_hash: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryState {
    File,
    Absent,
    Skipped,
}
impl EntryState {
    fn parse(s: &str) -> Self {
        match s {
            "file" => Self::File,
            "absent" => Self::Absent,
            _ => Self::Skipped,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDetail {
    pub info: SnapshotInfo,
    pub entries: Vec<EntryInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct Filter<'a> {
    pub session_id: Option<&'a str>,
    pub since_ms: Option<i64>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct RestoreOpts {
    /// Restrict to these paths (workspace-relative or absolute inside the root).
    pub paths: Option<Vec<PathBuf>>,
    pub dry_run: bool,
    /// Overwrite files whose current state differs from the recorded post-edit state (or has none recorded).
    pub force: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    /// Applied (empty on dry_run).
    pub restored: Vec<String>,
    /// Files that did not exist before the edit and were removed (empty on dry_run).
    pub deleted: Vec<String>,
    /// dry_run only: what a real restore would do.
    pub would_restore: Vec<String>,
    pub would_delete: Vec<String>,
    /// Current state differs from the recorded post-edit state; left untouched unless `force`.
    pub conflicts: Vec<Conflict>,
    /// Already identical to the snapshot.
    pub unchanged: Vec<String>,
    /// Not captured at snapshot time, unsafe path, corrupt object, ...: NOT restored.
    pub skipped: Vec<Skipped>,
}
impl RestoreReport {
    /// True only if every requested path ended in the snapshot state: nothing skipped, nothing in conflict.
    pub fn complete(&self) -> bool {
        self.skipped.is_empty() && self.conflicts.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PruneReport {
    pub snapshots_removed: usize,
    pub objects_removed: usize,
    pub bytes_freed: u64,
}

pub struct SnapshotStore {
    pub(crate) dir: PathBuf,
    pub(crate) db: Connection,
    pub(crate) cfg: Config,
    pub(crate) clock: Box<dyn Fn() -> i64 + Send>,
}

fn wall_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Root-relative normalised path. Rejects any '..' component, paths outside the root and the root itself.
pub(crate) fn relative_in_root(root: &Path, p: &Path) -> Result<PathBuf> {
    let err = || Error::Escape(p.display().to_string());
    if p.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err(err());
    }
    let joined = if p.is_absolute() { p.to_path_buf() } else { root.join(p) };
    let norm = |x: &Path| -> PathBuf { x.components().filter(|c| !matches!(c, Component::CurDir)).collect() };
    let rel = norm(&joined).strip_prefix(norm(root)).map_err(|_| err())?.to_path_buf();
    if rel.as_os_str().is_empty() {
        return Err(err());
    }
    Ok(rel)
}

/// Canonicalise the deepest existing ancestor of `root/rel` and require it to stay under the canonical root,
/// so no component can traverse a symlink out of the workspace (in-root directory symlinks are fine).
pub(crate) fn escapes_root(root: &Path, rel: &Path) -> bool {
    let Ok(canon_root) = fs::canonicalize(root) else { return true };
    let mut cur = root.join(rel);
    cur.pop(); // the file itself is checked separately (never follow a final symlink)
    loop {
        match fs::canonicalize(&cur) {
            Ok(c) => return !c.starts_with(&canon_root),
            Err(_) => {
                if !cur.pop() || !cur.starts_with(root) {
                    return false;
                }
            }
        }
    }
}

fn mode_of(m: &fs::Metadata) -> Option<u32> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        Some(m.permissions().mode() & 0o7777)
    }
    #[cfg(not(unix))]
    {
        let _ = m;
        None
    }
}

impl SnapshotStore {
    pub fn open(dir: &Path, cfg: Config) -> Result<Self> {
        fs::create_dir_all(dir.join("objects"))?;
        fs::create_dir_all(dir.join("tmp"))?;
        let db = Connection::open(dir.join("index.sqlite"))?;
        db.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;
             CREATE TABLE IF NOT EXISTS snapshots(
               id INTEGER PRIMARY KEY, session_id TEXT NOT NULL, turn_id TEXT NOT NULL, workspace_root TEXT NOT NULL,
               ts_ms INTEGER NOT NULL, label TEXT, UNIQUE(session_id, turn_id));
             CREATE INDEX IF NOT EXISTS snapshots_ts ON snapshots(ts_ms);
             CREATE TABLE IF NOT EXISTS objects(hash TEXT PRIMARY KEY, size INTEGER NOT NULL);
             CREATE TABLE IF NOT EXISTS entries(
               snapshot_id INTEGER NOT NULL REFERENCES snapshots(id) ON DELETE CASCADE,
               path TEXT NOT NULL, state TEXT NOT NULL, hash TEXT, size INTEGER NOT NULL DEFAULT 0, mode INTEGER, reason TEXT,
               after_recorded INTEGER NOT NULL DEFAULT 0, after_hash TEXT,
               PRIMARY KEY(snapshot_id, path));
             CREATE INDEX IF NOT EXISTS entries_hash ON entries(hash);",
        )?;
        Self::init_turn_tables(&db)?;
        Ok(Self { dir: dir.to_path_buf(), db, cfg, clock: Box::new(wall_ms) })
    }

    pub fn with_clock(mut self, f: impl Fn() -> i64 + Send + 'static) -> Self {
        self.clock = Box::new(f);
        self
    }

    pub(crate) fn object_path(&self, hash: &str) -> PathBuf {
        self.dir.join("objects").join(&hash[..2]).join(&hash[2..])
    }

    fn put_object(&self, bytes: &[u8]) -> Result<String> {
        let hash = hex::encode(Sha256::digest(bytes));
        let dest = self.object_path(&hash);
        if !dest.exists() {
            fs::create_dir_all(dest.parent().unwrap())?;
            let tmp = self.dir.join("tmp").join(format!("{hash}.{}", std::process::id()));
            {
                let mut f = fs::File::create(&tmp)?;
                f.write_all(bytes)?;
                f.sync_all()?;
            }
            fs::rename(&tmp, &dest)?;
        }
        self.db.execute("INSERT OR IGNORE INTO objects(hash,size) VALUES(?,?)", params![hash, bytes.len() as i64])?;
        Ok(hash)
    }

    /// Record the current state of `paths` before an edit. Same (session_id, turn_id) merges; the first record of a
    /// path wins. Every requested path gets an entry: File (bytes stored), Absent (tombstone) or Skipped (with reason),
    /// so a rewind that cannot undo something is never reported as complete.
    pub fn snapshot_before_edit(&mut self, req: &SnapshotRequest) -> Result<SnapshotOutcome> {
        let now = (self.clock)();
        let root = req.workspace_root.to_string_lossy().to_string();
        let existing: Option<i64> = self.db.query_row("SELECT id FROM snapshots WHERE session_id=? AND turn_id=?", params![req.session_id, req.turn_id], |r| r.get(0)).optional()?;
        let id = match existing {
            Some(i) => i,
            None => {
                self.db.execute("INSERT INTO snapshots(session_id,turn_id,workspace_root,ts_ms,label) VALUES(?,?,?,?,?)", params![req.session_id, req.turn_id, root, now, req.label])?;
                self.db.last_insert_rowid()
            }
        };
        let mut recorded = vec![];
        let mut skipped = vec![];
        for p in req.paths {
            let rel = match relative_in_root(req.workspace_root, p) {
                Ok(r) => r,
                Err(_) => {
                    // no entry possible (no safe key); surfaced to the caller only
                    skipped.push(Skipped { path: p.display().to_string(), reason: "outside workspace or contains '..'".into() });
                    continue;
                }
            };
            let key = rel.to_string_lossy().replace('\\', "/");
            let already: bool = self.db.query_row("SELECT 1 FROM entries WHERE snapshot_id=? AND path=?", params![id, key], |_| Ok(())).optional()?.is_some();
            if already {
                continue;
            }
            let abs = req.workspace_root.join(&rel);
            let skip = |this: &Self, reason: String| -> Result<Skipped> {
                this.db.execute("INSERT INTO entries(snapshot_id,path,state,reason) VALUES(?,?,'skipped',?)", params![id, key, reason])?;
                Ok(Skipped { path: key.clone(), reason })
            };
            if escapes_root(req.workspace_root, &rel) {
                skipped.push(skip(self, "symlink escapes workspace".into())?);
                continue;
            }
            match fs::symlink_metadata(&abs) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.db.execute("INSERT INTO entries(snapshot_id,path,state) VALUES(?,?,'absent')", params![id, key])?;
                    recorded.push(key);
                }
                Err(e) => skipped.push(skip(self, format!("stat failed: {e}"))?),
                Ok(m) if !m.is_file() => skipped.push(skip(self, if m.file_type().is_symlink() { "symlink" } else { "not a regular file" }.into())?),
                Ok(m) if m.len() > self.cfg.max_file_bytes => skipped.push(skip(self, format!("larger than {} bytes", self.cfg.max_file_bytes))?),
                Ok(m) => match fs::read(&abs) {
                    Ok(bytes) => {
                        let hash = self.put_object(&bytes)?;
                        self.db.execute("INSERT INTO entries(snapshot_id,path,state,hash,size,mode) VALUES(?,?,'file',?,?,?)", params![id, key, hash, bytes.len() as i64, mode_of(&m)])?;
                        recorded.push(key);
                    }
                    Err(e) => skipped.push(skip(self, format!("read failed: {e}"))?),
                },
            }
        }
        Ok(SnapshotOutcome { id: SnapshotId(id), recorded, skipped })
    }

    /// Record what the edit produced (content hash, or "deleted") for already-snapshotted paths of this turn.
    /// Restore uses it as the dirty check: current state != post-edit state means someone changed the file since.
    /// Does not store bytes. LAST call wins (it is the latest state the agent left); call it after every edit.
    pub fn record_after_edit(&mut self, session_id: &str, turn_id: &str, workspace_root: &Path, paths: &[PathBuf]) -> Result<usize> {
        let id: Option<i64> = self.db.query_row("SELECT id FROM snapshots WHERE session_id=? AND turn_id=?", params![session_id, turn_id], |r| r.get(0)).optional()?;
        let Some(id) = id else { return Ok(0) };
        let mut n = 0;
        for p in paths {
            let Ok(rel) = relative_in_root(workspace_root, p) else { continue };
            let key = rel.to_string_lossy().replace('\\', "/");
            let abs = workspace_root.join(&rel);
            let hash = match fs::symlink_metadata(&abs) {
                Ok(m) if m.is_file() => fs::read(&abs).ok().map(|b| hex::encode(Sha256::digest(&b))),
                _ => None,
            };
            n += self.db.execute("UPDATE entries SET after_recorded=1, after_hash=? WHERE snapshot_id=? AND path=?", params![hash, id, key])?;
        }
        Ok(n)
    }

    pub fn list(&self, f: &Filter) -> Result<Vec<SnapshotInfo>> {
        let mut st = self.db.prepare(
            "SELECT s.id,s.session_id,s.turn_id,s.workspace_root,s.ts_ms,s.label,(SELECT count(*) FROM entries e WHERE e.snapshot_id=s.id)
             FROM snapshots s WHERE (?1 IS NULL OR s.session_id=?1) AND (?2 IS NULL OR s.ts_ms>=?2) ORDER BY s.ts_ms DESC, s.id DESC LIMIT ?3",
        )?;
        let rows = st.query_map(params![f.session_id, f.since_ms, f.limit.map(|l| l as i64).unwrap_or(-1)], |r| {
            Ok(SnapshotInfo { id: SnapshotId(r.get(0)?), session_id: r.get(1)?, turn_id: r.get(2)?, workspace_root: r.get(3)?, ts_ms: r.get(4)?, label: r.get(5)?, files: r.get(6)? })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    pub fn get(&self, id: SnapshotId) -> Result<SnapshotDetail> {
        let info = self
            .db
            .query_row("SELECT s.id,s.session_id,s.turn_id,s.workspace_root,s.ts_ms,s.label,(SELECT count(*) FROM entries e WHERE e.snapshot_id=s.id) FROM snapshots s WHERE s.id=?", [id.0], |r| {
                Ok(SnapshotInfo { id: SnapshotId(r.get(0)?), session_id: r.get(1)?, turn_id: r.get(2)?, workspace_root: r.get(3)?, ts_ms: r.get(4)?, label: r.get(5)?, files: r.get(6)? })
            })
            .optional()?
            .ok_or(Error::NotFound(id.0))?;
        let mut st = self.db.prepare("SELECT path,state,hash,size,mode,reason,after_recorded,after_hash FROM entries WHERE snapshot_id=? ORDER BY path")?;
        let entries = st
            .query_map([id.0], |r| {
                Ok(EntryInfo {
                    path: r.get(0)?,
                    state: EntryState::parse(&r.get::<_, String>(1)?),
                    hash: r.get(2)?,
                    size: r.get::<_, i64>(3)? as u64,
                    mode: r.get::<_, Option<i64>>(4)?.map(|m| m as u32),
                    reason: r.get(5)?,
                    after_recorded: r.get::<_, i64>(6)? == 1,
                    after_hash: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(SnapshotDetail { info, entries })
    }

    /// Read the stored bytes of one entry (verifies the hash).
    pub fn read_object(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        match fs::read(self.object_path(hash)) {
            Ok(b) if hex::encode(Sha256::digest(&b)) == hash => Ok(Some(b)),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    /// Put files back to the snapshot state. Atomic per file (stage in the same directory, fsync, rename).
    /// Dirty check: if the current state differs from the recorded post-edit state (or none was recorded), the path is
    /// reported as a conflict and left untouched unless `opts.force`. `dry_run` changes nothing and fills would_*.
    pub fn restore(&self, id: SnapshotId, opts: &RestoreOpts) -> Result<RestoreReport> {
        let detail = self.get(id)?;
        let root = PathBuf::from(&detail.info.workspace_root);
        let wanted: Option<HashSet<String>> = opts.paths.as_ref().map(|ps| ps.iter().filter_map(|p| relative_in_root(&root, p).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).collect());
        let hash_of = |abs: &Path| fs::read(abs).ok().map(|b| hex::encode(Sha256::digest(&b)));
        let mut rep = RestoreReport::default();
        for e in &detail.entries {
            if wanted.as_ref().is_some_and(|w| !w.contains(&e.path)) {
                continue;
            }
            let skip = |rep: &mut RestoreReport, reason: &str| rep.skipped.push(Skipped { path: e.path.clone(), reason: reason.into() });
            if e.state == EntryState::Skipped {
                skip(&mut rep, &format!("not captured: {}", e.reason.clone().unwrap_or_default()));
                continue;
            }
            let Ok(rel) = relative_in_root(&root, Path::new(&e.path)) else {
                skip(&mut rep, "outside workspace");
                continue;
            };
            if escapes_root(&root, &rel) {
                skip(&mut rep, "symlink escapes workspace");
                continue;
            }
            let abs = root.join(&rel);
            let meta = fs::symlink_metadata(&abs).ok();
            if meta.as_ref().is_some_and(|m| m.file_type().is_symlink()) {
                skip(&mut rep, "symlink");
                continue;
            }
            if meta.as_ref().is_some_and(|m| !m.is_file()) {
                skip(&mut rep, "not a regular file");
                continue;
            }
            let current: Option<String> = meta.as_ref().and_then(|_| hash_of(&abs));
            if meta.is_some() && current.is_none() {
                skip(&mut rep, "read failed");
                continue;
            }
            // already in the snapshot state?
            let target: Option<&str> = if e.state == EntryState::File { e.hash.as_deref() } else { None };
            if current.as_deref() == target {
                rep.unchanged.push(e.path.clone());
                continue;
            }
            // dirty check against the post-edit state
            if !opts.force {
                if !e.after_recorded {
                    rep.conflicts.push(Conflict { path: e.path.clone(), reason: "post-edit state not recorded; cannot verify nobody changed it".into() });
                    continue;
                }
                if current != e.after_hash {
                    rep.conflicts.push(Conflict { path: e.path.clone(), reason: "changed since the edit".into() });
                    continue;
                }
            }
            if e.state == EntryState::Absent {
                if opts.dry_run {
                    rep.would_delete.push(e.path.clone());
                } else {
                    fs::remove_file(&abs)?;
                    rep.deleted.push(e.path.clone());
                }
                continue;
            }
            let Some(bytes) = self.read_object(target.unwrap_or_default())? else {
                skip(&mut rep, "object missing or corrupt");
                continue;
            };
            if opts.dry_run {
                rep.would_restore.push(e.path.clone());
                continue;
            }
            if let Some(parent) = abs.parent() {
                fs::create_dir_all(parent)?;
                if escapes_root(&root, &rel) {
                    skip(&mut rep, "symlink escapes workspace");
                    continue;
                }
            }
            let tmp = abs.with_file_name(format!(".reev-restore-{}.tmp", std::process::id()));
            {
                let mut f = fs::File::create(&tmp)?;
                f.write_all(&bytes)?;
                f.sync_all()?;
            }
            #[cfg(unix)]
            if let Some(mode) = e.mode {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
            }
            fs::rename(&tmp, &abs)?;
            rep.restored.push(e.path.clone());
        }
        Ok(rep)
    }

    pub fn delete_snapshot(&mut self, id: SnapshotId) -> Result<bool> {
        Ok(self.db.execute("DELETE FROM snapshots WHERE id=?", [id.0])? > 0)
    }

    /// Distinct object bytes currently referenced.
    pub fn total_bytes(&self) -> Result<u64> {
        Ok(self.db.query_row("SELECT coalesce(sum(size),0) FROM objects", [], |r| r.get::<_, i64>(0))? as u64)
    }

    /// Retention (age), then size cap (oldest first), then object GC and stale tmp sweep.
    pub fn prune(&mut self) -> Result<PruneReport> {
        let now = (self.clock)();
        let mut rep = PruneReport::default();
        let cutoff = now - self.cfg.retention_days as i64 * 86_400_000;
        rep.snapshots_removed += self.db.execute("DELETE FROM snapshots WHERE ts_ms < ?", [cutoff])?;
        self.prune_turns(cutoff)?;
        self.gc_into(&mut rep)?;
        while self.total_bytes()? > self.cfg.max_bytes {
            let oldest: Option<i64> = self.db.query_row("SELECT id FROM snapshots ORDER BY ts_ms ASC, id ASC LIMIT 1", [], |r| r.get(0)).optional()?;
            let Some(oldest) = oldest else { break };
            self.db.execute("DELETE FROM snapshots WHERE id=?", [oldest])?;
            rep.snapshots_removed += 1;
            self.gc_into(&mut rep)?;
        }
        // orphan files not in the objects table (crash between rename and insert) and stale tmp files
        let known: HashSet<String> = self.db.prepare("SELECT hash FROM objects")?.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        for sub in fs::read_dir(self.dir.join("objects"))?.flatten() {
            let prefix = sub.file_name().to_string_lossy().to_string();
            for f in fs::read_dir(sub.path())?.flatten() {
                let hash = format!("{prefix}{}", f.file_name().to_string_lossy());
                if !known.contains(&hash) {
                    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                    if fs::remove_file(f.path()).is_ok() {
                        rep.objects_removed += 1;
                        rep.bytes_freed += len;
                    }
                }
            }
        }
        for f in fs::read_dir(self.dir.join("tmp"))?.flatten() {
            let old = f.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() > 3600);
            if old {
                let _ = fs::remove_file(f.path());
            }
        }
        Ok(rep)
    }

    fn gc_into(&mut self, rep: &mut PruneReport) -> Result<()> {
        let dead: Vec<(String, i64)> = self
            .db
            .prepare("SELECT hash,size FROM objects WHERE hash NOT IN (SELECT hash FROM entries WHERE hash IS NOT NULL)")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (h, size) in dead {
            self.db.execute("DELETE FROM objects WHERE hash=?", [&h])?;
            if fs::remove_file(self.object_path(&h)).is_ok() {
                rep.objects_removed += 1;
                rep.bytes_freed += size as u64;
            }
        }
        Ok(())
    }
}
