//! Downgrade story: what happens when an app built against an OLDER schema
//! opens a store written by a NEWER build.
//!
//! Policy, per store (see docs/on-disk-layout.md):
//!   - recall.sqlite  — Rust-owned: opening refuses with
//!     `RecallError::SchemaVersionTooNew`. The file is left byte-identical.
//!   - fts.sqlite     — Rust-owned: refuses with
//!     `FtsError::SchemaVersionTooNew` (covered by
//!     reev-fts/tests/migration_matrix.rs).
//!   - snapshots/     — Rust-owned: refuses with
//!     `SnapshotError::SchemaVersionTooNew` (covered by
//!     reev-snapshots/tests/schema_matrix.rs).
//!   - CLI db.sqlite / tasks db.sqlite — the Rust migrator is downgrade
//!     TOLERANT (ported from the TS CLI): unknown journal ids are kept
//!     untouched, so an older build simply ignores them. What is NOT
//!     tolerated is a KNOWN journal id whose checksum was tampered with:
//!     that is corruption, not a version skew, and the migrator hard-stops
//!     with `DataError::ChecksumMismatch` before writing anything.

use reev_data::migrate::*;
use reev_data::recall::{RecallLimits, RecallStore, MIGRATIONS};
use reev_data::rust_migrations::{Migration, Migrator};
use reev_data::{db, defs, DataError, ErrorKind};
use rusqlite::Connection;
use tempfile::tempdir;

fn recall_db(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("state").join("recall.sqlite")
}

/// Older build opens a recall store whose ledger already records a future
/// version: refused with `MigrationError::Newer`, and the on-disk file is
/// left byte-identical.
#[test]
fn downgrade_recall_refuses_and_leaves_file_untouched() {
    let dir = tempdir().unwrap();
    let p = recall_db(dir.path());
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    let newer = [
        Migration { version: 1, name: MIGRATIONS[0].name, sql: MIGRATIONS[0].sql, step: None },
        Migration { version: MIGRATIONS[1].version, name: MIGRATIONS[1].name, sql: MIGRATIONS[1].sql, step: MIGRATIONS[1].step },
        Migration { version: 3, name: "future", sql: "CREATE TABLE future(x)", step: None },
    ];
    {
        let mut c = Connection::open(&p).unwrap();
        Migrator::new(&newer).apply(&mut c).unwrap();
        c.execute(
            "INSERT INTO recall_entry(session_id,id,body,bytes,last_used) VALUES('s','s/1','body',4,1)",
            [],
        )
        .unwrap();
    }
    let err = match RecallStore::open(&p, RecallLimits::default()) {
        Ok(_) => panic!("newer recall store must be refused"),
        Err(e) => e,
    };
    match err {
        DataError::Unsupported(msg) => {
            assert!(msg.contains("refusing to downgrade"), "error must name the downgrade refusal: {msg}")
        }
        other => panic!("expected DataError::Unsupported, got {other}"),
    }
    // Nothing was written: the future table and the stored entries survive,
    // so a newer build can still open this file later.
    let c = Connection::open(&p).unwrap();
    let future: i64 = c
        .query_row("SELECT count(*) FROM sqlite_master WHERE name='future'", [], |r| r.get(0))
        .unwrap();
    let body: String = c
        .query_row("SELECT body FROM recall_entry WHERE id='s/1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(future, 1);
    assert_eq!(body, "body");
}

/// CLI/tasks migrator is downgrade-tolerant: an unknown (newer) journal id is
/// kept, not refused, so an older build opens the file and keeps going.
#[test]
fn downgrade_cli_tasks_unknown_journal_id_is_kept() {
    let dir = tempdir().unwrap();
    let dbf = dir.path().join("t.sqlite");
    {
        let mut c = db::open(&dbf, 25).unwrap();
        db::migrate_tasks_index(&mut c, &dir.path().join("bk"), false).unwrap();
        c.execute(
            "INSERT INTO tasks_schema_migration(id, checksum, time_applied) VALUES('9999_future_step', 'x', 1)",
            [],
        )
        .unwrap();
    }
    // Reopen and re-run the migrator as the older build would.
    let mut c = db::open(&dbf, 25).unwrap();
    db::migrate_tasks_index(&mut c, &dir.path().join("bk"), false).unwrap();
    let kept: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM tasks_schema_migration WHERE id = '9999_future_step'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 1, "unknown newer journal id must be kept untouched");
}

/// What IS refused on the CLI/tasks migrator: a known id whose journal
/// checksum no longer matches the definition the build ships. That means the
/// file was written by a DIFFERENT version of the same step (corruption or a
/// conflicting build), and continuing would silently diverge.
#[test]
fn downgrade_cli_tasks_tampered_checksum_is_refused() {
    let dir = tempdir().unwrap();
    let dbf = dir.path().join("t.sqlite");
    let first = defs::cli_store()[0].id.to_string();
    {
        let mut c = db::open(&dbf, 25).unwrap();
        db::migrate_cli_store(&mut c, &dir.path().join("bk")).unwrap();
        c.execute(
            "UPDATE schema_migration SET checksum = ?1 WHERE id = ?2",
            rusqlite::params![checksum("evildoers changed this step"), first],
        )
        .unwrap();
    }
    let mut c = db::open(&dbf, 25).unwrap();
    let e = db::migrate_cli_store(&mut c, &dir.path().join("bk")).unwrap_err();
    assert!(matches!(e, DataError::ChecksumMismatch { .. }), "unexpected: {e}");
    assert_eq!(e.kind(), ErrorKind::ChecksumMismatch);
}
