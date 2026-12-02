//! Read API for the review UI: what did turn X change, with hashes, line counts, unified diffs and
//! pre-images. Three sources of truth are merged per turn:
//!  * Snapshot: paths the agent's edit tools recorded (`snapshot_before_edit` / `record_after_edit`).
//!  * Bash:     paths that differ between the turn-start and turn-end "temp tree" but were not recorded.
//!  * Git:      like Bash, but the turn also moved HEAD (commit/checkout/pull/reset) and the path differs between the old and the new HEAD.
//!
//! The temp tree is a git tree built with a throw-away index (git workspaces) or a native size/mtime/sha256
//! manifest (no git). Call `begin_turn` before the turn runs and `end_turn` after it; without them only
//! Snapshot entries are reported. All hashes are sha256 of the file bytes.
use crate::gitx::{self, Blob, CatFile};
use crate::manifest::{self, Manifest};
use crate::{relative_in_root, escapes_root, EntryState, Error, Result, SnapshotId, SnapshotStore};
use rusqlite::{params, OptionalExtension};
use sha2::{Digest, Sha256};
use similar::{ChangeTag, TextDiff};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

/// Kind of change to a file in a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    /// File did not exist before the turn.
    Added,
    /// Text file changed.
    Modified,
    /// File existed before and is gone now.
    Deleted,
    /// File moved; see `old_path`.
    Renamed,
    /// Binary content (any add/modify/delete); see `pre_exists` / `post_exists` for which.
    Binary,
}
/// Where a file entry was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeSource {
    /// A before-edit snapshot recorded it.
    Snapshot,
    /// Detected by comparing trees around a shell command.
    Bash,
    /// Detected through the git temp tree.
    Git,
}
/// How shell-made changes are detected for a turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BashDetection {
    /// Temp tree is a git tree.
    Git,
    /// Native manifest (no git): bash-made changes have no pre-image.
    Manifest,
    /// `begin_turn` was never called: only Snapshot entries are reported.
    None,
}

/// One changed file of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEntry {
    /// Workspace-relative path (new path for renames).
    pub path: String,
    /// Previous path for renames.
    pub old_path: Option<String>,
    /// Kind of change.
    pub status: FileStatus,
    /// Lines added. Valid only when `counts_known`.
    pub added: u64,
    /// Lines removed. Valid only when `counts_known`.
    pub removed: u64,
    /// False when the counts could not be computed (no pre-image, or file over the count cap).
    pub counts_known: bool,
    /// Hash of the content before the turn, if known.
    pub pre_hash: Option<String>,
    /// Hash of the content after the turn, if known.
    pub post_hash: Option<String>,
    /// The file existed before the turn.
    pub pre_exists: bool,
    /// The file exists after the turn.
    pub post_exists: bool,
    /// How the change was found.
    pub source: ChangeSource,
    /// Whether `file_pre_image` / `file_diff` can return the old content.
    pub pre_available: bool,
}

/// Identifies a recorded turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnRef {
    /// Session id.
    pub session_id: String,
    /// Turn id.
    pub turn_id: String,
    /// Workspace root as recorded.
    pub workspace_root: String,
    /// Edit snapshot of this turn, if any.
    pub snapshot_id: Option<SnapshotId>,
    /// True when a tree (git tree or manifest) was captured at turn start.
    pub tree_captured: bool,
    /// Turn start time, epoch milliseconds.
    pub started_ms: i64,
}

/// All changed files of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFiles {
    /// The turn.
    pub turn: TurnRef,
    /// Workspace path the turn ran in.
    pub workspace_path: String,
    /// The workspace is inside a git repository.
    pub has_git_repo: bool,
    /// How shell-made changes were detected.
    pub bash_detection: BashDetection,
    /// Changed files.
    pub files: Vec<FileEntry>,
    /// The manifest hit its file cap: bash-made changes may be incomplete.
    pub truncated: bool,
    /// Other sessions that reuse the same turn id (the newest one was used). Pass a session to pick.
    pub other_sessions: Vec<String>,
    /// Free-text notes about limits of this result.
    pub notes: Vec<String>,
}
/// A unified diff for one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// Git-style unified diff text.
    pub diff: String,
}
/// File content as it was before the turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreImage {
    /// False when the file did not exist before the turn (content is empty).
    pub existed: bool,
    /// Bytes of the old content; empty when `existed` is false.
    pub content: Vec<u8>,
}
impl PreImage {
    /// `content` encoded as base64.
    pub fn content_base64(&self) -> String {
        base64(&self.content)
    }
}

/// Selects a turn by id, optionally narrowed to a session.
#[derive(Debug, Clone, Copy)]
pub struct TurnSel<'a> {
    /// Turn id.
    pub turn_id: &'a str,
    /// Session id, to pick one when the turn id was reused.
    pub session_id: Option<&'a str>,
}
impl<'a> TurnSel<'a> {
    /// Select by turn id alone.
    pub fn new(turn_id: &'a str) -> Self {
        Self { turn_id, session_id: None }
    }
    /// Narrow to a session.
    pub fn session(mut self, s: &'a str) -> Self {
        self.session_id = Some(s);
        self
    }
}

/// What `begin_turn` captured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnBegin {
    /// Detection method that will be used.
    pub detection: BashDetection,
    /// True when the manifest hit its file cap.
    pub truncated: bool,
    /// Note for the caller, if any.
    pub note: Option<String>,
}

/// Read side of the turn recorder.
pub trait SnapshotsRead {
    /// turnId -> (session, workspace, turn) mappings, newest first. More than one entry means the id was reused.
    fn find_turn(&self, turn_id: &str) -> Result<Vec<TurnRef>>;
    /// Newest turn for a session (by start time), or None when the session has none.
    fn latest_turn(&self, session_id: &str) -> Result<Option<TurnRef>>;
    /// Changed files of a turn.
    fn turn_files(&self, sel: &TurnSel) -> Result<TurnFiles>;
    /// Unified git-style diff for one file (new path for renames). Any size.
    fn file_diff(&self, sel: &TurnSel, path: &str) -> Result<FileDiff>;
    /// Content before the turn (new path for renames).
    fn file_pre_image(&self, sel: &TurnSel, path: &str) -> Result<PreImage>;
}

// ---------- internals ----------

const COUNT_CAP: usize = 8 * 1024 * 1024;
const EMPTY_SHA: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

#[derive(Debug, Clone)]
enum Pre {
    Absent,
    Object(String),
    Blob(String),
    Unavailable,
}
#[derive(Debug, Clone)]
enum Post {
    Absent,
    Disk,
    Blob(String),
}
#[derive(Debug, Clone)]
struct Item {
    path: String,
    old_path: Option<String>,
    source: ChangeSource,
    pre: Pre,
    post: Post,
    pre_hash: Option<String>,
    post_hash: Option<String>,
    pre_exists: bool,
    post_exists: bool,
}
enum Loaded {
    Bytes(Vec<u8>),
    Absent,
    Unavailable,
}

struct TurnRow {
    mode: String,
    start_tree: Option<String>,
    start_head: Option<String>,
    end_tree: Option<String>,
    end_head: Option<String>,
    start_manifest: Option<Manifest>,
    end_manifest: Option<Manifest>,
    truncated: bool,
}

fn sha(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}
fn is_binary(b: &[u8]) -> bool {
    b[..b.len().min(8000)].contains(&0)
}
fn count_lines(b: &[u8]) -> u64 {
    if b.is_empty() {
        return 0;
    }
    let n = b.iter().filter(|c| **c == b'\n').count() as u64;
    if b.ends_with(b"\n") { n } else { n + 1 }
}
fn ref_prefix(session: &str, turn: &str) -> String {
    let h = hex::encode(Sha256::digest(format!("{session}\0{turn}").as_bytes()));
    format!("refs/reev/turns/{}", &h[..32])
}
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

fn disk_read(root: &Path, rel: &str) -> Option<Vec<u8>> {
    let r = relative_in_root(root, Path::new(rel)).ok()?;
    if escapes_root(root, &r) {
        return None;
    }
    let abs = root.join(&r);
    let md = std::fs::symlink_metadata(&abs).ok()?;
    if !md.is_file() {
        return None;
    }
    std::fs::read(abs).ok()
}

impl SnapshotStore {
    pub(crate) fn init_turn_tables(db: &rusqlite::Connection) -> Result<()> {
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS turns(
               session_id TEXT NOT NULL, turn_id TEXT NOT NULL, workspace_root TEXT NOT NULL,
               started_ms INTEGER NOT NULL, ended_ms INTEGER, mode TEXT NOT NULL,
               start_tree TEXT, start_head TEXT, end_tree TEXT, end_head TEXT,
               start_manifest TEXT, end_manifest TEXT, truncated INTEGER NOT NULL DEFAULT 0,
               PRIMARY KEY(session_id, turn_id));
             CREATE INDEX IF NOT EXISTS turns_turn ON turns(turn_id);
             CREATE INDEX IF NOT EXISTS turns_started ON turns(started_ms);",
        )?;
        Ok(())
    }

    /// Capture the turn-start temp tree. Same (session, turn) twice keeps the first capture.
    pub fn begin_turn(&mut self, session_id: &str, turn_id: &str, workspace_root: &Path) -> Result<TurnBegin> {
        let now = (self.clock)();
        let exists: bool = self.db.query_row("SELECT EXISTS(SELECT 1 FROM turns WHERE session_id=?1 AND turn_id=?2)", [session_id, turn_id], |r| r.get(0))?;
        if exists {
            let (mode, trunc): (String, bool) = self.db.query_row("SELECT mode, truncated FROM turns WHERE session_id=?1 AND turn_id=?2", [session_id, turn_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            return Ok(TurnBegin { detection: if mode == "git" { BashDetection::Git } else { BashDetection::Manifest }, truncated: trunc, note: Some("already begun".into()) });
        }
        let ws = workspace_root.to_string_lossy().to_string();
        let mut note = None;
        if gitx::detect(workspace_root) {
            match gitx::capture_tree(workspace_root, &self.dir.join("tmp")) {
                Ok(tree) => {
                    let head = gitx::head(workspace_root);
                    let _ = gitx::anchor(workspace_root, &format!("{}/start", ref_prefix(session_id, turn_id)), &tree);
                    self.db.execute(
                        "INSERT INTO turns(session_id,turn_id,workspace_root,started_ms,mode,start_tree,start_head) VALUES(?,?,?,?, 'git', ?,?)",
                        params![session_id, turn_id, ws, now, tree, head],
                    )?;
                    return Ok(TurnBegin { detection: BashDetection::Git, truncated: false, note: None });
                }
                Err(e) => note = Some(format!("git capture failed, using manifest: {e}")),
            }
        }
        let man = manifest::capture(workspace_root, None, self.cfg.max_file_bytes)?;
        let trunc = man.truncated;
        self.db.execute(
            "INSERT INTO turns(session_id,turn_id,workspace_root,started_ms,mode,start_manifest,truncated) VALUES(?,?,?,?, 'manifest', ?,?)",
            params![session_id, turn_id, ws, now, serde_json::to_string(&man).map_err(|e| Error::Git(e.to_string()))?, trunc],
        )?;
        Ok(TurnBegin { detection: BashDetection::Manifest, truncated: trunc, note })
    }

    /// Freeze the turn-end temp tree. Returns false when `begin_turn` never ran for this turn.
    pub fn end_turn(&mut self, session_id: &str, turn_id: &str) -> Result<bool> {
        let row = self.turn_row(session_id, turn_id)?;
        let Some(row) = row else { return Ok(false) };
        let ws: String = self.db.query_row("SELECT workspace_root FROM turns WHERE session_id=?1 AND turn_id=?2", [session_id, turn_id], |r| r.get(0))?;
        let wsp = PathBuf::from(&ws);
        let now = (self.clock)();
        if row.mode == "git" {
            let tree = gitx::capture_tree(&wsp, &self.dir.join("tmp"))?;
            let head = gitx::head(&wsp);
            let _ = gitx::anchor(&wsp, &format!("{}/end", ref_prefix(session_id, turn_id)), &tree);
            self.db.execute("UPDATE turns SET ended_ms=?3, end_tree=?4, end_head=?5 WHERE session_id=?1 AND turn_id=?2", params![session_id, turn_id, now, tree, head])?;
        } else {
            let man = manifest::capture(&wsp, row.start_manifest.as_ref(), self.cfg.max_file_bytes)?;
            let trunc = man.truncated || row.truncated;
            self.db.execute(
                "UPDATE turns SET ended_ms=?3, end_manifest=?4, truncated=?5 WHERE session_id=?1 AND turn_id=?2",
                params![session_id, turn_id, now, serde_json::to_string(&man).map_err(|e| Error::Git(e.to_string()))?, trunc],
            )?;
        }
        Ok(true)
    }

    fn turn_row(&self, session_id: &str, turn_id: &str) -> Result<Option<TurnRow>> {
        let r = self
            .db
            .query_row(
                "SELECT mode,start_tree,start_head,end_tree,end_head,start_manifest,end_manifest,truncated FROM turns WHERE session_id=?1 AND turn_id=?2",
                [session_id, turn_id],
                |r| {
                    let sm: Option<String> = r.get(5)?;
                    let em: Option<String> = r.get(6)?;
                    Ok(TurnRow {
                        mode: r.get(0)?,
                        start_tree: r.get(1)?,
                        start_head: r.get(2)?,
                        end_tree: r.get(3)?,
                        end_head: r.get(4)?,
                        start_manifest: sm.and_then(|s| serde_json::from_str(&s).ok()),
                        end_manifest: em.and_then(|s| serde_json::from_str(&s).ok()),
                        truncated: r.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(r)
    }

    /// Remove hidden git refs and rows of turn trees started before `cutoff_ms`.
    pub(crate) fn prune_turns(&mut self, cutoff_ms: i64) -> Result<usize> {
        let old: Vec<(String, String, String)> = self
            .db
            .prepare("SELECT session_id,turn_id,workspace_root FROM turns WHERE started_ms < ?")?
            .query_map([cutoff_ms], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<std::result::Result<_, _>>()?;
        for (s, t, ws) in &old {
            let p = ref_prefix(s, t);
            gitx::drop_ref(Path::new(ws), &format!("{p}/start"));
            gitx::drop_ref(Path::new(ws), &format!("{p}/end"));
        }
        Ok(self.db.execute("DELETE FROM turns WHERE started_ms < ?", [cutoff_ms])?)
    }

    /// Keep only the newest `max` turns (drops their anchoring git refs too).
    pub(crate) fn prune_turn_count(&mut self, max: u32) -> Result<usize> {
        let n: i64 = self.db.query_row("SELECT count(*) FROM turns", [], |r| r.get(0))?;
        if n <= max as i64 {
            return Ok(0);
        }
        let cutoff: i64 = self.db.query_row("SELECT started_ms FROM turns ORDER BY started_ms DESC, rowid DESC LIMIT 1 OFFSET ?1", [max as i64], |r| r.get(0))?;
        self.prune_turns(cutoff + 1)
    }

    fn resolve(&self, sel: &TurnSel) -> Result<(TurnRef, Vec<String>)> {
        let mut all = self.find_turn(sel.turn_id)?;
        if let Some(s) = sel.session_id {
            all.retain(|t| t.session_id == s);
        }
        if all.is_empty() {
            return Err(Error::NoSuchTurn(sel.turn_id.to_string()));
        }
        let first = all.remove(0);
        Ok((first, all.into_iter().map(|t| t.session_id).collect()))
    }

    fn build_items(&self, t: &TurnRef, notes: &mut Vec<String>) -> Result<(Vec<Item>, BashDetection, bool, bool)> {
        let ws = PathBuf::from(&t.workspace_root);
        let has_git = gitx::detect(&ws);
        let mut items: Vec<Item> = vec![];
        let mut seen: HashSet<String> = HashSet::new();
        // 1. snapshot entries
        if let Some(id) = t.snapshot_id {
            for e in self.get(id)?.entries {
                seen.insert(e.path.clone());
                let (pre, pre_hash, pre_exists) = match e.state {
                    EntryState::File => (Pre::Object(e.hash.clone().unwrap_or_default()), e.hash.clone(), true),
                    EntryState::Absent => (Pre::Absent, None, false),
                    EntryState::Skipped => {
                        notes.push(format!("{}: not captured before the edit ({})", e.path, e.reason.clone().unwrap_or_default()));
                        (Pre::Unavailable, None, true)
                    }
                };
                let (post_hash, post_exists) = if e.after_recorded {
                    (e.after_hash.clone(), e.after_hash.is_some())
                } else {
                    match disk_read(&ws, &e.path) {
                        Some(b) => (Some(sha(&b)), true),
                        None => (None, false),
                    }
                };
                if pre_hash.is_some() && pre_hash == post_hash || (!pre_exists && !post_exists) {
                    continue; // no net change
                }
                items.push(Item { path: e.path, old_path: None, source: ChangeSource::Snapshot, pre, post: if post_exists { Post::Disk } else { Post::Absent }, pre_hash, post_hash, pre_exists, post_exists });
            }
        }
        // 2. temp-tree differences
        let mut detection = BashDetection::None;
        let mut truncated = false;
        if let Some(row) = self.turn_row(&t.session_id, &t.turn_id)? {
            truncated = row.truncated;
            if row.mode == "git" {
                detection = BashDetection::Git;
                let start = row.start_tree.clone().unwrap_or_default();
                let end = match &row.end_tree {
                    Some(e) => e.clone(),
                    None => gitx::capture_tree(&ws, &self.dir.join("tmp"))?,
                };
                let end_head = if row.end_tree.is_some() { row.end_head.clone() } else { gitx::head(&ws) };
                let git_paths: HashSet<String> = if row.start_head != end_head {
                    match &end_head {
                        Some(eh) => gitx::names_between(&ws, row.start_head.as_deref().unwrap_or(gitx::EMPTY_TREE), eh).unwrap_or_default(),
                        None => HashSet::new(),
                    }
                } else {
                    HashSet::new()
                };
                let mut cat = CatFile::spawn(&ws)?;
                let cap = self.cfg.max_file_bytes;
                let hash_of = |oid: &str, cat: &mut CatFile| -> Result<Option<String>> {
                    Ok(match cat.get(oid, cap)? {
                        Blob::Bytes(b) => Some(sha(&b)),
                        _ => None,
                    })
                };
                for r in gitx::diff_raw(&ws, &start, &end)? {
                    if seen.contains(&r.path) || r.old_mode == "160000" || r.new_mode == "160000" {
                        continue;
                    }
                    let pre_exists = r.status != 'A';
                    let post_exists = r.status != 'D';
                    let pre_hash = if pre_exists { hash_of(&r.old_oid, &mut cat)? } else { None };
                    let post_hash = if post_exists { hash_of(&r.new_oid, &mut cat)? } else { None };
                    items.push(Item {
                        source: if git_paths.contains(&r.path) { ChangeSource::Git } else { ChangeSource::Bash },
                        pre: if pre_exists { Pre::Blob(r.old_oid.clone()) } else { Pre::Absent },
                        post: if post_exists { Post::Blob(r.new_oid.clone()) } else { Post::Absent },
                        path: r.path,
                        old_path: None,
                        pre_hash,
                        post_hash,
                        pre_exists,
                        post_exists,
                    });
                }
            } else if let Some(start) = &row.start_manifest {
                detection = BashDetection::Manifest;
                let end = match &row.end_manifest {
                    Some(e) => e.clone(),
                    None => manifest::capture(&ws, Some(start), self.cfg.max_file_bytes)?,
                };
                truncated |= end.truncated;
                for (p, a, b) in manifest::diff(start, &end) {
                    if seen.contains(&p) {
                        continue;
                    }
                    items.push(Item {
                        path: p,
                        old_path: None,
                        source: ChangeSource::Bash,
                        pre: if a.is_some() { Pre::Unavailable } else { Pre::Absent },
                        post: if b.is_some() { Post::Disk } else { Post::Absent },
                        pre_hash: a.and_then(|x| x.sha.clone()),
                        post_hash: b.and_then(|x| x.sha.clone()),
                        pre_exists: a.is_some(),
                        post_exists: b.is_some(),
                    });
                }
            }
        }
        // 3. exact-content renames: a Deleted and an Added path with the same non-empty sha256
        let mut deleted: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, it) in items.iter().enumerate() {
            if !it.post_exists && it.pre_exists {
                if let Some(h) = &it.pre_hash {
                    if h != EMPTY_SHA {
                        deleted.entry(h.clone()).or_default().push(i);
                    }
                }
            }
        }
        let mut drop_idx = HashSet::new();
        for i in 0..items.len() {
            if items[i].pre_exists || !items[i].post_exists {
                continue;
            }
            let Some(h) = items[i].post_hash.clone() else { continue };
            if let Some(list) = deleted.get_mut(&h) {
                if let Some(j) = list.pop() {
                    let (old, pre, ph) = (items[j].path.clone(), items[j].pre.clone(), items[j].pre_hash.clone());
                    items[i].old_path = Some(old);
                    items[i].pre = pre;
                    items[i].pre_hash = ph;
                    items[i].pre_exists = true;
                    drop_idx.insert(j);
                }
            }
        }
        let mut items: Vec<Item> = items.into_iter().enumerate().filter(|(i, _)| !drop_idx.contains(i)).map(|(_, x)| x).collect();
        items.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((items, detection, truncated, has_git))
    }

    fn load_pre(&self, ws: &Path, it: &Item, cat: &mut Option<CatFile>) -> Result<Loaded> {
        Ok(match &it.pre {
            Pre::Absent => Loaded::Absent,
            Pre::Unavailable => Loaded::Unavailable,
            Pre::Object(h) => match self.read_object(h)? {
                Some(b) => Loaded::Bytes(b),
                None => Loaded::Unavailable,
            },
            Pre::Blob(oid) => self.load_blob(ws, oid, cat)?,
        })
    }
    fn load_post(&self, ws: &Path, it: &Item, cat: &mut Option<CatFile>) -> Result<Loaded> {
        Ok(match &it.post {
            Post::Absent => Loaded::Absent,
            Post::Disk => match disk_read(ws, &it.path) {
                Some(b) => Loaded::Bytes(b),
                None => Loaded::Unavailable,
            },
            Post::Blob(oid) => self.load_blob(ws, oid, cat)?,
        })
    }
    fn load_blob(&self, ws: &Path, oid: &str, cat: &mut Option<CatFile>) -> Result<Loaded> {
        if cat.is_none() {
            *cat = Some(CatFile::spawn(ws)?);
        }
        Ok(match cat.as_mut().unwrap().get(oid, u64::MAX)? {
            Blob::Bytes(b) => Loaded::Bytes(b),
            _ => Loaded::Unavailable,
        })
    }

    fn find_item(&self, sel: &TurnSel, path: &str) -> Result<(TurnRef, PathBuf, Item)> {
        let (t, _) = self.resolve(sel)?;
        let mut notes = vec![];
        let (items, ..) = self.build_items(&t, &mut notes)?;
        let it = items.into_iter().find(|i| i.path == path || i.old_path.as_deref() == Some(path)).ok_or_else(|| Error::NoSuchFile(path.to_string()))?;
        let ws = PathBuf::from(&t.workspace_root);
        Ok((t, ws, it))
    }
}

fn unified(path: &str, old_path: Option<&str>, pre: &Loaded, post: &Loaded) -> Result<String> {
    let old_name = old_path.unwrap_or(path);
    let mut out = format!("diff --git a/{old_name} b/{path}\n");
    let (a, b): (&[u8], &[u8]) = match (pre, post) {
        (Loaded::Unavailable, _) | (_, Loaded::Unavailable) => return Err(Error::Unavailable(format!("{path}: content for one side is not available"))),
        (x, y) => (
            if let Loaded::Bytes(b) = x { b } else { &[] },
            if let Loaded::Bytes(b) = y { b } else { &[] },
        ),
    };
    let (pre_none, post_none) = (matches!(pre, Loaded::Absent), matches!(post, Loaded::Absent));
    if old_path.is_some() && a == b {
        out.push_str(&format!("similarity index 100%\nrename from {old_name}\nrename to {path}\n"));
        return Ok(out);
    }
    if pre_none {
        out.push_str("new file mode 100644\n");
    }
    if post_none {
        out.push_str("deleted file mode 100644\n");
    }
    if is_binary(a) || is_binary(b) {
        out.push_str(&format!("Binary files {} and {} differ\n", if pre_none { "/dev/null".into() } else { format!("a/{old_name}") }, if post_none { "/dev/null".into() } else { format!("b/{path}") }));
        return Ok(out);
    }
    let (sa, sb) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    let diff = TextDiff::configure().deadline(std::time::Instant::now() + std::time::Duration::from_secs(10)).diff_lines(&*sa, &*sb);
    let h_old = if pre_none { "/dev/null".to_string() } else { format!("a/{old_name}") };
    let h_new = if post_none { "/dev/null".to_string() } else { format!("b/{path}") };
    if old_path.is_some() {
        out.push_str(&format!("rename from {old_name}\nrename to {path}\n"));
    }
    out.push_str(&diff.unified_diff().context_radius(3).header(&h_old, &h_new).to_string());
    Ok(out)
}

impl SnapshotsRead for SnapshotStore {
    fn find_turn(&self, turn_id: &str) -> Result<Vec<TurnRef>> {
        let mut map: BTreeMap<String, TurnRef> = BTreeMap::new();
        let mut st = self.db.prepare("SELECT id,session_id,workspace_root,ts_ms FROM snapshots WHERE turn_id=?")?;
        let rows = st.query_map([turn_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?;
        for r in rows {
            let (id, s, ws, ts) = r?;
            map.insert(s.clone(), TurnRef { session_id: s, turn_id: turn_id.into(), workspace_root: ws, snapshot_id: Some(SnapshotId(id)), tree_captured: false, started_ms: ts });
        }
        let mut st = self.db.prepare("SELECT session_id,workspace_root,started_ms FROM turns WHERE turn_id=?")?;
        let rows = st.query_map([turn_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
        for r in rows {
            let (s, ws, ts) = r?;
            map.entry(s.clone())
                .and_modify(|t| {
                    t.tree_captured = true;
                    t.started_ms = t.started_ms.min(ts);
                })
                .or_insert(TurnRef { session_id: s, turn_id: turn_id.into(), workspace_root: ws, snapshot_id: None, tree_captured: true, started_ms: ts });
        }
        let mut v: Vec<TurnRef> = map.into_values().collect();
        v.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then(a.session_id.cmp(&b.session_id)));
        Ok(v)
    }

    fn latest_turn(&self, session_id: &str) -> Result<Option<TurnRef>> {
        let mut st = self.db.prepare("SELECT turn_id,workspace_root,started_ms FROM turns WHERE session_id=? ORDER BY started_ms DESC, turn_id DESC LIMIT 1")?;
        let mut rows = st.query_map([session_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
        if let Some(r) = rows.next() {
            let (tid, ws, ts) = r?;
            return Ok(Some(TurnRef { session_id: session_id.into(), turn_id: tid, workspace_root: ws, snapshot_id: None, tree_captured: true, started_ms: ts }));
        }
        // A turn with only a start snapshot (still open) still counts as latest.
        let mut st = self.db.prepare("SELECT id,turn_id,workspace_root,ts_ms FROM snapshots WHERE session_id=? ORDER BY ts_ms DESC, turn_id DESC LIMIT 1")?;
        let mut rows = st.query_map([session_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))?;
        match rows.next() {
            Some(r) => {
                let (id, tid, ws, ts) = r?;
                Ok(Some(TurnRef { session_id: session_id.into(), turn_id: tid, workspace_root: ws, snapshot_id: Some(SnapshotId(id)), tree_captured: false, started_ms: ts }))
            }
            None => Ok(None),
        }
    }

    fn turn_files(&self, sel: &TurnSel) -> Result<TurnFiles> {
        let (t, others) = self.resolve(sel)?;
        let mut notes = vec![];
        let (items, detection, truncated, has_git) = self.build_items(&t, &mut notes)?;
        if detection == BashDetection::None {
            notes.push("no turn-start tree was captured: bash-made changes are not detected".into());
        }
        let ws = PathBuf::from(&t.workspace_root);
        let mut cat: Option<CatFile> = None;
        let mut files = vec![];
        for it in items {
            let pre = self.load_pre(&ws, &it, &mut cat)?;
            let post = self.load_post(&ws, &it, &mut cat)?;
            let mut post_hash = it.post_hash.clone();
            if let (Loaded::Bytes(b), None) = (&post, &post_hash) {
                post_hash = Some(sha(b));
            }
            let pre_available = !matches!(pre, Loaded::Unavailable);
            let (mut added, mut removed, mut known, mut binary) = (0u64, 0u64, false, false);
            let renamed_same = it.old_path.is_some() && it.pre_hash.is_some() && it.pre_hash == post_hash;
            match (&pre, &post) {
                (Loaded::Unavailable, _) | (_, Loaded::Unavailable) => {
                    if let (Loaded::Absent, Loaded::Bytes(b)) | (Loaded::Bytes(b), Loaded::Absent) = (&pre, &post) {
                        binary = is_binary(b);
                        if !binary {
                            added = if matches!(pre, Loaded::Absent) { count_lines(b) } else { 0 };
                            removed = if matches!(post, Loaded::Absent) { count_lines(b) } else { 0 };
                        }
                        known = true;
                    }
                }
                (a, b) => {
                    let ab: &[u8] = if let Loaded::Bytes(x) = a { x } else { &[] };
                    let bb: &[u8] = if let Loaded::Bytes(x) = b { x } else { &[] };
                    binary = is_binary(ab) || is_binary(bb);
                    if renamed_same {
                        known = true;
                    } else if !binary && ab.len() + bb.len() <= COUNT_CAP {
                        known = true;
                        if matches!(a, Loaded::Absent) {
                            added = count_lines(bb);
                        } else if matches!(b, Loaded::Absent) {
                            removed = count_lines(ab);
                        } else {
                            let (sa, sb) = (String::from_utf8_lossy(ab), String::from_utf8_lossy(bb));
                            let d = TextDiff::configure().deadline(std::time::Instant::now() + std::time::Duration::from_secs(2)).diff_lines(&*sa, &*sb);
                            for c in d.iter_all_changes() {
                                match c.tag() {
                                    ChangeTag::Insert => added += 1,
                                    ChangeTag::Delete => removed += 1,
                                    ChangeTag::Equal => {}
                                }
                            }
                        }
                    } else if binary {
                        known = true;
                    }
                }
            }
            let status = if binary {
                FileStatus::Binary
            } else if it.old_path.is_some() {
                FileStatus::Renamed
            } else if !it.pre_exists {
                FileStatus::Added
            } else if !it.post_exists {
                FileStatus::Deleted
            } else {
                FileStatus::Modified
            };
            files.push(FileEntry { path: it.path, old_path: it.old_path, status, added, removed, counts_known: known, pre_hash: it.pre_hash, post_hash, pre_exists: it.pre_exists, post_exists: it.post_exists, source: it.source, pre_available });
        }
        Ok(TurnFiles { workspace_path: t.workspace_root.clone(), has_git_repo: has_git, bash_detection: detection, files, truncated, other_sessions: others, notes, turn: t })
    }

    fn file_diff(&self, sel: &TurnSel, path: &str) -> Result<FileDiff> {
        let (_t, ws, it) = self.find_item(sel, path)?;
        let mut cat = None;
        let pre = self.load_pre(&ws, &it, &mut cat)?;
        let post = self.load_post(&ws, &it, &mut cat)?;
        Ok(FileDiff { diff: unified(&it.path, it.old_path.as_deref(), &pre, &post)? })
    }

    fn file_pre_image(&self, sel: &TurnSel, path: &str) -> Result<PreImage> {
        let (_t, ws, it) = self.find_item(sel, path)?;
        let mut cat = None;
        match self.load_pre(&ws, &it, &mut cat)? {
            Loaded::Bytes(content) => Ok(PreImage { existed: true, content }),
            Loaded::Absent => Ok(PreImage { existed: false, content: vec![] }),
            Loaded::Unavailable => Err(Error::Unavailable(format!("{path}: no pre-image (not snapshotted, and the workspace has no git)"))),
        }
    }
}
