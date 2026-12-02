//! Kill (SIGKILL) while a large migration transaction runs: the file must end up fully old or fully new.
use reev_data::rust_migrations::{Migration, Migrator};
use rusqlite::Connection;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const ROWS: i64 = 300_000;
static LIST: [Migration; 2] = [
    Migration { version: 1, name: "base", sql: "CREATE TABLE t(id INTEGER PRIMARY KEY, a TEXT NOT NULL);", step: None },
    Migration {
        version: 2,
        name: "heavy",
        sql: "ALTER TABLE t ADD COLUMN b TEXT;",
        step: Some(|tx| {
            tx.execute("UPDATE t SET b = a || '-v2'", [])?;
            Ok(())
        }),
    },
];

fn seed(path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(path.with_extension("sqlite-wal"));
    let _ = std::fs::remove_file(path.with_extension("sqlite-shm"));
    let mut c = Connection::open(path).unwrap();
    c.pragma_update(None, "journal_mode", "WAL").unwrap();
    Migrator::new(&LIST[..1]).apply(&mut c).unwrap();
    let tx = c.transaction().unwrap();
    tx.execute("INSERT INTO t(a) SELECT 'row' || value FROM generate_series(1, ?1)", [ROWS]).or_else(|_| {
        let mut st = tx.prepare("INSERT INTO t(a) VALUES(?1)")?;
        for i in 0..ROWS {
            st.execute([format!("row{i}")])?;
        }
        Ok::<_, rusqlite::Error>(0)
    }).unwrap();
    tx.commit().unwrap();
}

#[test]
fn child_entry() {
    let Ok(p) = std::env::var("REEV_CRASH_DB") else { return };
    let mut c = Connection::open(&p).unwrap();
    c.pragma_update(None, "journal_mode", "WAL").unwrap();
    c.pragma_update(None, "synchronous", "NORMAL").unwrap();
    println!("READY");
    Migrator::new(&LIST).apply(&mut c).unwrap();
}

#[test]
fn kill_during_migration_is_all_or_nothing_and_resumable() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("m.sqlite");
    for delay in [0u64, 1, 3, 6, 10, 20, 40, 80] {
        seed(&db);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["child_entry", "--exact", "--nocapture", "--test-threads=1"])
            .env("REEV_CRASH_DB", &db)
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

        let mut c = Connection::open(&db).unwrap();
        let ok: String = c.query_row("PRAGMA integrity_check", [], |r| r.get(0)).unwrap();
        assert_eq!(ok, "ok", "delay {delay}");
        let cur = Migrator::current(&c).unwrap();
        let n: i64 = c.query_row("SELECT count(*) FROM t", [], |r| r.get(0)).unwrap();
        assert_eq!(n, ROWS);
        if cur == 1 {
            // old schema untouched: no half-filled column
            assert!(c.prepare("SELECT b FROM t LIMIT 1").is_err(), "column b leaked from an uncommitted migration (delay {delay})");
        } else {
            let filled: i64 = c.query_row("SELECT count(*) FROM t WHERE b IS NOT NULL", [], |r| r.get(0)).unwrap();
            assert_eq!(filled, ROWS);
        }
        // the next start finishes the job
        Migrator::new(&LIST).apply(&mut c).unwrap();
        assert_eq!(Migrator::current(&c).unwrap(), 2);
        let filled: i64 = c.query_row("SELECT count(*) FROM t WHERE b IS NOT NULL", [], |r| r.get(0)).unwrap();
        assert_eq!(filled, ROWS);
    }
}

#[test]
fn retention_policy_keeps_newest_and_respects_caps() {
    use reev_data::retention::*;
    let d = tempfile::tempdir().unwrap();
    let now = std::time::SystemTime::now();
    for i in 0..6u64 {
        let p = d.path().join(format!("f{i}.sqlite"));
        std::fs::write(&p, vec![0u8; 1000]).unwrap();
        let t = now - Duration::from_secs((6 - i) * 86_400); // f5 newest
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(t).unwrap();
    }
    std::fs::write(d.path().join("keep.txt"), b"ignored").unwrap();
    // size cap 2500 bytes: oldest go until under, but never the newest 2
    let r = prune_dir(d.path(), &Policy { max_age: None, max_total_bytes: Some(2500), keep_min: 2, suffix: ".sqlite" }, now).unwrap();
    assert_eq!(r.removed.len(), 4);
    assert!(d.path().join("f5.sqlite").exists() && d.path().join("f4.sqlite").exists());
    assert!(d.path().join("keep.txt").exists());
    // keep_min wins over age
    let r = prune_dir(d.path(), &Policy { max_age: Some(Duration::from_secs(1)), max_total_bytes: None, keep_min: 2, suffix: ".sqlite" }, now).unwrap();
    assert!(r.removed.is_empty());
    assert!(prune_dir(&d.path().join("missing"), &Policy::LOGS, now).unwrap().removed.is_empty());
}
