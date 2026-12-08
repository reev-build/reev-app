//! Session persistence. `FileStore` layout per session dir:
//! `meta.json` (atomic rewrite), `messages.jsonl`, `events.jsonl` (append-only).
//! JSONL tolerates a torn last line after a crash (it is skipped on load).
use crate::types::*;
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct Loaded {
    pub meta: SessionMeta,
    pub messages: Vec<Message>,
    pub events: Vec<Event>,
}

pub trait SessionStore: Send + Sync {
    fn save_meta(&self, m: &SessionMeta) -> std::io::Result<()>;
    fn append_message(&self, id: &str, m: &Message) -> std::io::Result<()>;
    fn append_event(&self, id: &str, e: &Event) -> std::io::Result<()>;
    fn load(&self, id: &str) -> std::io::Result<Option<Loaded>>;
    fn list(&self) -> std::io::Result<Vec<SessionMeta>>;
    fn delete(&self, id: &str) -> std::io::Result<()>;
    /// Replace the persisted message list (rewind / edit). Default: rewrite the session.
    fn replace_messages(&self, id: &str, msgs: &[Message]) -> std::io::Result<()> {
        let Some(l) = self.load(id)? else { return Ok(()) };
        self.delete(id)?;
        self.save_meta(&l.meta)?;
        for m in msgs {
            self.append_message(id, m)?;
        }
        for e in &l.events {
            self.append_event(id, e)?;
        }
        Ok(())
    }
    /// Keep the first `start` persisted messages and replace everything after them by `msgs`.
    fn replace_messages_from(&self, id: &str, start: usize, msgs: &[Message]) -> std::io::Result<()> {
        if start == 0 {
            return self.replace_messages(id, msgs);
        }
        let Some(l) = self.load(id)? else { return Ok(()) };
        let mut all: Vec<Message> = l.messages.into_iter().take(start).collect();
        all.extend(msgs.iter().cloned());
        self.replace_messages(id, &all)
    }
    /// Wire events evicted from the resident window, oldest first (ascending `seq`). Default: dropped.
    fn append_wire(&self, id: &str, evs: &[serde_json::Value]) -> std::io::Result<()> {
        let _ = (id, evs);
        Ok(())
    }
    /// Spilled wire events with `seq > after`, at most `limit`. `None`: this store keeps no spill.
    fn read_wire(&self, id: &str, after: u64, limit: usize) -> Option<Vec<serde_json::Value>> {
        let _ = (id, after, limit);
        None
    }

    /// `read_wire`, plus how many lines of the spill could not be parsed. A reader that skips a corrupt
    /// line silently cannot tell a client its replay is short; the count is that signal. Stores that keep
    /// no spill, or keep it in memory, have nothing to corrupt.
    fn read_wire_counted(&self, id: &str, after: u64, limit: usize) -> Option<(Vec<serde_json::Value>, usize)> {
        self.read_wire(id, after, limit).map(|v| (v, 0))
    }
    /// Path of the content-free performance log for a session (FileStore: inside the session dir).
    /// Default None: no recorder file.
    fn recorder_path(&self, id: &str) -> Option<std::path::PathBuf> {
        let _ = id;
        None
    }
    /// Path of the install-wide recorder salt file (FileStore: next to the session dirs).
    fn recorder_salt_path(&self) -> Option<std::path::PathBuf> {
        None
    }

    /// Append one trajectory line for a session, keeping the stored file under `max_bytes` by dropping
    /// the oldest lines first. Default: this store keeps no trajectory.
    fn append_trajectory(&self, id: &str, line: &str, max_bytes: u64) -> std::io::Result<()> {
        let _ = (id, line, max_bytes);
        Ok(())
    }
    /// The session's trajectory lines, oldest first. `None`: this store keeps none.
    fn read_trajectory(&self, id: &str) -> Option<Vec<String>> {
        let _ = id;
        None
    }
}

#[derive(Default)]
pub struct MemStore {
    inner: Mutex<HashMap<String, (SessionMeta, Vec<Message>, Vec<Event>)>>,
    wire: Mutex<HashMap<String, Vec<serde_json::Value>>>,
    /// Trajectory lines per session, bounded the same way the file is (oldest lines go first), with
    /// their byte total kept alongside: summing the lines on every append made the append itself
    /// O(turn), which the hot-loop bench noticed.
    traj: Mutex<HashMap<String, (Vec<String>, u64)>>,
}
impl MemStore {
    pub fn new() -> Self {
        Self::default()
    }
}
impl SessionStore for MemStore {
    fn replace_messages(&self, id: &str, msgs: &[Message]) -> std::io::Result<()> {
        if let Some(e) = self.inner.lock().unwrap_or_else(|e| e.into_inner()).get_mut(id) {
            e.1 = msgs.to_vec();
        }
        Ok(())
    }
    fn append_wire(&self, id: &str, evs: &[serde_json::Value]) -> std::io::Result<()> {
        self.wire.lock().unwrap_or_else(|e| e.into_inner()).entry(id.to_string()).or_default().extend(evs.iter().cloned());
        Ok(())
    }
    fn append_trajectory(&self, id: &str, line: &str, max_bytes: u64) -> std::io::Result<()> {
        let mut g = self.traj.lock().unwrap_or_else(|e| e.into_inner());
        let (v, total) = g.entry(id.to_string()).or_default();
        v.push(line.to_string());
        *total += line.len() as u64 + 1;
        // The same ceiling the file enforces, so a test that runs on MemStore exercises the bound
        // rather than a mock of it.
        let mut from = 0usize;
        while *total > max_bytes && v.len() - from > 1 {
            *total -= v[from].len() as u64 + 1;
            from += 1;
        }
        if from > 0 {
            v.drain(0..from);
        }
        Ok(())
    }
    fn read_trajectory(&self, id: &str) -> Option<Vec<String>> {
        Some(self.traj.lock().unwrap_or_else(|e| e.into_inner()).get(id).map(|(v, _)| v.clone()).unwrap_or_default())
    }
    fn read_wire(&self, id: &str, after: u64, limit: usize) -> Option<Vec<serde_json::Value>> {
        let g = self.wire.lock().unwrap_or_else(|e| e.into_inner());
        Some(g.get(id).map(|v| v.iter().filter(|e| e["seq"].as_u64().unwrap_or(0) > after).take(limit).cloned().collect()).unwrap_or_default())
    }
    fn save_meta(&self, m: &SessionMeta) -> std::io::Result<()> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.entry(m.session_id.clone()).or_insert_with(|| (m.clone(), vec![], vec![])).0 = m.clone();
        Ok(())
    }
    fn append_message(&self, id: &str, m: &Message) -> std::io::Result<()> {
        if let Some(e) = self.inner.lock().unwrap_or_else(|e| e.into_inner()).get_mut(id) {
            e.1.push(m.clone());
        }
        Ok(())
    }
    fn append_event(&self, id: &str, ev: &Event) -> std::io::Result<()> {
        if let Some(e) = self.inner.lock().unwrap_or_else(|e| e.into_inner()).get_mut(id) {
            e.2.push(ev.clone());
        }
        Ok(())
    }
    fn load(&self, id: &str) -> std::io::Result<Option<Loaded>> {
        Ok(self.inner.lock().unwrap_or_else(|e| e.into_inner()).get(id).map(|(m, ms, es)| Loaded { meta: m.clone(), messages: ms.clone(), events: es.clone() }))
    }
    fn list(&self) -> std::io::Result<Vec<SessionMeta>> {
        Ok(self.inner.lock().unwrap_or_else(|e| e.into_inner()).values().map(|e| e.0.clone()).collect())
    }
    fn delete(&self, id: &str) -> std::io::Result<()> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        self.traj.lock().unwrap_or_else(|e| e.into_inner()).remove(id);
        Ok(())
    }
}

pub struct FileStore {
    root: PathBuf,
    lock: Mutex<()>,
    /// Bytes appended to each session's wire spill since the last roll, seeded from the file's size on first use.
    /// The spill's cap has to be enforced where the allocation happens; the compaction-time roll is a sweep for
    /// what is already on disk, and a session that never compacts would grow past it forever.
    wire_bytes: Mutex<std::collections::HashMap<String, u64>>,
    /// Bytes in each session's `trajectory.jsonl` as this process has written them (seeded from the
    /// file's size on first use), so an append can tell whether a roll is due without reading it.
    traj_bytes: Mutex<std::collections::HashMap<String, u64>>,
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Bound on one session's event log. The event log is the replayable record of the turn machinery, and it
/// carries a second copy of every tool result (`messages.jsonl` holds the same output). Measured on this tree
/// it reached 96.6 MB after six shell-heavy turns while the message log stayed the transcript. Messages are
/// never trimmed; this is.
pub const EVENTS_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Bound on one session's wire spill (frames evicted from the resident window). Same reasoning: the spill is
/// transport, the transcript is `messages.jsonl`.
pub const WIRE_SPILL_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// Put a tool result's output back onto its persisted `tool.result` event from the transcript.
///
/// A `tool.result` event used to carry a second full copy of the output that `messages.jsonl` already holds, which
/// doubled the disk cost of every shell-heavy turn. The event no longer needs that copy, but readers of a resumed
/// session still need the bytes: `events_after` serves these events straight to a reconnecting client, and the wire
/// rebuild reads `output` to build `result.content`. Both read the events this function returns, so the transcript's
/// copy is restored here, by tool call id, at the one place that reads both files.
///
/// Only a missing or empty `output` is filled, and only when the transcript still has something to fill it with. A
/// microcompacted result is empty in the message log too - that is the point of microcompaction - so it stays empty
/// here rather than being invented. An event that already carries output is left exactly as it is.
fn hydrate_tool_output(messages: &[Message], events: &mut [Event]) {
    let mut by_id: HashMap<&str, &str> = HashMap::new();
    for m in messages {
        for p in &m.parts {
            if let Part::ToolResult { id, output, .. } = p {
                if !output.is_empty() {
                    by_id.insert(id.as_str(), output.as_str());
                }
            }
        }
    }
    if by_id.is_empty() {
        return;
    }
    for ev in events.iter_mut() {
        if ev.kind != "tool.result" {
            continue;
        }
        let Some(call_id) = ev.data.get("id").and_then(|v| v.as_str()) else { continue };
        let carried = ev.data.get("output").and_then(|v| v.as_str()).map_or(false, |s| !s.is_empty());
        if carried {
            continue;
        }
        if let Some(out) = by_id.get(call_id) {
            ev.data["output"] = serde_json::Value::String((*out).to_string());
        }
    }
}

/// Keep the newest `max_bytes` of a JSONL file. Line offsets are collected first, so memory is bounded by the
/// line count and not by the file size, then the chosen tail is written to a temp file and renamed: a kill
/// mid-roll leaves either the old file or the new one, never a half-written one. Returns whether it rolled.
fn roll_jsonl(path: &std::path::Path, max_bytes: u64) -> std::io::Result<bool> {
    let len = match fs::metadata(path) {
        Ok(m) => m.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if len <= max_bytes {
        return Ok(false);
    }
    let mut lines: Vec<(u64, u64)> = Vec::new();
    // Whether the file's LAST line ends with its newline byte. `lines` stores lengths without the
    // terminator, so the copy below has to add it back or the rolled file ends unterminated.
    let mut ends_with_nl = false;
    {
        use std::io::{BufRead, BufReader};
        let f = fs::File::open(path)?;
        let mut r = BufReader::new(f);
        let mut buf = Vec::new();
        let mut pos = 0u64;
        loop {
            buf.clear();
            let n = r.read_until(b'\n', &mut buf)?;
            if n == 0 {
                break;
            }
            let nl = buf.last() == Some(&b'\n');
            let l = if nl { n as u64 - 1 } else { n as u64 };
            if l > 0 {
                lines.push((pos, l));
                ends_with_nl = nl;
            }
            pos += n as u64;
        }
    }
    let mut first = lines.len();
    let mut used = 0u64;
    while first > 0 {
        // One byte for the newline: the span that gets copied includes it, so a budget that ignored it would
        // let the rolled file sit slightly over the bound it claims.
        let l = lines[first - 1].1 + 1;
        if used > 0 && used + l > max_bytes {
            break;
        }
        used += l;
        first -= 1;
    }
    if first == 0 {
        return Ok(false);
    }
    let start = lines[first].0;
    let last = lines[lines.len() - 1];
    // The budget loop above adds the terminator byte back (`lines[i].1 + 1`); this copy must agree with
    // it. Leaving it out wrote a rolled file whose last line had no newline, so the next append merged
    // the rolled file's last frame with the first frame of the new batch: two frames lost, every roll,
    // silently, to any line-based reader (wire spill and events.jsonl alike).
    let span = (last.0 + last.1 + u64::from(ends_with_nl) - start) as usize;
    let bytes = {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = fs::File::open(path)?;
        f.seek(SeekFrom::Start(start))?;
        let mut b = vec![0u8; span];
        f.read_exact(&mut b)?;
        b
    };
    let tmp = path.with_extension("jsonl.tmp");
    write_synced(&tmp, &bytes)?;
    fs::rename(&tmp, path)?;
    Ok(true)
}

/// Per-session budget for the message log, in bytes. The transcript is the one durable copy of full tool
/// output, and nothing bounded it: a session that produced megabytes of output per turn grew without a ceiling.
pub const TRANSCRIPT_BUDGET_BYTES: u64 = 32 * 1024 * 1024;

/// The newest messages are never trimmed, whatever the budget says: the turn in flight and the recent context a
/// reader scrolls back to keep their output in full.
pub const TRANSCRIPT_KEEP_RECENT: usize = 40;

/// The marker a trimmed tool result carries in place of its output. It starts with a fixed prefix so a reader can
/// tell a degraded row from a real one, and it carries the byte count so the row still says how much it had.
pub const TRIMMED_TOOL_OUTPUT_PREFIX: &str = "[tool output trimmed:";

pub fn trimmed_tool_output_marker(bytes: usize) -> String {
    format!("{TRIMMED_TOOL_OUTPUT_PREFIX} was {bytes} bytes; the full text is no longer stored on this device]")
}

/// What one trim pass did to one session's log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrimReport {
    pub bytes_before: u64,
    pub bytes_after: u64,
    pub messages_trimmed: usize,
}

impl FileStore {
    /// Degrade the oldest tool output until the log fits `budget`, keeping the newest `keep_recent` messages whole.
    ///
    /// Oldest first, because the newest output is what the model and the reader are still working from. A trimmed
    /// result keeps its row, its id, its name and its error flag, and its output becomes a marker that states the
    /// byte count it had: a row that looked truncated without saying so would be the same lie as a stale limit.
    /// `Ok(None)` when the log is under budget or nothing in it can be degraded.
    pub fn trim_tool_output(&self, id: &str, budget: u64, keep_recent: usize) -> std::io::Result<Option<TrimReport>> {
        let d = self.dir(id)?;
        let path = d.join("messages.jsonl");
        let before = match fs::metadata(&path) {
            Ok(m) => m.len(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        if before <= budget {
            return Ok(None);
        }
        let mut msgs: Vec<Message> = Self::read_jsonl(path.clone());
        if msgs.is_empty() {
            return Ok(None);
        }
        let keep = keep_recent.min(msgs.len());
        let trim_end = msgs.len() - keep;
        let mut projected = before;
        let mut trimmed = 0usize;
        for m in msgs.iter_mut().take(trim_end) {
            if projected <= budget {
                break;
            }
            for p in m.parts.iter_mut() {
                if projected <= budget {
                    break;
                }
                let Part::ToolResult { output, .. } = p else { continue };
                if output.is_empty() || output.starts_with(TRIMMED_TOOL_OUTPUT_PREFIX) {
                    continue;
                }
                let was = output.len();
                let marker = trimmed_tool_output_marker(was);
                if marker.len() >= was {
                    continue;
                }
                *output = marker;
                projected = projected.saturating_sub((was - output.len()) as u64);
                trimmed += 1;
            }
        }
        if trimmed == 0 {
            return Ok(None);
        }
        // The same rewrite the compaction path uses, so the derived logs are rolled with it and a reader never
        // sees a half-written log.
        self.replace_messages(id, &msgs)?;
        let after = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        Ok(Some(TrimReport { bytes_before: before, bytes_after: after, messages_trimmed: trimmed }))
    }

    pub fn new(root: impl Into<PathBuf>) -> std::io::Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        Ok(Self { root, lock: Mutex::new(()), wire_bytes: Mutex::new(std::collections::HashMap::new()), traj_bytes: Mutex::new(std::collections::HashMap::new()) })
    }
    fn dir(&self, id: &str) -> std::io::Result<PathBuf> {
        if !safe_id(id) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad session id"));
        }
        Ok(self.root.join(id))
    }
    /// Bound the append-only logs of one session. Called from the message-log rewrite, i.e. the compaction path.
    fn roll_derived_logs(&self, d: &std::path::Path) -> std::io::Result<()> {
        roll_jsonl(&d.join("events.jsonl"), EVENTS_MAX_BYTES)?;
        roll_jsonl(&d.join("wire-spill.jsonl"), WIRE_SPILL_MAX_BYTES)?;
        Ok(())
    }
    fn append(&self, path: PathBuf, v: &impl serde::Serialize, durable: bool) -> std::io::Result<()> {
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
        let mut line = serde_json::to_vec(v).map_err(std::io::Error::other)?;
        line.push(b'\n');
        f.write_all(&line)?;
        // Messages are the history: flush them so a force-stop right after a turn cannot lose the tail.
        // Events (high rate, rebuildable) stay unflushed.
        if durable {
            f.sync_data()?;
        }
        Ok(())
    }
    fn read_jsonl<T: serde::de::DeserializeOwned>(path: PathBuf) -> Vec<T> {
        let Ok(s) = fs::read(&path) else { return vec![] };
        String::from_utf8_lossy(&s).lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }
}

/// Write then flush to disk before the caller renames over the live file, so a kill never leaves a renamed-but-empty file.
fn write_synced(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

impl SessionStore for FileStore {
    fn append_wire(&self, id: &str, evs: &[serde_json::Value]) -> std::io::Result<()> {
        let path = self.dir(id)?.join("wire-spill.jsonl");
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        fs::create_dir_all(path.parent().unwrap())?;
        let mut f = fs::OpenOptions::new().create(true).append(true).open(&path)?;
        let mut buf = vec![];
        for e in evs {
            buf.extend(serde_json::to_vec(e).map_err(std::io::Error::other)?);
            buf.push(b'\n');
        }
        f.write_all(&buf)?;
        drop(f);
        // Enforce the cap here, on the write path, keeping half of it: rolling to the full cap would re-roll on
        // the next frame, so the file rolls rarely and the newest frames are always the ones that survive.
        let mut wb = self.wire_bytes.lock().unwrap_or_else(|e| e.into_inner());
        let used = wb.entry(id.to_string()).or_insert_with(|| fs::metadata(&path).map(|m| m.len()).unwrap_or(0));
        *used += buf.len() as u64;
        if *used > WIRE_SPILL_MAX_BYTES {
            roll_jsonl(&path, WIRE_SPILL_MAX_BYTES / 2)?;
            *used = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        }
        Ok(())
    }
    fn read_wire(&self, id: &str, after: u64, limit: usize) -> Option<Vec<serde_json::Value>> {
        self.read_wire_counted(id, after, limit).map(|(v, _)| v)
    }
    fn read_wire_counted(&self, id: &str, after: u64, limit: usize) -> Option<(Vec<serde_json::Value>, usize)> {
        let d = self.dir(id).ok()?;
        // Streamed, not loaded: this used to read the whole spill into memory to return `limit` frames, so an
        // unbounded file was also an unbounded allocation. Reading stops at `limit` now.
        let f = match fs::File::open(d.join("wire-spill.jsonl")) {
            Ok(f) => f,
            Err(_) => return Some((vec![], 0)),
        };
        use std::io::BufRead;
        let mut out = Vec::new();
        // Counted, not skipped: a line this reader cannot parse is a frame the client will never see, and
        // a reader that drops it quietly makes a truncated replay indistinguishable from a complete one.
        let mut unparsed = 0usize;
        for line in std::io::BufReader::new(f).lines() {
            let Ok(line) = line else { break };
            if line.trim().is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { unparsed += 1; continue };
            if v["seq"].as_u64().unwrap_or(0) > after {
                out.push(v);
                if out.len() >= limit {
                    break;
                }
            }
        }
        Some((out, unparsed))
    }
    fn replace_messages_from(&self, id: &str, start: usize, msgs: &[Message]) -> std::io::Result<()> {
        let d = self.dir(id)?;
        if !d.join("meta.json").exists() {
            return Ok(());
        }
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut buf = vec![];
        if start > 0 {
            let raw = fs::read(d.join("messages.jsonl")).unwrap_or_default();
            let mut kept = 0;
            for line in raw.split_inclusive(|b| *b == b'\n') {
                if kept == start {
                    break;
                }
                if serde_json::from_slice::<Message>(line).is_ok() {
                    buf.extend_from_slice(line);
                    kept += 1;
                }
            }
        }
        for m in msgs {
            buf.extend(serde_json::to_vec(m).map_err(std::io::Error::other)?);
            buf.push(b'\n');
        }
        let tmp = d.join("messages.jsonl.tmp");
        write_synced(&tmp, &buf)?;
        fs::rename(tmp, d.join("messages.jsonl"))?;
        self.roll_derived_logs(&d)
    }
    /// Rewrites the message log, then rolls the derived logs to their bounds. The message log is the transcript
    /// and is replaced by the caller's exact list; `events.jsonl` and `wire-spill.jsonl` are append-only, so
    /// this is where they get bounded - on the path that already runs whenever history is compacted, spilled or
    /// edited, rather than in a sweep of its own that nothing would call.
    fn replace_messages(&self, id: &str, msgs: &[Message]) -> std::io::Result<()> {
        let d = self.dir(id)?;
        if !d.join("meta.json").exists() {
            return Ok(());
        }
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut buf = vec![];
        for m in msgs {
            buf.extend(serde_json::to_vec(m).map_err(std::io::Error::other)?);
            buf.push(b'\n');
        }
        let tmp = d.join("messages.jsonl.tmp");
        write_synced(&tmp, &buf)?;
        fs::rename(tmp, d.join("messages.jsonl"))?;
        self.roll_derived_logs(&d)
    }
    fn recorder_path(&self, id: &str) -> Option<PathBuf> {
        self.dir(id).ok().map(|d| d.join("recorder.jsonl"))
    }
    fn append_trajectory(&self, id: &str, line: &str, max_bytes: u64) -> std::io::Result<()> {
        let d = self.dir(id)?;
        fs::create_dir_all(&d)?;
        let path = d.join(crate::trajectory::FILE);
        // Roll before appending, so one append can never take the file past its bound: keep the tail
        // that still fits with this line. The size is tracked as we append (seeded from the file the
        // first time this process sees it, the way the wire spill does): re-reading an 8 MB file to
        // decide whether it needs rolling would make every append cost the whole file.
        let keep = max_bytes.saturating_sub(line.len() as u64 + 1);
        {
            let mut g = self.traj_bytes.lock().unwrap_or_else(|e| e.into_inner());
            let seen = g.entry(id.to_string()).or_insert_with(|| fs::metadata(&path).map(|m| m.len()).unwrap_or(0));
            if *seen > keep {
                drop(g);
                roll_jsonl(&path, keep)?;
                *self.traj_bytes.lock().unwrap_or_else(|e| e.into_inner()).entry(id.to_string()).or_insert(0) = keep;
            }
        }
        let mut f = fs::OpenOptions::new().create(true).append(true).open(&path)?;
        f.write_all(line.as_bytes())?;
        f.write_all(b"\n")?;
        *self.traj_bytes.lock().unwrap_or_else(|e| e.into_inner()).entry(id.to_string()).or_insert(0) += line.len() as u64 + 1;
        Ok(())
    }
    fn read_trajectory(&self, id: &str) -> Option<Vec<String>> {
        let path = self.dir(id).ok()?.join(crate::trajectory::FILE);
        let raw = fs::read_to_string(path).ok()?;
        Some(raw.lines().map(str::to_string).collect())
    }
    fn recorder_salt_path(&self) -> Option<PathBuf> {
        Some(self.root.join("recorder.salt"))
    }
    fn save_meta(&self, m: &SessionMeta) -> std::io::Result<()> {
        let d = self.dir(&m.session_id)?;
        let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        fs::create_dir_all(&d)?;
        let tmp = d.join("meta.json.tmp");
        write_synced(&tmp, &serde_json::to_vec_pretty(m).map_err(std::io::Error::other)?)?;
        fs::rename(tmp, d.join("meta.json"))
    }
    fn append_message(&self, id: &str, m: &Message) -> std::io::Result<()> {
        self.append(self.dir(id)?.join("messages.jsonl"), m, true)
    }
    fn append_event(&self, id: &str, e: &Event) -> std::io::Result<()> {
        self.append(self.dir(id)?.join("events.jsonl"), e, false)
    }
    fn load(&self, id: &str) -> std::io::Result<Option<Loaded>> {
        let d = self.dir(id)?;
        let Ok(raw) = fs::read(d.join("meta.json")) else { return Ok(None) };
        let meta: SessionMeta = serde_json::from_slice(&raw).map_err(std::io::Error::other)?;
        let messages: Vec<Message> = Self::read_jsonl(d.join("messages.jsonl"));
        let mut events: Vec<Event> = Self::read_jsonl(d.join("events.jsonl"));
        hydrate_tool_output(&messages, &mut events);
        Ok(Some(Loaded { meta, messages, events }))
    }
    fn list(&self) -> std::io::Result<Vec<SessionMeta>> {
        let mut out = vec![];
        for e in fs::read_dir(&self.root)? {
            // one unreadable entry must not hide every other session
            let Ok(e) = e else { continue };
            let p = e.path().join("meta.json");
            if let Ok(raw) = fs::read(&p) {
                if let Ok(m) = serde_json::from_slice::<SessionMeta>(&raw) {
                    out.push(m);
                }
            }
        }
        Ok(out)
    }
    fn delete(&self, id: &str) -> std::io::Result<()> {
        let d = self.dir(id)?;
        if d.exists() {
            fs::remove_dir_all(d)?;
        }
        Ok(())
    }
}

impl FileStore {
    /// The session's persisted change summary (`<id>/changes.json`), or `None` when it recorded none.
    pub fn change_summary(&self, id: &str) -> Option<crate::filechanges::SessionChanges> {
        crate::filechanges::SessionChanges::read(&self.dir(id).ok()?)
    }
}

#[cfg(test)]
mod roll_tests {
    use super::*;
    use std::io::Write as _;

    /// A rolled file must keep the terminator of its last kept line. Without it the next append lands on
    /// the same line and both frames are lost to every line-based reader (wire spill, events.jsonl).
    #[test]
    fn a_rolled_file_keeps_the_terminator_of_its_last_line() {
        let d = std::env::temp_dir().join(format!("roll-nl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("log.jsonl");
        let mut s = String::new();
        for i in 1..=40u32 {
            s.push_str(&format!("{{\"seq\":{i},\"pad\":\"{}\"}}\n", "x".repeat(20)));
        }
        std::fs::write(&p, &s).unwrap();
        assert!(roll_jsonl(&p, 400).unwrap(), "the file is over the bound, so it rolls");
        let raw = std::fs::read_to_string(&p).unwrap();
        assert!(raw.ends_with('\n'), "a rolled file keeps its last line's terminator: {raw:?}");
        for l in raw.lines() {
            serde_json::from_str::<serde_json::Value>(l).expect("every rolled line is whole");
        }
        // the next append must not merge with the last kept line
        let mut f = fs::OpenOptions::new().append(true).open(&p).unwrap();
        f.write_all(b"{\"seq\":41}\n").unwrap();
        drop(f);
        let raw = std::fs::read_to_string(&p).unwrap();
        for l in raw.lines() {
            serde_json::from_str::<serde_json::Value>(l).expect("an append after a roll stays a separate line");
        }
        assert!(raw.contains("{\"seq\":41}"), "the appended frame is there: {raw:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
