//! Generic, ordered, checksummed migrations for Rust-owned SQLite files (search index, snapshots
//! metadata, exports). Not used for the CLI db.sqlite or the frozen tasks-index ledger: those
//! keep `migrate.rs`.
//!
//! Rules: versions are 1..n with no gaps; each step runs in one transaction together with its
//! ledger row; an applied step whose checksum changed is an error (never silently re-run); a
//! database newer than the code is refused (no downgrade); an optional pre-migration backup file
//! is written before the first pending step.
use rusqlite::{Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::path::Path;
use thiserror::Error;

pub type StepFn = fn(&rusqlite::Transaction) -> rusqlite::Result<()>;

pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
    /// Optional Rust data step, run after `sql` inside the same transaction. Its identity is part
    /// of the checksum through `name`, so bump the version instead of editing a shipped step.
    pub step: Option<StepFn>,
}

impl Migration {
    pub fn checksum(&self) -> String {
        let mut h = Sha256::new();
        h.update(self.version.to_be_bytes());
        h.update(self.name.as_bytes());
        h.update([0]);
        h.update(self.sql.as_bytes());
        h.update([self.step.is_some() as u8]);
        hex::encode(h.finalize())
    }
}

#[derive(Debug, Error)]
pub enum MigrationError {
    #[error("migration list is invalid: {0}")]
    BadList(String),
    #[error("database is at version {db} but this build only knows {code}: refusing to downgrade")]
    Newer { db: u32, code: u32 },
    #[error("applied migration {version} ({name}) was modified: ledger {ledger}, code {code}")]
    Tampered { version: u32, name: String, ledger: String, code: String },
    #[error("migration {version} ({name}) failed: {source}")]
    Failed { version: u32, name: String, source: rusqlite::Error },
    #[error("backup before migration failed: {0}")]
    Backup(String),
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct MigrationReport {
    pub from: u32,
    pub to: u32,
    pub applied: Vec<u32>,
    pub backup: Option<std::path::PathBuf>,
}

pub struct Migrator<'a> {
    list: &'a [Migration],
    backup_dir: Option<&'a Path>,
}

impl<'a> Migrator<'a> {
    pub fn new(list: &'a [Migration]) -> Self {
        Self { list, backup_dir: None }
    }
    /// Write `<dir>/pre-v<from>-to-v<to>.sqlite` before applying anything (file databases only).
    pub fn backup_to(mut self, dir: &'a Path) -> Self {
        self.backup_dir = Some(dir);
        self
    }

    pub fn latest(&self) -> u32 {
        self.list.last().map(|m| m.version).unwrap_or(0)
    }

    fn validate(&self) -> Result<(), MigrationError> {
        for (i, m) in self.list.iter().enumerate() {
            if m.version as usize != i + 1 {
                return Err(MigrationError::BadList(format!("expected version {} at position {}, got {}", i + 1, i, m.version)));
            }
            if m.name.is_empty() {
                return Err(MigrationError::BadList(format!("migration {} has no name", m.version)));
            }
        }
        Ok(())
    }

    fn ensure_ledger(conn: &Connection) -> rusqlite::Result<()> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _reev_migrations (
               version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL,
               applied_at INTEGER NOT NULL DEFAULT (unixepoch()))",
        )
    }

    /// Current applied version (0 for a fresh file). Does not create the ledger.
    pub fn current(conn: &Connection) -> Result<u32, MigrationError> {
        let has: Option<i64> = conn
            .query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name='_reev_migrations'", [], |r| r.get(0))
            .optional()?;
        if has.is_none() {
            return Ok(0);
        }
        Ok(conn.query_row("SELECT coalesce(max(version),0) FROM _reev_migrations", [], |r| r.get::<_, u32>(0))?)
    }

    /// Versions that `apply` would run, after validating the ledger. Writes nothing.
    pub fn pending(&self, conn: &Connection) -> Result<Vec<u32>, MigrationError> {
        self.validate()?;
        let cur = Self::current(conn)?;
        if cur > self.latest() {
            return Err(MigrationError::Newer { db: cur, code: self.latest() });
        }
        if cur > 0 {
            let mut st = conn.prepare("SELECT version, name, checksum FROM _reev_migrations ORDER BY version")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
            for row in rows {
                let (v, name, ledger) = row?;
                let m = &self.list[(v - 1) as usize];
                let code = m.checksum();
                if code != ledger || m.name != name {
                    return Err(MigrationError::Tampered { version: v, name, ledger, code });
                }
            }
        }
        Ok(self.list.iter().filter(|m| m.version > cur).map(|m| m.version).collect())
    }

    pub fn apply(&self, conn: &mut Connection) -> Result<MigrationReport, MigrationError> {
        let pending = self.pending(conn)?;
        let from = Self::current(conn)?;
        let mut rep = MigrationReport { from, to: from, ..Default::default() };
        if pending.is_empty() {
            return Ok(rep);
        }
        if let (Some(dir), true) = (self.backup_dir, from > 0) {
            std::fs::create_dir_all(dir).map_err(|e| MigrationError::Backup(e.to_string()))?;
            let dest = dir.join(format!("pre-v{}-to-v{}.sqlite", from, self.latest()));
            let _ = std::fs::remove_file(&dest);
            conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])
                .map_err(|e| MigrationError::Backup(e.to_string()))?;
            rep.backup = Some(dest);
        }
        Self::ensure_ledger(conn)?;
        for v in pending {
            let m = &self.list[(v - 1) as usize];
            let fail = |e| MigrationError::Failed { version: m.version, name: m.name.to_string(), source: e };
            let tx = conn.transaction().map_err(fail)?;
            tx.execute_batch(m.sql).map_err(fail)?;
            if let Some(step) = m.step {
                step(&tx).map_err(fail)?;
            }
            tx.execute(
                "INSERT INTO _reev_migrations(version,name,checksum) VALUES (?1,?2,?3)",
                (m.version, m.name, m.checksum()),
            )
            .map_err(fail)?;
            tx.commit().map_err(fail)?;
            rep.applied.push(m.version);
            rep.to = m.version;
        }
        Ok(rep)
    }
}
