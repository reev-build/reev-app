//! Android readiness for the FTS index: ENOSPC (simulated with RLIMIT_FSIZE,
//! SIGXFSZ ignored by the spawning shell) and SIGKILL during checkpoint
//! traffic. Child modes are #[test] fns gated on REEV_CHILD_DIR; the
//! orchestrator tests re-spawn this binary.
use reev_fts::*;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn child_dir() -> Option<PathBuf> {
    std::env::var("REEV_CHILD_DIR").ok().map(PathBuf::from)
}

fn seed(ix: &mut FtsIndex) {
    ix.upsert_session(&SessionRec { session_id: "s1".into(), title: "t".into(), project: None, updated_at: 1 }).unwrap();
}

fn batch(ix: &mut FtsIndex, base: usize, n: usize) -> Result<()> {
    let ms: Vec<MessageRec> = (0..n)
        .map(|i| MessageRec {
            message_id: format!("m{}", base + i),
            session_id: "s1".into(),
            seq: (base + i) as i64,
            role: "user".into(),
            ts: (base + i) as i64,
            text: format!("رسالة {} {}", base + i, "ن".repeat(1000)),
        })
        .collect();
    ix.upsert_messages(&ms)
}

#[test]
fn fill_until_full() {
    let Some(dir) = child_dir() else { return };
    let mut ix = FtsIndex::open(&dir.join("fts.sqlite")).unwrap();
    seed(&mut ix);
    let mut committed = 0usize;
    let err = loop {
        match batch(&mut ix, committed, 50) {
            Ok(()) => committed += 50,
            Err(e) => break e,
        }
        assert!(committed < 2_000_000, "never hit the size limit");
    };
    let msg = err.to_string().to_lowercase();
    assert!(msg.contains("full") || msg.contains("i/o") || msg.contains("io") || msg.contains("space"), "unexpected error: {msg}");
    // the store is still readable on the same handle, and the failed batch rolled back
    assert_eq!(ix.message_count().unwrap(), committed as i64);
}

#[test]
fn verify_after_space_returns() {
    let Some(dir) = child_dir() else { return };
    let mut ix = FtsIndex::open(&dir.join("fts.sqlite")).unwrap();
    ix.integrity_check().unwrap();
    let n = ix.message_count().unwrap();
    assert!(n > 0, "committed rows lost");
    let hits = ix.search("رسالة", &SearchOptions { limit: 5, ..Default::default() }).unwrap();
    assert!(!hits.is_empty(), "index unusable after ENOSPC");
    batch(&mut ix, n as usize, 10).unwrap(); // writes work again
    ix.integrity_check().unwrap();
}

#[test]
fn checkpoint_traffic_forever() {
    let Some(dir) = child_dir() else { return };
    let path = dir.join("fts.sqlite");
    let mut ix = FtsIndex::open(&path).unwrap();
    seed(&mut ix);
    let mut i = 0usize;
    loop {
        batch(&mut ix, i, 50).unwrap();
        i += 50;
        // Publish the committed row count. A WAL byte count is not a commit signal: a 50-message
        // batch dirties ~50 FTS pages (~240 KB) before its commit frame, so the parent can see the
        // WAL past its threshold while nothing has been committed at all.
        let tmp = dir.join("committed.tmp");
        std::fs::write(&tmp, i.to_string()).unwrap();
        std::fs::rename(&tmp, dir.join("committed")).unwrap();
        if i.is_multiple_of(1000) {
            let _ = ix.compact(Some(&path), &reev_data::compact::CompactPolicy::default());
        }
    }
}

#[test]
fn enospc_recovery() {
    if child_dir().is_some() {
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let exe = std::env::current_exe().unwrap();
    let st = Command::new("bash")
        .arg("-c")
        .arg("trap '' XFSZ; ulimit -f 768; exec \"$1\" fill_until_full --exact --nocapture")
        .arg("sh")
        .arg(&exe)
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "fill child failed: {st}");
    let st = Command::new(&exe)
        .args(["verify_after_space_returns", "--exact", "--nocapture"])
        .env("REEV_CHILD_DIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(st.success(), "verify child failed: {st}");
}

#[test]
fn kill_during_checkpoint_recovers() {
    if child_dir().is_some() {
        return;
    }
    for round in 0..3 {
        let d = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        let mut c = Command::new(&exe)
            .args(["checkpoint_traffic_forever", "--exact", "--nocapture"])
            .env("REEV_CHILD_DIR", d.path())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let wal = d.path().join("fts.sqlite-wal");
        let marker = d.path().join("committed");
        let committed = |m: &std::path::Path| -> i64 {
            std::fs::read_to_string(m).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
        };
        // A committed batch first, then the WAL threshold. The order matters: the WAL crosses 256 KB
        // inside the batch's own transaction, so with the byte threshold alone the kill lands on an
        // empty index whenever the commit has not happened yet (measured 3 of 60 rounds), and
        // "nothing survived" then says nothing about durability.
        let t0 = Instant::now();
        while committed(&marker) == 0 {
            assert!(t0.elapsed() < Duration::from_secs(60), "round {round}: child never committed a batch");
            std::thread::sleep(Duration::from_millis(5));
        }
        let t1 = Instant::now();
        while wal.metadata().map(|m| m.len()).unwrap_or(0) < 256 * 1024 {
            assert!(t1.elapsed() < Duration::from_secs(60), "round {round}: WAL never grew");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(round * 40)); // land at different checkpoint phases
        let before = committed(&marker);
        c.kill().unwrap();
        c.wait().unwrap();
        let mut ix = FtsIndex::open(&d.path().join("fts.sqlite")).unwrap();
        ix.integrity_check().unwrap();
        let n = ix.message_count().unwrap();
        assert!(n >= before, "round {round}: {before} rows were committed before the kill, {n} survived: a committed batch was lost");
        batch(&mut ix, n as usize, 10).unwrap();
    }
}
