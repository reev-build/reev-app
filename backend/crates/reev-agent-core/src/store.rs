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
}

#[derive(Default)]
pub struct MemStore {
    inner: Mutex<HashMap<String, (SessionMeta, Vec<Message>, Vec<Event>)>>,
    wire: Mutex<HashMap<String, Vec<serde_json::Value>>>,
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
        Ok(())
    }
}

pub struct FileStore {
    root: PathBuf,
    lock: Mutex<()>,
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 128 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

impl FileStore {
    pub fn new(root: impl Into<PathBuf>) -> std::io::Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        Ok(Self { root, lock: Mutex::new(()) })
    }
    fn dir(&self, id: &str) -> std::io::Result<PathBuf> {
        if !safe_id(id) {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "bad session id"));
        }
        Ok(self.root.join(id))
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
        let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
        let mut buf = vec![];
        for e in evs {
            buf.extend(serde_json::to_vec(e).map_err(std::io::Error::other)?);
            buf.push(b'\n');
        }
        f.write_all(&buf)
    }
    fn read_wire(&self, id: &str, after: u64, limit: usize) -> Option<Vec<serde_json::Value>> {
        let d = self.dir(id).ok()?;
        let v: Vec<serde_json::Value> = Self::read_jsonl(d.join("wire-spill.jsonl"));
        Some(v.into_iter().filter(|e| e["seq"].as_u64().unwrap_or(0) > after).take(limit).collect())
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
        fs::rename(tmp, d.join("messages.jsonl"))
    }
    /// Rewrites only the message log: the event log and the wire spill stay.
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
        fs::rename(tmp, d.join("messages.jsonl"))
    }
    fn recorder_path(&self, id: &str) -> Option<PathBuf> {
        self.dir(id).ok().map(|d| d.join("recorder.jsonl"))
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
        Ok(Some(Loaded { meta, messages: Self::read_jsonl(d.join("messages.jsonl")), events: Self::read_jsonl(d.join("events.jsonl")) }))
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
