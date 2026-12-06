//! The trigger, not the pass.
//!
//! `maintenance_pass.rs` already covers what a pass does to a store. What was missing in production was anything
//! that constructed one: the FTS WAL fold, the snapshot prune and the attachment sweep all had a bound and no
//! caller, so on a device none of them ever ran. These tests cover the caller: that boot starts it, and that the
//! timer asks for a second pass instead of stopping after the first.
use std::time::{Duration, Instant};

use reev_hub::maintenance::{
    Maintenance, MaintenanceLoop, MaintenancePaths, MaintenanceReport, MAINTENANCE_INTERVAL,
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
