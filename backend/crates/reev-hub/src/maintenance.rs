//! One maintenance pass over the derived stores: the FTS index, the snapshot store, and the materialized
//! attachment copies.
//!
//! Every one of these had a bound and nothing that ran it: `FtsIndex::maintenance` and `SnapshotStore::prune`
//! were called only from the smoke crate and from tests, so the FTS WAL was never folded and the 512 MiB snapshot
//! cap never evicted anything on a device, and the materialized attachment copies had no sweep at all. A bound
//! that nothing enforces is the same defect as no bound, with a false sense of safety on top.
//!
//! Two halves, deliberately:
//! * [`Maintenance::run_once`] is the pass: it folds the FTS WAL, prunes the snapshot store, and sweeps the
//!   attachment copies. It is what a periodic caller runs.
//! * [`Maintenance::prune_snapshots_if_over`] is the write-path half. A pass that runs every ten minutes is
//!   decorative for those ten minutes, so the cap is also enforced right after a snapshot is written.
//!
//! The pass is constructed with the paths it needs rather than reading them off the hub bootstrap: it stays
//! testable in isolation and nothing that already exists has to change to hold it.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reev_protocol::attachments::{sweep_materialized, MaterializedSweep, MATERIALIZED_GRACE_MS};
use reev_snapshots::SnapshotStore;

/// How often a periodic caller should run a pass. A ticker asks [`Maintenance::due`] rather than knowing this.
pub const MAINTENANCE_INTERVAL: Duration = Duration::from_secs(600);

/// Where the loop publishes what it last did, so a surface can show the pass's own word instead of guessing it
/// from timestamps. Absent means the loop has not run on this device, which is a fact worth showing too.
pub const MAINTENANCE_STATUS_FILE: &str = "maintenance.json";

/// The version of the status document this build writes. A reader compares it with what it knows and says the
/// document is newer than it, rather than showing fields it does not understand as if they were current.
pub const MAINTENANCE_STATUS_VERSION: u32 = 1;

/// The paths one pass needs. Every one is optional: a host that has no snapshot store simply has no snapshot
/// half, and the pass reports that rather than failing.
#[derive(Debug, Clone, Default)]
pub struct MaintenancePaths {
    /// The FTS index database (`<data>/search/fts.db`).
    pub fts_db: Option<PathBuf>,
    /// The snapshot store directory.
    pub snapshots_dir: Option<PathBuf>,
    /// The attachment store directory: materialized copies live under `<dir>/files/<tag>/`.
    pub attachments_dir: Option<PathBuf>,
    /// Root of the session store, scanned for the attachment refs a transcript still mentions.
    pub sessions_root: Option<PathBuf>,
    /// Where the loop publishes [`MaintenanceStatus`]. `None`: the loop runs but nothing can read what it did.
    pub status_file: Option<PathBuf>,
    /// The snapshot store's own limits. The pass must open the store with the same caps the writer uses, or it
    /// would enforce a different cap than the one the app configured and report a clean run while doing nothing.
    pub snapshot_config: reev_snapshots::Config,
}

/// What one pass did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaintenanceReport {
    /// The FTS WAL was folded.
    pub fts_maintained: bool,
    /// Snapshots the prune removed.
    pub snapshots_removed: u64,
    /// Bytes the snapshot prune reclaimed.
    pub snapshot_bytes_freed: u64,
    /// Transcript bytes the per-session budget reclaimed.
    pub transcript_bytes_freed: u64,
    /// Sessions whose oldest tool output was degraded to fit the budget.
    pub transcripts_trimmed: usize,
    /// What the attachment sweep did.
    pub attachments: MaterializedSweep,
    /// What could not be done, in the store's own words. A pass that fails quietly would look like a pass that
    /// found nothing, which is the defect this module exists to remove.
    pub errors: Vec<String>,
}

impl MaintenancePaths {
    /// The pass's paths for a device layout: the same four roots the host itself opens, derived here so the
    /// caller cannot hand the pass a different set from the one the writers use.
    pub fn for_device(files_root: &Path, data_dir: &Path) -> Self {
        Self {
            fts_db: Some(data_dir.join("search").join("fts.db")),
            snapshots_dir: Some(files_root.join("snapshots")),
            attachments_dir: Some(files_root.join("attachments")),
            sessions_root: Some(files_root.join("agent").join("sessions")),
            status_file: Some(files_root.join(MAINTENANCE_STATUS_FILE)),
            snapshot_config: reev_snapshots::Config::default(),
        }
    }
}

impl MaintenanceReport {
    /// True when the pass changed something on disk.
    pub fn changed(&self) -> bool {
        self.fts_maintained
            || self.transcript_bytes_freed > 0
            || self.snapshots_removed > 0
            || self.attachments.removed > 0
            || self.attachments.bytes > 0
    }
}

pub struct Maintenance {
    paths: MaintenancePaths,
    /// When the last pass finished, for [`Maintenance::due`].
    last: Mutex<Option<Instant>>,
}

impl Maintenance {
    pub fn new(paths: MaintenancePaths) -> Self {
        Self { paths, last: Mutex::new(None) }
    }

    /// Where this pass publishes its status, if it publishes one.
    pub fn status_path(&self) -> Option<&Path> {
        self.paths.status_file.as_deref()
    }

    /// Whether a pass is due, and marks it taken. The caller asks this on its own tick; the interval lives here
    /// rather than in the ticker, so a second consumer of the same tick does not need to know it.
    pub fn due(&self, now: Instant) -> bool {
        let mut last = crate::lock_recover(&self.last);
        match *last {
            Some(t) if now.duration_since(t) < MAINTENANCE_INTERVAL => false,
            _ => {
                *last = Some(now);
                true
            }
        }
    }

    /// The pass. Never panics and never stops at the first failure: each store is independent, and what could not
    /// be done is reported in `errors` so the caller can log it instead of assuming success.
    pub fn run_once(&self) -> MaintenanceReport {
        let mut rep = MaintenanceReport::default();
        if let Some(db) = &self.paths.fts_db {
            match reev_fts::FtsIndex::open(db) {
                Ok(mut ix) => match ix.maintenance() {
                    Ok(()) => rep.fts_maintained = true,
                    Err(e) => rep.errors.push(format!("fts maintenance: {e}")),
                },
                Err(e) => rep.errors.push(format!("fts open: {e}")),
            }
        }
        if let Some(root) = &self.paths.sessions_root {
            let (freed, trimmed, errors) = trim_transcripts(root);
            rep.transcript_bytes_freed = freed;
            rep.transcripts_trimmed = trimmed;
            rep.errors.extend(errors);
        }
        if let Some(dir) = &self.paths.snapshots_dir {
            match SnapshotStore::open(dir, self.paths.snapshot_config.clone()) {
                Ok(mut store) => match store.prune() {
                    Ok(p) => {
                        rep.snapshots_removed = p.snapshots_removed as u64;
                        rep.snapshot_bytes_freed = p.bytes_freed;
                    }
                    Err(e) => rep.errors.push(format!("snapshot prune: {e}")),
                },
                Err(e) => rep.errors.push(format!("snapshot open: {e}")),
            }
        }
        if let Some(dir) = &self.paths.attachments_dir {
            rep.attachments = self.sweep_attachments(dir, now_ms());
        }
        *crate::lock_recover(&self.last) = Some(Instant::now());
        rep
    }

    /// Remove materialized copies no transcript still mentions. Reachability decides; the grace period is a floor
    /// under it, for a turn that has written a file this second and not yet the message that mentions it.
    pub fn sweep_attachments(&self, attachments_dir: &Path, now_ms: u64) -> MaterializedSweep {
        let referenced = match &self.paths.sessions_root {
            Some(root) => referenced_refs(root),
            None => Default::default(),
        };
        sweep_materialized(attachments_dir, &referenced, MATERIALIZED_GRACE_MS, now_ms)
    }

    /// The write-path half of the snapshot cap: after a snapshot is written, evict the oldest until the store is
    /// under its cap again. `prune` already does the eviction; what was missing was anything calling it, so a
    /// store could sit over its cap for as long as the periodic pass was away.
    pub fn prune_snapshots_if_over(&self, store: &mut SnapshotStore) -> Result<u64, String> {
        let total = store.total_bytes().map_err(|e| e.to_string())?;
        if total <= self.paths.snapshot_config.max_bytes {
            return Ok(0);
        }
        store.prune().map(|p| p.bytes_freed).map_err(|e| e.to_string())
    }
}

/// What the loop last did, in the pass's own terms. Written by the loop itself, so a reader that finds no file
/// is looking at a device where the loop never ran rather than at a stale or defaulted value.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaintenanceStatus {
    /// The document version. Bumped only when a field changes meaning, never when one is added.
    pub version: u32,
    /// When the loop started (epoch ms).
    pub started_ms: u64,
    /// The last time the loop looked, whether or not a pass was due (epoch ms). The heartbeat.
    pub tick_ms: u64,
    /// The interval the loop ticks at, in seconds.
    pub interval_s: u64,
    /// Passes this loop has run since it started.
    pub runs: u64,
    /// When the last pass finished (epoch ms), if one has.
    pub last_run_ms: Option<u64>,
    /// What that pass did.
    pub fts_maintained: bool,
    pub snapshots_removed: u64,
    pub snapshot_bytes_freed: u64,
    /// Transcript bytes the per-session budget reclaimed. The transcript is the largest store the pass touches,
    /// and it was the one number this document did not carry: a reader saw a clean run with the history untouched.
    pub transcript_bytes_freed: u64,
    /// Sessions whose oldest tool output that pass degraded to fit the budget.
    pub transcripts_trimmed: u64,
    pub attachments_removed: u64,
    pub attachments_bytes: u64,
    /// What could not be done, in the stores' own words.
    pub errors: Vec<String>,
}

/// The caller the pass never had. Every store in here had a bound and nothing that ran it on a device, so the
/// fix is a trigger rather than another bound: one thread that asks [`Maintenance::due`] on its own tick and
/// runs the pass when it says yes. Kept separate from the pass so the trigger is testable without touching a
/// store, and so a test can see it fire instead of reading a log line.
pub struct MaintenanceLoop {
    pass: Arc<Maintenance>,
    runs: Arc<AtomicU64>,
    interval_s: AtomicU64,
    status: Mutex<MaintenanceStatus>,
}

impl MaintenanceLoop {
    pub fn new(pass: Maintenance) -> Self {
        let interval_s = MAINTENANCE_INTERVAL.as_secs();
        Self {
            pass: Arc::new(pass),
            runs: Arc::new(AtomicU64::new(0)),
            interval_s: AtomicU64::new(interval_s),
            status: Mutex::new(MaintenanceStatus {
                version: MAINTENANCE_STATUS_VERSION,
                started_ms: now_ms(),
                interval_s,
                ..Default::default()
            }),
        }
    }

    /// The last published status. Same object the file carries, so a caller and a reader cannot disagree.
    pub fn status(&self) -> MaintenanceStatus {
        crate::lock_recover(&self.status).clone()
    }

    /// How many passes this loop has run. The trigger's observable effect.
    pub fn runs(&self) -> u64 {
        self.runs.load(Ordering::SeqCst)
    }

    /// One tick. The pass runs only when it is due, so a ticker may wake more often than the interval. Either
    /// way the tick is published: a heartbeat that only moved when a pass ran could not tell a stopped loop from
    /// a quiet one.
    pub fn tick(&self, now: Instant) -> Option<MaintenanceReport> {
        let report = if self.pass.due(now) {
            let r = self.pass.run_once();
            self.runs.fetch_add(1, Ordering::SeqCst);
            Some(r)
        } else {
            None
        };
        self.publish(report.as_ref());
        report
    }

    /// Record the tick, and the pass's own report when there was one, where a surface can read it.
    fn publish(&self, report: Option<&MaintenanceReport>) {
        let path = match self.pass.status_path() {
            Some(p) => p.to_path_buf(),
            None => return,
        };
        let mut st = crate::lock_recover(&self.status);
        st.tick_ms = now_ms();
        st.interval_s = self.interval_s.load(Ordering::SeqCst);
        st.runs = self.runs.load(Ordering::SeqCst);
        if let Some(r) = report {
            st.last_run_ms = Some(st.tick_ms);
            st.fts_maintained = r.fts_maintained;
            st.snapshots_removed = r.snapshots_removed;
            st.snapshot_bytes_freed = r.snapshot_bytes_freed;
            st.transcript_bytes_freed = r.transcript_bytes_freed;
            st.transcripts_trimmed = r.transcripts_trimmed as u64;
            st.attachments_removed = r.attachments.removed;
            st.attachments_bytes = r.attachments.bytes;
            st.errors = r.errors.clone();
        }
        // A status that cannot be encoded is a bug in this file, not a store failure: skip the write and keep the
        // loop alive, because a loop that dies to report its own problem is worse than a missing line.
        let Ok(bytes) = serde_json::to_vec_pretty(&*st) else { return };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, &bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }

    /// The production caller: one pass at boot (the one moment the app is certainly alive), then one per
    /// `interval`. The loop never exits and a failing pass is not fatal: every store it touches is derived.
    pub fn spawn(
        self: &Arc<Self>,
        interval: Duration,
        on_run: Option<Arc<dyn Fn(&MaintenanceReport) + Send + Sync>>,
    ) -> std::io::Result<std::thread::JoinHandle<()>> {
        self.interval_s.store(interval.as_secs(), Ordering::SeqCst);
        let me = self.clone();
        std::thread::Builder::new().name("reev-maintenance".into()).spawn(move || loop {
            if let Some(report) = me.tick(Instant::now()) {
                if let Some(f) = on_run.as_ref() {
                    f(&report);
                }
            }
            std::thread::sleep(interval);
        })
    }
}

/// Construct the pass for a device layout and start its loop.
pub fn start(
    paths: MaintenancePaths,
    interval: Duration,
    on_run: Option<Arc<dyn Fn(&MaintenanceReport) + Send + Sync>>,
) -> std::io::Result<Arc<MaintenanceLoop>> {
    let lp = Arc::new(MaintenanceLoop::new(Maintenance::new(paths)));
    lp.spawn(interval, on_run)?;
    Ok(lp)
}

/// The transcript budget, over every session the store lists. Oldest tool output degrades first and the newest
/// messages are never touched; a session under its budget is not rewritten at all.
fn trim_transcripts(root: &Path) -> (u64, usize, Vec<String>) {
    use reev_agent_core::store::{TRANSCRIPT_BUDGET_BYTES, TRANSCRIPT_KEEP_RECENT};
    use reev_agent_core::SessionStore;
    let store = match reev_agent_core::FileStore::new(root) {
        Ok(s) => s,
        Err(e) => return (0, 0, vec![format!("transcript store: {e}")]),
    };
    let list = match store.list() {
        Ok(l) => l,
        Err(e) => return (0, 0, vec![format!("transcript list: {e}")]),
    };
    let (mut freed, mut trimmed, mut errors) = (0u64, 0usize, Vec::new());
    for m in list {
        match store.trim_tool_output(&m.session_id, TRANSCRIPT_BUDGET_BYTES, TRANSCRIPT_KEEP_RECENT) {
            Ok(Some(r)) => {
                freed += r.bytes_before.saturating_sub(r.bytes_after);
                trimmed += 1;
            }
            Ok(None) => {}
            Err(e) => errors.push(format!("transcript trim {}: {e}", m.session_id)),
        }
    }
    (freed, trimmed, errors)
}

/// The attachment refs the stored transcripts still mention. A ref is `att_<hex16>_<serial>`; the scan is over
/// `messages.jsonl`, which is the transcript and the only thing that can keep a copy alive.
fn referenced_refs(root: &Path) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Ok(rd) = std::fs::read_dir(root) else { return out };
    for ent in rd.flatten() {
        let path = ent.path().join("messages.jsonl");
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let mut rest = text.as_str();
        while let Some(i) = rest.find("att_") {
            rest = &rest[i..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            let candidate = &rest[..end];
            // `att_` + 16 hex chars + `_` + digits is the shape the store issues; anything else is a word that
            // happens to start the same way.
            let mut parts = candidate.splitn(3, '_');
            let (_, hash, serial) = (parts.next(), parts.next(), parts.next());
            if let (Some(h), Some(s)) = (hash, serial) {
                if h.len() == 16 && h.chars().all(|c| c.is_ascii_hexdigit()) && !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
                    out.insert(candidate.to_string());
                }
            }
            rest = &rest[end..];
        }
    }
    out
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
