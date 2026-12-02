//! Kill-during-operation tests. A child process (this same test binary, re-executed) runs a workload and the
//! parent SIGKILLs it at different moments. After every kill the database must open, pass the deep check, and
//! show all-or-nothing results for transactional operations.
use reev_fts::durability::*;
use reev_fts::{ExportOptions, FtsIndex, ImportMode, MessageRec, SearchOptions};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

fn rec(i: usize) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 50), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("رسالة رقم {i} السَّلامُ عليكم hello world {i}") }
}

/// Runs `kind` in a child, waits for its "ready" line, sleeps `delay_ms`, kills it. Returns after it exited.
fn run_and_kill(kind: &str, dir: &Path, delay_ms: u64) {
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new(exe)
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
        if rd.read_line(&mut line).unwrap() == 0 {
            break; // child finished on its own (workload shorter than the delay)
        }
        if line.trim().ends_with("READY") {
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
    let dir = std::path::PathBuf::from(std::env::var("REEV_CRASH_DIR").unwrap());
    match kind.as_str() {
        "bulk" => {
            let mut ix = FtsIndex::open(&dir.join("fts.sqlite")).unwrap();
            println!("READY");
            let mut i = 100_000usize;
            loop {
                let batch: Vec<MessageRec> = (i..i + 200).map(rec).collect();
                ix.upsert_messages(&batch).unwrap();
                i += 200;
            }
        }
        "export" => {
            let ix = FtsIndex::open(&dir.join("fts.sqlite")).unwrap();
            println!("READY");
            loop {
                ix.export_to(&dir.join("out.reevfts"), &ExportOptions::default()).unwrap();
            }
        }
        "import" => {
            let mut ix = FtsIndex::open(&dir.join("target.sqlite")).unwrap();
            println!("READY");
            ix.import_from(&dir.join("in.reevfts"), ImportMode::Merge).unwrap();
        }
        "migrate_open" => {
            println!("READY");
            let _ = FtsIndex::open(&dir.join("old.sqlite")).unwrap();
        }
        _ => {}
    }
}

const DELAYS: [u64; 8] = [0, 2, 5, 11, 23, 47, 95, 180];

#[test]
fn kill_during_bulk_writes_never_corrupts() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    {
        let mut ix = FtsIndex::open(&path).unwrap();
        let base: Vec<MessageRec> = (0..2000).map(rec).collect();
        ix.upsert_messages(&base).unwrap();
    }
    let mut last = 2000;
    for delay in DELAYS {
        run_and_kill("bulk", d.path(), delay);
        let ix = FtsIndex::open(&path).unwrap();
        ix.deep_check().unwrap();
        let n = ix.message_count().unwrap();
        assert!(n >= last, "committed rows vanished: {n} < {last}");
        assert_eq!((n - 2000) % 200, 0, "a batch transaction was half applied: {n}");
        last = n;
        // search still agrees with the table
        let hits = ix.search("hello", &SearchOptions::default()).unwrap();
        assert!(!hits.is_empty());
    }
    assert!(last > 2000, "child never committed anything");
}

#[test]
fn kill_during_export_keeps_previous_file_valid() {
    let d = tempfile::tempdir().unwrap();
    {
        let mut ix = FtsIndex::open(&d.path().join("fts.sqlite")).unwrap();
        let base: Vec<MessageRec> = (0..40_000).map(rec).collect();
        ix.upsert_messages(&base).unwrap();
        ix.export_to(&d.path().join("out.reevfts"), &ExportOptions::default()).unwrap();
    }
    for delay in DELAYS {
        run_and_kill("export", d.path(), delay);
        // the published file is always a complete, checksummed export
        let mut probe = FtsIndex::open_in_memory().unwrap();
        let rep = probe.import_from(&d.path().join("out.reevfts"), ImportMode::Merge).unwrap();
        assert_eq!(rep.messages_upserted, 40_000, "delay {delay}");
    }
}

#[test]
fn kill_during_import_is_all_or_nothing() {
    let d = tempfile::tempdir().unwrap();
    {
        let mut src = FtsIndex::open(&d.path().join("src.sqlite")).unwrap();
        let base: Vec<MessageRec> = (0..30_000).map(rec).collect();
        src.upsert_messages(&base).unwrap();
        src.export_to(&d.path().join("in.reevfts"), &ExportOptions::default()).unwrap();
    }
    for delay in DELAYS {
        let _ = std::fs::remove_file(d.path().join("target.sqlite"));
        run_and_kill("import", d.path(), delay);
        let ix = FtsIndex::open(&d.path().join("target.sqlite")).unwrap();
        ix.deep_check().unwrap();
        let n = ix.message_count().unwrap();
        assert!(n == 0 || n == 30_000, "partial import visible: {n} (delay {delay})");
    }
}

#[test]
fn kill_during_migration_leaves_old_or_new_schema() {
    let d = tempfile::tempdir().unwrap();
    let old = d.path().join("old.sqlite");
    for delay in DELAYS {
        let _ = std::fs::remove_file(&old);
        let _ = std::fs::remove_file(d.path().join("old.sqlite-wal"));
        let _ = std::fs::remove_file(d.path().join("old.sqlite-shm"));
        make_v1(&old, 20_000);
        run_and_kill("migrate_open", d.path(), delay);
        let (ix, rec) = FtsIndex::open_recovering(&old).unwrap();
        assert_eq!(rec.action, RecoveryAction::None, "delay {delay}: {rec:?}");
        ix.deep_check().unwrap();
        assert_eq!(ix.message_count().unwrap(), 20_000);
    }
}

/// A database as an older build left it: migration 1 only, plus data.
fn make_v1(path: &Path, n: usize) {
    {
        let mut ix = FtsIndex::open(path).unwrap();
        let base: Vec<MessageRec> = (0..n).map(rec).collect();
        ix.upsert_messages(&base).unwrap();
    }
    let db = rusqlite::Connection::open(path).unwrap();
    db.execute_batch("DROP TABLE sync_state; DELETE FROM _reev_migrations WHERE version=2; UPDATE meta SET value='0' WHERE key='norm_version';").unwrap();
    let _: i64 = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
}

#[test]
fn corrupt_file_is_replaced_by_latest_good_backup() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    let backups = d.path().join("fts-backups");
    {
        let mut ix = FtsIndex::open(&path).unwrap();
        let base: Vec<MessageRec> = (0..1000).map(rec).collect();
        ix.upsert_messages(&base).unwrap();
        ix.backup_rotating(&backups).unwrap();
        let more: Vec<MessageRec> = (1000..1100).map(rec).collect();
        ix.upsert_messages(&more).unwrap();
        ix.maintenance().unwrap();
    }
    // smash the middle of the file
    let mut bytes = std::fs::read(&path).unwrap();
    let mid = bytes.len() / 2;
    for b in &mut bytes[mid..mid + 8192] {
        *b = 0xA5;
    }
    std::fs::write(&path, &bytes).unwrap();
    let (ix, r) = FtsIndex::open_recovering(&path).unwrap();
    assert!(matches!(r.action, RecoveryAction::RestoredBackup(_)), "{r:?}");
    assert!(r.needs_resync());
    assert!(r.damaged_moved_to.as_ref().unwrap().exists());
    ix.deep_check().unwrap();
    assert_eq!(ix.message_count().unwrap(), 1000);
}

#[test]
fn garbage_file_without_backup_is_recreated_empty() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    std::fs::write(&path, vec![0x42u8; 50_000]).unwrap();
    let (ix, r) = FtsIndex::open_recovering(&path).unwrap();
    assert_eq!(r.action, RecoveryAction::Recreated);
    assert_eq!(ix.message_count().unwrap(), 0);
    ix.deep_check().unwrap();
}

#[test]
fn bad_backups_are_skipped_and_healthy_db_is_untouched() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    let backups = d.path().join("fts-backups");
    {
        let mut ix = FtsIndex::open(&path).unwrap();
        ix.upsert_messages(&(0..50).map(rec).collect::<Vec<_>>()).unwrap();
        ix.backup_rotating(&backups).unwrap();
    }
    // healthy: nothing happens
    let (_, r) = FtsIndex::open_recovering(&path).unwrap();
    assert_eq!(r.action, RecoveryAction::None);
    // a newer but broken backup must not be chosen over the good older one
    std::thread::sleep(Duration::from_millis(1100));
    std::fs::write(backups.join("auto-999999999999.sqlite"), b"not a database at all").unwrap();
    std::fs::write(&path, vec![0u8; 20_000]).unwrap();
    let (ix, r) = FtsIndex::open_recovering(&path).unwrap();
    assert!(matches!(r.action, RecoveryAction::RestoredBackup(_)));
    assert_eq!(ix.message_count().unwrap(), 50);
}

#[test]
fn backup_rotation_keeps_newest_three_and_wal_truncates() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("fts.sqlite");
    let mut ix = FtsIndex::open(&path).unwrap();
    ix.upsert_messages(&(0..5000).map(rec).collect::<Vec<_>>()).unwrap();
    for _ in 0..5 {
        ix.backup_rotating(&d.path().join("b")).unwrap();
    }
    assert_eq!(std::fs::read_dir(d.path().join("b")).unwrap().count(), KEEP_BACKUPS);
    ix.maintenance().unwrap();
    let wal = d.path().join("fts.sqlite-wal");
    assert!(!wal.exists() || wal.metadata().unwrap().len() == 0);
}
