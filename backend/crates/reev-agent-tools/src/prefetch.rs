//! Speculative read prefetch with a validated content cache (delta L).
//!
//! Coding-agent sessions re-read files constantly: after an edit the model reads the file
//! back, after a compile error it reads the failing file. On a phone-to-host link every
//! such read costs a tool round trip plus a model turn. This module predicts those reads
//! and warms a per-session cache ahead of time:
//!
//!   * write-through: a successful Write/Edit/MultiEdit commits content we already have,
//!     so the post-edit re-read is a guaranteed cache hit with zero I/O;
//!   * hints: file paths are mined from command output that mentions errors
//!     (`--> src/main.rs:12:3`, `File "app.py", line 3`, `foo.c:10:`) and prefetched on a
//!     single shared background thread;
//!   * validation: a cached entry is served only when length AND mtime still match the
//!     file on disk, so a stale or externally modified file is never served. A stale entry
//!     is a wasted prefetch, counted as such.
//!
//! The cache never changes what the model sees in substance: `Read` formats the cached
//! text exactly as it formats freshly read text. It changes only WHERE the bytes come from.

use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, OnceLock};

/// Same ceiling as `Read` (fs_tools::READ_MAX_FILE_SIZE_BYTES): bigger files are never cached.
pub const PREFETCH_MAX_FILE_BYTES: u64 = 256 * 1024;
/// Per-session cache size cap; LRU eviction above it.
pub const CACHE_MAX_BYTES: usize = 4 * 1024 * 1024;
/// Hints taken from one tool result.
pub const MAX_HINTS_PER_CALL: usize = 4;
/// Background queue depth; extra hints are dropped (prefetch is best-effort).
const QUEUE_CAP: usize = 64;

#[derive(Debug)]
struct Entry {
    content: String,
    len: u64,
    mtime_ms: u64,
}

/// Byte-capped LRU of file path -> (content, length, mtime). Served only on exact
/// (len, mtime) match; anything else is a miss and the caller reads from disk.
#[derive(Debug, Default)]
pub struct PrefetchCache {
    map: HashMap<String, Entry>,
    order: VecDeque<String>,
    bytes: usize,
}

impl PrefetchCache {
    fn insert(&mut self, path: &str, content: String, len: u64, mtime_ms: u64) {
        if content.len() as u64 > PREFETCH_MAX_FILE_BYTES {
            return;
        }
        if let Some(old) = self.map.remove(path) {
            self.bytes -= old.content.len();
        } else {
            self.order.push_back(path.to_string());
        }
        self.bytes += content.len();
        self.map.insert(path.to_string(), Entry { content, len, mtime_ms });
        while self.bytes > CACHE_MAX_BYTES {
            let Some(oldest) = self.order.pop_front() else { break };
            if let Some(e) = self.map.remove(&oldest) {
                self.bytes -= e.content.len();
            }
        }
    }

    fn get_valid(&self, path: &str, len: u64, mtime_ms: u64) -> Option<&str> {
        let e = self.map.get(path)?;
        if e.len == len && e.mtime_ms == mtime_ms {
            Some(&e.content)
        } else {
            None
        }
    }
}

/// Counters for the benchmark harness (`sched_stats` on the engine's ToolRuntime).
#[derive(Debug, Default)]
pub struct PrefetchStats {
    /// Hints produced from tool results.
    pub hints: AtomicU64,
    /// Paths handed to the background worker.
    pub enqueued: AtomicU64,
    /// Cache entries written (background prefetch, write-through, or fill on real read).
    pub filled: AtomicU64,
    /// Reads served from a validated cache entry (saved disk read + tool latency).
    pub hits: AtomicU64,
    /// Reads that found an entry but it was stale (wasted prefetch).
    pub stale: AtomicU64,
    /// All Read lookups against the cache (hit rate = hits / lookups).
    pub lookups: AtomicU64,
}

pub type SharedCache = Arc<Mutex<PrefetchCache>>;
pub type SharedStats = Arc<PrefetchStats>;

type Job = (SharedCache, SharedStats, String);

fn worker_tx() -> &'static SyncSender<Job> {
    static TX: OnceLock<SyncSender<Job>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = sync_channel::<Job>(QUEUE_CAP);
        std::thread::Builder::new()
            .name("reev-prefetch".into())
            .spawn(move || {
                while let Ok((cache, stats, path)) = rx.recv() {
                    fill_from_disk(&cache, &stats, &path);
                }
            })
            .ok();
        tx
    })
}

fn fill_from_disk(cache: &SharedCache, stats: &SharedStats, path: &str) {
    let Ok(meta) = std::fs::metadata(path) else { return };
    if !meta.is_file() || meta.len() == 0 || meta.len() > PREFETCH_MAX_FILE_BYTES {
        return;
    }
    let mtime_ms = mtime_ms(&meta);
    if crate::lock_recover(&cache).get_valid(path, meta.len(), mtime_ms).is_some() {
        return; // already warm and fresh
    }
    let Ok(bytes) = std::fs::read(path) else { return };
    if bytes[..bytes.len().min(8000)].contains(&0) {
        return; // looks binary; Read would reject it anyway
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    crate::lock_recover(&cache).insert(path, text, meta.len(), mtime_ms);
    stats.filled.fetch_add(1, Ordering::SeqCst);
}

fn mtime_ms(meta: &std::fs::Metadata) -> u64 {
    meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Per-session prefetch state: the cache plus the shared stats counters.
#[derive(Debug, Clone)]
pub struct Prefetch {
    pub cache: SharedCache,
    pub stats: SharedStats,
    queued: Arc<Mutex<HashSet<String>>>,
}

impl Default for Prefetch {
    fn default() -> Self {
        Self { cache: Arc::new(Mutex::new(PrefetchCache::default())), stats: Arc::new(PrefetchStats::default()), queued: Arc::new(Mutex::new(HashSet::new())) }
    }
}

impl Prefetch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Queue paths for background warming. Best-effort: duplicates in flight are dropped.
    pub fn enqueue(&self, paths: Vec<String>) {
        let mut queued = crate::lock_recover(&self.queued);
        for p in paths {
            if !queued.insert(p.clone()) {
                continue;
            }
            self.stats.enqueued.fetch_add(1, Ordering::SeqCst);
            let job: Job = (self.cache.clone(), self.stats.clone(), p);
            // Dropping when the queue is full is deliberate: prefetch is speculative.
            if let Err(TrySendError::Full(job)) = worker_tx().try_send(job) {
                queued.remove(&job.2);
            }
        }
    }

    /// Serve a read from the cache when the entry validates against (len, mtime).
    pub fn get_valid(&self, path: &str, len: u64, mtime_ms: u64) -> Option<String> {
        self.stats.lookups.fetch_add(1, Ordering::SeqCst);
        let mut cache = crate::lock_recover(&self.cache);
        match cache.get_valid(path, len, mtime_ms) {
            Some(c) => {
                self.stats.hits.fetch_add(1, Ordering::SeqCst);
                Some(c.to_string())
            }
            None => {
                if cache.map.contains_key(path) {
                    self.stats.stale.fetch_add(1, Ordering::SeqCst);
                    cache.map.remove(path);
                }
                None
            }
        }
    }

    /// Insert content we already hold: after a real disk read, or write-through after a
    /// Write/Edit commit (zero I/O, guaranteed fresh).
    pub fn fill(&self, path: &str, content: String, len: u64, mtime_ms: u64) {
        crate::lock_recover(&self.cache).insert(path, content, len, mtime_ms);
        self.stats.filled.fetch_add(1, Ordering::SeqCst);
    }
    /// Benchmark-only peek: would this (path, len, mtime) read hit the cache? Pure - no
    /// counters, no eviction. spec_bench uses it to skip simulated disk latency on hits.
    pub fn peek_hit(&self, path: &str, len: u64, mtime_ms: u64) -> bool {
        crate::lock_recover(&self.cache).get_valid(path, len, mtime_ms).is_some()
    }


    pub fn snapshot(&self) -> Value {
        let s = &self.stats;
        json!({
            "hints": s.hints.load(Ordering::SeqCst),
            "enqueued": s.enqueued.load(Ordering::SeqCst),
            "filled": s.filled.load(Ordering::SeqCst),
            "hits": s.hits.load(Ordering::SeqCst),
            "stale": s.stale.load(Ordering::SeqCst),
            "lookups": s.lookups.load(Ordering::SeqCst),
        })
    }
}

/// Paths the model is likely to read next, mined from a completed tool call. Raw
/// (unresolved) paths as they appear in the output; the caller resolves them against the
/// session cwd. Deliberately conservative: wrong hints cost only background I/O, but every
/// hint is counted so the hit rate can be measured honestly.
pub fn hints_for(tool: &str, input: &Value, output: &str, is_error: bool) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let push = |p: &str, out: &mut Vec<String>| {
        if out.len() < MAX_HINTS_PER_CALL && !p.is_empty() && !out.iter().any(|x| x == p) {
            out.push(p.to_string());
        }
    };
    match tool {
        // A successful write/edit is usually followed by a re-read of the same file.
        // (The write-through cache makes this hit free; the hint covers re-reads with
        // different offset/limit that bypass the cache.)
        "Write" | "Edit" | "MultiEdit" if !is_error => {
            if let Some(p) = input.get("file_path").and_then(Value::as_str) {
                push(p, &mut out);
            }
        }
        // Command output that mentions errors points at the file the model will open next.
        "Bash" => {
            let looks_failed = is_error || output.contains("error") || output.contains("FAILED") || output.contains("Traceback");
            if !looks_failed {
                return out;
            }
            for re_str in [
                r"(?m)^\s*-->\s+(\S+):\d+:\d+",   // rustc / cargo
                r#"File "([^"]+)", line \d+"#,    // python traceback
                r"(?m)^([^\s:()]+\.[A-Za-z0-9]{1,6}):\d+(?::\d+)?:", // gcc / clang: path:line:
            ] {
                let re = regex::Regex::new(re_str).expect("static regex");
                for cap in re.captures_iter(output) {
                    if out.len() >= MAX_HINTS_PER_CALL {
                        break;
                    }
                    if let Some(m) = cap.get(1) {
                        push(m.as_str(), &mut out);
                    }
                }
            }
        }
        _ => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms() -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
    }

    #[test]
    fn cache_serves_only_exact_len_and_mtime() {
        let p = Prefetch::new();
        p.fill("/a.rs", "fn main() {}".to_string(), 12, 1000);
        assert_eq!(p.get_valid("/a.rs", 12, 1000).as_deref(), Some("fn main() {}"));
        assert!(p.get_valid("/a.rs", 13, 1000).is_none(), "length mismatch must miss");
        // the stale entry was evicted by the mismatch above, so the next mismatch is a plain miss
        assert!(p.get_valid("/a.rs", 12, 1001).is_none(), "mtime mismatch must miss");
        assert!(p.get_valid("/b.rs", 12, 1000).is_none(), "unknown path must miss");
        let s = &p.stats;
        assert_eq!(s.hits.load(Ordering::SeqCst), 1);
        assert_eq!(s.stale.load(Ordering::SeqCst), 1); // counted once, then evicted
        assert_eq!(s.lookups.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn write_through_then_hit() {
        let p = Prefetch::new();
        p.fill("/w.rs", "v2".to_string(), 2, ms());
        let m = p.cache.lock().unwrap().map["/w.rs"].mtime_ms; // guard drops before get_valid locks
        assert_eq!(p.get_valid("/w.rs", 2, m).as_deref(), Some("v2"));
    }

    #[test]
    fn lru_evicts_under_byte_cap() {
        let mut c = PrefetchCache::default();
        // entries must stay under PREFETCH_MAX_FILE_BYTES (256 KB) or insert skips them;
        // 40 x 128 KB = 5 MB > the 4 MB cap, so the oldest ~8 must be evicted
        let big = "x".repeat(128 * 1024);
        let len = big.len() as u64;
        for i in 0..40 {
            c.insert(&format!("/{i}"), big.clone(), len, 1);
        }
        assert!(c.get_valid("/0", len, 1).is_none(), "oldest entry evicted");
        assert!(c.get_valid("/7", len, 1).is_none(), "the first 8 (1 MB) must go");
        assert!(c.get_valid("/39", len, 1).is_some(), "newest survives");
        assert!(c.bytes <= CACHE_MAX_BYTES);
    }

    #[test]
    fn hints_after_edit_and_compile_error() {
        let h = hints_for("Edit", &json!({"file_path": "src/main.rs"}), "ok", false);
        assert_eq!(h, vec!["src/main.rs".to_string()]);
        let cargo = "error[E0308]: mismatched types\n  --> src/lib.rs:12:5\nerror: aborting due to previous error\n";
        let h = hints_for("Bash", &json!({}), cargo, true);
        assert_eq!(h, vec!["src/lib.rs".to_string()]);
        let py = "Traceback (most recent call last):\n  File \"app.py\", line 3, in <module>\n";
        let h = hints_for("Bash", &json!({}), py, true);
        assert_eq!(h, vec!["app.py".to_string()]);
        let gcc = "main.c:10:5: error: expected ';' before '}' token\n";
        let h = hints_for("Bash", &json!({}), gcc, true);
        assert_eq!(h, vec!["main.c".to_string()]);
        // successful command output yields nothing
        assert!(hints_for("Bash", &json!({}), "ok\n", false).is_empty());
        // failed edit yields nothing (no new content committed)
        assert!(hints_for("Edit", &json!({"file_path": "x.rs"}), "String to replace not found", true).is_empty());
    }

    #[test]
    fn background_worker_warms_real_file() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("real.rs");
        std::fs::write(&f, "fn answer() -> u8 { 42 }\n").unwrap();
        let ps = f.to_string_lossy().to_string();
        let p = Prefetch::new();
        p.enqueue(vec![ps.clone()]);
        let meta = std::fs::metadata(&f).unwrap();
        let mut hit = None;
        for _ in 0..100 {
            if let Some(c) = p.get_valid(&ps, meta.len(), mtime_ms(&meta)) {
                hit = Some(c);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(hit.as_deref(), Some("fn answer() -> u8 { 42 }\n"));
        assert!(p.stats.filled.load(Ordering::SeqCst) >= 1);
    }


}
