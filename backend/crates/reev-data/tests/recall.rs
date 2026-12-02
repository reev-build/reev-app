use reev_data::recall::{RecallLimits, RecallStore, MIGRATIONS};
use reev_data::rust_migrations::{Migration, MigrationError, Migrator};
use rusqlite::Connection;

fn lim(n: usize, b: u64) -> RecallLimits {
    RecallLimits { max_entries: n, max_bytes: b }
}

#[test]
fn survives_restart() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
        s.put("s1", "s1/c0", "مرحبا بالعالم").unwrap();
    }
    let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
    assert_eq!(s.get("s1", "s1/c0").unwrap().as_deref(), Some("مرحبا بالعالم"));
    assert_eq!(s.get_by_id("s1/c0").unwrap().as_deref(), Some("مرحبا بالعالم"));
    assert_eq!(s.get("s2", "s1/c0").unwrap(), None);
}

#[test]
fn put_replaces_and_tracks_bytes() {
    let s = RecallStore::open_in_memory(lim(10, 1000)).unwrap();
    s.put("s", "a", "12345").unwrap();
    s.put("s", "a", "123").unwrap();
    assert_eq!(s.usage().unwrap(), (1, 3));
    assert_eq!(s.get("s", "a").unwrap().as_deref(), Some("123"));
}

#[test]
fn evicts_least_recently_used_by_count_and_read_counts_as_use() {
    let s = RecallStore::open_in_memory(lim(3, 1 << 20)).unwrap();
    for k in ["a", "b", "c"] {
        s.put("s", k, "x").unwrap();
    }
    assert!(s.get("s", "a").unwrap().is_some()); // a is now newest, b oldest
    let o = s.put("s", "d", "x").unwrap();
    assert_eq!((o.stored, o.evicted), (true, 1));
    assert_eq!(s.get("s", "b").unwrap(), None);
    for k in ["a", "c", "d"] {
        assert!(s.get("s", k).unwrap().is_some(), "{k}");
    }
}

#[test]
fn evicts_by_bytes_and_rejects_oversize() {
    let s = RecallStore::open_in_memory(lim(100, 10)).unwrap();
    s.put("s", "a", "123456").unwrap();
    let o = s.put("s", "b", "123456").unwrap();
    assert_eq!(o.evicted, 1);
    assert_eq!(s.usage().unwrap(), (1, 6));
    assert!(s.get("s", "b").unwrap().is_some());
    let big = s.put("s", "c", "01234567890").unwrap();
    assert!(!big.stored);
    assert_eq!(s.usage().unwrap(), (1, 6)); // nothing evicted for a rejected write
}

#[test]
fn bounds_hold_after_reopen_with_smaller_limits() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let s = RecallStore::open(&p, lim(10, 1 << 20)).unwrap();
        for i in 0..6 {
            s.put("s", &format!("k{i}"), "x").unwrap();
        }
    }
    let s = RecallStore::open(&p, lim(2, 1 << 20)).unwrap();
    s.put("s", "new", "x").unwrap(); // next write enforces the new bound
    assert_eq!(s.usage().unwrap().0, 2);
    assert!(s.get("s", "new").unwrap().is_some());
    assert!(s.get("s", "k5").unwrap().is_some());
}

#[test]
fn delete_session_removes_only_that_session() {
    let s = RecallStore::open_in_memory(RecallLimits::default()).unwrap();
    s.put("a", "a/1", "x").unwrap();
    s.put("a", "a/2", "x").unwrap();
    s.put("b", "b/1", "x").unwrap();
    assert_eq!(s.delete_session("a").unwrap(), 2);
    assert_eq!(s.usage().unwrap().0, 1);
}

#[test]
fn lookup_closure_matches_engine_shape() {
    let s = std::sync::Arc::new(RecallStore::open_in_memory(RecallLimits::default()).unwrap());
    s.put("s", "s/c0#a1", "orig").unwrap();
    let f = s.lookup();
    assert_eq!(f("s/c0#a1").as_deref(), Some("orig"));
    assert_eq!(f("nope"), None);
}

// ---- migration + retention matrix ----

#[test]
fn v1_database_upgrades_and_keeps_rows() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let mut c = Connection::open(&p).unwrap();
        let v1 = [Migration { version: 1, name: MIGRATIONS[0].name, sql: MIGRATIONS[0].sql, step: None }];
        Migrator::new(&v1).apply(&mut c).unwrap();
        c.execute("INSERT INTO recall_entry(session_id,id,body,bytes,last_used) VALUES('s','s/1','body',4,1)", []).unwrap();
    }
    let s = RecallStore::open(&p, RecallLimits::default()).unwrap(); // re-open is a no-op migration
    assert_eq!(s.get("s", "s/1").unwrap().as_deref(), Some("body"));
}

#[test]
fn newer_database_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    let v2 = [
        Migration { version: 1, name: MIGRATIONS[0].name, sql: MIGRATIONS[0].sql, step: None },
        Migration { version: MIGRATIONS[1].version, name: MIGRATIONS[1].name, sql: MIGRATIONS[1].sql, step: MIGRATIONS[1].step },
        Migration { version: 3, name: "future", sql: "CREATE TABLE future(x)", step: None },
    ];
    {
        let mut c = Connection::open(&p).unwrap();
        Migrator::new(&v2).apply(&mut c).unwrap();
    }
    assert!(RecallStore::open(&p, RecallLimits::default()).is_err());
    // the file is untouched: the future table is still there
    let c = Connection::open(&p).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name='future'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

#[test]
fn edited_v1_is_rejected() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let mut c = Connection::open(&p).unwrap();
        let edited = [Migration { version: 1, name: "recall-init", sql: "CREATE TABLE recall_entry(session_id,id,body,bytes,last_used)", step: None }];
        Migrator::new(&edited).apply(&mut c).unwrap();
    }
    let mut c = Connection::open(&p).unwrap();
    let e = Migrator::new(&MIGRATIONS).apply(&mut c).unwrap_err();
    assert!(matches!(e, MigrationError::Tampered { .. }));
    assert!(RecallStore::open(&p, RecallLimits::default()).is_err());
}

#[test]
fn many_writes_stay_within_bounds() {
    let s = RecallStore::open_in_memory(lim(50, 400)).unwrap();
    for i in 0..500 {
        s.put(&format!("s{}", i % 7), &format!("id{i}"), &"x".repeat(1 + i % 20)).unwrap();
        let (n, b) = s.usage().unwrap();
        assert!(n <= 50 && b <= 400, "i={i} n={n} b={b}");
    }
}

#[test]
fn v1_rows_get_checksums_during_upgrade_and_damage_is_then_detected() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let mut c = Connection::open(&p).unwrap();
        let v1 = [Migration { version: 1, name: MIGRATIONS[0].name, sql: MIGRATIONS[0].sql, step: None }];
        Migrator::new(&v1).apply(&mut c).unwrap();
        c.execute("INSERT INTO recall_entry(session_id,id,body,bytes,last_used) VALUES('s','s/1','نص أصلي',14,1)", []).unwrap();
    }
    {
        let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
        assert_eq!(s.get("s", "s/1").unwrap().as_deref(), Some("نص أصلي"));
    }
    let c = Connection::open(&p).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM recall_entry WHERE sum IS NOT NULL", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    // alter the body behind the store's back: it must read as absent, and the bad row is dropped
    c.execute("UPDATE recall_entry SET body='نص مغير'", []).unwrap();
    drop(c);
    let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
    assert_eq!(s.get("s", "s/1").unwrap(), None);
    assert_eq!(s.usage().unwrap().0, 0);
}

#[test]
fn invalid_utf8_body_reads_as_absent() {
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("r.sqlite");
    {
        let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
        s.put("s", "s/1", "hello").unwrap();
    }
    let c = Connection::open(&p).unwrap();
    c.execute("UPDATE recall_entry SET body=CAST(x'ff66' AS TEXT)", []).unwrap();
    drop(c);
    let s = RecallStore::open(&p, RecallLimits::default()).unwrap();
    assert_eq!(s.get("s", "s/1").unwrap(), None);
}
