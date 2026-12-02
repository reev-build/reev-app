//! Security pass: store permissions and restore-time refusal of path
//! traversal and symlink escapes in snapshot manifests (rows are injected
//! straight into index.sqlite to simulate a corrupted/hostile manifest).
#![cfg(unix)]
use reev_snapshots::{Config, RestoreOpts, SnapshotId, SnapshotRequest, SnapshotStore};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

fn mode(p: &Path) -> u32 {
    std::fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
fn store_files_are_owner_only() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("f.txt"), "hello").unwrap();
    let dir = d.path().join("store");
    let mut st = SnapshotStore::open(&dir, Config::default()).unwrap();
    let out = st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t", workspace_root: &ws, paths: &["f.txt".into()], label: None }).unwrap();
    assert_eq!(mode(&dir), 0o700);
    assert_eq!(mode(&dir.join("objects")), 0o700);
    assert_eq!(mode(&dir.join("tmp")), 0o700);
    assert_eq!(mode(&dir.join("index.sqlite")), 0o600);
    let detail = st.get(out.id).unwrap();
    let hash = detail.entries[0].hash.clone().unwrap();
    let obj = dir.join("objects").join(&hash[..2]).join(&hash[2..]);
    assert_eq!(mode(&obj), 0o600, "object mode {:o}", mode(&obj));
    assert_eq!(mode(&dir.join("objects").join(&hash[..2])), 0o700, "shard dir mode");
}

/// Inject a snapshot whose manifest entries point outside the workspace.
/// Every entry must be skipped; nothing may be written outside the root.
#[test]
fn restore_refuses_traversal_and_symlink_escape() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(ws.join("sub")).unwrap();
    let outside = d.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("target.txt"), "must survive").unwrap();
    std::os::unix::fs::symlink(&outside, ws.join("linkdir")).unwrap();
    std::os::unix::fs::symlink(outside.join("target.txt"), ws.join("linkfile")).unwrap();

    let dir = d.path().join("store");
    let st = SnapshotStore::open(&dir, Config::default()).unwrap();
    let db = rusqlite::Connection::open(dir.join("index.sqlite")).unwrap();
    db.execute(
        "INSERT INTO snapshots(id,session_id,turn_id,workspace_root,ts_ms,label) VALUES(42,'s','t',?1,1,NULL)",
        [ws.to_str().unwrap()],
    )
    .unwrap();
    let fake_hash = "00".repeat(32);
    for (i, path) in ["../evil.txt", "/tmp/reev-evil-abs.txt", "sub/../../evil2.txt", "linkdir/evil3.txt", "linkfile"].iter().enumerate() {
        db.execute(
            "INSERT INTO entries(snapshot_id,path,state,hash,size,mode,reason,after_recorded,after_hash) VALUES(42,?1,'file',?2,3,NULL,NULL,1,?2)",
            rusqlite::params![path, fake_hash],
        )
        .unwrap_or_else(|e| panic!("inject {i}: {e}"));
    }
    drop(db);
    let rep = st.restore(SnapshotId(42), &RestoreOpts { force: true, ..Default::default() }).unwrap();
    assert_eq!(rep.restored.len(), 0, "restored: {:?}", rep.restored);
    assert_eq!(rep.skipped.len(), 5, "skipped: {:?}", rep.skipped);
    assert!(!d.path().join("evil.txt").exists());
    assert!(!Path::new("/tmp/reev-evil-abs.txt").exists());
    assert!(!outside.join("evil3.txt").exists());
    assert_eq!(std::fs::read_to_string(outside.join("target.txt")).unwrap(), "must survive");
}
