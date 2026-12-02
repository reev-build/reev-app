//! Crash safety, WAL policy, corruption recovery and maintenance for the snapshot store.
//!
//! Object files are written tmp + fsync + rename, then recorded in `index.sqlite` (WAL, synchronous=NORMAL).
//! A kill between the rename and the insert leaves an orphan file (swept by `prune`); a kill before the rename
//! leaves a tmp file (swept after 1 h). An index row never points at a half-written object.
//! If `index.sqlite` is damaged, `open_recovering` restores the newest verified `index-backups/auto-*.sqlite`
//! or starts an empty index, and `reconcile` marks entries whose object file is gone as Skipped so a rewind
//! never claims to be complete when it is not.
use crate::{Config, Error, PruneReport, Result, SnapshotStore};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Automatic index backups kept (newest first).
pub const KEEP_INDEX_BACKUPS: usize = 3;

/// What `open_recovering` did about the index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreRecoveryAction {
    /// The index was healthy.
    None,
    /// The damaged index was replaced by this backup.
    RestoredBackup(PathBuf),
    /// No usable backup: history of this store is lost (object files stay and are swept by `prune`).
    Recreated,
}

/// Result of opening the store with corruption recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreRecovery {
    /// What was done.
    pub action: StoreRecoveryAction,
    /// Where the damaged file was moved, for diagnostics.
    pub damaged_moved_to: Option<PathBuf>,
    /// Why the index was judged damaged.
    pub reason: Option<String>,
    /// File entries whose object was missing and that were marked Skipped.
    pub entries_marked_lost: usize,
}

/// What a maintenance run did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaintenanceReport {
    /// Retention and size pruning result.
    pub prune: PruneReport,
    /// File entries whose object file was missing and that were marked Skipped.
    pub entries_marked_lost: usize,
    /// Backup written during this run, if any.
    pub backup: Option<PathBuf>,
}

fn file_check(path: &Path) -> std::result::Result<(), String> {
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    let rows: Vec<String> = db
        .prepare("PRAGMA quick_check")
        .and_then(|mut st| st.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>())
        .map_err(|e| e.to_string())?;
    if rows.len() == 1 && rows[0] == "ok" {
        Ok(())
    } else {
        Err(rows.join("; "))
    }
}

fn move_aside(path: &Path) -> Option<PathBuf> {
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let name = path.file_name()?.to_string_lossy().to_string();
    let dest = path.with_file_name(format!("{name}.corrupt-{ts}"));
    let ok = std::fs::rename(path, &dest).is_ok();
    for sfx in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(path.with_file_name(format!("{name}{sfx}")));
    }
    ok.then_some(dest)
}

fn is_damage(e: &Error) -> bool {
    use rusqlite::ffi::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e, Error::Sqlite(rusqlite::Error::SqliteFailure(f, _)) if f.code == DatabaseCorrupt || f.code == NotADatabase)
}

impl SnapshotStore {
    /// SQLite `quick_check` plus foreign key check.
    pub fn deep_check(&self) -> Result<()> {
        let rows: Vec<String> = self.db.prepare("PRAGMA quick_check")?.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        if !(rows.len() == 1 && rows[0] == "ok") {
            return Err(Error::Unavailable(format!("index damaged: {}", rows.join("; "))));
        }
        let bad: i64 = self.db.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| r.get(0))?;
        if bad > 0 {
            return Err(Error::Unavailable(format!("{bad} foreign key violations")));
        }
        Ok(())
    }

    /// Entries whose stored object file is missing or has the wrong size become Skipped("object lost").
    /// Cheap (stat only). Returns how many were marked.
    pub fn reconcile(&mut self) -> Result<usize> {
        let rows: Vec<(i64, String, String, i64)> = self
            .db
            .prepare("SELECT e.snapshot_id, e.path, e.hash, o.size FROM entries e JOIN objects o ON o.hash=e.hash WHERE e.state='file'")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let missing: Vec<_> = rows.into_iter().filter(|(_, _, h, size)| std::fs::metadata(self.object_path(h)).map(|m| m.len() as i64 != *size).unwrap_or(true)).collect();
        // entries whose objects row itself is gone
        let orphan_rows: Vec<(i64, String)> = self
            .db
            .prepare("SELECT snapshot_id, path FROM entries WHERE state='file' AND hash NOT IN (SELECT hash FROM objects)")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        let tx = self.db.transaction()?;
        let mut n = 0;
        for (sid, path, _, _) in &missing {
            n += tx.execute("UPDATE entries SET state='skipped', hash=NULL, reason='object lost' WHERE snapshot_id=?1 AND path=?2", rusqlite::params![sid, path])?;
        }
        for (sid, path) in &orphan_rows {
            n += tx.execute("UPDATE entries SET state='skipped', hash=NULL, reason='object lost' WHERE snapshot_id=?1 AND path=?2", rusqlite::params![sid, path])?;
        }
        for (_, _, h, _) in &missing {
            tx.execute("DELETE FROM objects WHERE hash=?1", [h])?;
        }
        tx.commit()?;
        Ok(n)
    }

    /// True when the turn recorder still has this turn.
    pub fn turn_recorded(&self, session_id: &str, turn_id: &str) -> Result<bool> {
        Ok(self.db.query_row("SELECT EXISTS(SELECT 1 FROM turns WHERE session_id=?1 AND turn_id=?2)", [session_id, turn_id], |r| r.get(0))?)
    }

    /// `PRAGMA wal_checkpoint(TRUNCATE)`; returns (frames in WAL, frames checkpointed).
    pub fn wal_checkpoint_truncate(&self) -> Result<(i64, i64)> {
        Ok(self.db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| Ok((r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?)
    }

    /// Verified copy of the index into `index-backups/auto-<ts>.sqlite`; keeps the newest KEEP_INDEX_BACKUPS.
    pub fn backup_index(&self) -> Result<PathBuf> {
        let dir = self.dir.join("index-backups");
        std::fs::create_dir_all(&dir)?;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut dest = dir.join(format!("auto-{ts:012}.sqlite"));
        let mut n = 0;
        while dest.exists() {
            n += 1;
            dest = dir.join(format!("auto-{ts:012}-{n}.sqlite"));
        }
        let tmp = dest.with_extension("tmp");
        let _ = std::fs::remove_file(&tmp);
        self.db.execute("VACUUM INTO ?1", [tmp.to_string_lossy().as_ref()])?;
        if let Err(e) = file_check(&tmp) {
            let _ = std::fs::remove_file(&tmp);
            return Err(Error::Unavailable(format!("new index backup failed its check: {e}")));
        }
        std::fs::rename(&tmp, &dest)?;
        let mut autos: Vec<PathBuf> = std::fs::read_dir(&dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sqlite")).collect();
        autos.sort();
        while autos.len() > KEEP_INDEX_BACKUPS {
            let _ = std::fs::remove_file(autos.remove(0));
        }
        Ok(dest)
    }

    /// Idle / background job: retention + size cap (`prune`), reconcile, WAL truncate, index backup.
    /// Run at most daily and when the app goes to background.
    pub fn maintenance(&mut self, backup: bool) -> Result<MaintenanceReport> {
        let prune = self.prune()?;
        let entries_marked_lost = self.reconcile()?;
        self.wal_checkpoint_truncate()?;
        let backup = if backup { Some(self.backup_index()?) } else { None };
        Ok(MaintenanceReport { prune, entries_marked_lost, backup })
    }

    /// `open`, repairing a damaged index. Other errors (permissions, disk full) are returned untouched.
    pub fn open_recovering(dir: &Path, cfg: Config) -> Result<(Self, StoreRecovery)> {
        let healthy = |n| StoreRecovery { action: StoreRecoveryAction::None, damaged_moved_to: None, reason: None, entries_marked_lost: n };
        let idx = dir.join("index.sqlite");
        let reason: String;
        if !idx.exists() {
            return Self::open(dir, cfg).map(|s| (s, healthy(0)));
        }
        match file_check(&idx) {
            Err(e) => reason = e,
            Ok(()) => match Self::open(dir, cfg.clone()) {
                Ok(mut s) => match s.deep_check() {
                    Ok(()) => match s.reconcile() {
                        Ok(n) => return Ok((s, healthy(n))),
                        // quick_check can miss damage that a real query then hits: treat it as damage too
                        Err(e) if is_damage(&e) => reason = e.to_string(),
                        Err(e) => return Err(e),
                    },
                    Err(e) => reason = e.to_string(),
                },
                Err(e) if is_damage(&e) => reason = e.to_string(),
                Err(e) => return Err(e),
            },
        }
        let moved = move_aside(&idx);
        let mut cands: Vec<PathBuf> = std::fs::read_dir(dir.join("index-backups")).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sqlite")).collect()).unwrap_or_default();
        cands.sort();
        cands.reverse(); // names carry the timestamp: newest first
        for c in cands {
            if file_check(&c).is_err() || std::fs::copy(&c, &idx).is_err() {
                continue;
            }
            match Self::open(dir, cfg.clone()) {
                Ok(mut s) if s.deep_check().is_ok() => match s.reconcile() {
                    Ok(n) => return Ok((s, StoreRecovery { action: StoreRecoveryAction::RestoredBackup(c), damaged_moved_to: moved, reason: Some(reason), entries_marked_lost: n })),
                    Err(_) => {
                        drop(s);
                        move_aside(&idx);
                    }
                },
                _ => {
                    move_aside(&idx);
                }
            }
        }
        let s = Self::open(dir, cfg)?;
        Ok((s, StoreRecovery { action: StoreRecoveryAction::Recreated, damaged_moved_to: moved, reason: Some(reason), entries_marked_lost: 0 }))
    }
}
