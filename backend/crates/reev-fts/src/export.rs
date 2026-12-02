//! Single-file portable export/import of sessions and messages.
//!
//! Format `reev-sessions-export` v1: UTF-8 JSON Lines. Line 1 is a header, then for each session a
//! `session` line followed by its `message` lines, then a trailer with counts and the SHA-256 of
//! every byte before the trailer line. Export writes a temp file and renames it (atomic). Import
//! checks the hash and counts, applies everything in one transaction, and changes nothing on error.
//! Message text is exported verbatim: it can contain secrets the user pasted. Run the secret scan
//! from reev-snapshots first if the file will leave the device.
use crate::{put_message, put_session, FtsError, FtsIndex, MessageRec, Result, SessionRec};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Seek, Write};
use std::path::Path;

/// Export format name written in the header.
pub const FORMAT: &str = "reev-sessions-export";
/// Export format version.
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Line {
    Header { format: String, version: u32, created_at: i64 },
    Session { session_id: String, title: String, project: Option<String>, updated_at: i64 },
    Message { message_id: String, session_id: String, seq: i64, role: String, ts: i64, text: String },
    End { sessions: u64, messages: u64, sha256: String },
}

/// Rewrites or drops a message before export (`None` drops it).
pub type MessageTransform = std::sync::Arc<dyn Fn(&MessageRec) -> Option<MessageRec> + Send + Sync>;
/// Rewrites a session title before export.
pub type TitleTransform = std::sync::Arc<dyn Fn(&str) -> String + Send + Sync>;

/// Options for [`FtsIndex::export_to`].
#[derive(Clone, Default)]
pub struct ExportOptions {
    /// Called for every message before it is written. None drops the message, Some replaces it.
    pub transform: Option<MessageTransform>,
    /// Called for every session title before it is written.
    pub title_transform: Option<TitleTransform>,
    /// Only these sessions (all when None).
    pub session_ids: Option<Vec<String>>,
    /// Stored in the header; pass the current unix time.
    pub created_at: i64,
    /// zstd compression level for the written file (None = plain JSON Lines).
    /// The SHA-256 in the trailer always covers the PLAINTEXT lines, so a
    /// compressed export verifies exactly like a plain one on import.
    pub compress: Option<i32>,
}
/// What an export wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    /// Sessions written.
    pub sessions: u64,
    /// Messages written.
    pub messages: u64,
    /// Bytes written, including the trailer.
    pub bytes: u64,
    /// SHA-256 (hex) of every byte before the trailer line.
    pub sha256: String,
}
/// How [`FtsIndex::import_from`] treats existing sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Upsert every session and message from the file.
    Merge,
    /// Leave sessions that already exist untouched (with their messages).
    SkipExistingSessions,
}
/// What an import did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Sessions that did not exist before.
    pub sessions_added: u64,
    /// Existing sessions that were overwritten.
    pub sessions_updated: u64,
    /// Existing sessions left alone (`SkipExistingSessions`).
    pub sessions_skipped: u64,
    /// Messages inserted or replaced.
    pub messages_upserted: u64,
}

struct HashingWriter<W: Write> {
    w: W,
    h: Sha256,
    n: u64,
}
impl<W: Write> HashingWriter<W> {
    fn line(&mut self, l: &Line) -> Result<()> {
        let mut b = serde_json::to_vec(l).map_err(|e| FtsError::BadExport(e.to_string()))?;
        b.push(b'\n');
        self.h.update(&b);
        self.n += b.len() as u64;
        self.w.write_all(&b)?;
        Ok(())
    }
}

/// Create a file with owner-only permissions (0600 on Unix): exports carry raw message text.
fn private_file(path: &Path) -> Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    Ok(o.open(path)?)
}

impl FtsIndex {
    /// Write the selected sessions and their messages to `dest` as JSON Lines through a temp file and an atomic rename. Message text is written verbatim unless a transform changes it.
    pub fn export_to(&self, dest: &Path, o: &ExportOptions) -> Result<ExportReport> {
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p)?;
        }
        let tmp = dest.with_extension("part");
        let f = private_file(&tmp)?;
        let mut w: HashingWriter<Box<dyn Write>> = match o.compress {
            Some(level) => {
                // autofinish: dropping the box completes the zstd frame
                let enc = zstd::stream::Encoder::new(f, level).map_err(FtsError::Io)?.auto_finish();
                HashingWriter { w: Box::new(enc), h: Sha256::new(), n: 0 }
            }
            None => HashingWriter { w: Box::new(std::io::BufWriter::new(f)), h: Sha256::new(), n: 0 },
        };
        let res = (|| -> Result<(u64, u64)> {
            w.line(&Line::Header { format: FORMAT.into(), version: VERSION, created_at: o.created_at })?;
            let mut sessions = 0u64;
            let mut messages = 0u64;
            let mut st = self.db.prepare("SELECT session_id,title,project,updated_at FROM sessions ORDER BY updated_at, session_id")?;
            let list: Vec<SessionRec> = st
                .query_map([], |r| Ok(SessionRec { session_id: r.get(0)?, title: r.get(1)?, project: r.get(2)?, updated_at: r.get(3)? }))?
                .collect::<std::result::Result<_, _>>()?;
            let mut ms = self.db.prepare("SELECT message_id,session_id,seq,role,ts,text FROM messages WHERE session_id=?1 ORDER BY seq,id")?;
            for s in list {
                if let Some(ids) = &o.session_ids {
                    if !ids.contains(&s.session_id) {
                        continue;
                    }
                }
                let title = match &o.title_transform { Some(f) => f(&s.title), None => s.title.clone() };
                w.line(&Line::Session { session_id: s.session_id.clone(), title, project: s.project, updated_at: s.updated_at })?;
                sessions += 1;
                let rows = ms.query_map([&s.session_id], |r| {
                    Ok(Line::Message { message_id: r.get(0)?, session_id: r.get(1)?, seq: r.get(2)?, role: r.get(3)?, ts: r.get(4)?, text: r.get(5)? })
                })?;
                for l in rows {
                    let l = l?;
                    let l = match (&o.transform, l) {
                        (Some(f), Line::Message { message_id, session_id, seq, role, ts, text }) => {
                            let rec = MessageRec { message_id, session_id, seq, role, ts, text };
                            match f(&rec) {
                                Some(r) => Line::Message { message_id: r.message_id, session_id: r.session_id, seq: r.seq, role: r.role, ts: r.ts, text: r.text },
                                None => continue,
                            }
                        }
                        (_, l) => l,
                    };
                    w.line(&l)?;
                    messages += 1;
                }
            }
            Ok((sessions, messages))
        })();
        let (sessions, messages) = match res {
            Ok(v) => v,
            Err(e) => {
                drop(w);
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        };
        let sha = hex::encode(w.h.clone().finalize());
        let end = serde_json::to_vec(&Line::End { sessions, messages, sha256: sha.clone() }).map_err(|e| FtsError::BadExport(e.to_string()))?;
        w.w.write_all(&end)?;
        w.w.write_all(b"\n")?;
        w.w.flush()?;
        drop(w.w); // completes the zstd frame when compressed
        std::fs::File::open(&tmp)?.sync_all()?;
        let bytes = std::fs::metadata(&tmp)?.len();
        std::fs::rename(&tmp, dest)?;
        Ok(ExportReport { sessions, messages, bytes, sha256: sha })
    }

    /// Import an export file in one transaction. The hash and counts are checked first; on any error nothing changes.
    pub fn import_from(&mut self, src: &Path, mode: ImportMode) -> Result<ImportReport> {
        let bad = |m: &str| FtsError::BadExport(m.to_string());
        let mut file = std::fs::File::open(src)?;
        let mut magic = [0u8; 4];
        let n = std::io::Read::read(&mut file, &mut magic).unwrap_or(0);
        file.rewind()?;
        let plain: Box<dyn std::io::Read> = if n == 4 && magic == [0x28, 0xB5, 0x2F, 0xFD] {
            Box::new(zstd::stream::Decoder::new(file).map_err(FtsError::Io)?)
        } else {
            Box::new(file)
        };
        let mut rd = BufReader::new(plain);
        let opts = self.opts;
        let tx = self.db.transaction()?;
        let mut h = Sha256::new();
        let mut rep = ImportReport::default();
        let (mut ns, mut nm) = (0u64, 0u64);
        let mut cur: Option<(String, bool)> = None; // (session_id, accepted)
        let mut buf = String::new();
        let mut first = true;
        let mut ended = false;
        loop {
            buf.clear();
            if rd.read_line(&mut buf)? == 0 {
                break;
            }
            if ended {
                return Err(bad("data after trailer"));
            }
            if !buf.ends_with('\n') {
                return Err(bad("truncated file"));
            }
            let line: Line = serde_json::from_str(buf.trim_end_matches('\n')).map_err(|e| FtsError::BadExport(e.to_string()))?;
            if first {
                match &line {
                    Line::Header { format, version, .. } if format == FORMAT => {
                        if *version > VERSION {
                            return Err(FtsError::BadExport(format!("version {version} is newer than supported {VERSION}")));
                        }
                    }
                    _ => return Err(bad("missing or wrong header")),
                }
                first = false;
                h.update(buf.as_bytes());
                continue;
            }
            match line {
                Line::Header { .. } => return Err(bad("second header")),
                Line::Session { session_id, title, project, updated_at } => {
                    h.update(buf.as_bytes());
                    ns += 1;
                    let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM sessions WHERE session_id=?1)", [&session_id], |r| r.get(0))?;
                    if exists && mode == ImportMode::SkipExistingSessions {
                        rep.sessions_skipped += 1;
                        cur = Some((session_id, false));
                    } else {
                        put_session(&tx, &SessionRec { session_id: session_id.clone(), title, project, updated_at }, &opts)?;
                        if exists { rep.sessions_updated += 1 } else { rep.sessions_added += 1 }
                        cur = Some((session_id, true));
                    }
                }
                Line::Message { message_id, session_id, seq, role, ts, text } => {
                    h.update(buf.as_bytes());
                    nm += 1;
                    match &cur {
                        Some((id, accepted)) if *id == session_id => {
                            if *accepted {
                                put_message(&tx, &MessageRec { message_id, session_id, seq, role, ts, text }, &opts)?;
                                rep.messages_upserted += 1;
                            }
                        }
                        _ => return Err(bad("message outside its session block")),
                    }
                }
                Line::End { sessions, messages, sha256 } => {
                    if sessions != ns || messages != nm {
                        return Err(bad("trailer counts do not match the content"));
                    }
                    if hex::encode(h.clone().finalize()) != sha256 {
                        return Err(bad("checksum mismatch"));
                    }
                    ended = true;
                }
            }
        }
        if !ended {
            return Err(bad("missing trailer (file is incomplete)"));
        }
        tx.commit()?;
        Ok(rep)
    }
}

/// A place where a secret pattern matched. It carries the location only, never the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretHit {
    /// Session containing the match.
    pub session_id: String,
    /// None when the finding is in the session title.
    pub message_id: Option<String>,
    /// Name of the matched secret pattern.
    pub kind: &'static str,
    /// 1-based line within the text.
    pub line: usize,
}

impl FtsIndex {
    /// Scan titles and message text of the selected sessions (all when None) with the
    /// reev-snapshots secret patterns. Findings carry locations only, never the secret.
    pub fn scan_secrets(&self, session_ids: Option<&[String]>) -> Result<Vec<SecretHit>> {
        let mut out = Vec::new();
        let mut st = self.db.prepare("SELECT session_id, title FROM sessions ORDER BY session_id")?;
        let sessions: Vec<(String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut ms = self.db.prepare("SELECT message_id, text FROM messages WHERE session_id=?1 ORDER BY seq,id")?;
        for (sid, title) in sessions {
            if let Some(ids) = session_ids {
                if !ids.contains(&sid) {
                    continue;
                }
            }
            for f in reev_snapshots::secrets::scan_text(&title) {
                out.push(SecretHit { session_id: sid.clone(), message_id: None, kind: f.kind, line: f.line });
            }
            let rows = ms.query_map([&sid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (mid, text) = r?;
                for f in reev_snapshots::secrets::scan_text(&text) {
                    out.push(SecretHit { session_id: sid.clone(), message_id: Some(mid.clone()), kind: f.kind, line: f.line });
                }
            }
        }
        Ok(out)
    }
}

/// Replace every line with a finding by a marker line. Returns None when nothing was found.
pub fn redact_secret_lines(text: &str) -> Option<String> {
    let found = reev_snapshots::secrets::scan_text(text);
    if found.is_empty() {
        return None;
    }
    let mut kinds: std::collections::HashMap<usize, &'static str> = std::collections::HashMap::new();
    for f in found {
        kinds.entry(f.line).or_insert(f.kind);
    }
    let mut out: Vec<String> = Vec::new();
    for (i, l) in text.lines().enumerate() {
        match kinds.get(&(i + 1)) {
            Some(k) => out.push(format!("[line removed: possible secret ({k})]")),
            None => out.push(l.to_string()),
        }
    }
    Some(out.join("\n"))
}
