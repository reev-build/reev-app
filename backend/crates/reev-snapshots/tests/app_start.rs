//! App-start simulation: the exact open sequence from docs/host-integration.md,
//! run against stores whose main file was damaged while the app was away.
//!
//! Every Rust-owned store must come back on its own: fts and snapshots restore
//! the newest verified backup, recall starts empty (its entries are
//! regenerable). The damaged files are kept as `.corrupt-*` artifacts for
//! diagnostics. A second start must be a clean no-op.

use reev_data::recall::{RecallLimits, RecallStore};
use reev_fts::durability::RecoveryAction;
use reev_fts::{FtsIndex, MessageRec, SessionRec};
use reev_snapshots::durability::StoreRecoveryAction;
use reev_snapshots::{Config, SnapshotStore};
use std::fs;
use std::path::{Path, PathBuf};

struct Layout {
    fts: PathBuf,
    recall: PathBuf,
    snaps: PathBuf,
    ws: PathBuf,
}

fn layout(root: &Path) -> Layout {
    Layout {
        fts: root.join("fts").join("fts.sqlite"),
        recall: root.join("state").join("recall.sqlite"),
        snaps: root.join("snapshots"),
        ws: root.join("ws"),
    }
}

fn msg(id: &str, text: &str) -> MessageRec {
    MessageRec {
        message_id: id.into(),
        session_id: "s1".into(),
        seq: 1,
        role: "user".into(),
        ts: 1,
        text: text.into(),
    }
}

/// Populate all three stores, run the idle backup job, then checkpoint and
/// close everything, as a clean app exit would.
fn populate_and_backup(l: &Layout) {
    fs::create_dir_all(l.fts.parent().unwrap()).unwrap();
    fs::create_dir_all(l.recall.parent().unwrap()).unwrap();
    fs::create_dir_all(&l.ws).unwrap();

    let mut ix = FtsIndex::open(&l.fts).unwrap();
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "hub session".into(), project: None, updated_at: 1 }).unwrap();
    ix.upsert_message(&msg("m1", "hello world from the hub")).unwrap();
    let bdir = l.fts.parent().unwrap().join("fts-backups");
    fs::create_dir_all(&bdir).unwrap();
    ix.backup_database(&bdir.join("auto-test.sqlite")).unwrap();
    drop(ix);

    let rc = RecallStore::open(&l.recall, RecallLimits::default()).unwrap();
    rc.put("s1", "s1/1", "remembered fact").unwrap();
    drop(rc);

    fs::write(l.ws.join("a.txt"), "one").unwrap();
    let mut st = SnapshotStore::open(&l.snaps, Config::default()).unwrap();
    let paths = [PathBuf::from("a.txt")];
    st.snapshot_before_edit(&reev_snapshots::SnapshotRequest {
        session_id: "s1", turn_id: "t1", workspace_root: &l.ws, paths: &paths, label: None,
    }).unwrap();
    st.record_after_edit("s1", "t1", &l.ws, &paths).unwrap();
    st.backup_index().unwrap();
    drop(st);
}

/// Overwrite the database header page. Simulates disk damage that survives a
/// clean shutdown (the WAL was already checkpointed away).
fn corrupt(path: &Path) {
    let mut b = fs::read(path).unwrap();
    assert!(b.len() > 64);
    for x in &mut b[..64] {
        *x = 0xAA;
    }
    fs::write(path, b).unwrap();
}

fn fts_found(ix: &FtsIndex) -> bool {
    !ix.search("hello", &reev_fts::SearchOptions { limit: 5, ..reev_fts::SearchOptions::default() }).unwrap().is_empty()
}

#[test]
fn app_start_recovers_every_damaged_store() {
    let d = tempfile::tempdir().unwrap();
    let l = layout(d.path());
    populate_and_backup(&l);
    corrupt(&l.fts);
    corrupt(&l.recall);
    corrupt(&l.snaps.join("index.sqlite"));

    // App start, in checklist order.
    let (st, srec) = SnapshotStore::open_recovering(&l.snaps, Config::default()).unwrap();
    assert!(
        matches!(srec.action, StoreRecoveryAction::RestoredBackup(_)),
        "snapshots index should restore from its backup: {srec:?}"
    );
    assert_eq!(st.list(&reev_snapshots::Filter::default()).unwrap().len(), 1);
    drop(st);

    let (ix, frec) = FtsIndex::open_recovering(&l.fts).unwrap();
    assert!(
        matches!(frec.action, RecoveryAction::RestoredBackup(_)),
        "fts index should restore from its backup: {frec:?}"
    );
    assert!(frec.needs_resync(), "a restored backup is stale by definition");
    assert!(fts_found(&ix), "restored backup still answers queries");
    assert!(frec.damaged_moved_to.as_ref().unwrap().to_string_lossy().contains(".corrupt-"));
    drop(ix);

    let (rc, replaced) = RecallStore::open_recovering(&l.recall, RecallLimits::default()).unwrap();
    assert!(replaced, "recall store was damaged and must be recreated");
    assert!(rc.get("s1", "s1/1").unwrap().is_none(), "recreated recall store starts empty");
    rc.put("s1", "s1/2", "new fact").unwrap(); // usable immediately
    assert!(fs::read_dir(l.recall.parent().unwrap()).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".corrupt-")));
    drop(rc);

    // Second start: everything healthy, no recovery actions.
    let (_st, srec2) = SnapshotStore::open_recovering(&l.snaps, Config::default()).unwrap();
    assert!(matches!(srec2.action, StoreRecoveryAction::None));
    let (_ix, frec2) = FtsIndex::open_recovering(&l.fts).unwrap();
    assert!(matches!(frec2.action, RecoveryAction::None));
    let (_rc, replaced2) = RecallStore::open_recovering(&l.recall, RecallLimits::default()).unwrap();
    assert!(!replaced2);
}
