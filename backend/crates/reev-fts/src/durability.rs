//! Crash safety and recovery for the FTS database.
//!
//! * `open` uses WAL + synchronous=NORMAL: a killed process (SIGKILL, OOM, Android low-memory kill) never
//!   corrupts the file; the last transactions may be lost only on power loss, which is fine because the
//!   index is derived data and `sync_from_cli` rebuilds it.
//! * `maintenance` is the WAL checkpoint policy (call when the app goes to background / on idle).
//! * `open_recovering` is the corruption path: integrity check fails -> move the bad file aside -> restore the
//!   newest backup that passes the check -> else start empty and ask the caller to re-sync.
use rusqlite::OptionalExtension;
use crate::{FtsError, FtsIndex, Result};
use reev_data::rust_migrations::MigrationError;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Backups kept by `backup_rotating`.
pub const KEEP_BACKUPS: usize = 3;
/// The WAL file is truncated back to this size after a checkpoint (bytes).
pub const WAL_SIZE_LIMIT: i64 = 16 * 1024 * 1024;

/// WAL checkpoint mode for [`FtsIndex::maintenance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointMode {
    /// Never blocks writers; may leave frames in the WAL.
    Passive,
    /// Waits for readers, then resets and truncates the WAL file to zero bytes.
    Truncate,
}

/// What `open_recovering` did about the database file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    /// The database was healthy.
    None,
    /// The database was damaged; this backup replaced it.
    RestoredBackup(PathBuf),
    /// The database was damaged and no usable backup existed; an empty index was created.
    /// The caller must run `sync_from_cli` (the index is derived data).
    Recreated,
}

/// Result of opening with corruption recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// What was done.
    pub action: RecoveryAction,
    /// Where the damaged file was moved (kept for diagnostics; delete after a few days).
    pub damaged_moved_to: Option<PathBuf>,
    /// Why the file was judged damaged, if it was.
    pub reason: Option<String>,
}
impl Recovery {
    /// True when the index is derived data that must be refilled from the CLI store (anything but a healthy open).
    pub fn needs_resync(&self) -> bool {
        !matches!(self.action, RecoveryAction::None)
    }
}

/// `quick_check` of the whole file (b-trees, indexes). Err text when damaged.
fn file_check(path: &Path) -> std::result::Result<(), String> {
    let db = Connection::open(path).map_err(|e| e.to_string())?;
    let mut st = db.prepare("PRAGMA quick_check").map_err(|e| e.to_string())?;
    let rows: Vec<String> = st.query_map([], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())?.collect::<std::result::Result<_, _>>().map_err(|e| e.to_string())?;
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
    let moved = std::fs::rename(path, &dest).is_ok();
    for sfx in ["-wal", "-shm"] {
        let side = path.with_file_name(format!("{name}{sfx}"));
        let _ = std::fs::remove_file(side);
    }
    moved.then_some(dest)
}

impl FtsIndex {
    /// Full health check: SQLite `quick_check` plus the FTS5 integrity check and the row-count cross-check.
    pub fn deep_check(&self) -> Result<()> {
        let rows: Vec<String> = self.db.prepare("PRAGMA quick_check")?.query_map([], |r| r.get::<_, String>(0))?.collect::<std::result::Result<_, _>>()?;
        if !(rows.len() == 1 && rows[0] == "ok") {
            return Err(FtsError::Integrity(rows.join("; ")));
        }
        self.integrity_check()
    }

    /// WAL checkpoint. Returns (frames in WAL, frames checkpointed).
    pub fn wal_checkpoint(&self, mode: CheckpointMode) -> Result<(i64, i64)> {
        let m = match mode {
            CheckpointMode::Passive => "PASSIVE",
            CheckpointMode::Truncate => "TRUNCATE",
        };
        Ok(self.db.query_row(&format!("PRAGMA wal_checkpoint({m})"), [], |r| Ok((r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?)
    }

    /// Idle / background maintenance: merge FTS segments, then truncate the WAL.
    pub fn maintenance(&mut self) -> Result<()> {
        self.optimize()?;
        self.wal_checkpoint(CheckpointMode::Truncate)?;
        Ok(())
    }

    /// Backup into `dir` as `auto-<unix secs>.sqlite` and keep the newest `KEEP_BACKUPS`. The backup is
    /// verified before older ones are deleted. Returns the new backup path.
    pub fn backup_rotating(&self, dir: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(dir)?;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let mut dest = dir.join(format!("auto-{ts:012}.sqlite"));
        let mut n = 0;
        while dest.exists() {
            n += 1;
            dest = dir.join(format!("auto-{ts:012}-{n}.sqlite"));
        }
        self.backup_database(&dest)?;
        if let Err(e) = file_check(&dest) {
            let _ = std::fs::remove_file(&dest);
            return Err(FtsError::Integrity(format!("new backup failed its check: {e}")));
        }
        let mut autos: Vec<PathBuf> = std::fs::read_dir(dir)?.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("auto-") && n.to_string_lossy().ends_with(".sqlite"))).collect();
        autos.sort();
        while autos.len() > KEEP_BACKUPS {
            let _ = std::fs::remove_file(autos.remove(0));
        }
        Ok(dest)
    }

    /// `open`, but a damaged database is repaired instead of returned as an error. Errors that are not damage
    /// (a newer schema than this build, a tampered migration ledger, permissions) are still returned and the
    /// file is left alone.
    ///
    /// The full integrity check (`quick_check` + FTS integrity + row checksums) costs ~15-30 ms per MiB, so
    /// it does not run on every start. It runs when
    ///   - the unclean-shutdown marker (`<name>.open` next to the database) is present: the previous process
    ///     died without closing, so the file is untrusted; or
    ///   - the last successful full check is older than [`FULL_CHECK_INTERVAL_SECS`]; or
    ///   - no check was ever recorded (first start, upgraded build, lost stamp).
    ///
    /// Otherwise a plain `open` is enough: SQLite's own page checks catch structural damage on read, and the
    /// weekly check bounds how long silent damage can hide. The marker is removed on clean drop, so the
    /// default for any ambiguous state is the full check.
    pub fn open_recovering(path: &Path) -> Result<(Self, Recovery)> {
        let healthy = || Recovery { action: RecoveryAction::None, damaged_moved_to: None, reason: None };
        let reason: Option<String>;
        let marker = marker_path(path);
        let unclean = marker.exists();
        // Stamp this run as open. Removed only by a clean Drop: if we die, the next start runs the full check.
        let _ = std::fs::write(&marker, now_secs().to_string());
        if !path.exists() {
            let mut ix = Self::open(path)?;
            stamp_last_check(&ix);
            ix.marker = Some(marker);
            return Ok((ix, healthy()));
        }
        if unclean {
            match file_check(path) {
                Err(e) => reason = Some(e),
                Ok(()) => match Self::open(path) {
                    Ok(mut ix) => match ix.deep_check() {
                        Ok(()) => {
                            stamp_last_check(&ix);
                            ix.marker = Some(marker);
                            return Ok((ix, healthy()));
                        }
                        Err(e) => reason = Some(e.to_string()),
                    },
                    Err(e) if is_damage(&e) => reason = Some(e.to_string()),
                    Err(e) => return Err(e),
                },
            }
        } else {
            match Self::open(path) {
                Err(e) if is_damage(&e) => reason = Some(e.to_string()),
                Err(e) => return Err(e),
                Ok(mut ix) => {
                    let due = last_check(&ix).map(|t| now_secs().saturating_sub(t) > FULL_CHECK_INTERVAL_SECS).unwrap_or(true);
                    if !due {
                        ix.marker = Some(marker);
                        return Ok((ix, healthy()));
                    }
                    match ix.deep_check() {
                        Ok(()) => {
                            stamp_last_check(&ix);
                            ix.marker = Some(marker);
                            return Ok((ix, healthy()));
                        }
                        Err(e) => reason = Some(e.to_string()),
                    }
                }
            }
        }
        let moved = move_aside(path);
        let dir = path.parent().map(|p| p.join("fts-backups"));
        let mut cands: Vec<PathBuf> = vec![];
        if let Some(d) = &dir {
            if let Ok(rd) = std::fs::read_dir(d) {
                cands = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "sqlite")).collect();
            }
        }
        // newest first by modification time
        cands.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
        for c in cands {
            if file_check(&c).is_err() || std::fs::copy(&c, path).is_err() {
                continue;
            }
            match Self::open(path) {
                Ok(mut ix) if ix.deep_check().is_ok() => {
                    stamp_last_check(&ix);
                    ix.marker = Some(marker);
                    return Ok((ix, Recovery { action: RecoveryAction::RestoredBackup(c), damaged_moved_to: moved, reason }));
                }
                _ => {
                    move_aside(path);
                }
            }
        }
        let mut ix = Self::open(path)?;
        stamp_last_check(&ix);
        ix.marker = Some(marker);
        Ok((ix, Recovery { action: RecoveryAction::Recreated, damaged_moved_to: moved, reason }))
    }
}

/// How often the full integrity check runs at most on clean restarts.
pub const FULL_CHECK_INTERVAL_SECS: u64 = 7 * 24 * 3600;

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The unclean-shutdown marker lives next to the database as `<name>.open`.
fn marker_path(path: &Path) -> std::path::PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    path.with_file_name(format!("{name}.open"))
}

fn last_check(ix: &FtsIndex) -> Option<u64> {
    ix.db.query_row("SELECT value FROM meta WHERE key='last_full_check'", [], |r| r.get::<_, String>(0)).optional().ok().flatten().and_then(|v| v.parse().ok())
}

fn stamp_last_check(ix: &FtsIndex) {
    let _ = ix.db.execute(
        "INSERT INTO meta(key,value) VALUES('last_full_check',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        [now_secs().to_string()],
    );
}

fn is_damage(e: &FtsError) -> bool {
    // A torn file is usually first touched by the migration's own queries, which wrap the SQLite error, so a
    // classification that only looked at `FtsError::Sql` treated corruption as an ordinary failure: the
    // recovering open returned it instead of moving the file aside, and the caller lost the whole store for
    // the life of the process.
    match e {
        FtsError::Sql(e) => is_damage_sql(e),
        FtsError::Migration(MigrationError::Sql(e)) => is_damage_sql(e),
        FtsError::Migration(MigrationError::Failed { source, .. }) => is_damage_sql(source),
        _ => false,
    }
}

fn is_damage_sql(e: &rusqlite::Error) -> bool {
    use rusqlite::ffi::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e, rusqlite::Error::SqliteFailure(f, _) if f.code == DatabaseCorrupt || f.code == NotADatabase)
}
