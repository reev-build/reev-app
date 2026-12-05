#![warn(missing_docs)]
//! Local full-text index over sessions and messages (Rust-owned SQLite file, never the CLI db).
pub mod norm;
pub mod durability;
pub mod export;
pub mod feed;
pub mod hub;
mod query;
pub mod sync;

pub use export::{redact_secret_lines, ExportOptions, ExportReport, ImportMode, ImportReport};
pub use feed::{FeedOptions, FeedReport, FeedState};
pub use norm::{fold_stream, index_text, norm_key, normalize, strip_clitics, tokens, tokens_with, NormOptions, NORM_VERSION};
pub use query::{Explain, FindMatch, HistoryContext, HistoryContextRequest, MessageHit, Rank, RetrieveReport, SearchOptions, SessionHit, TermEvidence, RETRIEVE_HIT_OVERHEAD};

use reev_data::rust_migrations::{Migration, MigrationError, Migrator};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

/// Schema version reported by `search.status`. Bumped to 3 with per-message checksums.
pub const SCHEMA_VERSION: u32 = 3;

/// Content checksum of one stored message text (sha-256, truncated). v3 stamps it on every row; a
/// bit flip inside stored text then fails [`FtsIndex::integrity_check`] instead of reading as altered text.
fn sum_of(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(bytes)[..16])
}

/// v3 data step: stamp every existing message with the checksum of its stored text.
fn fill_sums(tx: &rusqlite::Transaction) -> rusqlite::Result<()> {
    let rows: Vec<(i64, Vec<u8>)> = {
        let mut st = tx.prepare("SELECT id, CAST(text AS BLOB) FROM messages")?;
        let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    for (id, b) in rows {
        tx.execute("UPDATE messages SET sum=?1 WHERE id=?2", params![sum_of(&b), id])?;
    }
    Ok(())
}

/// Errors of the FTS index.
#[derive(Debug, thiserror::Error)]
pub enum FtsError {
    /// SQLite error.
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    /// Schema migration error (including a database from a newer build).
    #[error(transparent)]
    Migration(#[from] MigrationError),
    /// Filesystem error.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// An export file could not be read or has the wrong shape.
    #[error("export file is invalid: {0}")]
    BadExport(String),
    /// An integrity check failed (FTS5 check or row-count mismatch).
    #[error("integrity check failed: {0}")]
    Integrity(String),
}
/// Result alias using [`FtsError`].
pub type Result<T> = std::result::Result<T, FtsError>;

const MIGRATIONS: [Migration; 3] = [Migration {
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
},
Migration {
    version: 3,
    name: "message-checksum",
    sql: "ALTER TABLE messages ADD COLUMN sum TEXT",
    step: Some(fill_sums),
}];

/// A session row to index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRec {
    /// Session id (primary key).
    pub session_id: String,
    /// Title; normalized into `session_fts`.
    pub title: String,
    /// Project the session belongs to, if any.
    pub project: Option<String>,
    /// Last update time, epoch milliseconds.
    pub updated_at: i64,
}
/// A message row to index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageRec {
    /// Message id; unique across the index.
    pub message_id: String,
    /// Owning session id.
    pub session_id: String,
    /// Order within the session.
    pub seq: i64,
    /// Role string (for example `user`, `assistant`).
    pub role: String,
    /// Message time, epoch milliseconds.
    pub ts: i64,
    /// Original text, stored as is. Only the index copy is normalized.
    pub text: String,
}

/// Full-text index over sessions and messages. Owns one Rust-owned SQLite file; all writes go through `&mut self`.
pub struct FtsIndex {
    pub(crate) db: Connection,
    pub(crate) rebuilt_on_open: bool,
    pub(crate) opts: NormOptions,
    /// Unclean-shutdown marker created by `open_recovering`; removed here on clean drop.
    pub(crate) marker: Option<std::path::PathBuf>,
}

impl Drop for FtsIndex {
    fn drop(&mut self) {
        // Clean close: the next start may skip the full integrity check.
        if let Some(m) = self.marker.take() {
            let _ = std::fs::remove_file(m);
        }
    }
}

impl FtsIndex {
    /// Open or create the index at `path` (WAL, foreign keys on) and migrate it, writing a pre-migration backup under `fts-backups` next to it. Rebuilds the index when the normalizer version changed.
    pub fn open(path: &Path) -> Result<Self> {
        Self::open_with_options(path, NormOptions::default())
    }
    /// [`FtsIndex::open`] with explicit normalization options (for example opt-in clitic stripping). The
    /// options are part of the stored normalizer key, so opening an existing index with different options
    /// rebuilds it from the stored text.
    pub fn open_with_options(path: &Path, opts: NormOptions) -> Result<Self> {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        let _: String = db.query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        db.pragma_update(None, "journal_size_limit", durability::WAL_SIZE_LIMIT)?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        reev_data::db::harden_private(path)?;
        Self::init(db, path.parent().map(|p| p.join("fts-backups")), opts)
    }
    /// Open an in-memory index with the same schema. No backups.
    pub fn open_in_memory() -> Result<Self> {
        Self::open_in_memory_with_options(NormOptions::default())
    }
    /// [`FtsIndex::open_in_memory`] with explicit normalization options.
    pub fn open_in_memory_with_options(opts: NormOptions) -> Result<Self> {
        let db = Connection::open_in_memory()?;
        db.pragma_update(None, "foreign_keys", "ON")?;
        Self::init(db, None, opts)
    }
    /// The normalization options this index was opened with.
    pub fn norm_options(&self) -> NormOptions {
        self.opts
    }
    fn init(mut db: Connection, backups: Option<std::path::PathBuf>, opts: NormOptions) -> Result<Self> {
        let m = Migrator::new(&MIGRATIONS);
        match &backups {
            Some(d) => {
                m.backup_to(d).apply(&mut db)?;
            }
            None => {
                m.apply(&mut db)?;
            }
        }
        let mut ix = Self { db, rebuilt_on_open: false, opts, marker: None };
        let v: Option<String> = ix.db.query_row("SELECT value FROM meta WHERE key='norm_version'", [], |r| r.get(0)).optional()?;
        if v.as_deref() != Some(norm_key(&opts).as_str()) {
            ix.rebuild()?;
            ix.rebuilt_on_open = v.is_some();
        }
        Ok(ix)
    }
    /// True when the index was rebuilt on open because [`NORM_VERSION`] changed.
    pub fn rebuilt_on_open(&self) -> bool {
        self.rebuilt_on_open
    }

    /// Insert or replace a session by id and refresh its title in the index.
    pub fn upsert_session(&mut self, s: &SessionRec) -> Result<()> {
        let opts = self.opts;
        let tx = self.db.transaction()?;
        put_session(&tx, s, &opts)?;
        tx.commit()?;
        Ok(())
    }

    /// Insert or replace by `message_id`. A missing session is created with an empty title.
    pub fn upsert_message(&mut self, m: &MessageRec) -> Result<()> {
        self.upsert_messages(std::slice::from_ref(m))
    }
    /// Insert or replace several messages in one transaction. Missing sessions are created with an empty title.
    pub fn upsert_messages(&mut self, ms: &[MessageRec]) -> Result<()> {
        let opts = self.opts;
        let tx = self.db.transaction()?;
        for m in ms {
            put_message(&tx, m, &opts)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Delete a message and its index row. Returns false when the id is unknown.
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

    /// Number of sessions.
    pub fn session_count(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT count(*) FROM sessions", [], |r| r.get(0))?)
    }
    /// Number of messages.
    pub fn message_count(&self) -> Result<i64> {
        Ok(self.db.query_row("SELECT count(*) FROM messages", [], |r| r.get(0))?)
    }
    /// Read one session by id.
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
        let opts = self.opts;
        let tx = self.db.transaction()?;
        tx.execute("DELETE FROM msg_fts", [])?;
        tx.execute("DELETE FROM session_fts", [])?;
        {
            let mut sel = tx.prepare("SELECT id, text FROM messages")?;
            let mut ins = tx.prepare("INSERT INTO msg_fts(rowid, body) VALUES (?1, ?2)")?;
            let rows = sel.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, t) = r?;
                ins.execute(params![id, index_text(&t, &opts)])?;
            }
            let mut sel = tx.prepare("SELECT rowid, title FROM sessions")?;
            let mut ins = tx.prepare("INSERT INTO session_fts(rowid, title) VALUES (?1, ?2)")?;
            let rows = sel.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id, t) = r?;
                ins.execute(params![id, index_text(&t, &opts)])?;
            }
        }
        tx.execute(
            "INSERT INTO meta(key,value) VALUES('norm_version',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            [norm_key(&opts)],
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
        self.checksum_check()
    }

    /// Verify every stored message text against its v3 checksum. A missing or mismatched sum means the
    /// file was damaged (SQLite has no content checksum of its own); derived data, so the caller may
    /// repair by resyncing. Returns the number of bad rows on failure.
    pub fn checksum_check(&self) -> Result<()> {
        let mut st = self.db.prepare("SELECT message_id, CAST(text AS BLOB), sum FROM messages")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?, r.get::<_, Option<String>>(2)?)))?;
        let mut bad: Vec<String> = vec![];
        for r in rows {
            let (mid, b, sum) = r?;
            if sum.as_deref() != Some(sum_of(&b).as_str()) {
                bad.push(mid);
            }
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(FtsError::Integrity(format!("{} messages failed their checksum (first: {})", bad.len(), bad[0])))
        }
    }

    /// Merge FTS segments (call after bulk loads or from idle maintenance).
    pub fn optimize(&mut self) -> Result<()> {
        self.db.execute("INSERT INTO msg_fts(msg_fts) VALUES('optimize')", [])?;
        self.db.execute("INSERT INTO session_fts(session_fts) VALUES('optimize')", [])?;
        Ok(())
    }

    /// Idle/background compaction: merge FTS segments, checkpoint the WAL, VACUUM when the policy says it
    /// pays. `path` is the database file (None for an in-memory index). Not on the request path.
    pub fn compact(&mut self, path: Option<&Path>, policy: &reev_data::compact::CompactPolicy) -> Result<reev_data::compact::CompactReport> {
        self.optimize()?;
        Ok(reev_data::compact::compact_database(&self.db, path, policy)?)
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

pub(crate) fn put_session(tx: &rusqlite::Transaction, s: &SessionRec, opts: &NormOptions) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO sessions(session_id,title,project,updated_at) VALUES(?1,?2,?3,?4)
         ON CONFLICT(session_id) DO UPDATE SET title=excluded.title, project=excluded.project, updated_at=excluded.updated_at",
        params![s.session_id, s.title, s.project, s.updated_at],
    )?;
    let rowid: i64 = tx.query_row("SELECT rowid FROM sessions WHERE session_id=?1", [&s.session_id], |r| r.get(0))?;
    tx.execute("DELETE FROM session_fts WHERE rowid=?1", [rowid])?;
    tx.execute("INSERT INTO session_fts(rowid,title) VALUES(?1,?2)", params![rowid, index_text(&s.title, opts)])?;
    Ok(())
}

pub(crate) fn put_message(tx: &rusqlite::Transaction, m: &MessageRec, opts: &NormOptions) -> rusqlite::Result<()> {
    tx.execute("INSERT OR IGNORE INTO sessions(session_id,title) VALUES(?1,'')", [&m.session_id])?;
    let old: Option<i64> = tx.query_row("SELECT id FROM messages WHERE message_id=?1", [&m.message_id], |r| r.get(0)).optional()?;
    let id = match old {
        Some(id) => {
            tx.execute("DELETE FROM msg_fts WHERE rowid=?1", [id])?;
            tx.execute(
                "UPDATE messages SET session_id=?2, seq=?3, role=?4, ts=?5, text=?6, sum=?7 WHERE id=?1",
                params![id, m.session_id, m.seq, m.role, m.ts, m.text, sum_of(m.text.as_bytes())],
            )?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO messages(message_id,session_id,seq,role,ts,text,sum) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![m.message_id, m.session_id, m.seq, m.role, m.ts, m.text, sum_of(m.text.as_bytes())],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute("INSERT INTO msg_fts(rowid,body) VALUES(?1,?2)", params![id, index_text(&m.text, opts)])?;
    Ok(())
}
