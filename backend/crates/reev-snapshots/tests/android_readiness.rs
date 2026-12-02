//! Android readiness for the snapshot store: ENOSPC (RLIMIT_FSIZE, SIGXFSZ
//! ignored by the spawning shell) and SIGKILL during heavy capture traffic
//! (autocheckpoints). Child modes gated on REEV_CHILD_DIR.
use reev_snapshots::{Config, RestoreOpts, SnapshotRequest, SnapshotStore};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn child_dir() -> Option<PathBuf> {
    std::env::var("REEV_CHILD_DIR").ok().map(PathBuf::from)
}

fn mk_ws(dir: &Path) -> PathBuf {
    let ws = dir.join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    ws
}

fn snap(st: &mut SnapshotStore, ws: &Path, i: usize) -> reev_snapshots::Result<()> {
    std::fs::write(ws.join(format!("f{}.txt", i % 10)), format!("content {i} {}", "z".repeat(3000))).unwrap();
    st.snapshot_before_edit(&SnapshotRequest {
        session_id: "s",
        turn_id: &format!("t{i}"),
        workspace_root: ws,
        paths: &[format!("f{}.txt", i % 10).into()],
        label: None,
    })?;
    Ok(())
}

#[test]
fn snap_fill_until_full() {
    let Some(dir) = child_dir() else { return };
    let ws = mk_ws(&dir);
    let mut st = SnapshotStore::open(&dir.join("store"), Config::default()).unwrap();
    let mut committed = 0usize;
    let err = loop {
        match snap(&mut st, &ws, committed) {
            Ok(()) => committed += 1,
            Err(e) => break e,
        }
        assert!(committed < 2_000_000, "never hit the size limit");
    };
    let msg = err.to_string().to_lowercase();
    assert!(msg.contains("full") || msg.contains("i/o") || msg.contains("io") || msg.contains("space"), "unexpected error: {msg}");
    st.total_bytes().unwrap(); // store still answers
}

#[test]
fn snap_verify_after_space_returns() {
    let Some(dir) = child_dir() else { return };
    let ws = mk_ws(&dir);
    let mut st = SnapshotStore::open(&dir.join("store"), Config::default()).unwrap();
    assert!(st.total_bytes().unwrap() > 0, "captured objects lost");
    // capture + restore round trip still works
    let out = st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: "post", workspace_root: &ws, paths: &["f0.txt".into()], label: None }).unwrap();
    std::fs::write(ws.join("f0.txt"), "changed").unwrap();
    let rep = st.restore(out.id, &RestoreOpts { force: true, ..Default::default() }).unwrap();
    assert!(rep.complete(), "{rep:?}");
}

#[test]
fn snap_capture_traffic_forever() {
    let Some(dir) = child_dir() else { return };
    let ws = mk_ws(&dir);
    let mut st = SnapshotStore::open(&dir.join("store"), Config::default()).unwrap();
    let mut i = 0usize;
    loop {
        snap(&mut st, &ws, i).unwrap();
        i += 1;
    }
}

#[test]
fn snap_enospc_recovery() {
    if child_dir().is_some() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let st = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 768; exec \"$1\" snap_fill_until_full --exact --nocapture")
        .arg("sh")
        .arg(&exe)
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "fill child failed: {st}");
    let st = Command::new(&exe)
        .args(["snap_verify_after_space_returns", "--exact", "--nocapture"])
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "verify child failed: {st}");
}

#[test]
fn snap_kill_during_capture_recovers() {
    if child_dir().is_some() {
        return;
    }
    for round in 0..3 {
        let d = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        let mut c = Command::new(&exe)
            .args(["snap_capture_traffic_forever", "--exact", "--nocapture"])
            .env("REEV_CHILD_DIR", d.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let wal = d.path().join("store/index.sqlite-wal");
        let t0 = Instant::now();
        while wal.metadata().map(|m| m.len()).unwrap_or(0) < 128 * 1024 {
            assert!(t0.elapsed() < Duration::from_secs(60), "round {round}: WAL never grew");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(round * 40));
        c.kill().unwrap();
        c.wait().unwrap();
        let ws = mk_ws(d.path());
        let mut st = SnapshotStore::open(&d.path().join("store"), Config::default()).unwrap();
        assert!(st.total_bytes().unwrap() > 0, "round {round}: nothing survived the kill");
        let out = st.snapshot_before_edit(&SnapshotRequest { session_id: "s", turn_id: &format!("post{round}"), workspace_root: &ws, paths: &["f0.txt".into()], label: None }).unwrap();
        std::fs::write(ws.join("f0.txt"), "changed after kill").unwrap();
        assert!(st.restore(out.id, &RestoreOpts { force: true, ..Default::default() }).unwrap().complete());
    }
}
