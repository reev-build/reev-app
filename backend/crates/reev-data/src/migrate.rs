//! Port of `packages/shared/src/sqlite-migrations/runner.ts` (spec section 2.3).
//! Checksum = lowercase hex SHA-256 of UTF-8 bytes of `sql.trim()`.
use crate::backup::{self, BackupOutcome};
use crate::error::{is_busy, DataError, Result};
use rusqlite::{params, Connection, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// JS `String.prototype.trim` strips Unicode White_Space plus U+FEFF; Rust `trim` strips
/// White_Space. Handle the BOM explicitly so the identity matches.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// Checksum.
pub fn checksum(sql: &str) -> String {
    hex::encode(Sha256::digest(js_trim(sql).as_bytes()))
}

/// Rust data step run for a migration instead of its SQL.
pub type ApplyFn = fn(&Connection) -> Result<()>;

/// One ledger migration: SQL or a Rust step, with its checksum identity.
#[derive(Clone)]
pub struct Migration {
    /// Migration id, as recorded in the ledger.
    pub id: &'static str,
    /// Older ids this migration replaces. A ledger row under an old id is aliased, not re-run.
    pub previous_ids: &'static [&'static str],
    /// App version recorded with the ledger row.
    pub app_version: &'static str,
    /// Tables copied to the backup before this migration runs.
    pub touched_tables: &'static [&'static str],
    /// Identity text for the checksum; also the executed SQL when `apply` is `None`.
    pub sql: String,
    /// Rust step run instead of `sql`, if any.
    pub apply: Option<ApplyFn>,
}

impl Migration {
    /// Checksum.
    pub fn checksum(&self) -> String {
        checksum(&self.sql)
    }
}

/// Describes a ledger table and how to create it.
#[derive(Clone, Copy)]
pub struct Journal {
    /// Ledger table name.
    pub table: &'static str,
    /// DDL used when the ledger table does not exist yet (byte-copied from the baselines).
    pub create_sql: &'static str,
    /// Name of the column holding the apply time.
    pub time_column: &'static str,
    /// True when the ledger table has an `app_version` column.
    pub has_app_version: bool,
}

/// Ledger of the tasks index database (`tasks_schema_migration`).
pub const TASKS_JOURNAL: Journal = Journal {
    table: "tasks_schema_migration",
    create_sql: r#"CREATE TABLE IF NOT EXISTS "tasks_schema_migration" (id text primary key, checksum text not null,  "time_applied" integer not null)"#,
    time_column: "time_applied",
    has_app_version: false,
};
/// Ledger of the project-storage scope (`schema_migration`, column `applied_at`).
pub const PROJECT_JOURNAL: Journal = Journal {
    table: "schema_migration",
    create_sql: r#"CREATE TABLE IF NOT EXISTS "schema_migration" (id text primary key, checksum text not null, app_version text, "applied_at" integer not null)"#,
    time_column: "applied_at",
    has_app_version: true,
};
/// Ledger of the CLI-style `schema_migration` table (column `time_applied`).
pub const CLI_JOURNAL: Journal = Journal {
    table: "schema_migration",
    create_sql: r#"CREATE TABLE IF NOT EXISTS "schema_migration" (id text primary key, checksum text not null, app_version text, "time_applied" integer not null)"#,
    time_column: "time_applied",
    has_app_version: true,
};

/// Settings for one migration run.
pub struct MigrateOptions {
    /// Directories to try for the pre-migration backup, in order.
    pub backup_directories: Vec<PathBuf>,
    /// File name prefix of backup directories.
    pub backup_prefix: &'static str,
    /// Database name written into `backup.json`.
    pub database_name: &'static str,
    /// Total time to keep retrying SQLITE_BUSY on admission (tasks DB: 60 min).
    pub lock_wait: Duration,
    /// Sleep between SQLITE_BUSY retries.
    pub retry_interval: Duration,
    /// Clock in epoch milliseconds, injectable for tests.
    pub now_ms: fn() -> i64,
}

/// Now ms.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl MigrateOptions {
    /// New.
    pub fn new(database_name: &'static str, prefix: &'static str, dirs: Vec<PathBuf>) -> Self {
        Self {
            backup_directories: dirs,
            backup_prefix: prefix,
            database_name,
            lock_wait: Duration::from_secs(60 * 60),
            retry_interval: Duration::from_millis(100),
            now_ms,
        }
    }
}

/// What one migration run did.
#[derive(Debug, Default, Clone)]
pub struct MigrateReport {
    /// Ids applied in this run.
    pub applied: Vec<String>,
    /// ids whose ledger row was copied from an old id (renumbering), without re-running.
    pub aliased: Vec<String>,
    /// Outcome of the backup, if one was attempted.
    pub backup: Option<BackupOutcome>,
    /// True when pending work existed but no backup could be written; caller MUST warn the user.
    pub backup_skipped: bool,
}

fn valid_ident(s: &str) -> bool {
    let mut ch = s.chars();
    matches!(ch.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && ch.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Validate.
pub fn validate(migs: &[Migration]) -> Result<()> {
    for m in migs {
        if m.touched_tables.is_empty() {
            return Err(DataError::EmptyTouchedTables(m.id.into()));
        }
        for t in m.touched_tables {
            if !valid_ident(t) {
                return Err(DataError::InvalidTouchedTable((*t).into(), m.id.into()));
            }
        }
    }
    Ok(())
}

fn table_exists(conn: &Connection, name: &str) -> Result<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1", [name], |_| Ok(()))
        .map(|_| true)
        .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(false) } else { Err(e) })?)
}

fn ledger_checksum(conn: &Connection, j: &Journal, id: &str) -> Result<Option<String>> {
    let sql = format!("SELECT checksum FROM \"{}\" WHERE id=?1", j.table);
    match conn.query_row(&sql, [id], |r| r.get::<_, String>(0)) {
        Ok(c) => Ok(Some(c)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Fast path (`areTasksDatabaseMigrationsApplied`): every migration is in the ledger with
/// a matching checksum. A mismatch is a hard stop.
pub fn all_applied(conn: &Connection, j: &Journal, migs: &[Migration]) -> Result<bool> {
    if !table_exists(conn, j.table)? {
        return Ok(false);
    }
    for m in migs {
        match ledger_checksum(conn, j, m.id)? {
            None => return Ok(false),
            Some(c) if c != m.checksum() => {
                return Err(DataError::ChecksumMismatch { id: m.id.into(), ledger: c, expected: m.checksum() })
            }
            Some(_) => {}
        }
    }
    Ok(true)
}

/// Run `migs` against `conn` atomically. Unknown ledger ids are kept untouched.
pub fn migrate(
    conn: &mut Connection,
    j: &Journal,
    migs: &[Migration],
    opts: &MigrateOptions,
) -> Result<MigrateReport> {
    validate(migs)?;
    if all_applied(conn, j, migs)? {
        return Ok(MigrateReport::default());
    }
    let started = Instant::now();
    let tx = loop {
        match conn.transaction_with_behavior(TransactionBehavior::Immediate) {
            Ok(t) => break t,
            Err(e) if is_busy(&e) => {
                if started.elapsed() >= opts.lock_wait {
                    return Err(DataError::LockTimeout);
                }
                std::thread::sleep(opts.retry_interval);
            }
            Err(e) => return Err(e.into()),
        }
    };
    let mut report = MigrateReport::default();
    tx.execute_batch(j.create_sql)?;

    let mut pending: Vec<&Migration> = Vec::new();
    let mut alias_copies: Vec<(&Migration, String)> = Vec::new();
    for m in migs {
        let expected = m.checksum();
        let mut found = false;
        let mut found_under_old = None;
        let mut ids = vec![m.id];
        ids.extend(m.previous_ids.iter().copied());
        for (i, id) in ids.iter().enumerate() {
            if let Some(c) = ledger_checksum(&tx, j, id)? {
                if c != expected {
                    return Err(DataError::ChecksumMismatch { id: (*id).into(), ledger: c, expected });
                }
                if i == 0 {
                    found = true;
                } else if found_under_old.is_none() {
                    found_under_old = Some((*id).to_string());
                }
            }
        }
        if found {
            continue;
        }
        if let Some(old) = found_under_old {
            alias_copies.push((m, old));
        } else {
            pending.push(m);
        }
    }

    if !pending.is_empty() {
        let mut tables: Vec<&str> = Vec::new();
        for m in &pending {
            for t in m.touched_tables {
                if !tables.contains(t) {
                    tables.push(t);
                }
            }
        }
        let present: Vec<&str> =
            tables.iter().copied().filter(|t| table_exists(&tx, t).unwrap_or(false)).collect();
        if !present.is_empty() {
            let applied_ids: Vec<&str> = pending.iter().map(|m| m.id).collect();
            let outcome = backup::create(
                &tx,
                &present,
                opts.database_name,
                if j.table == "tasks_schema_migration" { Some(j.table) } else { None },
                &applied_ids,
                &opts.backup_directories,
                opts.backup_prefix,
                (opts.now_ms)(),
            )?;
            report.backup_skipped = outcome.skipped.is_some();
            report.backup = Some(outcome);
        }
    }

    for (m, old) in &alias_copies {
        let c = ledger_checksum(&tx, j, old)?.ok_or_else(|| {
            DataError::Sqlite(rusqlite::Error::QueryReturnedNoRows) // verified present above; gone = ledger changed mid-transaction
        })?;
        insert_row(&tx, j, m, &c, (opts.now_ms)())?;
        report.aliased.push(m.id.to_string());
    }
    for m in pending {
        match m.apply {
            Some(f) => f(&tx)?,
            None => tx.execute_batch(&m.sql)?,
        }
        insert_row(&tx, j, m, &m.checksum(), (opts.now_ms)())?;
        report.applied.push(m.id.to_string());
    }
    tx.commit()?;
    Ok(report)
}

fn insert_row(conn: &Connection, j: &Journal, m: &Migration, checksum: &str, now: i64) -> Result<()> {
    if j.has_app_version {
        let sql = format!(
            "INSERT INTO \"{}\" (id, checksum, app_version, \"{}\") VALUES (?1, ?2, ?3, ?4)",
            j.table, j.time_column
        );
        conn.execute(&sql, params![m.id, checksum, m.app_version, now])?;
    } else {
        let sql = format!("INSERT INTO \"{}\" (id, checksum, \"{}\") VALUES (?1, ?2, ?3)", j.table, j.time_column);
        conn.execute(&sql, params![m.id, checksum, now])?;
    }
    Ok(())
}
