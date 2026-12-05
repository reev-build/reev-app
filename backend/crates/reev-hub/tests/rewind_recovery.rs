//! A torn snapshot index - the ordinary result of a kill mid-write on a phone - must not take rewind and
//! the review windows away for the life of the install, and the boot path must be able to say it happened.
use reev_hub::rewind::SnapshotRewinder;

fn torn(dir: &std::path::Path) {
    // garbage over the header + first page: not a database, which is what a half-written file looks like
    std::fs::write(dir.join("index.sqlite"), b"not a sqlite database at all, just bytes from a dead write").unwrap();
    let _ = std::fs::remove_file(dir.join("index.sqlite-wal"));
    let _ = std::fs::remove_file(dir.join("index.sqlite-shm"));
}

#[test]
fn a_torn_snapshot_index_is_recovered_instead_of_disabling_rewind() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("snapshots");

    // a healthy first boot: the plain open succeeds and reports nothing to say
    let (r, rec) = SnapshotRewinder::open_default_recovering(&dir).expect("healthy open");
    assert_eq!(rec.action, "none");
    assert!(!rec.is_notable());
    drop(r);

    // the kill mid-write
    torn(&dir);

    // the open the boot path used to make cannot serve a torn store: it errors, and the caller's only
    // option was to log and disable rewind for the life of the install
    assert!(
        reev_snapshots::SnapshotStore::open(&dir, reev_snapshots::Config::default()).is_err(),
        "a torn index must not open plainly"
    );

    // recovering open hands back a usable store and an action worth telling the user about
    let (r, rec) = SnapshotRewinder::open_default_recovering(&dir).expect("recovering open");
    assert!(rec.is_notable(), "{rec:?}");
    assert_eq!(rec.action, "recreated", "no backup existed, so the store was recreated: {rec:?}");
    assert!(rec.reason.is_some(), "the reason is what logcat and the one-line notice carry");
    drop(r);

    // and the store is real: a second open of the repaired directory is healthy
    let (_r, rec2) = SnapshotRewinder::open_default_recovering(&dir).expect("reopen after repair");
    assert_eq!(rec2.action, "none", "{rec2:?}");
}

