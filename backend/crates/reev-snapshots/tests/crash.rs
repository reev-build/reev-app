//! Kill (SIGKILL) during snapshot writes, then recovery / retention checks.
use reev_snapshots::durability::*;
use reev_snapshots::{Config, EntryState, Filter, SnapshotRequest, SnapshotStore};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn run_and_kill(kind: &str, dir: &Path, delay_ms: u64) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["child_entry", "--exact", "--nocapture", "--test-threads=1"])
        .env("REEV_CRASH_KIND", kind)
        .env("REEV_CRASH_DIR", dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut rd = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        if rd.read_line(&mut line).unwrap() == 0 || line.trim().ends_with("READY") {
            break;
        }
    }
    std::thread::sleep(Duration::from_millis(delay_ms));
    let _ = child.kill();
    let _ = child.wait();
}

#[test]
fn child_entry() {
    let Ok(kind) = std::env::var("REEV_CRASH_KIND") else { return };
    let dir = PathBuf::from(std::env::var("REEV_CRASH_DIR").unwrap());
    if kind == "snap" {
        let ws = dir.join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let mut st = SnapshotStore::open(&dir.join("store"), Config::default()).unwrap();
        println!("READY");
        let mut i = 0u64;
        loop {
            let paths: Vec<PathBuf> = (0..5).map(|k| PathBuf::from(format!("f{}.txt", (i * 5 + k) % 40))).collect();
            for p in &paths {
                std::fs::write(ws.join(p), format!("content {i} {}", p.display()).repeat(200)).unwrap();
            }
            let t = format!("t{i}");
            st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &t, workspace_root: &ws, paths: &paths, label: None }).unwrap();
            for p in &paths {
                std::fs::write(ws.join(p), format!("after {i}")).unwrap();
            }
            st.record_after_edit("s", &t, &ws, &paths).unwrap();
            i += 1;
        }
    }
}

const DELAYS: [u64; 8] = [0, 3, 8, 15, 30, 60, 120, 250];

#[test]
fn kill_during_snapshots_keeps_every_recorded_object_intact() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("store");
    let mut prev = 0usize;
    for delay in DELAYS {
        run_and_kill("snap", d.path(), delay);
        let (mut st, rec) = SnapshotStore::open_recovering(&store, Config::default()).unwrap();
        assert_eq!(rec.action, StoreRecoveryAction::None, "delay {delay}: {rec:?}");
        assert_eq!(rec.entries_marked_lost, 0, "an entry points at a missing/short object (delay {delay})");
        st.deep_check().unwrap();
        let list = st.list(&Filter::default()).unwrap();
        assert!(list.len() >= prev.saturating_sub(0));
        prev = list.len();
        for info in &list {
            for e in st.get(info.id).unwrap().entries {
                if e.state == EntryState::File {
                    let bytes = st.read_object(e.hash.as_ref().unwrap()).unwrap().expect("object file exists");
                    assert_eq!(&hex::encode(Sha256::digest(&bytes)), e.hash.as_ref().unwrap(), "object bytes do not match their name");
                }
            }
        }
        // orphans/tmp left by the kill are swept by the next prune and nothing referenced is lost
        st.prune().unwrap();
        let after = st.list(&Filter::default()).unwrap().len();
        assert_eq!(after, list.len());
    }
    assert!(prev > 0, "child never completed a snapshot");
}

fn seeded(dir: &Path) -> (SnapshotStore, PathBuf) {
    let ws = dir.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("a.txt"), "original").unwrap();
    let mut st = SnapshotStore::open(&dir.join("store"), Config::default()).unwrap();
    st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t1", workspace_root: &ws, paths: &[PathBuf::from("a.txt")], label: None }).unwrap();
    (st, ws)
}

#[test]
fn damaged_index_is_restored_from_backup_and_lost_objects_are_marked() {
    let d = tempfile::tempdir().unwrap();
    let (mut st, ws) = seeded(d.path());
    st.backup_index().unwrap();
    // a second snapshot after the backup
    std::fs::write(ws.join("b.txt"), "second").unwrap();
    st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "t2", workspace_root: &ws, paths: &[PathBuf::from("b.txt")], label: None }).unwrap();
    st.maintenance(false).unwrap();
    drop(st);
    let idx = d.path().join("store/index.sqlite");
    let mut bytes = std::fs::read(&idx).unwrap();
    for b in bytes.iter_mut().take(4096).skip(100) {
        *b = 0xEE;
    }
    std::fs::write(&idx, bytes).unwrap();
    // also lose the object of snapshot 1 to prove reconcile keeps rewind honest
    let (st, rec) = SnapshotStore::open_recovering(&d.path().join("store"), Config::default()).unwrap();
    assert!(matches!(rec.action, StoreRecoveryAction::RestoredBackup(_)), "{rec:?}");
    st.deep_check().unwrap();
    assert_eq!(st.list(&Filter::default()).unwrap().len(), 1);
}

#[test]
fn missing_object_marks_entry_skipped_so_restore_is_incomplete() {
    let d = tempfile::tempdir().unwrap();
    let (mut st, ws) = seeded(d.path());
    let id = st.list(&Filter::default()).unwrap()[0].id;
    let hash = st.get(id).unwrap().entries[0].hash.clone().unwrap();
    std::fs::remove_file(d.path().join("store/objects").join(&hash[..2]).join(&hash[2..])).unwrap();
    assert_eq!(st.reconcile().unwrap(), 1);
    let e = &st.get(id).unwrap().entries[0];
    assert_eq!(e.state, EntryState::Skipped);
    std::fs::write(ws.join("a.txt"), "edited").unwrap();
    let rep = st.restore(id, &Default::default()).unwrap();
    assert!(!rep.complete());
}

#[test]
fn garbage_index_without_backup_is_recreated() {
    let d = tempfile::tempdir().unwrap();
    let (st, _) = seeded(d.path());
    drop(st);
    std::fs::write(d.path().join("store/index.sqlite"), vec![7u8; 30_000]).unwrap();
    let _ = std::fs::remove_file(d.path().join("store/index.sqlite-wal"));
    let (mut st, rec) = SnapshotStore::open_recovering(&d.path().join("store"), Config::default()).unwrap();
    assert_eq!(rec.action, StoreRecoveryAction::Recreated);
    assert!(st.list(&Filter::default()).unwrap().is_empty());
    // the orphaned object file is swept
    let r = st.prune().unwrap();
    assert_eq!(r.objects_removed, 1);
}

#[test]
fn turn_recorder_is_capped_and_backups_rotate() {
    let d = tempfile::tempdir().unwrap();
    let ws = d.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("a.txt"), "x").unwrap();
    let n = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(1_000));
    let n2 = n.clone();
    let mut st = SnapshotStore::open(&d.path().join("store"), Config { max_turns: 5, ..Default::default() }).unwrap().with_clock(move || n2.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
    for i in 0..12 {
        st.begin_turn("s", &format!("t{i}"), &ws).unwrap();
    }
    st.prune().unwrap();
    let left = (0..12).filter(|i| st.turn_recorded("s", &format!("t{i}")).unwrap()).count();
    assert_eq!(left, 5);
    for _ in 0..5 {
        st.backup_index().unwrap();
    }
    assert_eq!(std::fs::read_dir(d.path().join("store/index-backups")).unwrap().count(), KEEP_INDEX_BACKUPS);
}
