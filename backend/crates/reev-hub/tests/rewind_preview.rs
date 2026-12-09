//! The preview must be read-only by construction, and this is the test that says so in facts
//! rather than in a flag: after a preview over two turns of edits, no file's content or mtime has
//! moved and the snapshot store has not grown. The same fixture then rewinds and the files do move.
use reev_agent_core::FileRewinder;
use reev_hub::rewind::SnapshotRewinder;
use reev_snapshots::{Config, Filter, SnapshotRequest, SnapshotStore};

fn record(store: &mut SnapshotStore, root: &std::path::Path, session: &str, turn: &str, rel: &str) {
    let p = root.join(rel);
    std::fs::write(&p, format!("before {rel}")).unwrap();
    let req = SnapshotRequest {
        session_id: session,
        turn_id: turn,
        workspace_root: root,
        paths: &[p.clone()],
        label: None,
    };
    store.snapshot_before_edit(&req).unwrap();
    std::fs::write(&p, format!("after {rel}")).unwrap();
    store.record_after_edit(session, turn, root, &[p]).unwrap();
}

fn snapshot_count(r: &SnapshotRewinder, session: &str) -> usize {
    r.store
        .lock()
        .unwrap()
        .list(&Filter { session_id: Some(session), ..Default::default() })
        .unwrap()
        .len()
}

#[test]
fn preview_writes_nothing_and_the_rewind_after_it_does() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let mut store = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap();
    record(&mut store, &root, "s1", "t1", "a.txt");
    record(&mut store, &root, "s1", "t2", "b.txt");
    let r = SnapshotRewinder::new(store);

    let a = root.join("a.txt");
    let b = root.join("b.txt");
    let before = [
        std::fs::read_to_string(&a).unwrap(),
        std::fs::read_to_string(&b).unwrap(),
    ];
    let before_mtime = [
        std::fs::metadata(&a).unwrap().modified().unwrap(),
        std::fs::metadata(&b).unwrap().modified().unwrap(),
    ];
    let before_snaps = snapshot_count(&r, "s1");
    assert_eq!(before_snaps, 2, "two turns recorded two snapshots");

    let p = r.preview("s1", "t1").unwrap();
    assert_eq!(p["applied"], false, "a preview is not an apply: {p}");
    assert_eq!(p["preview"]["canApply"], true, "{p}");
    let safe = p["preview"]["safeFiles"].as_array().unwrap();
    assert!(safe.iter().any(|f| f["path"] == "a.txt"), "{p}");
    assert!(safe.iter().any(|f| f["path"] == "b.txt"), "{p}");

    assert_eq!(std::fs::read_to_string(&a).unwrap(), before[0], "the preview wrote a.txt");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), before[1], "the preview wrote b.txt");
    assert_eq!(
        std::fs::metadata(&a).unwrap().modified().unwrap(),
        before_mtime[0],
        "the preview touched a.txt"
    );
    assert_eq!(
        std::fs::metadata(&b).unwrap().modified().unwrap(),
        before_mtime[1],
        "the preview touched b.txt"
    );
    assert_eq!(snapshot_count(&r, "s1"), before_snaps, "the preview recorded a snapshot");

    // The same fixture, applied: the files move, which is what makes the assertions above mean
    // something rather than passing because nothing in this test works.
    let w = r.rewind("s1", "t1", false).unwrap();
    assert_eq!(w["applied"], true, "{w}");
    assert_eq!(std::fs::read_to_string(&a).unwrap(), "before a.txt");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "before b.txt");
}

#[test]
fn preview_of_a_turn_that_recorded_nothing_is_not_an_obstacle() {
    let d = tempfile::tempdir().unwrap();
    let store = SnapshotStore::open(&d.path().join("snap"), Config::default()).unwrap();
    let r = SnapshotRewinder::new(store);
    let p = r.preview("s1", "t9").unwrap();
    assert_eq!(p["applied"], true, "nothing to rewind is not a refusal: {p}");
    assert_eq!(p["preview"]["canApply"], true, "{p}");
    assert!(p["preview"]["safeFiles"].as_array().unwrap().is_empty(), "{p}");
}
