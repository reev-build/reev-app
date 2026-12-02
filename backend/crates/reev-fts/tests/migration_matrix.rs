//! FTS schema upgrade matrix (every shipped version -> latest) and downgrade/tamper refusal.
use reev_data::rust_migrations::MigrationError;
use reev_fts::{FtsError, FtsIndex, MessageRec, SearchOptions};
use rusqlite::Connection;
use std::path::Path;

const LATEST: i64 = 3;

fn rec(i: usize) -> MessageRec {
    MessageRec { message_id: format!("m{i}"), session_id: format!("s{}", i % 7), seq: i as i64, role: "user".into(), ts: i as i64, text: format!("السَّلامُ عليكم رقم {i} hello") }
}

/// Builds a database exactly as build `v` left it, with data.
fn build_at(path: &Path, v: i64) {
    {
        let mut ix = FtsIndex::open(path).unwrap();
        ix.upsert_messages(&(0..500).map(rec).collect::<Vec<_>>()).unwrap();
    }
    let c = Connection::open(path).unwrap();
    if v < 3 {
        c.execute_batch("ALTER TABLE messages DROP COLUMN sum; DELETE FROM _reev_migrations WHERE version=3;").unwrap();
    }
    if v < 2 {
        c.execute_batch("DROP TABLE sync_state; DELETE FROM _reev_migrations WHERE version=2;").unwrap();
    }
    if v < 1 {
        panic!("v0 is an empty file; tested separately");
    }
    c.execute("UPDATE meta SET value='0' WHERE key='norm_version'", []).unwrap(); // older normalizer too
    let _: i64 = c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
}

fn ledger_max(path: &Path) -> i64 {
    Connection::open(path).unwrap().query_row("SELECT max(version) FROM _reev_migrations", [], |r| r.get(0)).unwrap()
}

#[test]
fn v0_empty_file_creates_latest() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    Connection::open(&p).unwrap().execute_batch("PRAGMA user_version=0;").unwrap();
    let ix = FtsIndex::open(&p).unwrap();
    ix.deep_check().unwrap();
    drop(ix);
    assert_eq!(ledger_max(&p), LATEST);
}

#[test]
fn every_older_version_upgrades_with_data_search_and_backup() {
    for v in 1..LATEST {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f.sqlite");
        build_at(&p, v);
        let ix = FtsIndex::open(&p).unwrap();
        assert!(ix.rebuilt_on_open(), "v{v}: normalizer change must rebuild the index");
        ix.deep_check().unwrap();
        assert_eq!(ix.message_count().unwrap(), 500, "v{v}");
        assert_eq!(ix.search("السلام", &SearchOptions { limit: 1000, ..Default::default() }).unwrap().len(), 500, "v{v}: search");
        drop(ix);
        assert_eq!(ledger_max(&p), LATEST);
        // the pre-migration backup is a healthy copy of the OLD schema with all rows
        let b = d.path().join(format!("fts-backups/pre-v{v}-to-v{LATEST}.sqlite"));
        let bc = Connection::open(&b).unwrap();
        let n: i64 = bc.query_row("SELECT count(*) FROM messages", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 500);
        assert_eq!(bc.query_row("SELECT max(version) FROM _reev_migrations", [], |r| r.get::<_, i64>(0)).unwrap(), v);
        // and it can itself be opened by the current build (restore path)
        std::fs::copy(&b, d.path().join("restored.sqlite")).unwrap();
        assert_eq!(FtsIndex::open(&d.path().join("restored.sqlite")).unwrap().message_count().unwrap(), 500);
    }
}

#[test]
fn reopening_latest_is_a_noop() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    {
        let mut ix = FtsIndex::open(&p).unwrap();
        ix.upsert_messages(&[rec(1)]).unwrap();
    }
    let ix = FtsIndex::open(&p).unwrap();
    assert!(!ix.rebuilt_on_open());
    drop(ix);
    assert!(!d.path().join("fts-backups").exists() || std::fs::read_dir(d.path().join("fts-backups")).unwrap().count() == 0);
}

#[test]
fn newer_schema_is_refused_without_touching_the_file() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    drop(FtsIndex::open(&p).unwrap());
    Connection::open(&p).unwrap().execute("INSERT INTO _reev_migrations(version,name,checksum) VALUES(4,'from_the_future','x')", []).unwrap();
    let _: i64 = Connection::open(&p).unwrap().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap();
    let before = std::fs::read(&p).unwrap();
    for r in [FtsIndex::open(&p).err(), FtsIndex::open_recovering(&p).err()] {
        match r {
            Some(FtsError::Migration(MigrationError::Newer { db: 4, code: 3 })) => {}
            other => panic!("expected Newer, got {other:?}"),
        }
    }
    assert_eq!(std::fs::read(&p).unwrap(), before, "file modified");
    assert!(!d.path().join("fts-backups").exists());
    assert!(std::fs::read_dir(d.path()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("corrupt")));
}

#[test]
fn edited_migration_history_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("f.sqlite");
    drop(FtsIndex::open(&p).unwrap());
    Connection::open(&p).unwrap().execute("UPDATE _reev_migrations SET checksum='deadbeef' WHERE version=1", []).unwrap();
    assert!(matches!(FtsIndex::open(&p).err(), Some(FtsError::Migration(MigrationError::Tampered { version: 1, .. }))));
    assert!(matches!(FtsIndex::open_recovering(&p).err(), Some(FtsError::Migration(MigrationError::Tampered { .. }))));
}
