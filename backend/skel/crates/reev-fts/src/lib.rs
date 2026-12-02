//! Local full-text index over sessions and messages (Rust-owned SQLite file, never the CLI db).
pub mod norm;
pub mod export;
pub mod hub;
mod query;
pub mod sync;

pub use export::{ExportOptions, ExportReport, ImportMode, ImportReport};
pub use norm::{fold_stream, normalize, tokens, NormOptions, NORM_VERSION};
pub use query::{FindMatch, MessageHit, SearchOptions, SessionHit};

use reev_data::rust_migrations::{Migration, MigrationError, Migrator};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum FtsError {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Migration(#[from] MigrationError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("export file is invalid: {0}")]
    BadExport(String),
    #[error("integrity check failed: {0}")]
    Integrity(String),
}
pub type Result<T> = std::result::Result<T, FtsError>;

const MIGRATIONS: [Migration; 2] = [Migration {
    version: 1,
    name: "fts_init",
    sql: "
CREATE TABLE sessions(
  session_id TEXT PRIMARY KEY, title TEXT NOT NULL DEFAULT '', project TEXT, updated_at INTEGER NOT NULL DEFAULT 0);
CREATE TABLE messages(
  id INTEGER PRIMARY KEY AUTOINCREMENT, message_id TEXT NOT NULL UNIQUE,
  session_id TEXT NOT NULL REFERENCES sessions(session_id) ON DELETE CASCADE,
  seq INTEGER NOT NULL DEFAULT 0, role TEXT NOT NULL DEFAULT '', ts INTEGER NOT NULL DEFAULT 0, text TEXT NOT NULL);
CREATE INDEX idx_messages_session_seq ON messages(session_id, seq);
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE VIRTUAL TABLE msg_fts USING fts5(body, tokenize='unicode61 remove_diacritics 2', prefix='2 3');
CREATE VIRTUAL TABLE session_fts USING fts5(title, tokenize='unicode61 remove_diacritics 2', prefix='2 3');
",
    step: None,
},
Migration {
    version: 2,
    name: "sync_state",
    sql: "CREATE TABLE sync_state(session_id TEXT PRIMARY KEY, fingerprint TEXT NOT NULL, synced_at INTEGER NOT NULL DEFAULT (unixepoch()));",
    step: None,
}];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRec {
    pub session_id: String,
    pub title: String,
    pub project: Option<String>,
    pub updated_at: i64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRec {
    pub message_id: String,
    pub session_id: String,
    pub seq: i64,
    pub role: String,
    pub ts: i64,
    pub text: String,
}

pub struct FtsIndex {
    pub(crate) db: Connection,
    pub(crate) rebuilt_on_open: bool,
}

impl FtsIndex {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let _: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Self::init(db, path.parent().map(|p| p.join("fts-backups")))
    }
    pub fn open_in_memory() -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Self::init(db, None)
    }
    fn init(mut db: Connection, backups: Option<std::path::PathBuf>) -> Result<Self> {
        let m = Migrator::new(&MIGRATIONS);
        match &backups {
            Some(d) => {
                m.backup_to(d).apply(&mut db)?;
            }
            None => {
                m.apply(&mut db)?;
            }
        }
        let mut ix = Self { db, rebuilt_on_open: false };
        let v: Option<String> = ix.db.query_row("SELECT value FROM meta WHERE key='norm_version'", [], |r| r.get(0)).optional()?;
        if v.as_deref() != Some(&NORM_VERSION.to_string()) {
            ix.rebuild()?;
            ix.rebuilt_on_open = v.is_some();
        }
        Ok(ix)
    }
    pub fn rebuilt_on_open(&self) -> bool {
        self.rebuilt_on_open
    }

    pub fn upsert_session(&mut self, s: &SessionRec) -> Result<()> {
        let tx = self.db.transaction()?;
        put_session(&tx, s)?;
        tx.commit()?;
        Ok(())
    }

    /// Insert or replace by `message_id`. A missing session is created with an empty title.
    pub fn upsert_message(&mut self, m: &MessageRec) -> Result<()> {
        self.upsert_messages(std::slice::from_ref(m))
    }
    pub fn upsert_messages(&mut self, ms: &[MessageRec]) -> Result<()> {
        let tx = self.db.transaction()?;
        for m in ms {
            put_message(&tx, m)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_message(&mut self, message_id: &str) -> Result<bool> {
        let tx = self.db.transaction()?;
        let id: Option<i64> = tx.query_row("SELECT id FROM messages WHERE message_id=?1", [message_id], |r| r.get(0)).optional()?;
        let Some(id) = id else { return Ok(false) };
        tx.execute("DELETE FROM msg_fts WHERE rowid=?1", [id])?;
        tx.execute("DELETE FROM messages WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(true)
    }

    /// Removes the session, all its messages, and their index rows.
    pub fn delete_session(&mut self, session_id: &str) -> Result<bool> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM msg_fts WHERE rowid IN (SELECT id FROM messages WHERE session_id=?1)", [session_id])?;
        tx.execute("DELETE FROM messages WHERE session_id=?1", [session_id])?;
        tx.execute("DELETE FROM session_fts WHERE rowid=(SELECT rowid FROM sessions WHERE session_id=?1)", [session_id])?;
        let n = tx.execute("DELETE FROM sessions WHERE session_id=?1", [session_id])?;
        tx.commit()?;
        Ok(n > 0)
    }

    pub fn session_count(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))?)
    }
    pub fn message_count(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT count(*) FROM messages", [], |r| r.get(0))?)
    }
    pub fn get_session(&self, session_id: &str) -> Result<Option<SessionRec>> {
        Ok(self
            .db
            .query_row("SELECT session_id,title,project,updated_at FROM sessions WHERE session_id=?1", [session_id], |r| {
                Ok(SessionRec { session_id: r.get(0)?, title: r.get(1)?, project: r.get(2)?, updated_at: r.get(3)? })
            })
            .optional()?)
    }

    /// Drop and refill both FTS tables from the stored text with the current normalizer.
    pub fn rebuild(&mut self) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM msg_fts", [])?;
        tx.execute("DELETE FROM session_fts", [])?;
        {
            let mut sel = tx.prepare("SELECT id, text FROM messages")?;
            let mut ins = tx.prepare("INSERT INTO msg_fts(rowid, body) VALUES (?1, ?2)")?;
            let rows = sel.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, t) = r?;
                ins.execute(params![id, normalize(&t)])?;
            }
            let mut sel = tx.prepare("SELECT rowid, title FROM sessions")?;
            let mut ins = tx.prepare("INSERT INTO session_fts(rowid, title) VALUES (?1, ?2)")?;
            let rows = sel.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, t) = r?;
                ins.execute(params![id, normalize(&t)])?;
            }
        }
        tx.execute(
            "INSERT INTO meta(key,value) VALUES('norm_version',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [NORM_VERSION.to_string()],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// FTS5 integrity check plus a row-count cross-check between messages and the index.
    pub fn integrity_check(&self) -> Result<()> {
        self.db
            .execute("INSERT INTO msg_fts(msg_fts, rank) VALUES('integrity-check', 1)", [])
            .map_err(|e| FtsError::Integrity(e.to_string()))?;
        self.db
            .execute("INSERT INTO session_fts(session_fts, rank) VALUES('integrity-check', 1)", [])
            .map_err(|e| FtsError::Integrity(e.to_string()))?;
        let (a, b): (i64, i64) = self.db.query_row(
            "SELECT (SELECT count(*) FROM messages), (SELECT count(*) FROM msg_fts)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if a != b {
            return Err(FtsError::Integrity(format!("{a} messages but {b} index rows")));
        }
        Ok(())
    }

    /// Merge FTS segments (call after bulk loads or from idle maintenance).
    pub fn optimize(&mut self) -> Result<()> {
        self.db.execute("INSERT INTO msg_fts(msg_fts) VALUES('optimize')", [])?;
        self.db.execute("INSERT INTO session_fts(session_fts) VALUES('optimize')", [])?;
        Ok(())
    }

    /// Consistent single-file copy of the whole index database (VACUUM INTO). Replaces `dest`.
    pub fn backup_database(&self, dest: &Path) -> Result<()> {
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p)?;
        }
        let tmp = dest.with_extension("tmp-backup");
        let _ = std::fs::remove_file(&tmp);
        self.db.execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
        std::fs::rename(&tmp, dest)?;
        Ok(())
    }
}

pub(crate) fn put_session(tx: &rusqlite::Transaction, s: &SessionRec) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO sessions(session_id,title,project,updated_at) VALUES(?1,?2,?3,?4)
         ON CONFLICT(session_id) DO UPDATE SET title=excluded.title, project=excluded.project, updated_at=excluded.updated_at",
        params![s.session_id, s.title, s.project, s.updated_at],
    )?;
    let rowid: i64 = tx.query_row("SELECT rowid FROM sessions WHERE session_id=?1", [&s.session_id], |r| r.get(0))?;
    tx.execute("DELETE FROM session_fts WHERE rowid=?1", [rowid])?;
    tx.execute("INSERT INTO session_fts(rowid,title) VALUES(?1,?2)", params![rowid, normalize(&s.title)])?;
    Ok(())
}

pub(crate) fn put_message(tx: &rusqlite::Transaction, m: &MessageRec) -> rusqlite::Result<()> {
    tx.execute("INSERT OR IGNORE INTO sessions(session_id,title) VALUES(?1,'')", [&m.session_id])?;
    let old: Option<i64> = tx.query_row("SELECT id FROM messages WHERE message_id=?1", [&m.message_id], |r| r.get(0)).optional()?;
    let id = match old {
        Some(id) => {
            tx.execute("DELETE FROM msg_fts WHERE rowid=?1", [id])?;
            tx.execute(
                "UPDATE messages SET session_id=?2, seq=?3, role=?4, ts=?5, text=?6 WHERE id=?1",
                params![id, m.session_id, m.seq, m.role, m.ts, m.text],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO messages(message_id,session_id,seq,role,ts,text) VALUES(?1,?2,?3,?4,?5,?6)",
                params![m.message_id, m.session_id, m.seq, m.role, m.ts, m.text],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute("INSERT INTO msg_fts(rowid,body) VALUES(?1,?2)", params![id, normalize(&m.text)])?;
    Ok(())
}
