//! Git conflict resolution commands on the `git` channel (contract: GIT_CONFLICT_API v1).
//!
//! listConflicts / getConflictHunks / resolveHunk / markResolved over the working tree of one
//! workspace root. Resolution choices live in per-session server state until markResolved writes
//! the merged file and runs `git add`; resolveHunk never touches disk or the index. All errors
//! carry the `git.conflict.error` code the UI renders.

use super::gitutil::{ensure_ok, run_git, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES};
use super::{svc_err, SvcResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const ERR: &str = "git.conflict.error";

fn cerr<T>(msg: impl Into<String>) -> Result<T, (String, String)> {
    Err(svc_err(ERR, &msg.into()))
}

// ------------------------------------------------------------- marker parsing

#[derive(Debug, Clone)]
pub(crate) struct ConflictHunk {
    pub index: usize,
    /// Byte span of the whole conflict region, marker lines included.
    pub start: usize,
    pub end: usize,
    pub ours: String,
    pub theirs: String,
    pub base: Option<String>,
    pub ours_label: String,
    pub theirs_label: String,
}

/// Split into lines, each keeping its own line ending (like JS split with endings preserved).
fn lines_keepends(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        if b == b'\n' {
            out.push(&s[start..=i]);
            start = i + 1;
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

fn marker_kind(line: &str) -> Option<(&'static str, String)> {
    let trimmed = line.trim_end_matches(['\n', '\r']);
    for (marker, kind) in [("<<<<<<<", "begin"), ("|||||||", "base"), ("=======", "mid"), (">>>>>>>", "end")] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            // The marker must be followed by end-of-line or a space + label.
            if rest.is_empty() || rest.starts_with(' ') {
                return Some((kind, rest.trim().to_string()));
            }
        }
    }
    None
}

/// Parse conflict regions; unmatched or nested markers are ignored (not conflicts).
pub(crate) fn parse_conflict_hunks(content: &str) -> Vec<ConflictHunk> {
    let lines = lines_keepends(content);
    let mut offsets = Vec::with_capacity(lines.len() + 1);
    let mut pos = 0usize;
    for line in &lines {
        offsets.push(pos);
        pos += line.len();
    }
    offsets.push(pos);
    let mut hunks = vec![];
    let mut i = 0;
    while i < lines.len() {
        let Some(("begin", ours_label)) = marker_kind(lines[i]) else {
            i += 1;
            continue;
        };
        let begin = i;
        let mut j = i + 1;
        let mut base: Option<(usize, usize)> = None; // [start,end) line range of base body
        let mut mid: Option<usize> = None;
        let mut end: Option<(usize, String)> = None;
        while j < lines.len() {
            match marker_kind(lines[j]) {
                Some(("base", _)) if base.is_none() && mid.is_none() => {
                    base = Some((j + 1, 0));
                }
                Some(("mid", _)) if mid.is_none() => {
                    mid = Some(j);
                    if let Some((_, e)) = base.as_mut() {
                        *e = j;
                    }
                }
                Some(("end", label)) if mid.is_some() => {
                    end = Some((j, label));
                    break;
                }
                // A nested begin abandons the outer region.
                Some(("begin", _)) => break,
                _ => {}
            }
            j += 1;
        }
        if let (Some(mid), Some((end_line, theirs_label))) = (mid, end) {
            let ours_end = base.map(|(s, _)| s - 1).unwrap_or(mid);
            let ours: String = lines[begin + 1..ours_end].concat();
            let theirs: String = lines[mid + 1..end_line].concat();
            let base_text = base.filter(|(s, e)| *e >= *s).map(|(s, e)| lines[s..e].concat());
            hunks.push(ConflictHunk {
                index: hunks.len(),
                start: offsets[begin],
                end: offsets[end_line + 1],
                ours,
                theirs,
                base: base_text,
                ours_label,
                theirs_label,
            });
            i = end_line + 1;
        } else {
            i = begin + 1;
        }
    }
    hunks
}

// ------------------------------------------------------------- session state

#[derive(Debug, Clone)]
struct HunkResolution {
    choice: String,
    manual_text: Option<String>,
}

#[derive(Debug)]
struct ConflictSession {
    fingerprint: String,
    hunks: HashMap<usize, HunkResolution>,
}

fn sessions() -> &'static Mutex<HashMap<(String, String), ConflictSession>> {
    static S: OnceLock<Mutex<HashMap<(String, String), ConflictSession>>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(HashMap::new()))
}

fn fingerprint(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

// ------------------------------------------------------------- helpers

struct WorkspaceFile {
    /// Repo root (git cwd).
    repo_root: String,
    /// Workspace-relative normalized path.
    rel: String,
    /// Repo-relative normalized path (for `git add`).
    repo_rel: String,
    /// Absolute working-tree path.
    abs: PathBuf,
}

fn locate(workspace_path: &str, path: Option<&Value>) -> Result<WorkspaceFile, (String, String)> {
    let res = super::git::resolve_repository(workspace_path).map_err(cerr_msg)?;
    if !res.is_git_available || !res.is_repository {
        return cerr("workspace is not a git repository");
    }
    let rel = match path {
        None => return cerr("path required"),
        Some(Value::String(s)) => super::git::normalize_git_path(s),
        _ => return cerr("path must be a string"),
    };
    if rel.is_empty() || rel.starts_with('/') || rel.split('/').any(|seg| seg == "..") {
        return cerr("path must be workspace-relative");
    }
    // Workspace may sit below the repo root; resolve against the workspace directory.
    let abs = Path::new(&res.workspace_path).join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let ws_in_repo = res.workspace_in_repo_path.trim_matches('/');
    let repo_rel = if ws_in_repo.is_empty() { rel.clone() } else { format!("{ws_in_repo}/{rel}") };
    Ok(WorkspaceFile { repo_root: res.repo_root, rel, repo_rel, abs })
}

fn read_conflict_file(w: &WorkspaceFile) -> Result<Option<(Vec<u8>, String)>, (String, String)> {
    match std::fs::read(&w.abs) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => Ok(Some((text.as_bytes().to_vec(), text))),
            Err(_) => Ok(None), // binary conflict: shown, not resolvable here
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None), // delete/modify
        Err(e) => cerr(format!("cannot read {}: {e}", w.rel)),
    }
}

// ------------------------------------------------------------- commands

/// listConflicts(workspacePath) -> [{path, hunkCount, resolvedCount}]
pub(crate) fn list_conflicts(p: &Value) -> SvcResult {
    let o = p.as_object().ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o.get("workspacePath").and_then(Value::as_str).ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let res = super::git::resolve_repository(ws).map_err(cerr_msg)?;
    if !res.is_git_available || !res.is_repository {
        return Ok(json!([]));
    }
    let out = run_git(&res.repo_root, &["ls-files", "-u"], &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES).map_err(cerr_msg)?;
    // Stage-1/2/3 rows per path; dedupe and order by path.
    let mut paths: Vec<String> = out
        .stdout
        .lines()
        .filter_map(|l| l.split('\t').nth(1))
        .map(str::to_string)
        .collect();
    paths.sort();
    paths.dedup();
    let mut files = vec![];
    let mut sessions = sessions().lock().unwrap_or_else(|e| e.into_inner());
    for repo_rel in paths {
        let rel = super::git::to_workspace_relative_git_path(&repo_rel, &res.workspace_in_repo_path);
        if rel.is_empty() {
            continue; // outside this workspace root
        }
        let abs = Path::new(&res.workspace_path).join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
        let w = WorkspaceFile { repo_root: res.repo_root.clone(), rel: rel.clone(), repo_rel: repo_rel.clone(), abs };
        let (hunk_count, resolved) = match read_conflict_file(&w)? {
            Some((bytes, text)) => {
                let hunks = parse_conflict_hunks(&text);
                let key = (ws.to_string(), rel.clone());
                let resolved = match sessions.get(&key) {
                    // Same fingerprint = same file, so recorded choices still address the hunks.
                    Some(s) if s.fingerprint == fingerprint(&bytes) => s.hunks.len(),
                    Some(_) => {
                        sessions.remove(&key);
                        0
                    }
                    None => 0,
                };
                (hunks.len(), resolved)
            }
            None => (0, 0),
        };
        files.push(json!({"path": rel, "hunkCount": hunk_count, "resolvedCount": resolved}));
    }
    Ok(json!(files))
}

fn cerr_msg(e: String) -> (String, String) {
    svc_err(ERR, &e)
}

/// getConflictHunks(workspacePath, path) -> GitConflictHunk[]
pub(crate) fn get_conflict_hunks(p: &Value) -> SvcResult {
    let o = p.as_object().ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o.get("workspacePath").and_then(Value::as_str).ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let w = locate(ws, o.get("path"))?;
    let Some((bytes, text)) = read_conflict_file(&w)? else {
        return cerr("file has no readable text conflict");
    };
    let hunks = parse_conflict_hunks(&text);
    if hunks.is_empty() {
        return cerr("file has no conflict markers");
    }
    let fp = fingerprint(&bytes);
    let key = (ws.to_string(), w.rel.clone());
    let mut sessions = sessions().lock().unwrap_or_else(|e| e.into_inner());
    let session = sessions.entry(key).or_insert_with(|| ConflictSession { fingerprint: fp.clone(), hunks: HashMap::new() });
    if session.fingerprint != fp {
        session.fingerprint = fp;
        session.hunks.clear();
    }
    let out = hunks
        .iter()
        .map(|h| {
            let resolved = session.hunks.get(&h.index);
            json!({
                "index": h.index,
                "oursText": h.ours,
                "theirsText": h.theirs,
                "baseText": h.base,
                "oursLabel": h.ours_label,
                "theirsLabel": h.theirs_label,
                "choice": resolved.map(|r| r.choice.clone()),
                "manualText": resolved.and_then(|r| r.manual_text.clone()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!(out))
}

/// resolveHunk(workspacePath, path, hunkIndex, choice, manualText?) — session state only.
pub(crate) fn resolve_hunk(p: &Value) -> SvcResult {
    let o = p.as_object().ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o.get("workspacePath").and_then(Value::as_str).ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let w = locate(ws, o.get("path"))?;
    let index = match o.get("hunkIndex").and_then(Value::as_i64) {
        Some(n) if n >= 0 => n as usize,
        _ => return cerr("hunkIndex must be a non-negative integer"),
    };
    let choice = o.get("choice").and_then(Value::as_str).unwrap_or("");
    if !["ours", "theirs", "both", "manual"].contains(&choice) {
        return cerr("choice must be ours, theirs, both or manual");
    }
    let manual_text = match o.get("manualText") {
        Some(Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    if choice == "manual" && manual_text.is_none() {
        return cerr("manual choice requires manualText");
    }
    let Some((bytes, text)) = read_conflict_file(&w)? else {
        return cerr("file has no readable text conflict");
    };
    let hunks = parse_conflict_hunks(&text);
    if index >= hunks.len() {
        return cerr("unknown hunk");
    }
    let fp = fingerprint(&bytes);
    let key = (ws.to_string(), w.rel.clone());
    let mut sessions = sessions().lock().unwrap_or_else(|e| e.into_inner());
    match sessions.get(&key) {
        Some(s) if s.fingerprint == fp => {}
        // No getConflictHunks session, or the file changed since: the UI re-opens the file.
        _ => return cerr("file changed on disk since getConflictHunks"),
    }
    sessions
        .get_mut(&key)
        .expect("session")
        .hunks
        .insert(index, HunkResolution { choice: choice.to_string(), manual_text });
    Ok(json!({"path": w.rel, "hunkIndex": index, "choice": choice}))
}

/// markResolved(workspacePath, path) — writes the merged file, then `git add -- path`.
pub(crate) fn mark_resolved(p: &Value) -> SvcResult {
    let o = p.as_object().ok_or_else(|| svc_err("proto.invalidPayload", "params"))?;
    let ws = o.get("workspacePath").and_then(Value::as_str).ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let w = locate(ws, o.get("path"))?;
    let Some((bytes, text)) = read_conflict_file(&w)? else {
        return cerr("file has no readable text conflict");
    };
    let hunks = parse_conflict_hunks(&text);
    let fp = fingerprint(&bytes);
    let key = (ws.to_string(), w.rel.clone());
    let choices = {
        let sessions = sessions().lock().unwrap_or_else(|e| e.into_inner());
        match sessions.get(&key) {
            Some(s) if s.fingerprint == fp => s.hunks.clone(),
            _ => return cerr("file changed on disk since getConflictHunks"),
        }
    };
    if hunks.iter().any(|h| !choices.contains_key(&h.index)) {
        return cerr("every hunk must be resolved before markResolved");
    }
    // Rebuild the file with each region replaced by its chosen body.
    let mut merged = String::with_capacity(text.len());
    let mut cursor = 0;
    for h in &hunks {
        merged.push_str(&text[cursor..h.start]);
        let r = &choices[&h.index];
        match r.choice.as_str() {
            "ours" => merged.push_str(&h.ours),
            "theirs" => merged.push_str(&h.theirs),
            "both" => {
                merged.push_str(&h.ours);
                if !h.ours.ends_with('\n') {
                    merged.push('\n');
                }
                merged.push_str(&h.theirs);
            }
            _ => merged.push_str(r.manual_text.as_deref().unwrap_or("")),
        }
        cursor = h.end;
    }
    merged.push_str(&text[cursor..]);
    std::fs::write(&w.abs, merged).map_err(|e| svc_err(ERR, &format!("cannot write {}: {e}", w.rel)))?;
    // Stage exactly this path (repo-relative).
    let out = run_git(&w.repo_root, &["add", "--", &w.repo_rel], &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES).map_err(cerr_msg)?;
    ensure_ok("git add", &out, &[0]).map_err(cerr_msg)?;
    sessions().lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
    Ok(json!({"path": w.rel, "staged": true}))
}
