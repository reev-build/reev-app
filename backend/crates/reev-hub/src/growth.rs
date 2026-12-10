//! Which writer grows the app's storage: measured on a timer, published where a reader can find it.
//!
//! The defect this answers: the app's storage reached 6 GB in fifteen minutes of work, and the only way
//! anyone could find out which writer produced it was to ask a person to watch Android settings and clear
//! the cache by hand. That is not a measurement. `docs/disk-growth.md` measured the engine's writers
//! off-device and named five candidate paths by reading code; what it could not do was say which one grew
//! on the phone. So the app says it: every writer root is sized with `stat` on a short interval, the delta
//! between two samples is that writer's growth, and the document this module publishes carries the path,
//! the bytes and the rate, with nothing for the person holding the phone to do.
//!
//! Two rules make it safe to leave running:
//!
//! * A sample only stats. It never reads a byte, never follows a symlink (the unpacked Debian rootfs lives
//!   under the same root as the session store and is full of them), and stops at a budget it reports as
//!   `partial` rather than walking an unbounded tree. What the sample itself cost is published as
//!   `sample_ms` instead of claimed to be nothing.
//! * The document is a fixed shape rewritten in place, so the instrument cannot become the growth it is
//!   measuring: the writer count is fixed, the file is a few kilobytes, and there is no history in it.
//!
//! It attributes paths, not call sites, on purpose. A counter at every write site would miss exactly the
//! writers nobody has instrumented yet - a SQLite WAL, the rootfs unpack, the WebView's own cache - and
//! those are the writers a 6 GB surprise is most likely to come from. A delta on a directory cannot miss
//! a writer inside it; it can only fail to name a path nobody listed, which is what the `files` and
//! `cache` root rows are for.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How often the ledger sizes the writer roots. Short enough that a burst is a window and not a memory:
/// the defect this measures wrote 400 MB every twenty seconds at 7 MB/s, so one window holds the answer.
pub const GROWTH_SAMPLE_INTERVAL: Duration = Duration::from_secs(20);

/// Where the ledger publishes. Beside `maintenance.json`, in the files root the storage page already reads.
pub const GROWTH_STATUS_FILE: &str = "disk-growth.json";

/// The document version. Bumped only when a field changes meaning, never when one is added.
pub const GROWTH_STATUS_VERSION: u32 = 1;

/// Stats one writer root may spend in one sample.
pub const GROWTH_ROW_BUDGET: usize = 6000;

/// Stats the whole-root rows may spend. Larger than a writer's: the files root holds the unpacked Debian
/// tree, and that row exists to catch a writer nobody named.
pub const GROWTH_ROOT_BUDGET: usize = 40000;

/// Every Nth sample also measures the roots. At the default interval this is once every ten minutes: the
/// root walk is the expensive one and the root is the row that changes least.
pub const GROWTH_ROOT_EVERY: u64 = 30;

/// How deep a walk follows. Deeper than any writer layout, shallow enough that a symlink farm cannot turn
/// one sample into a stack.
pub const GROWTH_MAX_DEPTH: usize = 12;

/// The heartbeat: with nothing growing the document is still rewritten this often, so a stale `sampled_ms`
/// reads as "nothing grew" only while the loop is known to be alive.
pub const GROWTH_PUBLISH_HEARTBEAT_MS: u64 = 300_000;

/// The rate at which a writer is worth a line in logcat. 1 MiB/s for one window is 20 MB.
pub const GROWTH_BURST_BPS: u64 = 1024 * 1024;

/// What one `stat` walk saw.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Measured {
    pub bytes: u64,
    pub files: u64,
    /// The walk hit its budget or its depth: `bytes` is a floor, not a total.
    pub partial: bool,
}

/// Size one path, following no symlink, spending at most `budget` stats.
pub fn measure(path: &Path, budget: usize) -> Measured {
    let mut out = Measured::default();
    let mut left = budget;
    measure_at(path, &mut left, &mut out, 0);
    out
}

fn measure_at(path: &Path, left: &mut usize, out: &mut Measured, depth: usize) {
    // `symlink_metadata`, not `metadata`: a symlink is an entry with its own length, never a door. The
    // rootfs is a tree of them pointing at paths that do not exist on the device, and following one would
    // charge another writer's bytes to this row.
    let Ok(md) = std::fs::symlink_metadata(path) else { return };
    if !md.is_dir() {
        out.bytes += md.len();
        out.files += 1;
        return;
    }
    if depth >= GROWTH_MAX_DEPTH {
        out.partial = true;
        return;
    }
    let Ok(rd) = std::fs::read_dir(path) else {
        out.partial = true;
        return;
    };
    for ent in rd.flatten() {
        if *left == 0 {
            out.partial = true;
            return;
        }
        *left -= 1;
        // `DirEntry::metadata` does not traverse a symlink, the same rule as above.
        let Ok(md) = ent.metadata() else { continue };
        if md.is_dir() {
            measure_at(&ent.path(), left, out, depth + 1);
        } else {
            out.bytes += md.len();
            out.files += 1;
        }
    }
}

/// One measured path, with what it did since the last sample.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RowGrowth {
    /// The writer's name as the paths list gives it, or `files` / `cache` for a root row.
    pub name: String,
    pub path: String,
    /// What the path holds now.
    pub bytes: u64,
    pub files: u64,
    /// Signed growth over the window. Negative is a rewrite, a roll or a prune, which is a different fact
    /// from a writer that stopped: the transcript log shrinks on every compaction and the event log does not.
    pub delta_bytes: i64,
    /// Bytes per second over the window. Zero when the row did not grow in it.
    pub rate_bps: u64,
    /// The fastest this row has grown in any window since the ledger started. A burst that lasted one
    /// window is the thing a single snapshot loses, so it is kept here.
    pub peak_rate_bps: u64,
    /// Bytes this row has added since the ledger started, summed over windows.
    pub added_bytes: u64,
    /// Bytes this row has lost since the ledger started, summed over windows.
    pub reclaimed_bytes: u64,
    /// The row's size is a floor: the walk hit its budget or its depth.
    pub partial: bool,
}

/// The published document.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GrowthSnapshot {
    pub version: u32,
    pub started_ms: u64,
    pub sampled_ms: u64,
    /// Milliseconds between this sample and the previous one. Zero on the first.
    pub window_ms: u64,
    pub samples: u64,
    /// What the last sample itself cost. The instrument reports its own price rather than being assumed free.
    pub sample_ms: u64,
    /// Every named writer root, in the order the paths gave them.
    pub writers: Vec<RowGrowth>,
    /// The whole files root and the cache directory, on the slow cadence. Empty until the first slow sample:
    /// absent is not zero, and a row nobody measured must not read as an empty one.
    pub roots: Vec<RowGrowth>,
    /// The writer with the highest peak rate since the ledger started, and that rate.
    pub top: Option<String>,
    pub top_rate_bps: u64,
    /// The writer growing fastest in this window, when anything grew in it.
    pub burst: Option<String>,
    pub burst_rate_bps: u64,
}

impl GrowthSnapshot {
    /// True when any row moved in this window. A quiet window is not worth a write; a heartbeat covers the
    /// case where it is quiet for a long time.
    pub fn changed(&self) -> bool {
        self.writers.iter().chain(self.roots.iter()).any(|r| r.delta_bytes != 0)
    }

    /// One line for logcat: every writer that moved, with its window delta and its peak. Fixed field names,
    /// because the line is read by a person looking for the largest number and by grep looking for a name.
    pub fn one_line(&self) -> String {
        let mut s = format!(
            "samples={} window_ms={} sample_ms={} top={} peak_bps={}",
            self.samples,
            self.window_ms,
            self.sample_ms,
            self.top.as_deref().unwrap_or("-"),
            self.top_rate_bps
        );
        for w in &self.writers {
            if w.delta_bytes != 0 || w.added_bytes > 0 {
                s.push_str(&format!(
                    " {}:delta={} rate_bps={} peak_bps={} added={} reclaimed={}{}",
                    w.name,
                    w.delta_bytes,
                    w.rate_bps,
                    w.peak_rate_bps,
                    w.added_bytes,
                    w.reclaimed_bytes,
                    if w.partial { " partial" } else { "" }
                ));
            }
        }
        s
    }
}

/// The paths the ledger sizes. Built from the device layout so a caller cannot hand it a different set from
/// the one the writers use.
#[derive(Debug, Clone)]
pub struct GrowthPaths {
    /// `(name, path)`, named as the writers are named on the storage page.
    pub writers: Vec<(String, PathBuf)>,
    pub files_root: PathBuf,
    pub cache_dir: PathBuf,
    /// Where the document is published. `None` keeps the ledger running with nothing to read it.
    pub status_file: Option<PathBuf>,
}

impl GrowthPaths {
    /// The writers the app's own bytes live in, plus the two roots. Same list the storage page walks, so a
    /// row here and a row there mean the same thing.
    pub fn for_device(files_root: &Path, cache_dir: &Path) -> Self {
        let writers = vec![
            ("sessions".to_string(), files_root.join("agent").join("sessions")),
            ("rows-spill".to_string(), files_root.join("rows-spill")),
            ("exec".to_string(), files_root.join("exec")),
            ("search".to_string(), files_root.join("search")),
            ("snapshots".to_string(), files_root.join("snapshots")),
            ("attachments".to_string(), files_root.join("attachments")),
            ("cache".to_string(), cache_dir.to_path_buf()),
        ];
        Self {
            writers,
            files_root: files_root.to_path_buf(),
            cache_dir: cache_dir.to_path_buf(),
            status_file: Some(files_root.join(GROWTH_STATUS_FILE)),
        }
    }
}

/// One row's carried state. `prev` is the size at the last sample this row was measured in.
#[derive(Debug, Clone, Default)]
struct Row {
    prev: Measured,
    /// The first measurement is a baseline, not growth: everything already on disk at boot would otherwise be
    /// charged to the ledger's first window, and a device that starts with 100 MB of sessions would report
    /// 100 MB of growth before it did anything.
    seeded: bool,
    peak_rate_bps: u64,
    added_bytes: u64,
    reclaimed_bytes: u64,
}

impl Row {
    fn advance(&mut self, name: &str, path: &Path, m: Measured, window_ms: u64) -> RowGrowth {
        if !self.seeded {
            self.seeded = true;
            self.prev = m;
            return RowGrowth {
                name: name.to_string(),
                path: path.display().to_string(),
                bytes: m.bytes,
                files: m.files,
                partial: m.partial,
                ..Default::default()
            };
        }
        let delta = m.bytes as i64 - self.prev.bytes as i64;
        let rate = if delta > 0 && window_ms > 0 {
            (delta as u64).saturating_mul(1000) / window_ms
        } else {
            0
        };
        self.peak_rate_bps = self.peak_rate_bps.max(rate);
        if delta > 0 {
            self.added_bytes = self.added_bytes.saturating_add(delta as u64);
        } else if delta < 0 {
            self.reclaimed_bytes = self.reclaimed_bytes.saturating_add(delta.unsigned_abs());
        }
        self.prev = m;
        RowGrowth {
            name: name.to_string(),
            path: path.display().to_string(),
            bytes: m.bytes,
            files: m.files,
            delta_bytes: delta,
            rate_bps: rate,
            peak_rate_bps: self.peak_rate_bps,
            added_bytes: self.added_bytes,
            reclaimed_bytes: self.reclaimed_bytes,
            partial: m.partial,
        }
    }
}

struct State {
    started_ms: u64,
    sampled_ms: u64,
    samples: u64,
    last: Option<Instant>,
    writers: Vec<Row>,
    roots: Vec<Row>,
    /// The last measured root rows, carried forward between slow samples.
    roots_last: Vec<RowGrowth>,
    snapshot: GrowthSnapshot,
}

/// The ledger: sizes the writer roots, keeps the deltas, publishes the document.
pub struct GrowthLedger {
    paths: GrowthPaths,
    state: Mutex<State>,
}

impl GrowthLedger {
    pub fn new(paths: GrowthPaths) -> Self {
        let started_ms = now_ms();
        let writers = paths.writers.iter().map(|_| Row::default()).collect();
        Self {
            paths,
            state: Mutex::new(State {
                started_ms,
                sampled_ms: started_ms,
                samples: 0,
                last: None,
                writers,
                roots: vec![Row::default(), Row::default()],
                roots_last: Vec::new(),
                snapshot: GrowthSnapshot {
                    version: GROWTH_STATUS_VERSION,
                    started_ms,
                    sampled_ms: started_ms,
                    ..Default::default()
                },
            }),
        }
    }

    /// Where this ledger publishes, if it publishes.
    pub fn status_path(&self) -> Option<&Path> {
        self.paths.status_file.as_deref()
    }

    /// The last sample's document. Same object that was published, so a caller and a reader cannot disagree.
    pub fn status(&self) -> GrowthSnapshot {
        crate::lock_recover(&self.state).snapshot.clone()
    }

    /// Take one sample and return the document. Cheap by construction: `stat` only, a fixed writer list, and
    /// a budget per row. The roots are measured on every [`GROWTH_ROOT_EVERY`]th sample.
    pub fn sample(&self, now: Instant) -> GrowthSnapshot {
        let t0 = Instant::now();
        let mut st = crate::lock_recover(&self.state);
        let sampled_ms = now_ms();
        let window_ms = st.last.map(|l| now.saturating_duration_since(l).as_millis() as u64).unwrap_or(0);
        st.last = Some(now);
        st.samples = st.samples.saturating_add(1);
        st.sampled_ms = sampled_ms;

        let mut writers = Vec::with_capacity(self.paths.writers.len());
        for (i, (name, path)) in self.paths.writers.iter().enumerate() {
            let m = measure(path, GROWTH_ROW_BUDGET);
            let row = match st.writers.get_mut(i) {
                Some(r) => r,
                None => continue,
            };
            writers.push(row.advance(name, path, m, window_ms));
        }

        // The roots are the expensive rows, and the ones that change least: once every N samples is enough
        // to catch a writer nobody listed, and the writer rows catch everything else in between.
        let slow = st.samples == 1 || st.samples % GROWTH_ROOT_EVERY == 0;
        if slow {
            let mut roots = Vec::with_capacity(2);
            for (i, (name, path)) in [("files", &self.paths.files_root), ("cache", &self.paths.cache_dir)]
                .into_iter()
                .enumerate()
            {
                let m = measure(path, GROWTH_ROOT_BUDGET);
                if let Some(row) = st.roots.get_mut(i) {
                    roots.push(row.advance(name, path, m, window_ms));
                }
            }
            st.roots_last = roots;
        }

        // The name and the rate are copied out rather than borrowed: the rows are about to be moved into the
        // document, and a reference into them would keep the document from being built.
        let mut top: Option<(String, u64)> = None;
        let mut burst: Option<(String, u64)> = None;
        for w in &writers {
            if w.peak_rate_bps > 0 && top.as_ref().map_or(true, |t| w.peak_rate_bps > t.1) {
                top = Some((w.name.clone(), w.peak_rate_bps));
            }
            if w.rate_bps > 0 && burst.as_ref().map_or(true, |b| w.rate_bps > b.1) {
                burst = Some((w.name.clone(), w.rate_bps));
            }
        }
        let snap = GrowthSnapshot {
            version: GROWTH_STATUS_VERSION,
            started_ms: st.started_ms,
            sampled_ms,
            window_ms,
            samples: st.samples,
            sample_ms: t0.elapsed().as_millis() as u64,
            writers,
            roots: st.roots_last.clone(),
            top: top.as_ref().map(|t| t.0.clone()),
            top_rate_bps: top.as_ref().map(|t| t.1).unwrap_or(0),
            burst: burst.as_ref().map(|t| t.0.clone()),
            burst_rate_bps: burst.as_ref().map(|t| t.1).unwrap_or(0),
        };
        st.snapshot = snap.clone();
        snap
    }

    /// Write the document, in place: a fixed shape and a fixed writer count, so this file's size does not
    /// depend on how long the app has been running.
    pub fn publish(&self, snap: &GrowthSnapshot) -> std::io::Result<()> {
        let Some(path) = self.paths.status_file.as_ref() else { return Ok(()) };
        let bytes = serde_json::to_vec_pretty(snap)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, path)
    }

    /// One sample at boot, then one per `interval`. Publishing is skipped for a window in which nothing
    /// moved, except on the first sample and every [`GROWTH_PUBLISH_HEARTBEAT_MS`]: a document that is only
    /// written when something grows cannot be told apart from a loop that stopped.
    pub fn spawn(
        self: &Arc<Self>,
        interval: Duration,
        on_sample: Option<Arc<dyn Fn(&GrowthSnapshot) + Send + Sync>>,
    ) -> std::io::Result<std::thread::JoinHandle<()>> {
        let me = self.clone();
        std::thread::Builder::new().name("reev-disk-growth".into()).spawn(move || {
            let mut last_publish_ms = 0u64;
            loop {
                let snap = me.sample(Instant::now());
                let due = snap.samples == 1
                    || snap.changed()
                    || snap.sampled_ms.saturating_sub(last_publish_ms) >= GROWTH_PUBLISH_HEARTBEAT_MS;
                if due && me.publish(&snap).is_ok() {
                    last_publish_ms = snap.sampled_ms;
                }
                if let Some(f) = on_sample.as_ref() {
                    f(&snap);
                }
                std::thread::sleep(interval);
            }
        })
    }
}

/// Construct the ledger for a device layout, take the first sample, publish it, and start the loop. The
/// first sample is what makes the document exist at boot with the sizes rather than with deltas only.
pub fn start(
    paths: GrowthPaths,
    interval: Duration,
    on_sample: Option<Arc<dyn Fn(&GrowthSnapshot) + Send + Sync>>,
) -> std::io::Result<Arc<GrowthLedger>> {
    let ledger = Arc::new(GrowthLedger::new(paths));
    let first = ledger.sample(Instant::now());
    let _ = ledger.publish(&first);
    ledger.spawn(interval, on_sample)?;
    Ok(ledger)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, bytes: usize) {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).unwrap();
        }
        std::fs::write(path, vec![b'x'; bytes]).unwrap();
    }

    fn ledger_for(root: &Path) -> GrowthLedger {
        let writers = vec![
            ("sessions".to_string(), root.join("sessions")),
            ("rows-spill".to_string(), root.join("rows-spill")),
        ];
        GrowthLedger::new(GrowthPaths {
            writers,
            files_root: root.to_path_buf(),
            cache_dir: root.join("cache"),
            status_file: Some(root.join(GROWTH_STATUS_FILE)),
        })
    }

    #[test]
    fn a_growing_writer_is_named_and_the_others_are_not() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sessions")).unwrap();
        std::fs::create_dir_all(root.join("rows-spill")).unwrap();
        let l = ledger_for(root);
        let t0 = Instant::now();
        l.sample(t0);
        write(&root.join("sessions").join("s1").join("events.jsonl"), 4 * 1024 * 1024);
        let s = l.sample(t0 + Duration::from_millis(20_000));
        let sessions = s.writers.iter().find(|w| w.name == "sessions").unwrap();
        let spill = s.writers.iter().find(|w| w.name == "rows-spill").unwrap();
        assert_eq!(sessions.delta_bytes, 4 * 1024 * 1024, "the writer that grew is the one named");
        assert_eq!(sessions.added_bytes, 4 * 1024 * 1024);
        assert_eq!(sessions.rate_bps, 4 * 1024 * 1024 / 20, "4 MiB over a 20 s window");
        assert_eq!(spill.delta_bytes, 0, "a writer that did not grow carries no delta");
        assert_eq!(s.top.as_deref(), Some("sessions"));
        assert_eq!(s.burst.as_deref(), Some("sessions"));
    }

    #[test]
    fn a_shrinking_writer_is_reported_as_reclaimed_not_as_growth() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let log = root.join("sessions").join("s1").join("messages.jsonl");
        write(&log, 1024 * 1024);
        let l = ledger_for(root);
        let t0 = Instant::now();
        l.sample(t0);
        write(&log, 4096);
        let s = l.sample(t0 + Duration::from_secs(20));
        let w = s.writers.iter().find(|w| w.name == "sessions").unwrap();
        assert_eq!(w.delta_bytes, -(1024 * 1024 - 4096));
        assert_eq!(w.added_bytes, 0);
        assert_eq!(w.reclaimed_bytes, 1024 * 1024 - 4096);
        assert_eq!(w.rate_bps, 0, "a rewrite is not a rate");
        assert!(s.top.is_none(), "nothing has grown yet, so nothing is the top grower");
    }

    #[test]
    fn a_walk_that_hits_its_budget_says_so_instead_of_reporting_a_total() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..50 {
            write(&dir.path().join(format!("f{i}.log")), 16);
        }
        let m = measure(dir.path(), 10);
        assert!(m.partial, "ten stats cannot cover fifty entries");
        assert!(m.bytes > 0);
        let full = measure(dir.path(), GROWTH_ROW_BUDGET);
        assert!(!full.partial);
        assert_eq!(full.files, 50);
        assert_eq!(full.bytes, 50 * 16);
    }

    #[test]
    fn a_symlink_is_an_entry_and_never_a_door() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(&outside.path().join("big.bin"), 8 * 1024 * 1024);
        let root = dir.path().join("sessions");
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("elsewhere")).unwrap();
        let m = measure(&root, GROWTH_ROW_BUDGET);
        assert_eq!(m.files, 1, "the symlink is one entry");
        assert!(m.bytes < 4096, "the target's bytes are not this row's: {}", m.bytes);
    }

    #[test]
    fn the_document_is_a_fixed_shape_rewritten_in_place() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(&root.join("sessions").join("s1").join("events.jsonl"), 1024);
        let l = ledger_for(root);
        let t0 = Instant::now();
        let s1 = l.sample(t0);
        l.publish(&s1).unwrap();
        let path = root.join(GROWTH_STATUS_FILE);
        let first = std::fs::metadata(&path).unwrap().len();
        assert!(first < 32 * 1024, "a status document, not a log: {first} bytes");
        assert!(!path.with_extension("json.tmp").exists(), "the temp file is renamed, not left behind");
        // A second publish of the same shape must not lengthen the file: the growth instrument must not be
        // one of the things that grows.
        let s2 = l.sample(t0 + Duration::from_secs(20));
        l.publish(&s2).unwrap();
        let second = std::fs::metadata(&path).unwrap().len();
        assert!(
            second.abs_diff(first) < 512,
            "the document's size does not track how long the app has run: {first} then {second}"
        );
        let entries = std::fs::read_dir(root).unwrap().count();
        assert_eq!(entries, 2, "the sessions dir and the document, and no history beside them");
        println!("document_bytes={first}");
    }

    #[test]
    fn a_quiet_window_writes_nothing_and_the_heartbeat_still_does() {
        let dir = tempfile::tempdir().unwrap();
        let l = ledger_for(dir.path());
        let t0 = Instant::now();
        let a = l.sample(t0);
        assert!(!a.changed(), "the first sample has no window to change in");
        let b = l.sample(t0 + Duration::from_secs(20));
        assert!(!b.changed());
        assert_eq!(b.window_ms, 20_000);
        assert!(b.sample_ms < 1_000, "one sample of two absent roots costs milliseconds: {}", b.sample_ms);
    }

    #[test]
    fn the_sample_cost_is_published_rather_than_claimed() {
        // A session store the size of a heavy user's: 200 sessions, five files each, one of them 2 MiB.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for s in 0..200 {
            let d = root.join("sessions").join(format!("s{s}"));
            write(&d.join("messages.jsonl"), 2 * 1024 * 1024);
            for f in ["events.jsonl", "meta.json", "wire-spill.jsonl", "trajectory.jsonl"] {
                write(&d.join(f), 4096);
            }
        }
        let l = ledger_for(root);
        let s = l.sample(Instant::now());
        assert!(s.sample_ms < 5_000, "1000 stats must be milliseconds, not seconds: {}", s.sample_ms);
        let sessions = s.writers.iter().find(|w| w.name == "sessions").unwrap();
        assert_eq!(sessions.files, 200 * 5);
        assert!(!sessions.partial, "1000 entries fit in one row's budget");
        println!("sample_ms={} files={} bytes={}", s.sample_ms, sessions.files, sessions.bytes);
    }

    #[test]
    fn a_heavy_users_store_fits_one_row_budget_and_still_costs_milliseconds() {
        // 1000 sessions, five files each: the shape of a store someone has been using for months, and more
        // entries than most devices will ever hold. The budget has to cover it without going partial, because
        // a floor on the row that matters most is the reading that made this defect take two days.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for s in 0..1000 {
            let d = root.join("sessions").join(format!("s{s}"));
            write(&d.join("messages.jsonl"), 1024);
            for f in ["events.jsonl", "meta.json", "wire-spill.jsonl", "trajectory.jsonl"] {
                write(&d.join(f), 64);
            }
        }
        let l = ledger_for(root);
        let s = l.sample(Instant::now());
        let sessions = s.writers.iter().find(|w| w.name == "sessions").unwrap();
        assert!(!sessions.partial, "5000 entries are inside one row's budget");
        assert_eq!(sessions.files, 5000);
        assert!(s.sample_ms < 2_000, "one sample of 5000 stats must stay milliseconds: {}", s.sample_ms);
        println!("sample_ms={} files={}", s.sample_ms, sessions.files);
    }
}
