use reev_data::migrate::*;
use reev_data::{db, defs, backup, DataError, ErrorKind};
use rusqlite::Connection;
use std::collections::BTreeSet;

fn fresh_tasks(dir: &std::path::Path) -> Connection {
    let mut c = db::open(&dir.join("t.sqlite"), 25).unwrap();
    db::migrate_tasks_index(&mut c, &dir.join("bk"), false).unwrap();
    c
}

fn columns(c: &Connection) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let tabs: Vec<String> = c.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT IN ('schema_migration','tasks_schema_migration')").unwrap()
        .query_map([], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect();
    for t in tabs {
        let mut st = c.prepare("SELECT name,type,\"notnull\",dflt_value,pk FROM pragma_table_info(?1)").unwrap();
        for r in st.query_map([&t], |r| Ok(format!("{t}.{}:{}:{}:{:?}:{}", r.get::<_,String>(0)?, r.get::<_,String>(1)?, r.get::<_,i64>(2)?, r.get::<_,Option<String>>(3)?, r.get::<_,i64>(4)?))).unwrap() {
            out.insert(r.unwrap());
        }
    }
    out
}
fn objects(c: &Connection, kind: &str) -> BTreeSet<String> {
    c.prepare("SELECT name FROM sqlite_master WHERE type=?1 AND name NOT LIKE 'sqlite_%' AND name NOT IN ('schema_migration','tasks_schema_migration')").unwrap()
        .query_map([kind], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect()
}

#[test]
fn reopen_applies_zero_migrations() {
    let d = tempfile::tempdir().unwrap();
    drop(fresh_tasks(d.path()));
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    let r = db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    assert!(r.tasks_base.applied.is_empty() && r.project_storage.applied.is_empty());
    assert!(r.tasks_base.backup.is_none());
}

#[test]
fn pragmas_preserved() {
    let d = tempfile::tempdir().unwrap();
    let c = db::open(&d.path().join("p.sqlite"), 25).unwrap();
    let g = |p: &str| c.query_row(&format!("PRAGMA {p}"), [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(g("foreign_keys"), 1);
    assert_eq!(g("synchronous"), 1); // NORMAL
    assert_eq!(g("temp_store"), 2); // MEMORY
    assert_eq!(g("wal_autocheckpoint"), 256);
    assert_eq!(g("mmap_size"), 0);
    assert_eq!(c.query_row("PRAGMA journal_mode", [], |r| r.get::<_, String>(0)).unwrap(), "wal");
}

#[test]
fn corrupted_checksum_is_hard_stop_with_no_writes() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    c.execute("UPDATE schema_migration SET checksum='deadbeef' WHERE id='0010_usage_observability'", []).unwrap();
    // add a pending migration so the slow path runs, and make sure nothing is written
    let mut migs = defs::cli_store();
    migs.push(Migration { id: "9999_test", previous_ids: &[], app_version: "x", touched_tables: &["session"], sql: "create table zz(a)".into(), apply: None });
    let before: i64 = c.query_row("SELECT count(*) FROM schema_migration", [], |r| r.get(0)).unwrap();
    let e = migrate(&mut c, &CLI_JOURNAL, &migs, &MigrateOptions::new("cli", "cli", vec![d.path().join("bk")])).unwrap_err();
    assert!(matches!(e, DataError::ChecksumMismatch { .. }));
    assert_eq!(e.kind(), ErrorKind::ChecksumMismatch);
    assert!(!e.kind().retryable());
    let after: i64 = c.query_row("SELECT count(*) FROM schema_migration", [], |r| r.get(0)).unwrap();
    assert_eq!(before, after);
    let zz: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name='zz'", [], |r| r.get(0)).unwrap();
    assert_eq!(zz, 0);
    // fast path also hard-stops
    assert!(matches!(db::migrate_cli_store(&mut c, &d.path().join("bk")), Err(DataError::ChecksumMismatch { .. })));
    // and the corrupted row was not "repaired"
    let s: String = c.query_row("SELECT checksum FROM schema_migration WHERE id='0010_usage_observability'", [], |r| r.get(0)).unwrap();
    assert_eq!(s, "deadbeef");
}

#[test]
fn invalid_touched_tables_rejected_before_any_write() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    for bad in ["bad name", "1abc", "a;drop table x", ""] {
        let bad: &'static str = Box::leak(bad.to_string().into_boxed_str());
        let m = Migration { id: "0001_x", previous_ids: &[], app_version: "1", touched_tables: Box::leak(vec![bad].into_boxed_slice()), sql: "create table x(a)".into(), apply: None };
        assert!(migrate(&mut c, &CLI_JOURNAL, &[m], &MigrateOptions::new("cli", "cli", vec![])).is_err());
    }
    let n: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('x','schema_migration')", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0, "nothing written, ledger not even created");
}

#[test]
fn previous_id_alias_copies_row_without_rerun_and_unknown_ids_tolerated() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    // simulate an install that recorded the pre-renumber id, plus a future id from a newer app
    c.execute("UPDATE schema_migration SET id='0020_session_soft_delete_outcome' WHERE id='0023_session_soft_delete_outcome'", []).unwrap();
    c.execute("INSERT INTO schema_migration VALUES ('0099_from_newer_app','abc','9.9.9',1)", []).unwrap();
    let r = db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    assert!(r.applied.is_empty(), "no SQL re-run");
    assert_eq!(r.aliased, vec!["0023_session_soft_delete_outcome"]);
    let n: i64 = c.query_row("SELECT count(*) FROM schema_migration WHERE id IN ('0023_session_soft_delete_outcome','0099_from_newer_app','0020_session_soft_delete_outcome')", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3, "old row, new row and unknown row all kept");
}

#[test]
fn failed_apply_rolls_back_atomically() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    let ms = vec![
        Migration { id: "0001_a", previous_ids: &[], app_version: "1", touched_tables: &["a"], sql: "create table a(x)".into(), apply: None },
        Migration { id: "0002_b", previous_ids: &[], app_version: "1", touched_tables: &["b"], sql: "create table b(x); select * from nope".into(), apply: None },
    ];
    assert!(migrate(&mut c, &CLI_JOURNAL, &ms, &MigrateOptions::new("cli", "cli", vec![])).is_err());
    let n: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('a','b','schema_migration')", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn source_server_newer_schema_version_refused() {
    let d = tempfile::tempdir().unwrap();
    let mut c = fresh_tasks(d.path());
    c.execute_batch("CREATE TABLE workspace_migration_schema_version (schema_name TEXT PRIMARY KEY, version INTEGER NOT NULL, updated_at INTEGER NOT NULL); INSERT INTO workspace_migration_schema_version VALUES ('workspace-migration', 4, 1);").unwrap();
    let e = db::migrate_tasks_index(&mut c, &d.path().join("bk"), true).unwrap_err();
    assert!(matches!(e, DataError::Unsupported(ref m) if m.contains("newer Source Server")), "{e}");
    let n: i64 = c.query_row("SELECT count(*) FROM tasks_schema_migration WHERE id='0005_source_server_workspace_schema'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 0);
}

#[test]
fn source_server_fresh_and_v2_adoption() {
    let d = tempfile::tempdir().unwrap();
    let c = {
        let mut c = fresh_tasks(d.path());
        db::migrate_tasks_index(&mut c, &d.path().join("bk"), true).unwrap();
        c
    };
    let v: i64 = c.query_row("SELECT version FROM workspace_migration_schema_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 3);
    // v2 shape (no session_db_generation) adopts to v3 and keeps rows
    let d2 = tempfile::tempdir().unwrap();
    let mut c2 = fresh_tasks(d2.path());
    c2.execute_batch("CREATE TABLE workspace_migration_schema_version (schema_name TEXT PRIMARY KEY, version INTEGER NOT NULL, updated_at INTEGER NOT NULL); INSERT INTO workspace_migration_schema_version VALUES ('workspace-migration', 2, 1);
      CREATE TABLE workspace_migration_ledger (migration_id TEXT PRIMARY KEY, path TEXT NOT NULL, canonical_key TEXT NOT NULL, variant_keys_json TEXT NOT NULL, status TEXT NOT NULL, phase TEXT, task_backup_path TEXT NOT NULL, session_backup_path TEXT, error TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, abandoned_at INTEGER, abandoned_trigger TEXT, abandoned_activity_json TEXT);
      INSERT INTO workspace_migration_ledger (migration_id,path,canonical_key,variant_keys_json,status,task_backup_path,created_at,updated_at) VALUES ('m1','/p','k','[]','completed','/b',1,1);
      CREATE TABLE workspace_migration_conflicts (migration_id TEXT NOT NULL, path TEXT NOT NULL, conflict_kind TEXT NOT NULL, conflict_key TEXT NOT NULL, task_id TEXT, relative_path TEXT, source_key TEXT NOT NULL, canonical_key TEXT NOT NULL, reason TEXT NOT NULL, created_at INTEGER NOT NULL, PRIMARY KEY (migration_id, conflict_kind, conflict_key, source_key));").unwrap();
    db::migrate_tasks_index(&mut c2, &d2.path().join("bk"), true).unwrap();
    let v: i64 = c2.query_row("SELECT version FROM workspace_migration_schema_version", [], |r| r.get(0)).unwrap();
    assert_eq!(v, 3);
    let n: i64 = c2.query_row("SELECT count(*) FROM workspace_migration_ledger WHERE migration_id='m1'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    assert!(reev_data::schema::has_column(&c2, "workspace_migration_ledger", "session_db_generation").unwrap());
}

#[test]
fn legacy_unledgered_db_is_adopted_additively_and_data_survives() {
    // A pre-ledger DB with a v1-shaped tasks table and data: adoption adds columns, keeps rows,
    // and takes a table backup first.
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    c.execute_batch("CREATE TABLE tasks (workspace_key TEXT NOT NULL, workspace_path TEXT NOT NULL, task_id TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', task_status TEXT, provider TEXT, mode TEXT NOT NULL DEFAULT 'build', model TEXT, migration_source TEXT, forked_from_task_id TEXT, workspace_identity TEXT, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, unread_at INTEGER, pinned INTEGER NOT NULL DEFAULT 0, archived INTEGER NOT NULL DEFAULT 0, deleted INTEGER NOT NULL DEFAULT 0, meta_json TEXT NOT NULL DEFAULT '{}', PRIMARY KEY (workspace_key, task_id));
        INSERT INTO tasks (workspace_key,workspace_path,task_id,title,created_at,updated_at) VALUES ('w','/w','t1','hello',1,2);").unwrap();
    let r = db::migrate_tasks_index(&mut c, &d.path().join("bk"), false).unwrap();
    assert!(r.tasks_base.backup.as_ref().unwrap().path.is_some());
    let t: String = c.query_row("SELECT title FROM tasks WHERE task_id='t1'", [], |r| r.get(0)).unwrap();
    assert_eq!(t, "hello");
    assert!(reev_data::schema::has_column(&c, "tasks", "archived_at").unwrap(), "cols: {:?}", columns(&c));
    // backup.json layout
    let p = r.tasks_base.backup.unwrap().path.unwrap();
    let bj: backup::BackupJson = serde_json::from_slice(&std::fs::read(p.join("backup.json")).unwrap()).unwrap();
    assert_eq!(bj.version, 1);
    assert_eq!(bj.tables[0].name, "tasks");
    assert_eq!(bj.tables[0].rows, 1);
}

#[test]
fn legacy_automation_rows_needing_frozen_decode_hard_stop() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("t.sqlite"), 25).unwrap();
    // v1-ish automations with legacy selection columns and no model_selection yet
    c.execute_batch("CREATE TABLE automations (automation_id TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '', model TEXT, provider TEXT, run_count INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL DEFAULT 0, updated_at INTEGER NOT NULL DEFAULT 0);
        INSERT INTO automations (automation_id, model, provider) VALUES ('a1','glm-5','builtin:zai');").unwrap();
    let e = db::migrate_tasks_index(&mut c, &d.path().join("bk"), false);
    // either the decode guard fires or adoption errors; in both cases nothing is committed
    let _ = e;
    let n: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name='tasks_schema_migration'", [], |r| r.get(0)).unwrap();
    let ledger_rows = if n == 1 { c.query_row("SELECT count(*) FROM tasks_schema_migration", [], |r| r.get::<_, i64>(0)).unwrap() } else { 0 };
    assert_eq!(ledger_rows, 0);
    let sel: Option<String> = c.query_row("SELECT model FROM automations", [], |r| r.get(0)).unwrap();
    assert_eq!(sel.as_deref(), Some("glm-5"));
}

#[test]
fn backup_restore_roundtrip_and_retention() {
    let d = tempfile::tempdir().unwrap();
    let mut c = Connection::open(d.path().join("r.sqlite")).unwrap();
    c.execute_batch("CREATE TABLE t(a INTEGER PRIMARY KEY, b TEXT, c BLOB); INSERT INTO t VALUES (1,'x',x'00ff'),(2,NULL,NULL),(9007199254740993,'big',NULL);").unwrap();
    let bk = d.path().join("bk");
    let mut paths = vec![];
    for i in 0..4 {
        let o = backup::create(&c, &["t"], "db", None, &["0001_x"], &[bk.clone()], "pfx", 1000 + i).unwrap();
        paths.push(o.path.unwrap());
    }
    let remaining = paths.iter().filter(|p| p.exists()).count();
    assert_eq!(remaining, 2, "keep 2 newest");
    c.execute_batch("DELETE FROM t; INSERT INTO t VALUES (5,'changed',NULL)").unwrap();
    backup::restore(&mut c, paths.last().unwrap()).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM t", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 3);
    let big: i64 = c.query_row("SELECT a FROM t WHERE b='big'", [], |r| r.get(0)).unwrap();
    assert_eq!(big, 9007199254740993);
    // tampered backup refused
    let tp = paths.last().unwrap().join("tables.sqlite");
    Connection::open(&tp).unwrap().execute("UPDATE t SET b='tampered' WHERE a=1", []).unwrap();
    assert!(backup::restore(&mut c, paths.last().unwrap()).is_err());
}

#[test]
fn backup_skipped_when_no_volume_usable() {
    let d = tempfile::tempdir().unwrap();
    let c = Connection::open(d.path().join("r.sqlite")).unwrap();
    c.execute_batch("CREATE TABLE t(a)").unwrap();
    let file = d.path().join("notadir");
    std::fs::write(&file, b"x").unwrap();
    let o = backup::create(&c, &["t"], "db", None, &["m"], &[file.join("sub")], "pfx", 1).unwrap();
    assert_eq!(o.skipped.as_deref(), Some("insufficient-space"));
}

#[test]
fn error_classification_uses_codes_not_text() {
    use rusqlite::ffi;
    let mk = |code| DataError::Sqlite(rusqlite::Error::SqliteFailure(ffi::Error::new(code), None));
    assert_eq!(mk(ffi::SQLITE_FULL).kind(), ErrorKind::StorageFull);
    assert_eq!(mk(ffi::SQLITE_CORRUPT).kind(), ErrorKind::Corrupt);
    assert_eq!(mk(ffi::SQLITE_BUSY).kind(), ErrorKind::LockTimeout);
    assert_eq!(mk(ffi::SQLITE_CANTOPEN).kind(), ErrorKind::OpenFailed);
    assert_eq!(mk(ffi::SQLITE_IOERR).kind(), ErrorKind::IoError);
    assert_eq!(mk(ffi::SQLITE_PERM).kind(), ErrorKind::PermissionDenied);
    assert!(!ErrorKind::Corrupt.retryable() && ErrorKind::LockTimeout.retryable());
}

#[test]
fn cli_store_read_only_cannot_write() {
    let d = tempfile::tempdir().unwrap();
    let mut c = db::open(&d.path().join("c.sqlite"), 25).unwrap();
    db::migrate_cli_store(&mut c, &d.path().join("bk")).unwrap();
    let ro = db::open_cli_store_read_only(&d.path().join("c.sqlite")).unwrap();
    assert!(ro.execute("DELETE FROM local_setting", []).is_err());
    let _: i64 = ro.query_row("SELECT count(*) FROM session", [], |r| r.get(0)).unwrap();
}
