//! The shared compaction policy: WAL checkpoint/truncate, VACUUM only when it pays, data intact after.
use reev_data::compact::{compact_database, CompactPolicy};
use reev_data::recall::{RecallLimits, RecallStore};
use rusqlite::Connection;

fn len(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

fn wal_len(p: &std::path::Path) -> u64 {
    let w = p.with_file_name(format!("{}-wal", p.file_name().unwrap().to_string_lossy()));
    std::fs::metadata(w).map(|m| m.len()).unwrap_or(0)
}

fn big_db(p: &std::path::Path, rows: usize) -> Connection {
    let c = Connection::open(p).unwrap();
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0; CREATE TABLE t(id INTEGER PRIMARY KEY, body TEXT NOT NULL);").unwrap();
    let chunk = "x".repeat(400);
    for i in 0..rows {
        c.execute("INSERT INTO t(body) VALUES(?1)", [format!("{chunk}{i}")]).unwrap();
    }
    c
}

#[test]
fn vacuum_reclaims_freed_pages_and_keeps_data() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("c.sqlite");
    let c = big_db(&p, 4000);
    c.execute("DELETE FROM t WHERE id % 10 != 0", []).unwrap(); // free 90% of the rows
    let rep = compact_database(&c, Some(&p), &CompactPolicy::default()).unwrap();
    assert!(rep.vacuumed, "90% free must vacuum: {rep:?}");
    assert!(rep.bytes_after < rep.bytes_before / 2, "{} -> {}", rep.bytes_before, rep.bytes_after);
    assert_eq!(len(&p), rep.bytes_after);
    let n: i64 = c.query_row("SELECT count(*) FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 400);
    // id 10 survives (multiple of 10) and holds chunk + "9" (insert i=9)
    let body: String = c.query_row("SELECT body FROM t WHERE id=10", [], |r| r.get(0)).unwrap();
    assert!(body.ends_with('9') && body.len() == 401);
}

#[test]
fn small_or_full_files_are_not_vacuumed() {
    let d = tempfile::tempdir().unwrap();
    // small file, mostly free: below vacuum_min_bytes
    let p1 = d.path().join("small.sqlite");
    let c1 = big_db(&p1, 100);
    c1.execute("DELETE FROM t WHERE id > 5", []).unwrap();
    let r1 = compact_database(&c1, Some(&p1), &CompactPolicy::default()).unwrap();
    assert!(!r1.vacuumed, "small file: {r1:?}");
    // big file, nothing free
    let p2 = d.path().join("full.sqlite");
    let c2 = big_db(&p2, 4000);
    let r2 = compact_database(&c2, Some(&p2), &CompactPolicy::default()).unwrap();
    assert!(!r2.vacuumed, "no free pages: {r2:?}");
}

#[test]
fn wal_is_checkpointed_and_truncated() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("w.sqlite");
    let c = big_db(&p, 2000);
    assert!(wal_len(&p) > 0, "writes must have gone through the WAL");
    let rep = compact_database(&c, Some(&p), &CompactPolicy::default()).unwrap();
    assert!(rep.wal_checkpointed > 0, "{rep:?}");
    assert_eq!(wal_len(&p), 0, "TRUNCATE resets the WAL");
    // PASSIVE keeps the file but still checkpoints
    let c2 = big_db(&d.path().join("w2.sqlite"), 10);
    let rep2 = compact_database(&c2, Some(&d.path().join("w2.sqlite")), &CompactPolicy { wal_truncate: false, ..Default::default() }).unwrap();
    assert!(rep2.wal_checkpointed > 0);
}

#[test]
fn recall_store_compact_smoke() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("recall.sqlite");
    let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
    for i in 0..500 {
        s.put("sess", &format!("tool-{i}"), &"نتيجة طويلة بعض الشيء".repeat(20)).unwrap();
    }
    let rep = s.compact(Some(&p), &CompactPolicy::default()).unwrap();
    let _ = rep; // autocheckpoint may already have moved the frames; the call itself is the contract
    assert_eq!(s.usage().unwrap().0, 500);
    // in-memory store: checkpoint is a no-op but the call works
    let mem = RecallStore::open_in_memory(RecallLimits::default()).unwrap();
    mem.compact(None, &CompactPolicy::default()).unwrap();
}
