//! Snapshot store compaction: prune (retention + object GC) then SQLite reclaim, store consistent after.
use reev_data::compact::CompactPolicy;
use reev_snapshots::{Config, Filter, SnapshotRequest, SnapshotStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;

fn turns(st: &mut SnapshotStore, ws: &std::path::Path, from: usize, to: usize) {
    for t in from..to {
        let paths: Vec<PathBuf> = (0..4).map(|f| PathBuf::from(format!("f{}-t{}.txt", f, t))).collect();
        for p in &paths {
            std::fs::write(ws.join(p), format!("content {t} ").repeat(200)).unwrap();
        }
        st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &format!("t{t}"), workspace_root: ws, paths: &paths, label: None }).unwrap();
    }
}

#[test]
fn compact_prunes_old_snapshots_and_reclaims_space() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("store");
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let clock = Arc::new(AtomicI64::new(1_800_000_000_000));
    let c2 = clock.clone();
    let mut st = SnapshotStore::open(&dir, Config { retention_days: 30, ..Default::default() }).unwrap().with_clock(move || c2.load(Ordering::SeqCst));
    turns(&mut st, &ws, 0, 30);
    clock.store(1_800_000_000_000 + 31 * 86_400_000, Ordering::SeqCst); // 31 days later
    turns(&mut st, &ws, 30, 35);
    let (prune, _) = st.compact(&CompactPolicy::default()).unwrap();
    assert_eq!(prune.snapshots_removed, 30, "{prune:?}");
    assert_eq!(st.list(&Filter::default()).unwrap().len(), 5, "the 5 recent turns survive");
    assert!(st.total_bytes().unwrap() > 0);
    assert!(prune.bytes_freed > 0, "objects of pruned snapshots collected: {prune:?}");
    // age out the rest: everything goes, object files and index space reclaimed
    clock.store(1_800_000_000_000 + 90 * 86_400_000, Ordering::SeqCst);
    let before = std::fs::metadata(dir.join("index.sqlite")).map(|m| m.len()).unwrap_or(0);
    let (prune2, rep2) = st.compact(&CompactPolicy { vacuum_min_bytes: 0, ..Default::default() }).unwrap();
    assert_eq!(prune2.snapshots_removed, 5);
    assert_eq!(st.list(&Filter::default()).unwrap().len(), 0);
    assert_eq!(st.total_bytes().unwrap(), 0);
    let after = std::fs::metadata(dir.join("index.sqlite")).map(|m| m.len()).unwrap_or(0);
    assert!(rep2.vacuumed, "{rep2:?}");
    assert!(after <= before, "{before} -> {after}");
}

#[test]
fn compact_on_a_healthy_store_is_a_cheap_noop() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("store");
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let mut st = SnapshotStore::open(&dir, Config::default()).unwrap();
    turns(&mut st, &ws, 0, 3);
    let (prune, rep) = st.compact(&CompactPolicy::default()).unwrap();
    assert_eq!(prune.snapshots_removed, 0);
    assert!(!rep.vacuumed, "tiny index file: {rep:?}");
    assert_eq!(st.list(&Filter::default()).unwrap().len(), 3);
}
