//! Persistent backing for the engine's `Recall` tool: originals of content that micro-compaction cleared.
//!
//! A Rust-owned SQLite file (its own [`crate::rust_migrations`] ledger; never the CLI or tasks databases).
//! Entries are keyed by `(session_id, id)` where `id` is the recall id the engine put in the tombstone
//! (for example `<session>/<tool_call_id>` or `<session>/<tool_call_id>#a0`). The store is bounded by
//! entry count and by total text bytes; when a write exceeds either bound the least recently used entries
//! are evicted. A read counts as a use. Entries survive a restart. Each body carries a checksum (v2), so a damaged body reads as absent instead of altered text.
//!
//! The default limits ([`RecallLimits::default`]) are proposals, not values from the TS source.
//!
//! ```
//! use reev_data::recall::{RecallLimits, RecallStore};
//! let dir = tempfile::tempdir().unwrap();
//! let store = RecallStore::open(&dir.path().join("recall.sqlite"), RecallLimits::default()).unwrap();
//! store.put("s1", "s1/c0", "original output").unwrap();
//! assert_eq!(store.get("s1", "s1/c0").unwrap().as_deref(), Some("original output"));
//! assert_eq!(store.get("s1", "missing").unwrap(), None);
//! ```
use crate::error::Result;
use crate::rust_migrations::{Migration, MigrationError, Migrator};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

fn sum_of(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(bytes)[..16])
}

/// v2 data step: stamp every existing row with its checksum.
fn fill_sums(tx: &rusqlite::Transaction) -> rusqlite::Result<()> {
    let rows: Vec<(String, String, Vec<u8>)> = {
        let mut st = tx.prepare("SELECT session_id, id, CAST(body AS BLOB) FROM recall_entry")?;
        let it = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        it.collect::<rusqlite::Result<_>>()?
    };
    for (sid, id, b) in rows {
        tx.execute("UPDATE recall_entry SET sum=? WHERE session_id=? AND id=?", params![sum_of(&b), sid, id])?;
    }
    Ok(())
}

/// Ledger of the recall database. Never edit a shipped entry: append a new version.
pub const MIGRATIONS: [Migration; 2] = [Migration {
    version: 1,
    name: "recall-init",
    sql: "CREATE TABLE recall_entry(
            session_id TEXT NOT NULL,
            id TEXT NOT NULL,
            body TEXT NOT NULL,
            bytes INTEGER NOT NULL,
            last_used INTEGER NOT NULL,
            PRIMARY KEY(session_id, id)
          ) WITHOUT ROWID;
          CREATE INDEX recall_entry_lru ON recall_entry(last_used);
          CREATE INDEX recall_entry_id ON recall_entry(id);",
    step: None,
},
Migration {
    version: 2,
    name: "recall-checksum",
    sql: "ALTER TABLE recall_entry ADD COLUMN sum TEXT",
    step: Some(fill_sums),
}];

/// Size bounds of a [`RecallStore`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecallLimits {
    /// Maximum number of entries.
    pub max_entries: usize,
    /// Maximum total bytes of stored text.
    pub max_bytes: u64,
}
impl Default for RecallLimits {
    /// 2000 entries and 64 MiB. A proposal, not from the TS source.
    fn default() -> Self {
        Self { max_entries: 2000, max_bytes: 64 << 20 }
    }
}

/// What a `put` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PutOutcome {
    /// False when the text alone exceeds `max_bytes`, so it was not stored.
    pub stored: bool,
    /// Entries evicted to make room.
    pub evicted: usize,
}

/// Persistent, bounded, LRU recall store. Safe to share between threads.
pub struct RecallStore {
    conn: Mutex<Connection>,
    limits: RecallLimits,
}

fn map_mig(e: MigrationError) -> crate::error::DataError {
    match e {
        MigrationError::Sql(s) => s.into(),
        MigrationError::Failed { source, .. } => source.into(),
        other => crate::error::DataError::Unsupported(other.to_string()),
    }
}

impl RecallStore {
    /// Open or create the database at `path`, migrating it. A database written by a newer build is refused.
    pub fn open(path: &Path, limits: RecallLimits) -> Result<Self> {
        let mut conn = crate::db::open(path, 5000)?;
        Migrator::new(&MIGRATIONS).apply(&mut conn).map_err(map_mig)?;
        Ok(Self { conn: Mutex::new(conn), limits })
    }

    /// Open like [`RecallStore::open`], but a damaged file is moved aside (`<name>.corrupt-<n>`) and replaced by an
    /// empty store. Recall entries are regenerable (the model re-runs the tool), so losing them is acceptable.
    /// Errors that are not damage (a newer schema, a tampered ledger, permissions) are returned and the file is
    /// left alone. The flag is true when the file was replaced.
    pub fn open_recovering(path: &Path, limits: RecallLimits) -> Result<(Self, bool)> {
        if !path.exists() {
            return Ok((Self::open(path, limits)?, false));
        }
        let damaged = match Self::open(path, limits) {
            Ok(s) => match s.quick_check() {
                Ok(()) => return Ok((s, false)),
                Err(_) => true,
            },
            Err(crate::error::DataError::Sqlite(e)) if matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)) => true,
            Err(e) => return Err(e),
        };
        debug_assert!(damaged);
        let mut n = 0u32;
        let moved = loop {
            let cand = path.with_extension(format!("sqlite.corrupt-{n}"));
            if !cand.exists() {
                break cand;
            }
            n += 1;
        };
        std::fs::rename(path, &moved)?;
        for ext in ["sqlite-wal", "sqlite-shm"] {
            let side = path.with_extension(ext);
            if side.exists() {
                let _ = std::fs::rename(&side, moved.with_extension(format!("{}-{ext}", n)));
            }
        }
        Ok((Self::open(path, limits)?, true))
    }

    /// SQLite `quick_check` of the whole file. `Err` carries the report when it is not `ok`.
    pub fn quick_check(&self) -> Result<()> {
        let conn = self.lock();
        let mut st = conn.prepare("PRAGMA quick_check")?;
        let rows: Vec<String> = st.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        if rows.len() == 1 && rows[0] == "ok" {
            Ok(())
        } else {
            Err(crate::error::DataError::Unsupported(format!("quick_check failed: {}", rows.join("; "))))
        }
    }

    /// Idle/background compaction: checkpoint the WAL, VACUUM when the policy says it pays. `path` is the
    /// database file (None for an in-memory store). Not on the request path: VACUUM rewrites the file.
    pub fn compact(&self, path: Option<&Path>, policy: &crate::compact::CompactPolicy) -> Result<crate::compact::CompactReport> {
        Ok(crate::compact::compact_database(&self.lock(), path, policy)?)
    }

    /// In-memory store with the same schema, for tests and ephemeral sessions.
    pub fn open_in_memory(limits: RecallLimits) -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        Migrator::new(&MIGRATIONS).apply(&mut conn).map_err(map_mig)?;
        Ok(Self { conn: Mutex::new(conn), limits })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn next_tick(conn: &Connection) -> rusqlite::Result<i64> {
        conn.query_row("SELECT coalesce(max(last_used),0)+1 FROM recall_entry", [], |r| r.get(0))
    }

    /// Store `text` under `(session_id, id)`, replacing any previous value, then evict least recently used
    /// entries until both limits hold. Text larger than `max_bytes` is not stored.
    pub fn put(&self, session_id: &str, id: &str, text: &str) -> Result<PutOutcome> {
        let bytes = text.len() as u64;
        if bytes > self.limits.max_bytes {
            return Ok(PutOutcome { stored: false, evicted: 0 });
        }
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let tick = Self::next_tick(&tx)?;
        tx.execute(
            "INSERT INTO recall_entry(session_id,id,body,bytes,last_used,sum) VALUES(?,?,?,?,?,?)
             ON CONFLICT(session_id,id) DO UPDATE SET body=excluded.body,bytes=excluded.bytes,last_used=excluded.last_used,sum=excluded.sum",
            params![session_id, id, text, bytes as i64, tick, sum_of(text.as_bytes())],
        )?;
        let mut evicted = 0usize;
        loop {
            let (n, total): (i64, i64) = tx.query_row("SELECT count(*), coalesce(sum(bytes),0) FROM recall_entry", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
            if n as usize <= self.limits.max_entries && total as u64 <= self.limits.max_bytes {
                break;
            }
            // The entry just written has the highest tick, so it is the last to go.
            let d = tx.execute(
                "DELETE FROM recall_entry WHERE (session_id,id) = (SELECT session_id,id FROM recall_entry ORDER BY last_used ASC LIMIT 1)",
                [],
            )?;
            if d == 0 {
                break;
            }
            evicted += d;
        }
        tx.commit()?;
        Ok(PutOutcome { stored: true, evicted })
    }

    /// Verify a stored body against its checksum. A mismatch or invalid UTF-8 means the file was damaged: the entry
    /// is deleted and reads as absent, so the caller re-runs the tool instead of using altered text.
    fn checked(tx: &rusqlite::Transaction, session_id: &str, id: &str, bytes: Vec<u8>, sum: Option<String>) -> Result<Option<String>> {
        let ok = sum.as_deref().is_none_or(|s| s == sum_of(&bytes));
        match (ok, String::from_utf8(bytes)) {
            (true, Ok(t)) => Ok(Some(t)),
            _ => {
                tx.execute("DELETE FROM recall_entry WHERE session_id=? AND id=?", params![session_id, id])?;
                Ok(None)
            }
        }
    }

    /// Text stored under `(session_id, id)`. Counts as a use for LRU. An entry that fails its checksum is dropped
    /// and reads as `None`.
    pub fn get(&self, session_id: &str, id: &str) -> Result<Option<String>> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let row: Option<(Vec<u8>, Option<String>)> =
            tx.query_row("SELECT CAST(body AS BLOB), sum FROM recall_entry WHERE session_id=? AND id=?", params![session_id, id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let out = match row {
            Some((b, sum)) => {
                let t = Self::checked(&tx, session_id, id, b, sum)?;
                if t.is_some() {
                    let tick = Self::next_tick(&tx)?;
                    tx.execute("UPDATE recall_entry SET last_used=? WHERE session_id=? AND id=?", params![tick, session_id, id])?;
                }
                t
            }
            None => None,
        };
        tx.commit()?;
        Ok(out)
    }

    /// Lookup by recall id alone, for callers that do not know the session (the `Recall` tool receives only the
    /// id). Recall ids embed the session id, so they are unique in practice; if two sessions share an id the most
    /// recently used one wins. Checksum failures behave as in [`RecallStore::get`].
    pub fn get_by_id(&self, id: &str) -> Result<Option<String>> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let row: Option<(String, Vec<u8>, Option<String>)> = tx
            .query_row("SELECT session_id, CAST(body AS BLOB), sum FROM recall_entry WHERE id=? ORDER BY last_used DESC LIMIT 1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()?;
        let out = match row {
            Some((sid, b, sum)) => {
                let t = Self::checked(&tx, &sid, id, b, sum)?;
                if t.is_some() {
                    let tick = Self::next_tick(&tx)?;
                    tx.execute("UPDATE recall_entry SET last_used=? WHERE session_id=? AND id=?", params![tick, sid, id])?;
                }
                t
            }
            None => None,
        };
        tx.commit()?;
        Ok(out)
    }

    /// Remove every entry of a session (for example when the session is deleted). Returns the number removed.
    pub fn delete_session(&self, session_id: &str) -> Result<usize> {
        Ok(self.lock().execute("DELETE FROM recall_entry WHERE session_id=?", [session_id])?)
    }

    /// Current `(entries, total_bytes)`.
    pub fn usage(&self) -> Result<(usize, u64)> {
        let (n, b): (i64, i64) = self.lock().query_row("SELECT count(*), coalesce(sum(bytes),0) FROM recall_entry", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok((n as usize, b as u64))
    }

    /// Closure with the shape the engine's `Recall` tool takes. Database errors read as "unknown".
    pub fn lookup(self: &std::sync::Arc<Self>) -> std::sync::Arc<dyn Fn(&str) -> Option<String> + Send + Sync> {
        let s = self.clone();
        std::sync::Arc::new(move |id| s.get_by_id(id).ok().flatten())
    }
}
