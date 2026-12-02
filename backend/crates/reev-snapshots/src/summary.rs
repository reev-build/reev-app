//! Turn summary: what a turn changed, computed from the turn's snapshot (before) against the files now on disk.
use crate::{relative_in_root, EntryState, Result, SnapshotId, SnapshotStore};
use sha2::{Digest, Sha256};
use similar::{ChangeTag, TextDiff};
use std::fs;
use std::path::PathBuf;

/// Files above this many lines per side are not line-diffed (counts reported as None).
pub const MAX_DIFF_LINES: usize = 50_000;

/// Kind of change of a path since the snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// Did not exist at snapshot time, exists now.
    Added,
    /// Exists in both and the content differs.
    Modified,
    /// Existed at snapshot time, gone now.
    Deleted,
    /// Identical to the snapshot.
    Unchanged,
    /// Snapshot has no before-bytes (skipped/oversize): the change cannot be measured or undone.
    Unknown,
}

/// Change of one path since the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// Workspace-relative path.
    pub path: String,
    /// Kind of change.
    pub kind: ChangeKind,
    /// None for binary, unknown, or too-large files.
    pub added: Option<usize>,
    /// Lines removed; `None` when unmeasured.
    pub removed: Option<usize>,
    /// The content is binary.
    pub binary: bool,
    /// File is over the size cap now or was not captured; rewind cannot undo it.
    pub oversize: bool,
    /// Explicit skipped marker from the snapshot (reason), so the summary never hides an uncaptured file.
    pub skipped_reason: Option<String>,
}

/// Summary of a turn's changes against the current files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnSummary {
    /// Per-file changes.
    pub files: Vec<FileChange>,
    /// Files with a change.
    pub changed_files: usize,
    /// Total lines added.
    pub added: usize,
    /// Total lines removed.
    pub removed: usize,
    /// Binary files changed.
    pub binary_files: usize,
    /// Files whose line counts could not be measured.
    pub unmeasured_files: usize,
}

fn is_binary(b: &[u8]) -> bool {
    b[..b.len().min(8000)].contains(&0) || std::str::from_utf8(b).is_err()
}

fn count(before: &str, after: &str) -> Option<(usize, usize)> {
    if before.lines().count() > MAX_DIFF_LINES || after.lines().count() > MAX_DIFF_LINES {
        return None;
    }
    let d = TextDiff::from_lines(before, after);
    let (mut a, mut r) = (0, 0);
    for c in d.iter_all_changes() {
        match c.tag() {
            ChangeTag::Insert => a += 1,
            ChangeTag::Delete => r += 1,
            ChangeTag::Equal => {}
        }
    }
    Some((a, r))
}

impl SnapshotStore {
    /// Summary of the snapshot for (session, turn) against the current files. None if the turn has no snapshot.
    pub fn turn_summary(&self, session_id: &str, turn_id: &str) -> Result<Option<TurnSummary>> {
        match self.find(session_id, turn_id)? {
            Some(id) => Ok(Some(self.snapshot_summary(id)?)),
            None => Ok(None),
        }
    }

    /// Id of the snapshot for `(session_id, turn_id)`, if one exists.
    pub fn find(&self, session_id: &str, turn_id: &str) -> Result<Option<SnapshotId>> {
        use rusqlite::OptionalExtension;
        Ok(self.db.query_row("SELECT id FROM snapshots WHERE session_id=? AND turn_id=?", rusqlite::params![session_id, turn_id], |r| r.get::<_, i64>(0)).optional()?.map(SnapshotId))
    }

    /// Compare snapshot `id` with the current files in its workspace root.
    pub fn snapshot_summary(&self, id: SnapshotId) -> Result<TurnSummary> {
        let d = self.get(id)?;
        let root = PathBuf::from(&d.info.workspace_root);
        let mut sum = TurnSummary::default();
        for e in &d.entries {
            let mut fc = FileChange { path: e.path.clone(), kind: ChangeKind::Unchanged, added: Some(0), removed: Some(0), binary: false, oversize: false, skipped_reason: None };
            let cur_path = relative_in_root(&root, std::path::Path::new(&e.path)).map(|r| root.join(r)).ok();
            let cur: Option<Vec<u8>> = cur_path.as_ref().and_then(|p| match fs::symlink_metadata(p) {
                Ok(m) if m.is_file() => fs::read(p).ok(),
                _ => None,
            });
            match e.state {
                EntryState::Skipped => {
                    fc.kind = ChangeKind::Unknown;
                    fc.added = None;
                    fc.removed = None;
                    fc.oversize = e.reason.as_deref().is_some_and(|r| r.starts_with("larger than"));
                    fc.skipped_reason = e.reason.clone().or(Some("skipped".into()));
                    fc.binary = cur.as_deref().is_some_and(is_binary);
                }
                EntryState::Absent => match &cur {
                    None => {}
                    Some(c) => {
                        fc.kind = ChangeKind::Added;
                        fc.binary = is_binary(c);
                        fc.oversize = c.len() as u64 > self.cfg.max_file_bytes;
                        if fc.binary {
                            fc.added = None;
                            fc.removed = None;
                        } else {
                            let t = String::from_utf8_lossy(c);
                            fc.added = Some(t.lines().count());
                            fc.removed = Some(0);
                        }
                    }
                },
                EntryState::File => {
                    let before = self.read_object(e.hash.as_deref().unwrap_or_default())?;
                    match (&before, &cur) {
                        (None, _) => {
                            fc.kind = ChangeKind::Unknown;
                            fc.added = None;
                            fc.removed = None;
                            fc.skipped_reason = Some("before object missing or corrupt".into());
                        }
                        (Some(b), None) => {
                            fc.kind = ChangeKind::Deleted;
                            fc.binary = is_binary(b);
                            if fc.binary {
                                fc.added = None;
                                fc.removed = None;
                            } else {
                                fc.removed = Some(String::from_utf8_lossy(b).lines().count());
                            }
                        }
                        (Some(b), Some(c)) => {
                            if hex::encode(Sha256::digest(c)) != e.hash.clone().unwrap_or_default() {
                                fc.kind = ChangeKind::Modified;
                                fc.binary = is_binary(b) || is_binary(c);
                                fc.oversize = c.len() as u64 > self.cfg.max_file_bytes;
                                if fc.binary {
                                    fc.added = None;
                                    fc.removed = None;
                                } else {
                                    let (bt, ct) = (String::from_utf8_lossy(b), String::from_utf8_lossy(c));
                                    match count(&bt, &ct) {
                                        Some((a, r)) => {
                                            fc.added = Some(a);
                                            fc.removed = Some(r);
                                        }
                                        None => {
                                            fc.added = None;
                                            fc.removed = None;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            if fc.kind != ChangeKind::Unchanged {
                sum.changed_files += 1;
            }
            if fc.binary {
                sum.binary_files += 1;
            }
            if fc.kind == ChangeKind::Unknown || (fc.added.is_none() && !fc.binary && fc.kind != ChangeKind::Unchanged) {
                sum.unmeasured_files += 1;
            }
            sum.added += fc.added.unwrap_or(0);
            sum.removed += fc.removed.unwrap_or(0);
            sum.files.push(fc);
        }
        Ok(sum)
    }

    /// Unified diff (before -> now) of the turn's text files, `--- a/path` / `+++ b/path` headers, for review UIs and
    /// `scan_diff`. Binary, skipped and unchanged files are omitted. Output is capped at `max_bytes` (truncated flag).
    pub fn turn_diff(&self, id: SnapshotId, max_bytes: usize) -> Result<(String, bool)> {
        let d = self.get(id)?;
        let root = PathBuf::from(&d.info.workspace_root);
        let mut out = String::new();
        for e in &d.entries {
            let before: Option<Vec<u8>> = match e.state {
                EntryState::Skipped => continue,
                EntryState::Absent => None,
                EntryState::File => match self.read_object(e.hash.as_deref().unwrap_or_default())? {
                    Some(b) => Some(b),
                    None => continue,
                },
            };
            let cur = relative_in_root(&root, std::path::Path::new(&e.path)).ok().map(|r| root.join(r)).and_then(|p| match fs::symlink_metadata(&p) {
                Ok(m) if m.is_file() => fs::read(&p).ok(),
                _ => None,
            });
            if before == cur || before.as_deref().is_some_and(is_binary) || cur.as_deref().is_some_and(is_binary) {
                continue;
            }
            let bt = before.as_deref().map(String::from_utf8_lossy).unwrap_or_default().to_string();
            let ct = cur.as_deref().map(String::from_utf8_lossy).unwrap_or_default().to_string();
            let old = if before.is_some() { format!("a/{}", e.path) } else { "/dev/null".to_string() };
            let new = if cur.is_some() { format!("b/{}", e.path) } else { "/dev/null".to_string() };
            let diff = TextDiff::from_lines(&bt, &ct);
            let u = diff.unified_diff().context_radius(3).header(&old, &new).to_string();
            if out.len() + u.len() > max_bytes {
                return Ok((out, true));
            }
            out.push_str(&u);
        }
        Ok((out, false))
    }
}
