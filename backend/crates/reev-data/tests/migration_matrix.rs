//! Generic Migrator matrix: every start version v0..vN reaches latest with the same final data, a newer
//! database is refused untouched, and a changed or reordered list is refused.
use reev_data::rust_migrations::{Migration, MigrationError, Migrator};
use rusqlite::Connection;

fn m(version: u32, name: &'static str, sql: &'static str, step: Option<fn(&rusqlite::Transaction) -> rusqlite::Result<()>>) -> Migration {
    Migration { version, name, sql, step }
}
fn list() -> Vec<Migration> {
    vec![
        m(1, "base", "CREATE TABLE t(id INTEGER PRIMARY KEY, name TEXT NOT NULL);", None),
        m(2, "add_slug", "ALTER TABLE t ADD COLUMN slug TEXT;", Some(|tx| tx.execute("UPDATE t SET slug = lower(name)", []).map(|_| ()))),
        m(3, "index_slug", "CREATE INDEX t_slug ON t(slug);", None),
        m(4, "split_table", "CREATE TABLE u(id INTEGER PRIMARY KEY, t_id INTEGER NOT NULL REFERENCES t(id)); INSERT INTO u(t_id) SELECT id FROM t;", None),
    ]
}

fn seed_rows(c: &Connection) {
    for n in ["Alpha", "Beta", "Gamma"] {
        c.execute("INSERT INTO t(name) VALUES (?1)", [n]).unwrap();
    }
}

#[test]
fn every_start_version_reaches_latest_with_identical_data() {
    let l = list();
    for start in 0..=l.len() {
        let mut c = Connection::open_in_memory().unwrap();
        if start > 0 {
            Migrator::new(&l[..start]).apply(&mut c).unwrap();
            seed_rows(&c);
        }
        let rep = Migrator::new(&l).apply(&mut c).unwrap();
        assert_eq!(rep.from as usize, start);
        assert_eq!(rep.to as usize, l.len());
        assert_eq!(rep.applied, ((start as u32 + 1)..=l.len() as u32).collect::<Vec<_>>());
        assert_eq!(Migrator::current(&c).unwrap() as usize, l.len());
        if start >= 1 {
            // data survived and the data step ran for rows that existed before v2
            let slugs: Vec<Option<String>> = c.prepare("SELECT slug FROM t ORDER BY id").unwrap().query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
            if start < 2 {
                assert_eq!(slugs, vec![Some("alpha".into()), Some("beta".into()), Some("gamma".into())], "start {start}");
            }
            let n: i64 = c.query_row("SELECT count(*) FROM u", [], |r| r.get(0)).unwrap();
            assert_eq!(n, if start < 4 { 3 } else { 0 }, "start {start}"); // v4 copies rows that exist when it runs
        }
        // second apply does nothing
        assert!(Migrator::new(&l).apply(&mut c).unwrap().applied.is_empty());
    }
}

#[test]
fn newer_database_is_refused_and_nothing_changes() {
    let l = list();
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&l).apply(&mut c).unwrap();
    c.execute("INSERT INTO _reev_migrations(version,name,checksum) VALUES(5,'future','x')", []).unwrap();
    let err = Migrator::new(&l).apply(&mut c).unwrap_err();
    assert!(matches!(err, MigrationError::Newer { db: 5, code: 4 }), "{err:?}");
    assert_eq!(Migrator::current(&c).unwrap(), 5);
    // an older build (shorter list) is also refused against a v4 database
    let mut c2 = Connection::open_in_memory().unwrap();
    Migrator::new(&l).apply(&mut c2).unwrap();
    assert!(matches!(Migrator::new(&l[..2]).apply(&mut c2).unwrap_err(), MigrationError::Newer { db: 4, code: 2 }));
}

#[test]
fn failed_step_rolls_back_only_that_migration() {
    let mut l = list();
    l.push(m(5, "boom", "CREATE TABLE z(id INTEGER);", Some(|_| Err(rusqlite::Error::InvalidQuery))));
    let mut c = Connection::open_in_memory().unwrap();
    let err = Migrator::new(&l).apply(&mut c).unwrap_err();
    assert!(matches!(err, MigrationError::Failed { version: 5, .. }), "{err:?}");
    assert_eq!(Migrator::current(&c).unwrap(), 4);
    assert!(c.prepare("SELECT 1 FROM z").is_err(), "table from the failed migration leaked");
}

#[test]
fn edited_or_reordered_history_is_refused() {
    let l = list();
    let mut c = Connection::open_in_memory().unwrap();
    Migrator::new(&l[..2]).apply(&mut c).unwrap();
    let mut edited = list();
    edited[1] = m(2, "add_slug", "ALTER TABLE t ADD COLUMN slug TEXT; -- edited", edited[1].step);
    assert!(matches!(Migrator::new(&edited).apply(&mut c).unwrap_err(), MigrationError::Tampered { version: 2, .. }));
    let mut renamed = list();
    renamed[0] = m(1, "other", renamed[0].sql, None);
    assert!(matches!(Migrator::new(&renamed).apply(&mut c).unwrap_err(), MigrationError::Tampered { version: 1, .. }));
    let mut gap = list();
    gap.remove(1);
    assert!(matches!(Migrator::new(&gap).apply(&mut c).unwrap_err(), MigrationError::BadList(_)));
}
