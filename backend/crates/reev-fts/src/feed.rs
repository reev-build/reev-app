//! One-way index of the engine's own session store (the `reev-agent-core` `FileStore` layout) into
//! the FTS index. This is the on-device feeder: a phone has no CLI db, so [`crate::sync`] (which
//! reads the CLI store) has nothing to read, and `files_dir/agent/sessions` is the only record of
//! what the user wrote. Indexed text = the `text` parts of each message, the same rule as `sync.rs`
//! (tool calls, reasoning and other part types are not indexed). Nothing here writes the store, so a
//! feed can never fail a session write.
//!
//! A session is re-read only when its fingerprint changed: the size and modification time of its
//! `meta.json` and `messages.jsonl`. `FileStore` appends messages (the size grows) and rewrites
//! `messages.jsonl` on rewind/edit (the mtime, and usually the size, changes), so an unchanged
//! fingerprint means unchanged content. A session directory that disappeared is deleted from the
//! index, and a message that is no longer in the file loses its rows, so a rewind leaves no stale
//! hit behind.
//!
//! One pass is bounded by [`FeedOptions`]. Sessions are taken newest first, so a pass cut short by a
//! bound still covers what a user is most likely to search; the bound only delays the older
//! sessions, because a later pass pays nothing for the sessions that are already up to date and
//! reaches them. A pass that hit a bound (or a session too large to read whole) reports
//! [`FeedReport::behind`], and `search.status` then says the index is behind instead of presenting a
//! short result list as complete.
use crate::{put_message, put_session, FtsError, FtsIndex, MessageRec, Result, SessionRec};
use rusqlite::{params, OptionalExtension};
use serde_json::Value;
use std::collections::HashSet;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Bounds for one feed pass. The defaults hold a phone-sized store (a few hundred sessions, tens of
/// megabytes) in one pass and still cap a pathological one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedOptions {
    /// Sessions considered per pass, newest first.
    pub max_sessions: usize,
    /// Bytes read from one `messages.jsonl`. A larger session contributes its newest messages only.
    pub max_session_bytes: u64,
    /// Bytes of one message's text that are indexed. A single huge tool result used to consume the whole
    /// per-session budget and push every other message in that session out of the index; the text is cut here
    /// instead, and the pass reports it, so the index is smaller than the message but never emptier than it.
    pub max_message_bytes: u64,
    /// Bytes read from the whole store per pass.
    pub max_total_bytes: u64,
}

impl Default for FeedOptions {
    fn default() -> Self {
        Self { max_sessions: 5_000, max_session_bytes: 8 * 1024 * 1024, max_message_bytes: 256 * 1024, max_total_bytes: 96 * 1024 * 1024 }
    }
}

/// What one feed pass did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedReport {
    /// Session directories found in the store.
    pub sessions_seen: u64,
    /// Sessions re-read because their fingerprint changed.
    pub sessions_indexed: u64,
    /// Sessions skipped because the fingerprint was unchanged.
    pub sessions_unchanged: u64,
    /// Indexed sessions removed because their directory is gone.
    pub sessions_pruned: u64,
    /// Sessions whose `meta.json` could not be read (left out of the index, counted here).
    pub sessions_skipped: u64,
    /// Sessions whose `messages.jsonl` was larger than the per-session bound (newest messages only).
    pub sessions_truncated: u64,
    /// Messages written to the index.
    pub messages_indexed: u64,
    /// Messages whose text was longer than [`FeedOptions::max_message_bytes`] and was indexed up to it.
    pub messages_truncated: u64,
    /// Message lines skipped because their JSON could not be parsed (a torn last line after a crash).
    pub messages_skipped_bad_json: u64,
    /// A bound stopped this pass before every changed session was read.
    pub truncated: bool,
}

impl FeedReport {
    /// True when this pass could not see the whole store, so the index may be missing results.
    pub fn behind(&self) -> bool {
        self.truncated || self.sessions_truncated > 0 || self.messages_truncated > 0
    }
}

/// Last recorded feed outcome, kept in the index `meta` table so it survives a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FeedState {
    /// Unix time (seconds) of the last pass, successful or not.
    pub last_at: Option<i64>,
    /// Message of the last pass that failed outright, if any.
    pub last_error: Option<String>,
    /// The last pass could not see the whole store.
    pub behind: bool,
}

impl FtsIndex {
    /// Feed the index from the engine session store at `root` (`<root>/<session_id>/meta.json` plus
    /// `messages.jsonl`, the `reev-agent-core` `FileStore` layout). Incremental: only sessions whose
    /// fingerprint changed are re-read. `prune` removes indexed sessions whose directory is gone. A
    /// missing `root` is an empty store, not an error, and an unreadable store leaves the index
    /// serving what it already has.
    pub fn feed_from_store(&mut self, root: &Path, opts: &FeedOptions, prune: bool) -> Result<FeedReport> {
        match self.feed_pass(root, opts, prune) {
            Ok(rep) => {
                self.set_meta("feed_last_at", &now_secs().to_string())?;
                self.set_meta("feed_last_error", "")?;
                // A session cut by the per-session bound is not re-read on the next pass (its
                // fingerprint did not change), so that pass reports nothing truncated. Deriving
                // "complete" from this pass alone therefore cleared the flag while messages were still
                // missing, and the hub runs a pass before every search method: the index claimed to be
                // complete on the user's next query. Coverage is persisted instead.
                let behind = rep.behind() || !self.cut_sessions()?.is_empty();
                self.set_meta("feed_behind", if behind { "1" } else { "0" })?;
                Ok(rep)
            }
            Err(e) => {
                // Recorded, not raised further: search keeps serving the rows it has and says it is behind.
                let _ = self.set_meta("feed_last_at", &now_secs().to_string());
                let _ = self.set_meta("feed_last_error", &e.to_string());
                let _ = self.set_meta("feed_behind", "1");
                Err(e)
            }
        }
    }

    /// The last recorded feed outcome.
    pub fn feed_state(&self) -> Result<FeedState> {
        let get = |k: &str| -> Result<Option<String>> {
            Ok(self.db.query_row("SELECT value FROM meta WHERE key=?1", [k], |r| r.get::<_, String>(0)).optional()?)
        };
        Ok(FeedState {
            last_at: get("feed_last_at")?.and_then(|v| v.parse().ok()),
            last_error: get("feed_last_error")?.filter(|e| !e.is_empty()),
            behind: get("feed_behind")?.as_deref() == Some("1"),
        })
    }

    /// Sessions known to be larger than the per-session bound, so the index holds only part of them.
    /// Kept until a later pass reads one whole: the index must not call itself complete while it is
    /// missing messages it has already seen.
    fn cut_sessions(&self) -> Result<HashSet<String>> {
        let raw: Option<String> = self
            .db
            .query_row("SELECT value FROM meta WHERE key='feed_cut_sessions'", [], |r| r.get(0))
            .optional()?;
        Ok(raw
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect())
    }

    fn set_cut_sessions(&self, set: &HashSet<String>) -> Result<()> {
        let mut ids: Vec<&str> = set.iter().map(String::as_str).collect();
        ids.sort_unstable();
        self.set_meta("feed_cut_sessions", &ids.join("\n"))
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT INTO meta(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key, value])?;
        Ok(())
    }

    fn feed_pass(&mut self, root: &Path, opts: &FeedOptions, prune: bool) -> Result<FeedReport> {
        let mut rep = FeedReport::default();
        let mut cut_set = self.cut_sessions()?;
        let mut dirs: Vec<(String, std::path::PathBuf, u128)> = Vec::new();
        match std::fs::read_dir(root) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let dir = e.path();
                    // One unreadable entry must not hide the rest; only a session dir has meta.json.
                    if !dir.join("meta.json").is_file() {
                        continue;
                    }
                    let Some(id) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
                    let mtime = std::fs::metadata(dir.join("messages.jsonl")).ok().map(|m| mtime_ns(&m)).unwrap_or(0);
                    dirs.push((id, dir, mtime));
                }
            }
            // No store yet (a fresh install): nothing to index and nothing to prune.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(rep),
            Err(e) => return Err(FtsError::Io(e)),
        }
        rep.sessions_seen = dirs.len() as u64;
        let live: HashSet<String> = dirs.iter().map(|d| d.0.clone()).collect();
        dirs.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        let mut budget = opts.max_total_bytes;
        let mut taken = 0usize;
        for (id, dir, _) in dirs {
            if taken >= opts.max_sessions || budget == 0 {
                rep.truncated = true;
                continue;
            }
            taken += 1;
            let Ok((fp, msgs_len)) = fingerprint(&dir) else {
                rep.sessions_skipped += 1;
                continue;
            };
            let old: Option<String> = self.db.query_row("select fingerprint from sync_state where session_id=?1", [&id], |r| r.get(0)).optional()?;
            if old.as_deref() == Some(fp.as_str()) {
                rep.sessions_unchanged += 1;
                continue;
            }
            // One unreadable session must not hide the rest: a corrupt meta.json or an unreadable
            // messages.jsonl drops that session from this pass (no fingerprint is written, so the next
            // pass retries it) and the feed carries on. Index-level failures still propagate.
            let sr = match read_session(&dir, &id, opts) {
                Ok(v) => v,
                Err(_) => {
                    rep.sessions_skipped += 1;
                    continue;
                }
            };
            let SessionRead { title, updated_at, msgs, bad, cut, truncated_msgs } = sr;
            budget = budget.saturating_sub(msgs_len.min(opts.max_session_bytes));
            let norm = self.opts;
            let tx = self.db.transaction()?;
            put_session(&tx, &SessionRec { session_id: id.clone(), title, project: None, updated_at }, &norm)?;
            // A message that is no longer in the file (rewind / edit) must not survive as a stale hit.
            let keep: HashSet<&str> = msgs.iter().map(|m| m.message_id.as_str()).collect();
            let existing: Vec<String> = {
                let mut q = tx.prepare("select message_id from messages where session_id=?1")?;
                let v = q.query_map([&id], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
                v
            };
            for mid in existing {
                if !keep.contains(mid.as_str()) {
                    let rid: i64 = tx.query_row("select id from messages where message_id=?1", [&mid], |r| r.get(0))?;
                    tx.execute("delete from msg_fts where rowid=?1", [rid])?;
                    tx.execute("delete from messages where id=?1", [rid])?;
                }
            }
            for m in &msgs {
                put_message(&tx, m, &norm)?;
            }
            tx.execute(
                "insert into sync_state(session_id,fingerprint) values(?1,?2)
                 on conflict(session_id) do update set fingerprint=excluded.fingerprint, synced_at=unixepoch()",
                params![id, fp],
            )?;
            tx.commit()?;
            rep.sessions_indexed += 1;
            rep.messages_indexed += msgs.len() as u64;
            rep.messages_skipped_bad_json += bad;
            rep.messages_truncated += truncated_msgs;
            if cut {
                rep.sessions_truncated += 1;
                cut_set.insert(id.clone());
            } else {
                // Read whole this time, so it is no longer a session the index is missing part of.
                cut_set.remove(&id);
            }
        }
        if prune {
            let indexed: Vec<String> = {
                let mut q = self.db.prepare("select session_id from sessions")?;
                let v = q.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
                v
            };
            for sid in indexed {
                if !live.contains(&sid) {
                    self.delete_session(&sid)?;
                    self.db.execute("delete from sync_state where session_id=?1", [&sid])?;
                    cut_set.remove(&sid);
                    rep.sessions_pruned += 1;
                }
            }
        }
        self.set_cut_sessions(&cut_set)?;
        Ok(rep)
    }
}

/// `(fingerprint, messages.jsonl size)` of a session directory. Unreadable `meta.json` is an error for
/// this session only; a missing `messages.jsonl` is an empty history.
fn fingerprint(dir: &Path) -> std::io::Result<(String, u64)> {
    let meta = std::fs::metadata(dir.join("meta.json"))?;
    let (len, mtime) = match std::fs::metadata(dir.join("messages.jsonl")) {
        Ok(m) => (m.len(), mtime_ns(&m)),
        Err(_) => (0, 0),
    };
    Ok((format!("{}:{}:{}:{}", meta.len(), mtime_ns(&meta), len, mtime), len))
}

fn mtime_ns(m: &std::fs::Metadata) -> u128 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0)
}

/// Title, update time, indexable messages, bad-JSON line count and whether the file was cut to its
/// newest `cap` bytes.
/// What one session contributed to a feed pass.
struct SessionRead {
    title: String,
    updated_at: i64,
    msgs: Vec<MessageRec>,
    /// Message lines that could not be parsed (a torn last line after a crash).
    bad: u64,
    /// The history was larger than the per-session bound, so only its newest messages were read.
    cut: bool,
    /// Messages whose text was longer than the per-message bound and was indexed up to it.
    truncated_msgs: u64,
}

/// Read one session's indexable messages.
///
/// Two passes over `messages.jsonl`: the first records line offsets only, the second reads the newest lines
/// that fit [`FeedOptions::max_session_bytes`]. The old version read the whole file and then cut the byte
/// tail, which meant one 10 MB tool result took the entire budget: the cut landed inside that message, the
/// rest of the history was never seen, and the session showed up in the index as one message out of thirty.
/// The per-message bound now cuts the text of a huge message instead, so the other messages survive.
fn read_session(dir: &Path, id: &str, opts: &FeedOptions) -> Result<SessionRead> {
    let raw = std::fs::read(dir.join("meta.json"))?;
    let meta: Value = serde_json::from_slice(&raw)
        .map_err(|e| FtsError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, format!("meta.json: {e}"))))?;
    let title = meta["title"].as_str().unwrap_or("").to_string();
    let updated_at = meta["updatedAt"].as_u64().unwrap_or(0) as i64;
    let empty = |title: String| SessionRead { title, updated_at, msgs: vec![], bad: 0, cut: false, truncated_msgs: 0 };
    let file = match std::fs::File::open(dir.join("messages.jsonl")) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(empty(title)),
        Err(e) => return Err(FtsError::Io(e)),
    };
    // Pass 1: offsets and lengths of the lines. Memory is bounded by the line count, not by the file size.
    let mut lines: Vec<(u64, u64)> = Vec::new();
    {
        use std::io::BufRead;
        let mut r = std::io::BufReader::new(file);
        let mut buf = Vec::new();
        let mut pos = 0u64;
        loop {
            buf.clear();
            let n = r.read_until(b'\n', &mut buf)?;
            if n == 0 {
                break;
            }
            let len = if buf.last() == Some(&b'\n') { n as u64 - 1 } else { n as u64 };
            if len > 0 {
                lines.push((pos, len));
            }
            pos += n as u64;
        }
    }
    // Newest lines first until the budget is spent. A line costs what it will put in the index, not what it
    // occupies in the file: a 10 MB tool result is cut to the per-message bound below, so it must not spend the
    // session's whole budget and push the rest of the history out.
    let mut first = lines.len();
    let mut used = 0u64;
    while first > 0 {
        let len = lines[first - 1].1;
        let cost = len.min(opts.max_message_bytes + 1024);
        if used > 0 && used + cost > opts.max_session_bytes {
            break;
        }
        used += cost;
        first -= 1;
    }
    let cut = first > 0;
    let mut out: Vec<MessageRec> = Vec::new();
    let mut bad = 0u64;
    let mut truncated_msgs = 0u64;
    if used > 0 {
        use std::io::{Read, Seek, SeekFrom};
        // The byte span of the chosen lines: the line lengths exclude the newlines between them, so the span
        // runs from the first chosen line to the end of the last one.
        let start = lines[first].0;
        let last = lines[lines.len() - 1];
        let span = (last.0 + last.1 - start) as usize;
        let mut f = std::fs::File::open(dir.join("messages.jsonl"))?;
        f.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![0u8; span];
        f.read_exact(&mut bytes)?;
        for line in bytes.split(|b| *b == b'\n') {
            if line.is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_slice::<Value>(line) else {
                bad += 1;
                continue;
            };
            let Some(mid) = v["id"].as_str() else {
                bad += 1;
                continue;
            };
            let mut text = v["parts"]
                .as_array()
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|p| {
                            if p["type"].as_str() == Some("text") && p["ignored"].as_bool() != Some(true) {
                                p["text"].as_str()
                            } else {
                                None
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
            if text.is_empty() {
                continue;
            }
            if text.len() as u64 > opts.max_message_bytes {
                // Cut on a character boundary: the index stores text, and half a character is not text.
                let mut end = opts.max_message_bytes.min(text.len() as u64) as usize;
                while end > 0 && !text.is_char_boundary(end) {
                    end -= 1;
                }
                text.truncate(end);
                truncated_msgs += 1;
            }
            out.push(MessageRec {
                message_id: mid.to_string(),
                session_id: id.to_string(),
                seq: out.len() as i64,
                role: v["role"].as_str().unwrap_or("").to_string(),
                ts: v["ts"].as_u64().unwrap_or(0) as i64,
                text,
            });
        }
    }
    Ok(SessionRead { title, updated_at, msgs: out, bad, cut, truncated_msgs })
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}
