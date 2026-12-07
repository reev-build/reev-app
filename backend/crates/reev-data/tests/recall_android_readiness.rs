//! Android readiness for the recall store: ENOSPC (RLIMIT_FSIZE, SIGXFSZ
//! ignored by the spawning shell) and SIGKILL during checkpoint traffic.
use reev_data::recall::{RecallLimits, RecallStore};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn child_dir() -> Option<PathBuf> {
    std::env::var("REEV_CHILD_DIR").ok().map(PathBuf::from)
}

fn limits() -> RecallLimits {
    RecallLimits { max_entries: 1_000_000, max_bytes: 1 << 32 }
}

#[test]
fn recall_fill_until_full() {
    let Some(dir) = child_dir() else { return };
    let s = RecallStore::open(&dir.join("recall.sqlite"), limits()).unwrap();
    let mut committed = 0usize;
    let err = loop {
        match s.put("s1", &format!("id{committed}"), &format!("value{committed} {}", "x".repeat(2000))) {
            Ok(o) => {
                assert!(o.stored);
                committed += 1;
            }
            Err(e) => break e,
        }
        assert!(committed < 2_000_000, "never hit the size limit");
    };
    let msg = err.to_string().to_lowercase();
    assert!(msg.contains("full") || msg.contains("i/o") || msg.contains("io") || msg.contains("space"), "unexpected error: {msg}");
    let (n, _) = s.usage().unwrap();
    assert_eq!(n, committed, "failed put did not roll back");
}

#[test]
fn recall_verify_after_space_returns() {
    let Some(dir) = child_dir() else { return };
    let (s, recovered) = RecallStore::open_recovering(&dir.join("recall.sqlite"), limits()).unwrap();
    assert!(!recovered, "ENOSPC must not count as damage");
    s.quick_check().unwrap();
    let (n, _) = s.usage().unwrap();
    assert!(n > 0, "committed rows lost");
    for i in [0, n / 2, n - 1] {
        let v = s.get("s1", &format!("id{i}")).unwrap();
        assert!(v.unwrap().starts_with(&format!("value{i}")), "entry {i} mangled");
    }
    s.put("s1", "after", "recovered writes work").unwrap();
}

#[test]
fn recall_checkpoint_traffic_forever() {
    let Some(dir) = child_dir() else { return };
    let path = dir.join("recall.sqlite");
    let s = RecallStore::open(&path, limits()).unwrap();
    let mut i = 0usize;
    loop {
        s.put("s1", &format!("id{}", i % 5000), &format!("value{i} {}", "y".repeat(2000))).unwrap();
        i += 1;
        // Publish the committed row count. A WAL byte count is not a commit signal: it only happens
        // to line up here because one 2 KB row per transaction needs ~64 commits to reach 256 KB.
        let tmp = dir.join("committed.tmp");
        std::fs::write(&tmp, i.to_string()).unwrap();
        std::fs::rename(&tmp, dir.join("committed")).unwrap();
        if i.is_multiple_of(1000) {
            let _ = s.compact(Some(&path), &reev_data::compact::CompactPolicy::default());
        }
    }
}

#[test]
fn recall_enospc_recovery() {
    if child_dir().is_some() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let st = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 768; exec \"$1\" recall_fill_until_full --exact --nocapture")
        .arg("sh")
        .arg(&exe)
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "fill child failed: {st}");
    let st = Command::new(&exe)
        .args(["recall_verify_after_space_returns", "--exact", "--nocapture"])
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "verify child failed: {st}");
}

#[test]
fn recall_kill_during_checkpoint_recovers() {
    if child_dir().is_some() {
        return;
    }
    for round in 0..3 {
        let d = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        let mut c = Command::new(&exe)
            .args(["recall_checkpoint_traffic_forever", "--exact", "--nocapture"])
            .env("REEV_CHILD_DIR", d.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let wal = d.path().join("recall.sqlite-wal");
        let marker = d.path().join("committed");
        let committed = |m: &std::path::Path| -> i64 {
            std::fs::read_to_string(m).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
        };
        // A committed row first, then the WAL threshold: the threshold is a proxy for "the child is
        // writing", not for "the child has committed", and the assertion below is about the latter.
        let t0 = Instant::now();
        while committed(&marker) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(60), "round {round}: child never committed a row");
            std::thread::sleep(Duration::from_millis(5));
        }
        let t1 = Instant::now();
        while wal.metadata().map(|m| m.len()).unwrap_or(0) < 256 * 1024 {
            assert!(t1.elapsed() < Duration::from_secs(60), "round {round}: WAL never grew");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(round * 40));
        let before = committed(&marker);
        c.kill().unwrap();
        c.wait().unwrap();
        let (s, recovered) = RecallStore::open_recovering(&d.path().join("recall.sqlite"), limits()).unwrap();
        assert!(!recovered, "round {round}: clean WAL must not count as damage");
        s.quick_check().unwrap();
        let n = s.usage().unwrap().0 as i64;
        assert!(n >= before, "round {round}: {before} rows were committed before the kill, {n} survived: a committed row was lost");
        s.put("s1", "post", "after kill").unwrap();
    }
}
