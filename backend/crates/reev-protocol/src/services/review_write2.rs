//! Review channel write side, commit flow (contract: reev_review
//! REVIEW_INTEGRATION.md): generateCommitMessage, scanSecrets, commit.
//!
//! generateCommitMessage is deterministic here: the original generator is
//! LLM-based (`gitCommitMessageGenerator.ts`) and the hub has no model
//! provider. The UI treats the message as editable and never overwrites
//! user input, so a plain summary is a safe seed.
//!
//! scanSecrets scans the staged diff (`git diff --cached -- paths`) with the
//! data lane's scanner and returns pattern name, path and line ONLY: the
//! matched value never leaves the backend (UI contract).

use super::git::{normalize_input_path, resolve_repository};
use super::gitutil::{ensure_ok, run_git, GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES};
use super::review::{snap_err_read, store, turn_sel_from};
use super::{svc_err, SvcResult};
use reev_snapshots::SnapshotsRead;
use serde_json::{json, Value};

fn o_of(p: &Value) -> Result<&serde_json::Map<String, Value>, (String, String)> {
    p.as_object()
        .ok_or_else(|| svc_err("proto.invalidPayload", "params"))
}

fn str_list(o: &serde_json::Map<String, Value>, name: &str) -> Result<Vec<String>, (String, String)> {
    let items = o
        .get(name)
        .and_then(Value::as_array)
        .ok_or_else(|| svc_err("proto.invalidPayload", name))?;
    let mut out = vec![];
    for item in items {
        let s = item
            .as_str()
            .ok_or_else(|| svc_err("proto.invalidPayload", name))?;
        out.push(s.to_string());
    }
    Ok(out)
}

fn repo_rel_paths(
    res: &super::git::Resolution,
    paths: &[String],
) -> Result<Vec<String>, (String, String)> {
    paths
        .iter()
        .map(|p| normalize_input_path(res, p).map_err(|e| svc_err("fault.review.failed", &e)))
        .collect()
}

/// generateCommitMessage {turnId, sessionId?, paths} -> {message}
pub(crate) fn generate_commit_message(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let sel = turn_sel_from(o)?;
    let paths: std::collections::HashSet<String> = str_list(o, "paths")?.into_iter().collect();
    let mut guard = store().map_err(|e| svc_err("fault.review.unavailable", &e))?;
    let store = &mut guard.as_mut().expect("store opened").1;
    let files = store.turn_files(&sel).map_err(snap_err_read)?;
    let selected: Vec<&str> = files
        .files
        .iter()
        .filter(|f| paths.contains(&f.path))
        .map(|f| f.path.as_str())
        .collect();
    if selected.is_empty() {
        return Err(svc_err(
            "fault.review.failed",
            "no turn files selected for commit",
        ));
    }
    // Host hook (engine/models lane): scrubbed + size-capped summary.
    // Deterministic fallback when no hook is set, the hook errors, or the
    // secret scan trips on the summary text.
    let selected_entries: Vec<&reev_snapshots::FileEntry> = files
        .files
        .iter()
        .filter(|f| paths.contains(&f.path))
        .collect();
    let summary = build_diff_summary(&selected_entries);
    if reev_snapshots::scan_text(&summary).is_empty() {
        if let Ok(msg) = super::review_github::generate_with_hook(&summary) {
            let msg = msg.trim().to_string();
            if !msg.is_empty() {
                return Ok(json!({"message": msg, "generated": true}));
            }
        }
    }
    let message = if selected.len() == 1 {
        format!("Update {}", selected[0])
    } else {
        format!("Update {} files", selected.len())
    };
    Ok(json!({"message": message}))
}

/// scanSecrets {workspacePath, paths} -> [{path, line, kind}]
pub(crate) fn scan_secrets(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let ws = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let paths = str_list(o, "paths")?;
    let res = resolve_repository(ws).map_err(|e| svc_err("fault.review.failed", &e))?;
    if !res.is_git_available || !res.is_repository {
        return Err(svc_err(
            "fault.review.unavailable",
            "secret scan needs a git repository (staged diff)",
        ));
    }
    let repo_rel = repo_rel_paths(&res, &paths)?;
    let mut args: Vec<&str> = vec!["diff", "--cached", "--"];
    for p in &repo_rel {
        args.push(p);
    }
    let out = run_git(&res.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(|e| svc_err("fault.review.failed", &e))?;
    ensure_ok("git diff --cached", &out, &[0])
        .map_err(|e| svc_err("fault.review.failed", &e))?;
    let findings: Vec<Value> = reev_snapshots::scan_diff(&out.stdout)
        .iter()
        .map(|f| {
            json!({
                "path": f.file.clone().unwrap_or_default(),
                "line": f.line,
                "kind": f.kind,
            })
        })
        .collect();
    Ok(json!(findings))
}

/// commit {workspacePath, message, paths} -> {hash}. Local only, never pushes.
pub(crate) fn commit(p: &Value) -> SvcResult {
    let o = o_of(p)?;
    let ws = o
        .get("workspacePath")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "workspacePath"))?;
    let message = o
        .get("message")
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", "message"))?;
    if message.trim().is_empty() || message.len() > 1000 {
        return Err(svc_err("proto.invalidPayload", "message"));
    }
    let paths = str_list(o, "paths")?;
    if paths.is_empty() {
        return Err(svc_err("proto.invalidPayload", "paths"));
    }
    let res = resolve_repository(ws).map_err(|e| svc_err("fault.review.failed", &e))?;
    if !res.is_git_available || !res.is_repository {
        return Err(svc_err(
            "fault.review.unavailable",
            "commit needs a git repository",
        ));
    }
    let repo_rel = repo_rel_paths(&res, &paths)?;
    let mut add_args: Vec<&str> = vec!["add", "--"];
    for p in &repo_rel {
        add_args.push(p);
    }
    let out = run_git(&res.repo_root, &add_args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(|e| svc_err("fault.review.failed", &e))?;
    if let Err(e) = ensure_ok("git add", &out, &[0]) {
        let msg = out.stderr.trim();
        return Err(svc_err(
            "fault.review.failed",
            if msg.is_empty() { &e } else { msg },
        ));
    }
    let mut commit_args: Vec<&str> = vec!["commit", "-m", message, "--"];
    for p in &repo_rel {
        commit_args.push(p);
    }
    let out = run_git(&res.repo_root, &commit_args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(|e| svc_err("fault.review.failed", &e))?;
    if let Err(e) = ensure_ok("git commit", &out, &[0]) {
        let msg = out.stderr.trim();
        return Err(svc_err(
            "fault.review.failed",
            if msg.is_empty() { &e } else { msg },
        ));
    }
    let out = run_git(
        &res.repo_root,
        &["rev-parse", "HEAD"],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_DIFF_BYTES,
    )
    .map_err(|e| svc_err("fault.review.failed", &e))?;
    ensure_ok("git rev-parse", &out, &[0]).map_err(|e| svc_err("fault.review.failed", &e))?;
    Ok(json!({"hash": out.stdout.trim()}))
}

/// Cap on the diff summary handed to the host commit-message hook.
pub const COMMIT_SUMMARY_MAX_CHARS: usize = 12000;

/// Diff summary handed to the host hook: one `status path` line per file,
/// capped at COMMIT_SUMMARY_MAX_CHARS.
pub(crate) fn build_diff_summary(files: &[&reev_snapshots::FileEntry]) -> String {
    use reev_snapshots::FileStatus;
    let mut out = String::new();
    for f in files {
        let status = match f.status {
            FileStatus::Added => "added",
            FileStatus::Modified => "modified",
            FileStatus::Deleted => "deleted",
            FileStatus::Renamed => "renamed",
            FileStatus::Binary => "binary",
        };
        let line = format!("{status} {}\n", f.path);
        if out.len() + line.len() > COMMIT_SUMMARY_MAX_CHARS {
            let remaining = files.len() - out.matches('\n').count();
            out.push_str(&format!("... ({remaining} more files)\n"));
            break;
        }
        out.push_str(&line);
    }
    out
}
