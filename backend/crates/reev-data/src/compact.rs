//! Size and compaction policy for the Rust-owned SQLite stores (recall, fts, snapshot index).
//!
//! One policy drives every store: checkpoint the WAL (truncating it back), then VACUUM the main file
//! when enough space is actually reclaimable. Call it from idle/background maintenance, not on the
//! request path: VACUUM rewrites the whole file. The defaults are proposals, not values from the TS
//! source.
use rusqlite::Connection;
use std::path::Path;

/// When compaction does what. Defaults: vacuum a file of at least 1 MiB when a quarter of it is free
/// pages, and always truncate the WAL after checkpointing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompactPolicy {
    /// Files smaller than this are never vacuumed (the rewrite costs more than it saves).
    pub vacuum_min_bytes: u64,
    /// Vacuum only when free pages are at least this fraction of the file (0..1).
    pub vacuum_free_ratio: f64,
    /// Checkpoint the WAL in TRUNCATE mode (resets it to zero) instead of PASSIVE.
    pub wal_truncate: bool,
}
impl Default for CompactPolicy {
    fn default() -> Self {
        Self { vacuum_min_bytes: 1024 * 1024, vacuum_free_ratio: 0.25, wal_truncate: true }
    }
}

/// What one `compact_database` pass did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompactReport {
    /// WAL frames before the checkpoint.
    pub wal_frames: i64,
    /// Frames moved into the main file by the checkpoint.
    pub wal_checkpointed: i64,
    /// Whether VACUUM ran.
    pub vacuumed: bool,
    /// Free pages before the decision.
    pub free_pages: u64,
    /// Total pages before the decision.
    pub page_count: u64,
    /// Main-file size before, 0 for an in-memory database.
    pub bytes_before: u64,
    /// Main-file size after, 0 for an in-memory database.
    pub bytes_after: u64,
}

/// One checkpoint pass. Counts come from a PASSIVE checkpoint (TRUNCATE reports zeros even when it does
/// the work); TRUNCATE then resets the WAL when the policy asks for it.
fn checkpoint(db: &Connection, policy: &CompactPolicy, rep: &mut CompactReport) -> rusqlite::Result<()> {
    let (frames, ckpt): (i64, i64) = db.query_row("PRAGMA wal_checkpoint(PASSIVE)", [], |r| Ok((r.get(1)?, r.get(2)?)))?;
    rep.wal_frames += frames;
    rep.wal_checkpointed += ckpt;
    if policy.wal_truncate {
        db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| Ok((r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))?;
    }
    Ok(())
}

/// Apply the policy to one open database: WAL checkpoint, then VACUUM when the free-page ratio and
/// size say it pays. Must not be called inside a transaction (VACUUM forbids it). `path` is the main
/// database file, or None for an in-memory database (sizes are then reported as 0).
pub fn compact_database(db: &Connection, path: Option<&Path>, policy: &CompactPolicy) -> rusqlite::Result<CompactReport> {
    let mut rep = CompactReport::default();
    checkpoint(db, policy, &mut rep)?;
    rep.page_count = db.query_row("PRAGMA page_count", [], |r| r.get::<_, i64>(0))? as u64;
    rep.free_pages = db.query_row("PRAGMA freelist_count", [], |r| r.get::<_, i64>(0))? as u64;
    rep.bytes_before = path.and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
    let big_enough = rep.bytes_before >= policy.vacuum_min_bytes || path.is_none();
    let worth_it = rep.page_count > 0 && rep.free_pages as f64 >= policy.vacuum_free_ratio * rep.page_count as f64;
    if big_enough && worth_it {
        db.execute_batch("VACUUM")?;
        rep.vacuumed = true;
        // In WAL mode the vacuumed pages land in the WAL; a second checkpoint applies the shrink to the
        // main file (and TRUNCATE keeps the WAL at zero).
        checkpoint(db, policy, &mut rep)?;
    }
    rep.bytes_after = path.and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
    Ok(rep)
}
