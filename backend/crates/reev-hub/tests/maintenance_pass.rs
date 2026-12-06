//! The maintenance pass, tested the way the parent asked: it must fire on a store that is over its cap and bring
//! the bytes down, not merely work when called. Before this pass existed, `SnapshotStore::prune` and
//! `FtsIndex::maintenance` had the smoke crate as their only caller, so the 512 MiB cap and the FTS compaction
//! were bounds nothing enforced.
use reev_hub::maintenance::{Maintenance, MaintenancePaths};
use reev_protocol::attachments::materialized_tag;
use reev_snapshots::{Config, SnapshotRequest, SnapshotStore};
use std::path::Path;

fn write_file(dir: &Path, name: &str, bytes: usize) -> std::path::PathBuf {
    // Distinct content per file: identical bytes would be one object in the store (it dedupes by hash) and the
    // fixture would never reach the cap it is meant to exceed.
    let fill = (name.bytes().map(|b| b as usize).sum::<usize>() % 251) as u8;
    let p = dir.join(name);
    std::fs::write(&p, vec![fill; bytes]).unwrap();
    p
}

fn snapshot(store: &mut SnapshotStore, ws: &Path, turn: &str, path: &std::path::Path) {
    store
        .snapshot_before_edit(&SnapshotRequest {
            session_id: "s1",
            turn_id: turn,
            workspace_root: ws,
            paths: &[path.to_path_buf()],
            label: None,
        })
        .unwrap();
}

#[test]
fn the_pass_fires_on_an_over_cap_snapshot_store_and_the_bytes_come_down() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let store_dir = d.path().join("snapshots");
    // A cap small enough that four 64 KiB files are over it, so the pass has real work to do.
    let cfg = Config { max_bytes: 128 * 1024, max_file_bytes: 1024 * 1024, ..Config::default() };
    let mut store = SnapshotStore::open(&store_dir, cfg).unwrap();
    for i in 0..4 {
        let f = write_file(&ws, &format!("f{i}.txt"), 64 * 1024);
        snapshot(&mut store, &ws, &format!("t{i}"), &f);
    }
    let before = store.total_bytes().unwrap();
    assert!(before > 128 * 1024, "the fixture must be over the cap: {before} bytes");
    drop(store);

    let cfg = Config { max_bytes: 128 * 1024, max_file_bytes: 1024 * 1024, ..Config::default() };
    let m = Maintenance::new(MaintenancePaths { snapshots_dir: Some(store_dir.clone()), snapshot_config: cfg, ..Default::default() });
    let rep = m.run_once();
    assert!(rep.errors.is_empty(), "a pass over a healthy store reports no errors: {:?}", rep.errors);
    assert!(rep.snapshots_removed > 0, "the pass must evict when over the cap: {rep:?}");
    assert!(rep.snapshot_bytes_freed > 0, "{rep:?}");

    let store = SnapshotStore::open(&store_dir, Config { max_bytes: 128 * 1024, max_file_bytes: 1024 * 1024, ..Config::default() }).unwrap();
    let after = store.total_bytes().unwrap();
    assert!(after <= 128 * 1024, "the store is back under its cap: {before} -> {after}");
}

#[test]
fn the_write_path_half_evicts_without_waiting_for_a_pass() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let store_dir = d.path().join("snapshots");
    let mut store = SnapshotStore::open(&store_dir, Config { max_bytes: 128 * 1024, max_file_bytes: 1024 * 1024, ..Config::default() }).unwrap();
    let cfg = Config { max_bytes: 128 * 1024, max_file_bytes: 1024 * 1024, ..Config::default() };
    let m = Maintenance::new(MaintenancePaths { snapshot_config: cfg, ..Default::default() });
    // Under the cap: the write path does nothing and says so.
    let f = write_file(&ws, "a.txt", 32 * 1024);
    snapshot(&mut store, &ws, "t0", &f);
    assert_eq!(m.prune_snapshots_if_over(&mut store).unwrap(), 0, "nothing to do under the cap");
    // Over the cap: the same call evicts now, not at the next pass.
    for i in 1..5 {
        let f = write_file(&ws, &format!("b{i}.txt"), 64 * 1024);
        snapshot(&mut store, &ws, &format!("t{i}"), &f);
    }
    assert!(store.total_bytes().unwrap() > 128 * 1024);
    let freed = m.prune_snapshots_if_over(&mut store).unwrap();
    assert!(freed > 0, "the write path reclaimed {freed} bytes");
    assert!(store.total_bytes().unwrap() <= 128 * 1024, "the store is under its cap immediately after the write");
}

#[test]
fn the_pass_sweeps_attachment_copies_by_reachability_and_keeps_referenced_ones() {
    let d = tempfile::tempdir().unwrap();
    let sessions = d.path().join("sessions");
    let att = d.path().join("attachments");
    std::fs::create_dir_all(sessions.join("s1")).unwrap();
    let kept_ref = "att_0123456789abcdef_7";
    let dead_ref = "att_fedcba9876543210_9";
    // The transcript mentions one ref; the other copy is referenced by nothing.
    std::fs::write(
        sessions.join("s1").join("messages.jsonl"),
        format!("{{\"id\":\"m1\",\"role\":\"user\",\"parts\":[{{\"type\":\"text\",\"text\":\"see {kept_ref} please\"}}]}}\n"),
    )
    .unwrap();
    for (r, name) in [(kept_ref, "kept.png"), (dead_ref, "dead.png")] {
        let dir = att.join("files").join(materialized_tag(r));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), vec![b'x'; 1024]).unwrap();
    }
    // Old enough to be sweepable: the grace period only protects copies younger than an hour.
    let m = Maintenance::new(MaintenancePaths {
        attachments_dir: Some(att.clone()),
        sessions_root: Some(sessions.clone()),
        ..Default::default()
    });
    let rep = m.sweep_attachments(&att, u64::MAX / 2);
    assert_eq!((rep.removed, rep.kept), (1, 1), "one unreferenced copy goes, the referenced one stays: {rep:?}");
    assert!(att.join("files").join(materialized_tag(kept_ref)).is_dir(), "the transcript keeps its attachment view");
    assert!(!att.join("files").join(materialized_tag(dead_ref)).exists(), "nothing references it, so it is gone");
}

#[test]
fn the_pass_reports_what_it_could_not_do_instead_of_claiming_success() {
    let d = tempfile::tempdir().unwrap();
    // A "database" that is not one: the pass must say so rather than report a clean run.
    let bogus = d.path().join("fts.db");
    std::fs::write(&bogus, b"not a database at all").unwrap();
    let m = Maintenance::new(MaintenancePaths { fts_db: Some(bogus), ..Default::default() });
    let rep = m.run_once();
    assert!(!rep.errors.is_empty(), "a store it cannot open is reported: {rep:?}");
    assert!(!rep.fts_maintained, "and it does not claim the FTS half ran");
}
