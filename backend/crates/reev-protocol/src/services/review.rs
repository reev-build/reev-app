//! Review channel read side (contract: reev_review REVIEW_INTEGRATION.md,
//! names 1:1 with the Dart ReviewService): turnSummary / fileDiff /
//! currentHash, backed by the data lane's `reev_snapshots::review`
//! SnapshotsRead (s1j). The store lives at `<data base>/snapshots` and is
//! opened lazily; read calls are read-only and safe to retry.
//!
//! Wire additions over the Dart models (additive, client may ignore):
//! per-file `countsKnown` / `preAvailable` and summary-level `bashDetection`,
//! `truncated`, `otherSessions`, `notes`. No-git workspaces return
//! Unavailable for modified/deleted pre-images and `countsKnown=false`
//! there; the UI must not offer pre-image actions for those files.

use super::{svc_err, Service, SvcResult};
use reev_snapshots::{
    BashDetection, ChangeSource, Config, Error as SnapError, FileStatus, SnapshotStore,
    SnapshotsRead, TurnSel,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// Original `getDataBaseDir` (paths.ts): env ZCODE_DATA_BASE_DIR > $HOME.
fn data_base_dir() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("ZCODE_DATA_BASE_DIR") {
        return Ok(PathBuf::from(v));
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .ok_or_else(|| "no data base dir".to_string())
}

pub(crate) fn store() -> Result<std::sync::MutexGuard<'static, Option<(PathBuf, SnapshotStore)>>, String> {
    static STORE: OnceLock<Mutex<Option<(PathBuf, SnapshotStore)>>> = OnceLock::new();
    let mutex = STORE.get_or_init(|| Mutex::new(None));
    let mut guard = mutex.lock().unwrap_or_else(|e| e.into_inner());
    let dir = data_base_dir()?.join("snapshots");
    // Re-open when the data base moved (tests re-point ZCODE_DATA_BASE_DIR).
    if guard.as_ref().map(|(d, _)| d != &dir).unwrap_or(true) {
        *guard = Some((
            dir.clone(),
            SnapshotStore::open(&dir, Config::default()).map_err(|e| e.to_string())?,
        ));
    }
    Ok(guard)
}

pub(crate) fn snap_err_read(e: SnapError) -> (String, String) {
    match e {
        SnapError::NoSuchTurn(m) => svc_err("fault.review.turnNotFound", &m),
        SnapError::NoSuchFile(m) => svc_err("fault.review.fileNotFound", &m),
        SnapError::Unavailable(m) => svc_err("fault.review.unavailable", &m),
        other => svc_err("fault.review.failed", &other.to_string()),
    }
}

fn status_kind(status: FileStatus) -> &'static str {
    match status {
        FileStatus::Added => "added",
        FileStatus::Modified => "modified",
        FileStatus::Deleted => "deleted",
        FileStatus::Renamed => "renamed",
        FileStatus::Binary => "binary",
    }
}

fn source_kind(source: ChangeSource) -> &'static str {
    match source {
        ChangeSource::Snapshot => "snapshot",
        ChangeSource::Bash => "bash",
        ChangeSource::Git => "git",
    }
}

fn detection_kind(detection: BashDetection) -> &'static str {
    match detection {
        BashDetection::Git => "git",
        BashDetection::Manifest => "manifest",
        BashDetection::None => "none",
    }
}

pub struct ReviewService;

impl Default for ReviewService {
    fn default() -> Self {
        Self::new()
    }
}

impl ReviewService {
    pub fn new() -> Self {
        Self
    }
}

impl Service for ReviewService {
    fn channel(&self) -> &'static str {
        "review"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["turnSummary", "fileDiff", "currentHash", "hunkPatch", "applyPatch", "discard", "restoreDryRun", "restore", "generateCommitMessage", "scanSecrets", "commit", "hasGithubToken", "createPullRequest", "ciStatus"]
    }

    fn call(&self, command: &str, params: Value) -> SvcResult {
        match command {
            "turnSummary" => self.turn_summary(params),
            "fileDiff" => self.file_diff(params),
            "currentHash" => self.current_hash(params),
            "hunkPatch" => super::review_write::hunk_patch(&params),
            "applyPatch" => super::review_write::apply_patch(&params),
            "discard" => super::review_write::discard(&params),
            "restoreDryRun" => super::review_write::restore_dry_run(&params),
            "restore" => super::review_write::restore(&params),
            "generateCommitMessage" => super::review_write2::generate_commit_message(&params),
            "scanSecrets" => super::review_write2::scan_secrets(&params),
            "commit" => super::review_write2::commit(&params),
            "hasGithubToken" => super::review_github::has_github_token(&params),
            "createPullRequest" => super::review_github::create_pull_request(&params),
            "ciStatus" => super::review_github::ci_status(&params),
            _ => Err(svc_err("proto.invalidPayload", "unknown command")),
        }
    }
}

pub(crate) fn turn_sel_from<'a>(o: &'a serde_json::Map<String, Value>) -> Result<TurnSel<'a>, (String, String)> {
    let turn_id = o
        .get("turnId")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "turnId"))?;
    let mut sel = TurnSel::new(turn_id);
    if let Some(session) = o.get("sessionId").and_then(Value::as_str) {
        sel = sel.session(session);
    }
    Ok(sel)
}

impl ReviewService {
    /// turnSummary {turnId?, sessionId?} -> {turnId, files, noGit, ...}.
    /// turnId omitted: resolves the session's latest turn (sessionId required then) so
    /// sessionId-only openReview navigation works end to end.
    fn turn_summary(&self, params: Value) -> SvcResult {
        let o = params
            .as_object()
            .ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
        let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
        let store = &mut guard.as_mut().expect("store opened").1;
        let resolved;
        let sel = match o.get("turnId").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            Some(_) => turn_sel_from(o)?,
            None => {
                let session = o
                    .get("sessionId")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| svc_err("proto.invalidPayload", "turnId or sessionId"))?;
                let t = store
                    .latest_turn(session)
                    .map_err(snap_err_read)?
                    .ok_or_else(|| svc_err("fault.review.turnNotFound", "no turns for session"))?;
                resolved = t.turn_id.clone();
                TurnSel::new(&resolved).session(session)
            }
        };
        let files = store.turn_files(&sel).map_err(snap_err_read)?;
        let entries: Vec<Value> = files
            .files
            .iter()
            .map(|f| {
                // The stale check hashes the end-of-turn content; a deleted
                // file keeps its pre hash so a recreated file still differs.
                let hash = f
                    .post_hash
                    .clone()
                    .or_else(|| f.pre_hash.clone())
                    .unwrap_or_default();
                let mut v = json!({
                    "path": f.path,
                    "kind": status_kind(f.status),
                    "added": f.added,
                    "removed": f.removed,
                    "hash": hash,
                    "source": source_kind(f.source),
                    "countsKnown": f.counts_known,
                    "preAvailable": f.pre_available,
                });
                if let Some(old) = &f.old_path {
                    v["oldPath"] = json!(old);
                }
                v
            })
            .collect();
        let mut notes = files.notes.clone();
        if !files.has_git_repo && super::gitutil::git_binary().is_none() {
            // The Review tab must say *why* git data is absent, not only
            // that it is: no git binary and no built-in engine in this build.
            notes.push(super::gitutil::GIT_UNAVAILABLE_MESSAGE.to_string());
        }
        Ok(json!({
            "turnId": files.turn.turn_id,
            "sessionId": files.turn.session_id,
            "workspacePath": files.workspace_path,
            "files": entries,
            "noGit": !files.has_git_repo,
            "bashDetection": detection_kind(files.bash_detection),
            "truncated": files.truncated,
            "otherSessions": files.other_sessions,
            "notes": notes,
        }))
    }

    /// fileDiff {turnId, sessionId?, path} -> {diff}
    fn file_diff(&self, params: Value) -> SvcResult {
        let o = params
            .as_object()
            .ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
        let sel = turn_sel_from(o)?;
        let path = o
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| svc_err("proto.invalidPayload", "path"))?;
        let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
        let store = &mut guard.as_mut().expect("store opened").1;
        let diff = store.file_diff(&sel, path).map_err(snap_err_read)?;
        Ok(json!({"diff": diff.diff}))
    }

    /// currentHash {workspacePath, path} -> {hash}: sha256 of the current
    /// file bytes (decision (b), confirmed). The stale check compares this
    /// against the turn summary's per-file hash before any write.
    fn current_hash(&self, params: Value) -> SvcResult {
        let o = params
            .as_object()
            .ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
        let ws = o
            .get("workspacePath")
            .and_then(Value::as_str)
            .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
        let path = o
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| svc_err("proto.invalidPayload", "path"))?;
        let root = std::fs::canonicalize(ws)
            .map_err(|e| svc_err("fault.review.failed", &format!("workspace: {e}")))?;
        let raw = if Path::new(path).is_absolute() {
            PathBuf::from(path)
        } else {
            root.join(path)
        };
        let abs = std::fs::canonicalize(&raw).map_err(|e| {
            svc_err("fault.review.failed", &format!("cannot read {path}: {e}"))
        })?;
        if !abs.starts_with(&root) {
            return Err(svc_err("fault.review.failed", "path escapes workspace"));
        }
        let bytes = std::fs::read(&abs).map_err(|e| {
            svc_err("fault.review.failed", &format!("cannot read {path}: {e}"))
        })?;
        let mut h = Sha256::new();
        h.update(&bytes);
        let digest = h.finalize();
        let mut hex = String::with_capacity(digest.len() * 2);
        for b in digest {
            hex.push_str(&format!("{b:02x}"));
        }
        Ok(json!({"hash": hex}))
    }
}
