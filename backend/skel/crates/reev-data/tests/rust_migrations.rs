use reev_data::rust_migrations::*;
use rusqlite::Connection;

const M1: Migration = Migration { version: 1, name: "init", sql: "CREATE TABLE a(id INTEGER PRIMARY KEY, v TEXT);", step: None };
const M2: Migration = Migration { version: 2, name: "add_col", sql: "ALTER TABLE a ADD COLUMN w INTEGER DEFAULT 0;", step: None };
fn seed(tx: &rusqlite::Transaction) -> rusqlite::Result<()> {
    tx.execute("INSERT INTO a(v,w) VALUES ('seeded',7)", [])?;
    Ok(())
}

#[test]
fn applies_in_order_and_is_idempotent() {
    let mut c = Connection::open_in_memory().unwrap();
    let list = [M1, M2];
    let m = Migrator::new(&list);
    assert_eq!(Migrator::current(&c).unwrap(), 0);
    assert_eq!(m.pending(&c).unwrap(), vec![1, 2]);
    let r = m.apply(&mut c).unwrap();
    assert_eq!((r.from, r.to, r.applied.clone()), (0, 2, vec![1, 2]));
    let r = m.apply(&mut c).unwrap();
    assert_eq!((r.from, r.to, r.applied.len()), (2, 2, 0));
    c.execute("INSERT INTO a(v,w) VALUES ('x',1)", []).unwrap();
}

#[test]
fn incremental_upgrade_only_runs_new_steps() {
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&[M1]).apply(&mut c).unwrap();
    let list = [M1, M2];
    let r = Migrator::new(&list).apply(&mut c).unwrap();
    assert_eq!((r.from, r.applied), (1, vec![2]));
}

#[test]
fn failed_step_rolls_back_and_leaves_version() {
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&[M1]).apply(&mut c).unwrap();
    let bad = Migration { version: 2, name: "bad", sql: "ALTER TABLE a ADD COLUMN z INTEGER; SELECT * FROM nope;", step: None };
    let list = [M1, bad];
    let e = Migrator::new(&list).apply(&mut c).unwrap_err();
    assert!(matches!(e, MigrationError::Failed { version: 2, .. }), "{e}");
    assert_eq!(Migrator::current(&c).unwrap(), 1);
    // the ALTER inside the failed transaction was rolled back
    assert!(c.prepare("SELECT z FROM a").is_err());
}

#[test]
fn rust_step_runs_in_same_transaction() {
    let mut c = Connection::open_in_memory().unwrap();
    let ok = Migration { version: 2, name: "seed", sql: "ALTER TABLE a ADD COLUMN w INTEGER DEFAULT 0;", step: Some(seed) };
    Migrator::new(&[M1, ok]).apply(&mut c).unwrap();
    let w: i64 = c.query_row("SELECT w FROM a WHERE v='seeded'", [], |r| r.get(0)).unwrap();
    assert_eq!(w, 7);
    fn boom(_: &rusqlite::Transaction) -> rusqlite::Result<()> { Err(rusqlite::Error::InvalidQuery) }
    let mut c2 = Connection::open_in_memory().unwrap();
    let bad = Migration { version: 1, name: "boom", sql: "CREATE TABLE q(x);", step: Some(boom) };
    assert!(Migrator::new(&[bad]).apply(&mut c2).is_err());
    assert!(c2.prepare("SELECT x FROM q").is_err());
}

#[test]
fn modified_shipped_migration_is_rejected() {
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&[M1]).apply(&mut c).unwrap();
    let edited = Migration { version: 1, name: "init", sql: "CREATE TABLE a(id INTEGER PRIMARY KEY, v TEXT, extra TEXT);", step: None };
    let list = [edited, M2];
    let e = Migrator::new(&list).apply(&mut c).unwrap_err();
    assert!(matches!(e, MigrationError::Tampered { version: 1, .. }), "{e}");
    assert_eq!(Migrator::current(&c).unwrap(), 1);
}

#[test]
fn newer_database_is_refused() {
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&[M1, M2]).apply(&mut c).unwrap();
    let e = Migrator::new(&[M1]).apply(&mut c).unwrap_err();
    assert!(matches!(e, MigrationError::Newer { db: 2, code: 1 }), "{e}");
}

#[test]
fn invalid_lists_are_rejected() {
    let mut c = Connection::open_in_memory().unwrap();
    let gap = Migration { version: 3, name: "gap", sql: "", step: None };
    assert!(matches!(Migrator::new(&[M1, gap]).apply(&mut c), Err(MigrationError::BadList(_))));
    let dup = Migration { version: 1, name: "dup", sql: "", step: None };
    assert!(matches!(Migrator::new(&[M1, dup]).apply(&mut c), Err(MigrationError::BadList(_))));
}

#[test]
fn pre_migration_backup_is_written_for_existing_databases_only() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("x.sqlite");
    let mut c = Connection::open(&db).unwrap();
    let bk = dir.path().join("bk");
    let r = Migrator::new(&[M1]).backup_to(&bk).apply(&mut c).unwrap();
    assert!(r.backup.is_none(), "fresh file needs no backup");
    c.execute("INSERT INTO a(v) VALUES ('keep')", []).unwrap();
    let list = [M1, M2];
    let r = Migrator::new(&list).backup_to(&bk).apply(&mut c).unwrap();
    let b = r.backup.unwrap();
    assert_eq!(b.file_name().unwrap(), "pre-v1-to-v2.sqlite");
    let old = Connection::open(&b).unwrap();
    assert_eq!(Migrator::current(&old).unwrap(), 1);
    let n: i64 = old.query_row("SELECT count(*) FROM a", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}
