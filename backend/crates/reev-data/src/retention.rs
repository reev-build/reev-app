//! Retention for directories of regenerable files: migration backups, index backups, exports, logs.
//! Order: age first, then the total size cap (oldest first). The newest `keep_min` files are never removed,
//! so a policy can never delete the only recent backup. Files that do not match `suffix` are ignored.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// What to keep in one directory. Age is applied first, then the size cap, oldest first.
#[derive(Debug, Clone)]
pub struct Policy {
    /// Remove files older than this. `None` disables the age rule.
    pub max_age: Option<Duration>,
    /// Remove oldest files until the total is at most this many bytes. `None` disables the size rule.
    pub max_total_bytes: Option<u64>,
    /// Never remove the newest this many matching files.
    pub keep_min: usize,
    /// Only files whose name ends with this are considered ("" = all regular files).
    pub suffix: &'static str,
}

impl Policy {
    /// `pre-vN-to-vM.sqlite` copies written by the migrator before an upgrade: keep 2 newest, 60 days, 256 MB.
    pub const MIGRATION_BACKUPS: Policy = Policy { max_age: Some(Duration::from_secs(60 * 86_400)), max_total_bytes: Some(256 << 20), keep_min: 2, suffix: ".sqlite" };
    /// Export files made by the app (user-visible): never auto-delete the newest 5, 90 days, 1 GB.
    pub const EXPORTS: Policy = Policy { max_age: Some(Duration::from_secs(90 * 86_400)), max_total_bytes: Some(1 << 30), keep_min: 5, suffix: "" };
    /// Rolling log files: 14 days, 50 MB total, keep the newest 2 (the active one is always newest).
    pub const LOGS: Policy = Policy { max_age: Some(Duration::from_secs(14 * 86_400)), max_total_bytes: Some(50 << 20), keep_min: 2, suffix: ".log" };
}

/// What a prune did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Paths removed.
    pub removed: Vec<PathBuf>,
    /// Bytes freed by the removed files.
    pub bytes_freed: u64,
    /// Bytes in the matching files that remain.
    pub bytes_left: u64,
}

/// Prune dir.
pub fn prune_dir(dir: &Path, p: &Policy, now: SystemTime) -> std::io::Result<Report> {
    let mut files: Vec<(PathBuf, SystemTime, u64)> = vec![];
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Report::default()),
        Err(e) => return Err(e),
    };
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        if !md.is_file() || !e.file_name().to_string_lossy().ends_with(p.suffix) {
            continue;
        }
        files.push((e.path(), md.modified().unwrap_or(now), md.len()));
    }
    files.sort_by(|a, b| b.1.cmp(&a.1).then(b.0.cmp(&a.0))); // newest first
    let mut rep = Report::default();
    let mut total: u64 = files.iter().map(|f| f.2).sum();
    let drop = |i: usize, files: &Vec<(PathBuf, SystemTime, u64)>, total: &mut u64, rep: &mut Report| {
        if std::fs::remove_file(&files[i].0).is_ok() {
            *total -= files[i].2;
            rep.bytes_freed += files[i].2;
            rep.removed.push(files[i].0.clone());
            true
        } else {
            false
        }
    };
    let n = files.len();
    // oldest first, never touching the newest keep_min
    for i in (p.keep_min..n).rev() {
        let too_old = p.max_age.is_some_and(|a| now.duration_since(files[i].1).unwrap_or_default() > a);
        let over = p.max_total_bytes.is_some_and(|c| total > c);
        if too_old || over {
            drop(i, &files, &mut total, &mut rep);
        }
    }
    rep.bytes_left = total;
    Ok(rep)
}
