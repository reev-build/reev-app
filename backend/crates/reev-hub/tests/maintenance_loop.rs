//! The trigger, not the pass.
//!
//! `maintenance_pass.rs` already covers what a pass does to a store. What was missing in production was anything
//! that constructed one: the FTS WAL fold, the snapshot prune and the attachment sweep all had a bound and no
//! caller, so on a device none of them ever ran. These tests cover the caller: that boot starts it, and that the
//! timer asks for a second pass instead of stopping after the first.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reev_hub::maintenance::{
    Maintenance, MaintenanceLoop, MaintenancePaths, MaintenanceReport, MaintenanceStatus,
    MAINTENANCE_INTERVAL, MAINTENANCE_STATUS_FILE, MAINTENANCE_STATUS_VERSION,
};

/// A loop with no stores wired is the trigger on its own: every pass is a no-op, so a run can only be seen
/// through the loop's own counter.
#[test]
fn the_timer_runs_the_pass_again() {
    let lp = MaintenanceLoop::new(Maintenance::new(MaintenancePaths::default()));
    let t0 = Instant::now();

    let first = lp.tick(t0).expect("the first tick is due: nothing has run yet");
    assert_eq!(first, MaintenanceReport::default(), "this fixture has no stores; the pass must be a no-op");
    assert_eq!(lp.runs(), 1);

    // A tick inside the interval must not run the pass again, or the loop is a busy loop with a cap on nothing.
    assert!(lp.tick(t0 + Duration::from_secs(1)).is_none(), "a tick one second later is not due");
    assert_eq!(lp.runs(), 1);

    // One interval later it is due again. The margin covers the real `Instant::now()` that `run_once` records
    // when it finishes, which can be a hair after `t0`.
    assert!(lp.tick(t0 + MAINTENANCE_INTERVAL + Duration::from_secs(2)).is_some(), "the timer must fire again");
    assert_eq!(lp.runs(), 2);
}

/// The pass must be handed the same roots the host itself opens, or it would enforce a cap on a directory nothing
/// writes to and report a clean run.
#[test]
fn device_paths_are_the_roots_the_host_opens() {
    let files = std::path::Path::new("/data/files");
    let data = std::path::Path::new("/data/data");
    let p = MaintenancePaths::for_device(files, data);
    assert_eq!(p.fts_db.as_deref(), Some(std::path::Path::new("/data/data/search/fts.db")));
    assert_eq!(p.snapshots_dir.as_deref(), Some(std::path::Path::new("/data/files/snapshots")));
    assert_eq!(p.attachments_dir.as_deref(), Some(std::path::Path::new("/data/files/attachments")));
    assert_eq!(p.sessions_root.as_deref(), Some(std::path::Path::new("/data/files/agent/sessions")));
    assert_eq!(p.snapshot_config.max_bytes, reev_snapshots::Config::default().max_bytes);
}

/// Boot is the only caller. A loop nothing starts is the same defect one level up, so the boot source is read and
/// checked for the call. The positive controls below keep this from passing on an empty or moved file.
#[test]
fn production_boot_starts_the_loop() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let boot_src = manifest.join("../reev-android/src/lib.rs");
    let src = std::fs::read_to_string(&boot_src)
        .unwrap_or_else(|e| panic!("boot source {} unreadable: {e}", boot_src.display()));
    assert!(src.len() > 20_000, "positive control: boot source read whole, got {} bytes", src.len());
    assert!(
        src.contains("reev_hub::maintenance::start("),
        "the device boot must start the maintenance loop; without it the pass has no caller in production"
    );

    let pass_src = std::fs::read_to_string(manifest.join("src/maintenance.rs")).expect("pass source readable");
    assert!(pass_src.contains("pub fn start("), "positive control: the helper this test looks for exists");
}

/// The claim the wiring makes, watched rather than asserted about the code: started with nobody ticking it,
/// the loop runs a pass at once and the pass folds a real FTS WAL to zero. No store is stubbed here.
#[test]
fn the_boot_pass_folds_a_real_fts_wal() {
    let dir = std::env::temp_dir().join(format!("reev-maint-wal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let db = dir.join("search").join("fts.db");
    std::fs::create_dir_all(db.parent().expect("parent")).expect("mkdir");
    // Kept open for the whole test: the last connection to close checkpoints the WAL away, and then there
    // is nothing left to watch fold.
    let mut ix = reev_fts::FtsIndex::open(&db).expect("open index");
    {
        ix.upsert_session(&reev_fts::SessionRec {
            session_id: "s1".into(),
            title: "a session".into(),
            project: None,
            updated_at: 0,
        })
        .expect("session");
        for i in 0..200i64 {
            ix.upsert_message(&reev_fts::MessageRec {
                message_id: format!("m{i}"),
                session_id: "s1".into(),
                seq: i,
                role: "user".into(),
                ts: i,
                text: format!("message body {i} with enough words in it to be indexed properly"),
            })
            .expect("message");
        }
    }
    let wal = db.with_extension("db-wal");
    let before = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
    assert!(before > 0, "the writes must leave a WAL worth folding, got {before} bytes");

    let seen: Arc<Mutex<Option<MaintenanceReport>>> = Arc::new(Mutex::new(None));
    let sink = seen.clone();
    let _lp = reev_hub::maintenance::start(
        MaintenancePaths { fts_db: Some(db.clone()), ..Default::default() },
        Duration::from_secs(30),
        Some(Arc::new(move |r: &MaintenanceReport| {
            *sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(r.clone());
        })),
    )
    .expect("the loop starts");

    for _ in 0..100 {
        if seen.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let report = seen
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .expect("the loop must run a pass at start, with nobody ticking it");
    assert!(report.fts_maintained, "the pass must fold the index: {:?}", report.errors);
    let after = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
    assert_eq!(after, 0, "the fold truncates the WAL: {before} bytes -> {after}");
    // The fold must not have cost the index: the same rows are still there afterwards.
    assert_eq!(ix.message_count().expect("count after the pass"), 200, "the pass folded the WAL, not the rows");
    drop(ix);
}

/// The page that shows storage has no way to ask the pass a question, so the pass writes its own answer where the
/// page can read it. Absence of that file is the "never ran" fact, which is why this test also checks the first
/// tick creates it.
#[test]
fn the_loop_publishes_what_it_did_where_the_page_can_read_it() {
    let dir = std::env::temp_dir().join(format!("reev-maint-status-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("mkdir");
    let status_path = dir.join(MAINTENANCE_STATUS_FILE);
    assert!(!status_path.exists(), "nothing has run yet, so nothing has been published");

    let lp = MaintenanceLoop::new(Maintenance::new(MaintenancePaths {
        status_file: Some(status_path.clone()),
        ..Default::default()
    }));
    let t0 = Instant::now();
    lp.tick(t0).expect("first tick runs");
    let first: MaintenanceStatus =
        serde_json::from_slice(&std::fs::read(&status_path).expect("the tick published a status")).expect("json");
    assert_eq!(first.version, MAINTENANCE_STATUS_VERSION, "the document names the version it is");
    assert_eq!(first.runs, 1);
    assert!(first.started_ms > 0 && first.tick_ms >= first.started_ms);
    assert!(first.last_run_ms.is_some(), "a pass ran, so it has a finish time");
    assert_eq!(first.interval_s, MAINTENANCE_INTERVAL.as_secs());
    assert!(first.errors.is_empty());

    // A tick inside the interval runs nothing, and the heartbeat still moves: a heartbeat that only moved when a
    // pass ran could not tell a stopped loop from a quiet one.
    std::thread::sleep(Duration::from_millis(5));
    assert!(lp.tick(t0 + Duration::from_secs(1)).is_none());
    let second: MaintenanceStatus =
        serde_json::from_slice(&std::fs::read(&status_path).expect("read back")).expect("json");
    assert_eq!(second.runs, 1, "no pass ran");
    assert_eq!(second.last_run_ms, first.last_run_ms, "the last run did not change");
    assert!(second.tick_ms > first.tick_ms, "the heartbeat moved");
    assert_eq!(second, lp.status(), "the file and the loop agree");
}
