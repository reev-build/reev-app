//! Blame and worktree commands on the `git` channel (contract:
//! GIT_BLAME_WORKTREE_API v1, reev_git GitBlameService/GitWorktreeService).
//!
//! blame: `git blame --porcelain [rev] -- path`, one entry per line, 1-based.
//! Uncommitted lines keep git's all-zero hash (the UI renders "Not committed
//! yet"). Worktrees: list/add/remove over `git worktree ... --porcelain`.
//! Errors keep git's own message (the UI shows it as is); the
//! branch-checked-out-elsewhere failure reuses the channel's
//! `branch-in-other-worktree` code.

use super::git::{normalize_input_path, resolve_repository};
use super::gitutil::{ensure_ok, run_git, GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES};
use super::{svc_err, SvcResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

fn werr<T>(msg: impl Into<String>) -> Result<T, (String, String)> {
    Err(svc_err("fault.git.failed", &msg.into()))
}

fn werr_msg(e: String) -> (String, String) {
    svc_err("fault.git.failed", &e)
}

fn params(p: &Value) -> Result<&serde_json::Map<String, Value>, (String, String)> {
    p.as_object()
        .ok_or_else(|| svc_err("proto.invalidPayload", "params"))
}

fn str_param<'a>(
    o: &'a serde_json::Map<String, Value>,
    name: &str,
) -> Result<&'a str, (String, String)> {
    o.get(name)
        .and_then(Value::as_str)
        .ok_or_else(|| svc_err("proto.invalidPayload", name))
}

/// First non-empty stderr/stdout line set, trimmed; git's own wording.
fn git_message(out: &super::gitutil::GitOutput) -> String {
    let msg = out.stderr.trim();
    if !msg.is_empty() {
        return msg.to_string();
    }
    let msg = out.stdout.trim();
    if !msg.is_empty() {
        return msg.to_string();
    }
    "git command failed".to_string()
}

// ------------------------------------------------------------------ blame

#[derive(Debug, Clone, Default)]
struct BlameCommit {
    author: String,
    author_time: Option<i64>,
    summary: String,
}

/// `git blame --porcelain`: an entry header `<sha> <orig> <final> [count]`,
/// header key lines (shown once per commit), then one `\t<text>` content
/// line per final line covered by the entry.
fn parse_blame_porcelain(output: &str) -> Vec<Value> {
    let mut commits: HashMap<String, BlameCommit> = HashMap::new();
    let mut lines_out = vec![];
    let mut lines = output.lines().peekable();
    while let Some(header) = lines.next() {
        let mut parts = header.split_whitespace();
        let (Some(sha), Some(_orig), Some(final_line)) =
            (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let count: usize = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
        let Ok(final_line) = final_line.parse::<u64>() else {
            continue;
        };
        let sha = sha.to_string();
        let mut boundary = false;
        // Header keys until the first content line; commits seen before get
        // no repeated keys (their entry header carries only line numbers).
        for line in lines.by_ref() {
            if let Some(text) = line.strip_prefix('\t') {
                let commit = commits.get(&sha).cloned().unwrap_or_default();
                let mut entry = json!({
                    "line": final_line,
                    "hash": sha,
                    "author": commit.author,
                    "text": text,
                    "summary": commit.summary,
                    "boundary": boundary,
                });
                if let Some(t) = commit.author_time {
                    entry["authoredAtMs"] = json!(t * 1000);
                }
                lines_out.push(entry);
                break;
            }
            if line == "boundary" {
                boundary = true;
                continue;
            }
            let Some((key, value)) = line.split_once(' ') else {
                continue;
            };
            let commit = commits.entry(sha.clone()).or_default();
            match key {
                "author" => commit.author = value.to_string(),
                "author-time" => commit.author_time = value.parse().ok(),
                "summary" => commit.summary = value.to_string(),
                _ => {}
            }
        }
        // Extra lines of a multi-line entry follow as bare `\t` lines with no
        // new entry header only in non-porcelain mode; porcelain repeats the
        // entry header per group, so `count` only sizes the current entry.
        let _ = count;
    }
    lines_out
}

/// blame {workspacePath, path, rev?} -> [{line, hash, author, text, authoredAtMs?, summary, boundary}]
pub(crate) fn blame(p: &Value) -> SvcResult {
    let o = params(p)?;
    let ws = str_param(o, "workspacePath")?;
    let path = str_param(o, "path")?;
    let rev = o.get("rev").and_then(Value::as_str);
    if let Some(rev) = rev {
        if rev.starts_with('-') || rev.is_empty() {
            return Err(svc_err("proto.invalidPayload", "rev"));
        }
    }
    let res = resolve_repository(ws).map_err(werr_msg)?;
    if !res.is_git_available {
        return werr("Git binary is not available in the current environment.");
    }
    if !res.is_repository {
        return werr("Workspace is not inside a Git repository.");
    }
    let repo_rel = normalize_input_path(&res, path).map_err(werr_msg)?;
    let mut args = vec!["blame", "--porcelain"];
    if let Some(rev) = rev {
        args.push(rev);
    }
    args.push("--");
    args.push(&repo_rel);
    let out = run_git(&res.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(werr_msg)?;
    if out.output_truncated {
        return werr("File is too large to blame.");
    }
    if let Err(e) = ensure_ok("git blame", &out, &[0]) {
        return werr(git_message(&out).if_empty(e));
    }
    Ok(json!(parse_blame_porcelain(&out.stdout)))
}

trait IfEmpty {
    fn if_empty(self, fallback: String) -> String;
}

impl IfEmpty for String {
    fn if_empty(self, fallback: String) -> String {
        if self.is_empty() {
            fallback
        } else {
            self
        }
    }
}

// --------------------------------------------------------------- worktrees

#[derive(Debug, Clone, PartialEq, Eq)]
struct WorktreeEntry {
    path: String,
    head: String,
    branch: Option<String>,
    locked: bool,
    prunable: bool,
}

fn parse_worktree_list(output: &str) -> Vec<WorktreeEntry> {
    let mut entries = vec![];
    let mut current: Option<WorktreeEntry> = None;
    for line in output.lines() {
        if line.is_empty() {
            if let Some(e) = current.take() {
                entries.push(e);
            }
            continue;
        }
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(e) = current.take() {
                entries.push(e);
            }
            current = Some(WorktreeEntry {
                path: path.to_string(),
                head: String::new(),
                branch: None,
                locked: false,
                prunable: false,
            });
            continue;
        }
        let Some(entry) = current.as_mut() else {
            continue;
        };
        if let Some(head) = line.strip_prefix("HEAD ") {
            entry.head = head.to_string();
        } else if let Some(branch) = line.strip_prefix("branch ") {
            entry.branch = Some(
                branch
                    .strip_prefix("refs/heads/")
                    .unwrap_or(branch)
                    .to_string(),
            );
        } else if line == "detached" {
            entry.branch = None;
        } else if line == "locked" || line.starts_with("locked ") {
            entry.locked = true;
        } else if line == "prunable" || line.starts_with("prunable ") {
            entry.prunable = true;
        }
    }
    if let Some(e) = current.take() {
        entries.push(e);
    }
    entries
}

/// listWorktrees {workspacePath} -> [{path, head, branch?, isMain, isCurrent, locked, prunable}]
pub(crate) fn list_worktrees(p: &Value) -> SvcResult {
    let o = params(p)?;
    let ws = str_param(o, "workspacePath")?;
    let res = resolve_repository(ws).map_err(werr_msg)?;
    if !res.is_git_available || !res.is_repository {
        return Ok(json!([]));
    }
    let out = run_git(
        &res.repo_root,
        &["worktree", "list", "--porcelain"],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_DIFF_BYTES,
    )
    .map_err(werr_msg)?;
    if let Err(e) = ensure_ok("git worktree list", &out, &[0]) {
        return werr(git_message(&out).if_empty(e));
    }
    let entries = parse_worktree_list(&out.stdout);
    let current = std::fs::canonicalize(&res.repo_root)
        .unwrap_or_else(|_| Path::new(&res.repo_root).to_path_buf());
    let mut first = true;
    let list: Vec<Value> = entries
        .iter()
        .map(|e| {
            let canonical = std::fs::canonicalize(&e.path)
                .unwrap_or_else(|_| Path::new(&e.path).to_path_buf());
            let is_main = first;
            first = false;
            let mut v = json!({
                "path": e.path,
                "head": e.head,
                "isMain": is_main,
                "isCurrent": canonical == current,
                "locked": e.locked,
                "prunable": e.prunable,
            });
            match &e.branch {
                Some(b) => v["branch"] = json!(b),
                None => v["branch"] = Value::Null,
            }
            v
        })
        .collect();
    Ok(json!(list))
}

/// addWorktree {workspacePath, path, branch, createBranch}
pub(crate) fn add_worktree(p: &Value) -> SvcResult {
    let o = params(p)?;
    let ws = str_param(o, "workspacePath")?;
    let path = str_param(o, "path")?;
    let branch = str_param(o, "branch")?;
    let create_branch = o
        .get("createBranch")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    if path.starts_with('-')
        || path.is_empty()
        || branch.starts_with('-')
        || branch.is_empty()
        || branch.contains([' ', '\t', '\n', '~', '^', ':', '?', '*', '[', '\\'])
        || branch.contains("..")
        || branch.ends_with('/')
        || branch.ends_with(".lock")
    {
        return Err(svc_err("proto.invalidPayload", "path/branch"));
    }
    let res = resolve_repository(ws).map_err(werr_msg)?;
    if !res.is_git_available || !res.is_repository {
        return werr("Workspace is not inside a Git repository.");
    }
    let args: Vec<&str> = if create_branch {
        vec!["worktree", "add", "-b", branch, path]
    } else {
        vec!["worktree", "add", path, branch]
    };
    let out = run_git(&res.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(werr_msg)?;
    if out.exit_code != Some(0) {
        let msg = git_message(&out);
        let normalized = msg.to_lowercase();
        if normalized.contains("is already used by worktree at")
            || normalized.contains("already checked out")
        {
            return Err(svc_err("branch-in-other-worktree", &msg));
        }
        if normalized.contains("already exists") {
            return Err(svc_err("branch-already-exists", &msg));
        }
        return werr(msg);
    }
    Ok(json!({"ok": true}))
}

/// removeWorktree {workspacePath, path, force=false}: never force by
/// default; git refuses on uncommitted changes and its message goes back
/// as the error.
pub(crate) fn remove_worktree(p: &Value) -> SvcResult {
    let o = params(p)?;
    let ws = str_param(o, "workspacePath")?;
    let path = str_param(o, "path")?;
    let force = o.get("force").and_then(Value::as_bool).unwrap_or(false);
    if path.starts_with('-') || path.is_empty() {
        return Err(svc_err("proto.invalidPayload", "path"));
    }
    let res = resolve_repository(ws).map_err(werr_msg)?;
    if !res.is_git_available || !res.is_repository {
        return werr("Workspace is not inside a Git repository.");
    }
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(path);
    let out = run_git(&res.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES)
        .map_err(werr_msg)?;
    if out.exit_code != Some(0) {
        return werr(git_message(&out));
    }
    Ok(json!({"ok": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_blame_porcelain_with_commit_cache() {
        let output = concat!(
            "abc123 1 1 2\n",
            "author Alice\n",
            "author-time 1700000000\n",
            "summary first commit\n",
            "boundary\n",
            "filename a.txt\n",
            "\tone\n",
            "abc123 2 2\n",
            "\ttwo\n",
            "def456 3 3 1\n",
            "author Bob\n",
            "author-time 1700000100\n",
            "summary second commit\n",
            "filename a.txt\n",
            "\tthree\n"
        );
        let lines = parse_blame_porcelain(output);
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0]["line"], json!(1));
        assert_eq!(lines[0]["hash"], json!("abc123"));
        assert_eq!(lines[0]["author"], json!("Alice"));
        assert_eq!(lines[0]["authoredAtMs"], json!(1_700_000_000_000_i64));
        assert_eq!(lines[0]["summary"], json!("first commit"));
        assert_eq!(lines[0]["boundary"], json!(true));
        assert_eq!(lines[0]["text"], json!("one"));
        // Second line reuses the cached commit metadata.
        assert_eq!(lines[1]["author"], json!("Alice"));
        assert_eq!(lines[1]["line"], json!(2));
        assert_eq!(lines[1]["boundary"], json!(false));
        assert_eq!(lines[2]["author"], json!("Bob"));
        assert_eq!(lines[2]["text"], json!("three"));
    }

    #[test]
    fn parses_worktree_list_porcelain() {
        let output = concat!(
            "worktree /repo/main\n",
            "HEAD 111aaa\n",
            "branch refs/heads/main\n",
            "\n",
            "worktree /repo/feature\n",
            "HEAD 222bbb\n",
            "branch refs/heads/feature-x\n",
            "locked reason here\n",
            "\n",
            "worktree /repo/detached\n",
            "HEAD 333ccc\n",
            "detached\n",
            "prunable gitdir file points to non-existent location\n"
        );
        let entries = parse_worktree_list(output);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].branch.as_deref(), Some("main"));
        assert!(!entries[0].locked);
        assert_eq!(entries[1].branch.as_deref(), Some("feature-x"));
        assert!(entries[1].locked);
        assert_eq!(entries[2].branch, None);
        assert!(entries[2].prunable);
    }
}
