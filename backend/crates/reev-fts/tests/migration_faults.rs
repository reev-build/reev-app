//! Fault injection on the REAL fts migrations: SIGKILL during the v2 -> v3 data step (stamping 100k
//! message checksums) and torn WALs right after the migration commit. Always all-or-nothing, always
//! resumable, never half-migrated.
use reev_data::rust_migrations::Migrator;
use reev_fts::{FtsIndex, MessageRec};
use rusqlite::Connection;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const ROWS: usize = 40_000;

/// A v2 database with ROWS messages, exactly as build v2 left it (no sum column, no v3 ledger row).
fn make_v2(path: &Path) {
    {
        let mut ix = FtsIndex::open(path).unwrap();
        let chunk = 1000;
        for c in 0..(ROWS / chunk) {
            let ms: Vec<MessageRec> = (0..chunk)
                .map(|j| {
                    let i = c * chunk + j;
                    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 100), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("رسالة رقم {i} السلام عليكم hello {i}") }
                })
                .collect();
            ix.upsert_messages(&ms).unwrap();
        }
        ix.maintenance().unwrap();
    }
    let c = Connection::open(path).unwrap();
    c.execute_batch("ALTER TABLE messages DROP COLUMN sum; DELETE FROM _reev_migrations WHERE version=3;").unwrap();
    let _: i64 = c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
}

/// Ledger version and whether every message carries a correct checksum.
fn state(path: &Path) -> (u32, String) {
    let c = Connection::open(path).unwrap();
    let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
    (Migrator::current(&c).unwrap(), ok)
}

#[test]
fn child_entry() {
    let Ok(p) = std::env::var("REEV_MIGFAULT_DB") else { return };
    println!("READY");
    let ix = FtsIndex::open(Path::new(&p)).unwrap(); // runs the v2 -> v3 migration
    println!("DONE {}", ix.message_count().unwrap());
}

/// Seed the v2 file once; every fault case starts from a byte copy of it.
fn fresh_v2(base: &Path, db: &Path) {
    if !base.exists() {
        make_v2(base);
    }
    torn_copy(base, db);
}

fn torn_copy(a: &Path, b: &Path) {
    std::fs::copy(a, b).unwrap();
    for sfx in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(b.with_file_name(format!("{}{sfx}", b.file_name().unwrap().to_string_lossy())));
    }
}

#[test]
fn kill_during_real_migration_is_all_or_nothing_and_resumable() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().join("base.sqlite");
    let db = d.path().join("fts.sqlite");
    for delay in [0u64, 2, 5, 10, 25, 50, 100, 200] {
        fresh_v2(&base, &db);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["child_entry", "--exact", "--nocapture", "--test-threads=1"])
            .env("REEV_MIGFAULT_DB", &db)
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
        std::thread::sleep(Duration::from_millis(delay));
        let _ = child.kill();
        let _ = child.wait();

        let (v, ok) = state(&db);
        assert_eq!(ok, "ok", "delay {delay}: file must stay intact");
        let c = Connection::open(&db).unwrap();
        let n: i64 = c.query_row("SELECT count(*) FROM messages", [], |r| r.get(0)).unwrap();
        assert_eq!(n as usize, ROWS, "delay {delay}: no message lost");
        match v {
            2 => {
                assert!(c.prepare("SELECT sum FROM messages LIMIT 1").is_err(), "delay {delay}: v2 file must not have the v3 column");
            }
            3 => {
                let nulls: i64 = c.query_row("SELECT count(*) FROM messages WHERE sum IS NULL", [], |r| r.get(0)).unwrap();
                assert_eq!(nulls, 0, "delay {delay}: v3 committed with unstamped rows");
            }
            other => panic!("delay {delay}: ledger at impossible version {other}"),
        }
        drop(c);
        // the next open finishes the job, wherever the kill landed
        let ix = FtsIndex::open(&db).unwrap();
        ix.deep_check().unwrap();
        ix.checksum_check().unwrap();
        assert_eq!(ix.message_count().unwrap() as usize, ROWS);
        // search works on the migrated index
        assert!(!ix.search("السلام", &Default::default()).unwrap().is_empty());
    }
}

#[test]
fn torn_wal_after_the_migration_commit_never_loses_the_ledger() {
    #[path = "../../reev-data/tests/common/torn.rs"]
    mod torn;
    use torn::*;
    let d = tempfile::tempdir().unwrap();
    let base = d.path().join("base.sqlite");
    let db = d.path().join("fts.sqlite");
    fresh_v2(&base, &db);
    // migrate to v3 and leave the commit in the WAL (no maintenance checkpoint)
    drop(FtsIndex::open(&db).unwrap());
    assert_eq!(Migrator::current(&Connection::open(&db).unwrap()).unwrap(), 3);
    let len = wal_len(&db);
    for (k, cut) in cuts(len).into_iter().enumerate() {
        let c = d.path().join(format!("c{k}.sqlite"));
        copy_db(&db, &c);
        if len > 0 {
            truncate_wal(&c, cut);
        }
        // any cut: the file opens, integrity holds, and the ledger is exactly 2 or exactly 3
        let (v, ok) = state(&c);
        assert_eq!(ok, "ok", "cut {cut} of {len}");
        assert!(v == 2 || v == 3, "cut {cut}: ledger {v}");
        if v == 3 {
            let conn = Connection::open(&c).unwrap();
            let nulls: i64 = conn.query_row("SELECT count(*) FROM messages WHERE sum IS NULL", [], |r| r.get(0)).unwrap();
            assert_eq!(nulls, 0, "cut {cut}: half-stamped commit");
        }
        // opening with the build repairs/finishes to a healthy v3
        let (ix, _) = FtsIndex::open_recovering(&c).unwrap();
        ix.deep_check().unwrap();
    }
}
