//! `git` channel: port of the original `gitService.ts` + `repo/gitCliRepo.ts`
//! (`packages/services/src/git`). Same git CLI invocations, same parsing, same
//! JSON shapes (`packages/shared/src/git.ts`). Errors keep the original messages.
use super::gitutil::{
    ensure_ok, git_binary, run_git, GitOutput, GIT_COMMAND_TIMEOUT, GIT_DIFF_BYTES,
    GIT_DIFF_TIMEOUT, GIT_OUTPUT_BYTES, GIT_PUSH_OUTPUT_BYTES, GIT_PUSH_TIMEOUT,
};
use super::{invalid, req_str, svc_err, Service, SvcResult};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const GIT_OPERATION_MARKERS: &[&str] = &[
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "REBASE_HEAD",
    "rebase-merge",
    "rebase-apply",
    "BISECT_LOG",
];
const DEFAULT_GIT_GRAPH_MAX_COUNT: u64 = 100;
const MAX_GIT_GRAPH_MAX_COUNT: u64 = 200;
const GIT_UNTRACKED_STAT_MAX_BYTES: u64 = 1024 * 1024;

fn ferr(msg: String) -> (String, String) {
    svc_err("fault.git.failed", &msg)
}

// ---------------------------------------------------------------- paths

pub(crate) fn normalize_git_path(p: &str) -> String {
    p.replace('\\', "/")
}

fn normalize_workspace_in_repo_path(p: &str) -> String {
    let n = normalize_git_path(p);
    let n = n.strip_prefix("./").unwrap_or(&n).to_string();
    let n = n.trim_end_matches('/').to_string();
    if n.is_empty() {
        ".".into()
    } else {
        n
    }
}

fn is_path_in_workspace_scope(repo_relative: &str, workspace_in_repo: &str) -> bool {
    let path = normalize_git_path(repo_relative);
    let path = path.strip_prefix("./").unwrap_or(&path);
    let ws = normalize_workspace_in_repo_path(workspace_in_repo);
    if ws == "." {
        return true;
    }
    path == ws || path.starts_with(&format!("{ws}/"))
}

pub(crate) fn to_workspace_relative_git_path(repo_relative: &str, workspace_in_repo: &str) -> String {
    let path = normalize_git_path(repo_relative);
    let path = path.strip_prefix("./").unwrap_or(&path).to_string();
    let ws = normalize_workspace_in_repo_path(workspace_in_repo);
    if ws == "." {
        return path;
    }
    if path == ws {
        return ".".into();
    }
    path.strip_prefix(&format!("{ws}/"))
        .map(str::to_string)
        .unwrap_or(path)
}

fn join_abs(repo_root: &str, repo_relative: &str) -> String {
    let mut p = PathBuf::from(repo_root);
    for seg in repo_relative.split('/') {
        p.push(seg);
    }
    p.to_string_lossy().into_owned()
}

/// Original `normalizeInputPath`: absolute or workspace-relative input ->
/// repo-relative posix path, rejecting paths outside the repo.
pub(crate) fn normalize_input_path(res: &Resolution, input: &str) -> Result<String, String> {
    let raw = if Path::new(input).is_absolute() {
        PathBuf::from(input)
    } else {
        let mut p = PathBuf::from(&res.workspace_path);
        for seg in input.split('/') {
            p.push(seg);
        }
        p
    };
    let abs = std::fs::canonicalize(&raw).unwrap_or(raw);
    let root = Path::new(&res.repo_root);
    let rel = abs
        .strip_prefix(root)
        .map_err(|_| format!("Path is outside repository scope: {input}"))?;
    let rel = normalize_git_path(&rel.to_string_lossy());
    if rel.is_empty() || rel == "." || rel == ".." || rel.starts_with("../") {
        return Err(format!("Path is outside repository scope: {input}"));
    }
    Ok(rel)
}

// ---------------------------------------------------------------- types

#[derive(Debug, Clone)]
pub struct Resolution {
    pub workspace_path: String,
    pub repo_root: String,
    pub workspace_in_repo_path: String,
    pub auto_refresh_watch_paths: Vec<(String, bool)>,
    pub is_git_available: bool,
    pub is_repository: bool,
}

#[derive(Debug, Clone)]
pub struct StatusEntry {
    pub path: String,
    pub original_path: Option<String>,
    pub kind: &'static str,
    pub x: Option<char>,
    pub y: Option<char>,
    pub is_untracked: bool,
    pub is_conflicted: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LineStat {
    pub added: u64,
    pub removed: u64,
    pub kind: Option<&'static str>,
    pub original_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct StatusSnapshot {
    pub resolution: Option<Resolution>,
    pub summary: Value,
    pub entries: Vec<StatusEntry>,
    pub staged_stats: Vec<(String, LineStat)>,
    pub unstaged_stats: Vec<(String, LineStat)>,
    pub untracked_stats: Vec<(String, LineStat)>,
}

impl StatusSnapshot {
    fn res(&self) -> &Resolution {
        self.resolution.as_ref().unwrap_or_else(|| unreachable_res())
    }
}

fn unreachable_res() -> &'static Resolution {
    // Only used as a fallback for the never-constructed default; snapshots are
    // always built with a resolution. Kept total to avoid panicking Option paths.
    use std::sync::OnceLock;
    static R: OnceLock<Resolution> = OnceLock::new();
    R.get_or_init(|| Resolution {
        workspace_path: String::new(),
        repo_root: String::new(),
        workspace_in_repo_path: ".".into(),
        auto_refresh_watch_paths: vec![],
        is_git_available: false,
        is_repository: false,
    })
}

fn stat_get(stats: &[(String, LineStat)], path: &str) -> LineStat {
    stats
        .iter()
        .find(|(p, _)| p == path)
        .map(|(_, s)| s.clone())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- parsing

fn infer_kind_from_status_code(c: char) -> &'static str {
    match c {
        'A' | '?' => "added",
        'D' => "deleted",
        'R' | 'C' => "renamed",
        _ => "modified",
    }
}

fn parse_ahead_behind(v: &str) -> (u64, u64) {
    let mut ahead = 0;
    let mut behind = 0;
    for tok in v.split_whitespace() {
        if let Some(a) = tok.strip_prefix('+') {
            ahead = a.parse().unwrap_or(0);
        } else if let Some(b) = tok.strip_prefix('-') {
            behind = b.parse().unwrap_or(0);
        }
    }
    (ahead, behind)
}

struct ParsedStatus {
    branch_name: Option<String>,
    tracking_branch_name: Option<String>,
    head_ref_type: &'static str,
    ahead: u64,
    behind: u64,
    entries: Vec<StatusEntry>,
}

/// Original `parseStatusPorcelain` (`git status --porcelain=v2 --branch -z`).
fn parse_status_porcelain(stdout: &str) -> ParsedStatus {
    let records: Vec<&str> = stdout.split('\0').filter(|r| !r.is_empty()).collect();
    let mut entries = Vec::new();
    let mut branch_name = None;
    let mut tracking_branch_name = None;
    let mut head_ref_type = "branch";
    let mut ahead = 0;
    let mut behind = 0;
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        if let Some(header) = rec.strip_prefix("# ") {
            if let Some(head) = header.strip_prefix("branch.head ") {
                if head == "(detached)" {
                    branch_name = None;
                    head_ref_type = "detached";
                } else {
                    branch_name = Some(head.to_string());
                    head_ref_type = "branch";
                }
            } else if let Some(up) = header.strip_prefix("branch.upstream ") {
                tracking_branch_name = Some(up.to_string());
            } else if let Some(ab) = header.strip_prefix("branch.ab ") {
                let (a, b) = parse_ahead_behind(ab);
                ahead = a;
                behind = b;
            }
            i += 1;
            continue;
        }
        if let Some(path) = rec.strip_prefix("? ") {
            entries.push(StatusEntry {
                path: normalize_git_path(path),
                original_path: None,
                kind: "added",
                x: None,
                y: Some('?'),
                is_untracked: true,
                is_conflicted: false,
            });
            i += 1;
            continue;
        }
        if rec.starts_with("1 ") {
            let f: Vec<&str> = rec.splitn(9, ' ').collect();
            if f.len() == 9 {
                let xy: Vec<char> = f[1].chars().collect();
                if xy.len() == 2 {
                    let (x, y) = (xy[0], xy[1]);
                    entries.push(StatusEntry {
                        path: normalize_git_path(f[8]),
                        original_path: None,
                        kind: infer_kind_from_status_code(if x != '.' { x } else { y }),
                        x: Some(x),
                        y: Some(y),
                        is_untracked: false,
                        is_conflicted: false,
                    });
                }
            }
            i += 1;
            continue;
        }
        if rec.starts_with("2 ") {
            let f: Vec<&str> = rec.splitn(10, ' ').collect();
            if f.len() == 10 {
                let xy: Vec<char> = f[1].chars().collect();
                let original_path = records.get(i + 1).map(|s| normalize_git_path(s));
                if original_path.is_some() {
                    i += 1;
                }
                if xy.len() == 2 {
                    entries.push(StatusEntry {
                        path: normalize_git_path(f[9]),
                        original_path,
                        kind: "renamed",
                        x: Some(xy[0]),
                        y: Some(xy[1]),
                        is_untracked: false,
                        is_conflicted: false,
                    });
                }
            }
            i += 1;
            continue;
        }
        if rec.starts_with("u ") {
            let f: Vec<&str> = rec.splitn(11, ' ').collect();
            if f.len() == 11 {
                let xy: Vec<char> = f[1].chars().collect();
                if xy.len() == 2 {
                    entries.push(StatusEntry {
                        path: normalize_git_path(f[10]),
                        original_path: None,
                        kind: "modified",
                        x: Some(xy[0]),
                        y: Some(xy[1]),
                        is_untracked: false,
                        is_conflicted: true,
                    });
                }
            }
            i += 1;
            continue;
        }
        i += 1;
    }
    ParsedStatus {
        branch_name,
        tracking_branch_name,
        head_ref_type,
        ahead,
        behind,
        entries,
    }
}

fn parse_numstat_value(v: &str) -> u64 {
    if v == "-" {
        0
    } else {
        v.parse().unwrap_or(0)
    }
}

fn infer_kind_from_numstat(stat: &LineStat) -> &'static str {
    if let Some(k) = stat.kind {
        return k;
    }
    if stat.added > 0 && stat.removed == 0 {
        return "added";
    }
    if stat.removed > 0 && stat.added == 0 {
        return "deleted";
    }
    "modified"
}

/// Original `parseNumstat` (`git diff --numstat -z --find-renames`).
fn parse_numstat(stdout: &str) -> Vec<(String, LineStat)> {
    let records: Vec<&str> = stdout.split('\0').collect();
    let mut stats: Vec<(String, LineStat)> = Vec::new();
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        i += 1;
        if rec.is_empty() {
            continue;
        }
        let fields: Vec<&str> = rec.split('\t').collect();
        if fields.len() < 3 {
            continue;
        }
        let added = parse_numstat_value(fields[0]);
        let removed = parse_numstat_value(fields[1]);
        let path_field = fields[2..].join("\t");
        if !path_field.is_empty() {
            stats.push((
                normalize_git_path(&path_field),
                LineStat {
                    added,
                    removed,
                    ..Default::default()
                },
            ));
            continue;
        }
        // rename: empty path field, then two records (original, new)
        let original = records.get(i).copied().unwrap_or("");
        let renamed = records.get(i + 1).copied().unwrap_or("");
        i += 2;
        if renamed.is_empty() {
            continue;
        }
        stats.push((
            normalize_git_path(renamed),
            LineStat {
                added,
                removed,
                kind: Some("renamed"),
                original_path: Some(normalize_git_path(original)),
            },
        ));
    }
    stats
}

// Count newlines of an untracked file within the original budget
/// (`buildUntrackedStats`): >1MB, NUL byte or read error -> 0 lines.
fn count_untracked_file_lines(abs: &Path) -> u64 {
    let meta = match std::fs::metadata(abs) {
        Ok(m) if m.is_file() && m.len() <= GIT_UNTRACKED_STAT_MAX_BYTES => m,
        _ => return 0,
    };
    let _ = meta;
    let data = match std::fs::read(abs) {
        Ok(d) => d,
        Err(_) => return 0,
    };
    if data.len() as u64 > GIT_UNTRACKED_STAT_MAX_BYTES || data.contains(&0) {
        return 0;
    }
    let mut lines = data.iter().filter(|b| **b == b'\n').count() as u64;
    if !data.is_empty() && !data.ends_with(b"\n") {
        lines += 1;
    }
    lines
}

fn build_untracked_stats(repo_root: &str, entries: &[StatusEntry]) -> Vec<(String, LineStat)> {
    entries
        .iter()
        .filter(|e| e.is_untracked)
        .map(|e| {
            let added = count_untracked_file_lines(Path::new(&join_abs(repo_root, &e.path)));
            (
                e.path.clone(),
                LineStat {
                    added,
                    ..Default::default()
                },
            )
        })
        .collect()
}

fn empty_summary(res: &Resolution) -> Value {
    summary_value(
        res,
        None,
        None,
        "branch",
        0,
        0,
        false,
        res.is_git_available,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn summary_value(
    res: &Resolution,
    branch_name: Option<&str>,
    tracking: Option<&str>,
    head_ref_type: &str,
    ahead: u64,
    behind: u64,
    dirty: bool,
    git_available: bool,
    is_repo: bool,
) -> Value {
    json!({
        "workspacePath": res.workspace_path,
        "repoRoot": res.repo_root,
        "workspaceInRepoPath": res.workspace_in_repo_path,
        "autoRefreshWatchPaths": res.auto_refresh_watch_paths.iter()
            .map(|(p, r)| json!({"path": p, "recursive": r}))
            .collect::<Vec<_>>(),
        "branchName": branch_name,
        "trackingBranchName": tracking,
        "headRefType": head_ref_type,
        "ahead": ahead,
        "behind": behind,
        "isDirty": dirty,
        "isGitAvailable": git_available,
        "isRepository": is_repo,
    })
}

// ---------------------------------------------------------------- resolution

fn normalize_watch_path(path: &str) -> String {
    let t = path.trim();
    if t == "/" || t.len() <= 3 && t.chars().nth(1) == Some(':') {
        return t.to_string();
    }
    t.trim_end_matches(['/', '\\']).to_string()
}

fn build_auto_refresh_watch_paths(
    workspace_path: &str,
    absolute_git_dir: &str,
    git_common_dir: &str,
) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut add = |p: String| {
        let n = normalize_watch_path(&p);
        if !n.is_empty() && !out.iter().any(|(e, _)| *e == n) {
            out.push((n, true));
        }
    };
    add(absolute_git_dir.to_string());
    let common = if git_common_dir.is_empty() {
        absolute_git_dir.to_string()
    } else if Path::new(git_common_dir).is_absolute() {
        git_common_dir.to_string()
    } else {
        Path::new(workspace_path)
            .join(git_common_dir)
            .to_string_lossy()
            .into_owned()
    };
    add(common);
    out
}

fn is_not_repository_result(out: &GitOutput) -> bool {
    let e = out.stderr.to_lowercase();
    e.contains("not a git repository") || e.contains("outside repository")
}

fn is_missing_workdir_result(out: &GitOutput) -> bool {
    let e = out.stderr.to_lowercase();
    e.contains("unable to read current working directory") || e.contains("no such file or directory")
}

pub(crate) fn resolve_repository(workspace_path: &str) -> Result<Resolution, String> {
    let not_repo = |available: bool| Resolution {
        workspace_path: workspace_path.to_string(),
        repo_root: workspace_path.to_string(),
        workspace_in_repo_path: ".".into(),
        auto_refresh_watch_paths: vec![],
        is_git_available: available,
        is_repository: false,
    };
    if git_binary().is_none() {
        return Ok(not_repo(false));
    }
    let result = run_git(
        workspace_path,
        &[
            "rev-parse",
            "--show-toplevel",
            "--show-prefix",
            "--absolute-git-dir",
            "--git-common-dir",
        ],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    );
    let result = match result {
        Ok(r) => r,
        Err(_) => return Ok(not_repo(true)), // missing cwd / spawn failure
    };
    if result.exit_code != Some(0) {
        if is_missing_workdir_result(&result) || is_not_repository_result(&result) {
            return Ok(not_repo(true));
        }
        ensure_ok("git rev-parse", &result, &[0])?;
    }
    let normalized = result.stdout.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let repo_root = lines.first().map(|l| l.trim()).unwrap_or("");
    if repo_root.is_empty() {
        return Err("Failed to resolve Git repository root".into());
    }
    let prefix = lines.get(1).copied().unwrap_or("");
    let git_dir = lines.get(2).map(|l| l.trim()).unwrap_or("");
    let common_dir = lines.get(3).map(|l| l.trim()).unwrap_or("");
    Ok(Resolution {
        workspace_path: workspace_path.to_string(),
        repo_root: repo_root.to_string(),
        workspace_in_repo_path: normalize_workspace_in_repo_path(prefix),
        auto_refresh_watch_paths: build_auto_refresh_watch_paths(
            workspace_path,
            git_dir,
            common_dir,
        ),
        is_git_available: true,
        is_repository: true,
    })
}

fn ensure_repository_available(res: &Resolution, label: &str) -> Result<(), String> {
    if !res.is_git_available {
        return Err(format!("Cannot {label}: Git binary is not available"));
    }
    if !res.is_repository {
        return Err(format!(
            "Cannot {label}: workspace is not inside a Git repository"
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------- status

fn execute_git_status(res: &Resolution, untracked_mode: &str) -> Result<GitOutput, String> {
    run_git(
        &res.repo_root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            &format!("--untracked-files={untracked_mode}"),
            "-z",
        ],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    )
}

pub struct GitService {
    /// Repo roots whose detailed untracked status once overflowed the output cap;
    /// they stay in collapsed (`normal`) mode, mirroring the original.
    collapsed_untracked: Mutex<HashSet<String>>,
}

impl Default for GitService {
    fn default() -> Self {
        Self::new()
    }
}

impl GitService {
    pub fn new() -> Self {
        Self {
            collapsed_untracked: Mutex::new(HashSet::new()),
        }
    }

    fn run_git_status(&self, res: &Resolution) -> Result<GitOutput, String> {
        let collapsed = self.collapsed_untracked.lock().unwrap().contains(&res.repo_root);
        let mode = if collapsed { "normal" } else { "all" };
        let result = execute_git_status(res, mode)?;
        if collapsed || !result.output_truncated {
            return Ok(result);
        }
        self.collapsed_untracked
            .lock()
            .unwrap()
            .insert(res.repo_root.clone());
        execute_git_status(res, "normal")
    }

    fn get_status(&self, workspace_path: &str) -> Result<StatusSnapshot, String> {
        let resolution = resolve_repository(workspace_path)?;
        if !resolution.is_git_available || !resolution.is_repository {
            return Ok(StatusSnapshot {
                summary: empty_summary(&resolution),
                resolution: Some(resolution),
                ..Default::default()
            });
        }
        let status_result = self.run_git_status(&resolution)?;
        let staged_result = run_git(
            &resolution.repo_root,
            &["diff", "--cached", "--numstat", "-z", "--find-renames", "--"],
            &[],
            GIT_COMMAND_TIMEOUT,
            GIT_OUTPUT_BYTES,
        )?;
        let unstaged_result = run_git(
            &resolution.repo_root,
            &["diff", "--numstat", "-z", "--find-renames", "--"],
            &[],
            GIT_COMMAND_TIMEOUT,
            GIT_OUTPUT_BYTES,
        )?;
        ensure_ok("git status", &status_result, &[0])?;
        ensure_ok("git diff --cached --numstat", &staged_result, &[0])?;
        ensure_ok("git diff --numstat", &unstaged_result, &[0])?;

        let parsed = parse_status_porcelain(&status_result.stdout);
        let untracked_stats = build_untracked_stats(&resolution.repo_root, &parsed.entries);
        let summary = summary_value(
            &resolution,
            parsed.branch_name.as_deref(),
            parsed.tracking_branch_name.as_deref(),
            parsed.head_ref_type,
            parsed.ahead,
            parsed.behind,
            !parsed.entries.is_empty(),
            true,
            true,
        );
        Ok(StatusSnapshot {
            resolution: Some(resolution),
            summary,
            entries: parsed.entries,
            staged_stats: parse_numstat(&staged_result.stdout),
            unstaged_stats: parse_numstat(&unstaged_result.stdout),
            untracked_stats,
        })
    }
}

// ---------------------------------------------------------------- changes

fn build_file_change(
    snap: &StatusSnapshot,
    entry: &StatusEntry,
    section: &str,
    added: u64,
    removed: u64,
) -> Value {
    let res = snap.res();
    let mut v = Map::new();
    v.insert("path".into(), json!(join_abs(&res.repo_root, &entry.path)));
    v.insert("repoRelativePath".into(), json!(entry.path));
    v.insert(
        "workspaceRelativePath".into(),
        json!(to_workspace_relative_git_path(&entry.path, &res.workspace_in_repo_path)),
    );
    if let Some(x) = entry.x {
        v.insert("x".into(), json!(x.to_string()));
    }
    if let Some(y) = entry.y {
        v.insert("y".into(), json!(y.to_string()));
    }
    v.insert("kind".into(), json!(entry.kind));
    v.insert("section".into(), json!(section));
    v.insert("added".into(), json!(added));
    v.insert("removed".into(), json!(removed));
    v.insert("isStaged".into(), json!(section == "staged"));
    v.insert("isUntracked".into(), json!(section == "untracked"));
    v.insert("isConflicted".into(), json!(section == "conflicted"));
    Value::Object(v)
}

fn matches_scope(snap: &StatusSnapshot, path: &str, original: Option<&str>) -> bool {
    let ws = &snap.res().workspace_in_repo_path;
    is_path_in_workspace_scope(path, ws)
        || original
            .map(|o| is_path_in_workspace_scope(o, ws))
            .unwrap_or(false)
}

/// Original `getChangesForSource` + `shouldIncludeUntrackedChange`.
fn get_changes_for_source(snap: &StatusSnapshot, source_id: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for entry in &snap.entries {
        if !matches_scope(snap, &entry.path, entry.original_path.as_deref()) {
            continue;
        }
        if source_id == "staged" {
            if entry.is_untracked || entry.is_conflicted || entry.x.is_none() || entry.x == Some('.')
            {
                continue;
            }
            let stat = stat_get(&snap.staged_stats, &entry.path);
            out.push(build_file_change(snap, entry, "staged", stat.added, stat.removed));
            continue;
        }
        if entry.is_conflicted {
            out.push(build_file_change(snap, entry, "conflicted", 0, 0));
            continue;
        }
        if entry.is_untracked {
            let stat = stat_get(&snap.untracked_stats, &entry.path);
            if !(entry.path.ends_with('/') || stat.added > 0 || stat.removed > 0) {
                continue;
            }
            out.push(build_file_change(snap, entry, "untracked", stat.added, stat.removed));
            continue;
        }
        if entry.y.is_none() || entry.y == Some('.') {
            continue;
        }
        let stat = stat_get(&snap.unstaged_stats, &entry.path);
        out.push(build_file_change(snap, entry, "unstaged", stat.added, stat.removed));
    }
    out
}

// ---------------------------------------------------------------- diff helpers

fn is_previewable_text(content: &[u8]) -> bool {
    !content.contains(&0)
}

fn read_working_tree_preview(absolute: &str) -> Option<String> {
    let meta = std::fs::metadata(absolute).ok()?;
    if !meta.is_file() || meta.len() > GIT_DIFF_BYTES as u64 {
        return None;
    }
    let data = std::fs::read(absolute).ok()?;
    if !is_previewable_text(&data) {
        return None;
    }
    Some(String::from_utf8_lossy(&data).into_owned())
}

fn read_git_blob_preview(repo_root: &str, refspec: &str, path: &str) -> Option<String> {
    let result = run_git(
        repo_root,
        &["show", &format!("{refspec}:{path}")],
        &[],
        GIT_DIFF_TIMEOUT,
        GIT_DIFF_BYTES,
    )
    .ok()?;
    if result.timed_out || result.output_truncated || result.exit_code != Some(0) {
        return None;
    }
    if !is_previewable_text(result.stdout.as_bytes()) {
        return None;
    }
    Some(result.stdout)
}

fn to_complete_diff_contents(before: Option<String>, after: Option<String>) -> Option<(String, String)> {
    match (before, after) {
        (Some(b), Some(a)) => Some((b, a)),
        _ => None,
    }
}

fn is_binary_diff(stdout: &str) -> bool {
    stdout.contains("GIT binary patch") || stdout.contains("Binary files ")
}

fn diff_result_value(
    path: &str,
    availability: &str,
    patch: Option<String>,
    before: Option<String>,
    after: Option<String>,
    summary: Option<String>,
) -> Value {
    json!({
        "path": path,
        "availability": availability,
        "patch": patch,
        "beforeContent": before,
        "afterContent": after,
        "summary": summary,
    })
}

/// Original `toDiffResult`.
fn to_diff_result(path: &str, result: &GitOutput, allowed: &[i32], empty_summary: &str) -> Value {
    if result.timed_out {
        return diff_result_value(path, "unavailable", None, None, None, Some("Git diff command timed out.".into()));
    }
    if result.output_truncated {
        return diff_result_value(path, "truncated", None, None, None, Some("Git diff output exceeded the preview limit.".into()));
    }
    if !allowed.contains(&result.exit_code.unwrap_or(-1)) {
        let e = result.stderr.trim();
        let o = result.stdout.trim();
        let detail = if !e.is_empty() { e } else { o };
        return diff_result_value(path, "unavailable", None, None, None, Some(detail.to_string()));
    }
    if result.stdout.trim().is_empty() {
        return diff_result_value(path, "unavailable", None, None, None, Some(empty_summary.into()));
    }
    if is_binary_diff(&result.stdout) {
        return diff_result_value(path, "binary", None, None, None, Some("Binary diff is not previewable.".into()));
    }
    diff_result_value(path, "patch", Some(result.stdout.clone()), None, None, None)
}

fn with_diff_contents(diff: Value, contents: Option<(String, String)>) -> Value {
    if diff["availability"] != json!("patch") {
        return diff;
    }
    let Some((before, after)) = contents else {
        return diff;
    };
    let mut v = diff;
    v["beforeContent"] = json!(before);
    v["afterContent"] = json!(after);
    v
}

/// Original `buildUntrackedTextDiffResult`: stable single-file patch for
/// untracked files (no platform diff headers).
fn build_untracked_text_diff(absolute: &str, repo_relative: &str) -> Option<Value> {
    let data = std::fs::read(absolute).ok()?;
    if data.contains(&0) {
        return Some(diff_result_value(absolute, "binary", None, None, None, Some("Binary diff is not previewable.".into())));
    }
    if data.len() > GIT_DIFF_BYTES {
        return Some(diff_result_value(absolute, "truncated", None, None, None, Some("Git diff output exceeded the preview limit.".into())));
    }
    let content = String::from_utf8_lossy(&data).into_owned();
    let normalized = content.replace("\r\n", "\n");
    let has_trailing_newline = normalized.ends_with('\n');
    let mut lines: Vec<&str> = normalized.split('\n').collect();
    if normalized.is_empty() {
        lines = vec![];
    } else if has_trailing_newline {
        lines.pop();
    }
    let normalized_path = normalize_git_path(repo_relative);
    let mut patch_lines = vec![format!("--- /dev/null"), format!("+++ b/{normalized_path}")];
    if !lines.is_empty() {
        patch_lines.push(format!("@@ -0,0 +1,{} @@", lines.len()));
        for line in &lines {
            patch_lines.push(format!("+{line}"));
        }
        if !has_trailing_newline {
            patch_lines.push("\\ No newline at end of file".into());
        }
    }
    let patch = format!("{}\n", patch_lines.join("\n"));
    Some(diff_result_value(
        absolute,
        "patch",
        Some(patch),
        Some(String::new()),
        Some(content),
        None,
    ))
}

// ---------------------------------------------------------------- branch mutation issues

fn to_invalid_branch_name_issue(detail: Option<String>) -> Value {
    json!({
        "code": "invalid-branch-name",
        "message": "Branch name is invalid.",
        "detail": detail.and_then(|d| { let t = d.trim().to_string(); if t.is_empty() { None } else { Some(t) } }),
    })
}

fn extract_indented_paths(lines: &[String], header_needle: &str) -> Vec<String> {
    let Some(start) = lines.iter().position(|l| l.to_lowercase().contains(header_needle)) else {
        return vec![];
    };
    let mut paths = vec![];
    for line in &lines[start + 1..] {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) {
            break;
        }
        let v = line.trim();
        if !v.is_empty() {
            paths.push(normalize_git_path(v));
        }
    }
    paths
}

/// Original `parseGitBranchMutationIssues`: stderr text -> stable issue codes.
fn parse_branch_mutation_issues(result: &GitOutput) -> Vec<Value> {
    let detail = {
        let e = result.stderr.trim();
        let o = result.stdout.trim();
        if !e.is_empty() {
            Some(e.to_string())
        } else if !o.is_empty() {
            Some(o.to_string())
        } else {
            None
        }
    };
    let normalized = detail.clone().unwrap_or_default().to_lowercase();
    let lines: Vec<String> = detail
        .clone()
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .split('\n')
        .map(|l| l.trim_end().to_string())
        .collect();

    let tracked = ["your local changes to the following files would be overwritten by checkout",
        "your local changes to the following files would be overwritten by switch"]
        .iter()
        .find_map(|h| {
            let p = extract_indented_paths(&lines, h);
            if p.is_empty() { None } else { Some(p) }
        });
    if let Some(paths) = tracked {
        return vec![json!({
            "code": "tracked-changes-would-be-overwritten",
            "message": "Tracked changes would be overwritten by switching branches.",
            "paths": paths,
            "detail": detail,
        })];
    }
    let untracked = ["the following untracked working tree files would be overwritten by checkout",
        "the following untracked working tree files would be overwritten by switch"]
        .iter()
        .find_map(|h| {
            let p = extract_indented_paths(&lines, h);
            if p.is_empty() { None } else { Some(p) }
        });
    if let Some(paths) = untracked {
        return vec![json!({
            "code": "untracked-changes-would-be-overwritten",
            "message": "Untracked files would be overwritten by switching branches.",
            "paths": paths,
            "detail": detail,
        })];
    }
    if normalized.contains("already exists") {
        return vec![json!({"code": "branch-already-exists", "message": "Branch already exists.", "detail": detail})];
    }
    if normalized.contains("invalid reference:") {
        return vec![json!({"code": "target-branch-not-found", "message": "Target branch was not found.", "detail": detail})];
    }
    if normalized.contains("is already used by worktree at") {
        return vec![json!({"code": "branch-in-other-worktree", "message": "Branch is already checked out in another worktree.", "detail": detail})];
    }
    if normalized.contains("resolve your current index first") {
        return vec![json!({"code": "conflicts-present", "message": "Repository still has unresolved conflicts.", "detail": detail})];
    }
    let ops = ["merging", "rebasing", "cherry-picking", "reverting", "bisecting"];
    if ops.iter().any(|op| normalized.contains(&format!("cannot switch branch while {op}")))
        || normalized.contains("you have not concluded your merge")
        || normalized.contains("rebase in progress")
    {
        return vec![json!({"code": "operation-in-progress", "message": "Another Git operation is still in progress.", "detail": detail})];
    }
    vec![json!({"code": "unknown", "message": "Git could not complete the branch operation.", "detail": detail})]
}

fn branch_mutation_failure(action: &str, branch: Option<String>, summary: Value, issues: Vec<Value>, created: bool) -> Value {
    json!({
        "ok": false,
        "action": action,
        "branchName": branch,
        "didChange": false,
        "created": created,
        "summary": summary,
        "issues": issues,
    })
}

fn branch_mutation_success(action: &str, branch: &str, did_change: bool, created: bool, summary: Value) -> Value {
    json!({
        "ok": true,
        "action": action,
        "branchName": branch,
        "didChange": did_change,
        "created": created,
        "summary": summary,
        "issues": [],
    })
}

fn validate_branch_name(res: &Resolution, name: &str) -> Result<Option<Value>, String> {
    let result = run_git(
        &res.repo_root,
        &["check-ref-format", "--branch", name],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    )?;
    if result.timed_out || result.output_truncated {
        ensure_ok("git check-ref-format --branch", &result, &[0])?;
    }
    if result.exit_code == Some(0) {
        return Ok(None);
    }
    let detail = {
        let e = result.stderr.trim().to_string();
        if e.is_empty() { None } else { Some(e) }
    };
    Ok(Some(to_invalid_branch_name_issue(detail)))
}

fn has_operation_in_progress(res: &Resolution) -> Result<bool, String> {
    let mut args: Vec<String> = vec!["rev-parse".into()];
    for marker in GIT_OPERATION_MARKERS {
        args.push("--git-path".into());
        args.push(marker.to_string());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = run_git(&res.repo_root, &arg_refs, &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
    ensure_ok("git rev-parse --git-path", &result, &[0])?;
    let exists = result
        .stdout
        .replace("\r\n", "\n")
        .split('\n')
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .any(|line| {
            let p = if Path::new(line).is_absolute() {
                PathBuf::from(line)
            } else {
                Path::new(&res.repo_root).join(line)
            };
            p.exists()
        });
    Ok(exists)
}

fn read_optional_git_config(res: &Resolution, key: &str) -> Result<Option<String>, String> {
    let result = run_git(
        &res.repo_root,
        &["config", "--get", key],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    )?;
    if result.timed_out || result.output_truncated {
        ensure_ok(&format!("git config --get {key}"), &result, &[0])?;
    }
    match result.exit_code {
        Some(0) => {
            let v = result.stdout.trim().to_string();
            Ok(if v.is_empty() { None } else { Some(v) })
        }
        Some(1) => Ok(None),
        _ => {
            ensure_ok(&format!("git config --get {key}"), &result, &[0])?;
            Ok(None)
        }
    }
}

fn list_remotes(res: &Resolution) -> Result<Vec<String>, String> {
    let result = run_git(
        &res.repo_root,
        &["remote"],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    )?;
    ensure_ok("git remote", &result, &[0])?;
    Ok(result
        .stdout
        .replace("\r\n", "\n")
        .split('\n')
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
        .collect())
}

fn parse_tracking_remote_name(tracking: Option<&str>) -> Option<String> {
    let name = tracking?.split('/').next()?.trim().to_string();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

// ---------------------------------------------------------------- commit graph

fn parse_git_graph_refs(raw: &str) -> Vec<Value> {
    let mut refs: Vec<Value> = vec![];
    let mut add = |name: &str, kind: &str| {
        if !refs.iter().any(|r| r["name"] == json!(name) && r["kind"] == json!(kind)) {
            refs.push(json!({"name": name, "kind": kind}));
        }
    };
    for dec in raw.split(',').map(str::trim).filter(|d| !d.is_empty()) {
        if let Some(pointed) = dec.strip_prefix("HEAD -> ") {
            add("HEAD", "head");
            parse_one_ref(pointed.trim(), &mut add);
            continue;
        }
        parse_one_ref(dec, &mut add);
    }
    refs
}

fn parse_one_ref(r: &str, add: &mut impl FnMut(&str, &str)) {
    if r.is_empty() {
        return;
    }
    if r == "HEAD" {
        return add("HEAD", "head");
    }
    if let Some(tag) = r.strip_prefix("tag: ") {
        let name = tag.trim().strip_prefix("refs/tags/").unwrap_or(tag.trim());
        if !name.is_empty() {
            return add(name, "tag");
        }
        return;
    }
    if let Some(b) = r.strip_prefix("refs/heads/") {
        if !b.is_empty() {
            return add(b, "branch");
        }
        return;
    }
    if let Some(b) = r.strip_prefix("refs/remotes/") {
        if !b.is_empty() {
            return add(b, "remote");
        }
        return;
    }
    if let Some(t) = r.strip_prefix("refs/tags/") {
        if !t.is_empty() {
            return add(t, "tag");
        }
        return;
    }
    add(r, if r.contains('/') { "remote" } else { "branch" });
}

fn parse_git_graph_records(stdout: &str) -> Vec<Value> {
    stdout
        .split('\u{1e}')
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .filter_map(|rec| {
            let f: Vec<&str> = rec.split('\0').collect();
            let hash = f.first().copied().unwrap_or("");
            if hash.is_empty() {
                return None;
            }
            let parents: Vec<&str> = f
                .get(1)
                .copied()
                .unwrap_or("")
                .split(' ')
                .filter(|p| !p.is_empty())
                .collect();
            let author = f.get(2).copied().unwrap_or("");
            let ts: Option<u64> = f.get(3).and_then(|s| s.parse::<u64>().ok());
            let subject = f.get(4).copied().unwrap_or("");
            let decorations = f.get(5).copied().unwrap_or("");
            Some(json!({
                "hash": hash,
                "parents": parents,
                "refs": parse_git_graph_refs(decorations),
                "subject": subject,
                "authorName": if author.is_empty() { Value::Null } else { json!(author) },
                "authoredAtMs": ts.map(|t| json!(t * 1000)).unwrap_or(Value::Null),
            }))
        })
        .collect()
}

fn parse_branch_ref_records(stdout: &str, current: Option<&str>) -> Vec<Value> {
    let mut branches: Vec<Value> = stdout
        .replace("\r\n", "\n")
        .split('\n')
        .filter(|l| !l.is_empty())
        .filter_map(|line| {
            let f: Vec<&str> = line.split('\0').collect();
            let name = f.first().copied().unwrap_or("");
            if name.is_empty() {
                return None;
            }
            let upstream = f.get(1).copied().unwrap_or("");
            let hash = f.get(2).copied().unwrap_or("");
            let ts: Option<u64> = f.get(3).and_then(|s| s.parse::<u64>().ok());
            Some(json!({
                "name": name,
                "isCurrent": Some(name) == current,
                "upstreamName": if upstream.is_empty() { Value::Null } else { json!(upstream) },
                "commitHash": if hash.is_empty() { Value::Null } else { json!(hash) },
                "commitTimestampMs": ts.map(|t| json!(t * 1000)).unwrap_or(Value::Null),
            }))
        })
        .collect();
    branches.sort_by(|a, b| {
        let cur_b = b["isCurrent"].as_bool().unwrap_or(false);
        let cur_a = a["isCurrent"].as_bool().unwrap_or(false);
        cur_b
            .cmp(&cur_a)
            .then_with(|| {
                let ta = a["commitTimestampMs"].as_i64().unwrap_or(i64::MIN);
                let tb = b["commitTimestampMs"].as_i64().unwrap_or(i64::MIN);
                tb.cmp(&ta)
            })
            .then_with(|| {
                a["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["name"].as_str().unwrap_or(""))
            })
    });
    branches
}

// ---------------------------------------------------------------- diff contents

fn read_branch_diff_contents(
    repo_root: &str,
    path: &str,
    tracking: &str,
) -> Option<(String, String)> {
    let merge_base = run_git(
        repo_root,
        &["merge-base", tracking, "HEAD"],
        &[],
        GIT_COMMAND_TIMEOUT,
        GIT_OUTPUT_BYTES,
    )
    .ok()
    .filter(|r| r.exit_code == Some(0))
    .map(|r| r.stdout.trim().to_string())
    .unwrap_or_default();
    let before_ref = if merge_base.is_empty() {
        tracking.to_string()
    } else {
        merge_base
    };
    to_complete_diff_contents(
        read_git_blob_preview(repo_root, &before_ref, path),
        read_git_blob_preview(repo_root, "HEAD", path),
    )
}

// ---------------------------------------------------------------- service impl

fn workspace_param(p: &Value) -> Result<String, (String, String)> {
    let o = p.as_object().ok_or_else(|| invalid("params"))?;
    req_str(o, "workspacePath")
}

impl GitService {
    fn get_diff(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let workspace = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let resolution = resolve_repository(workspace)?;
        let absolute = if Path::new(path).is_absolute() {
            path.to_string()
        } else {
            let mut b = PathBuf::from(workspace);
            for seg in path.split('/') {
                b.push(seg);
            }
            b.to_string_lossy().into_owned()
        };
        if !resolution.is_git_available {
            return Ok(diff_result_value(&absolute, "unavailable", None, None, None, Some("Git binary is not available in the current environment.".into())));
        }
        if !resolution.is_repository {
            return Ok(diff_result_value(&absolute, "unavailable", None, None, None, Some("Workspace is not inside a Git repository.".into())));
        }
        let repo_relative = normalize_input_path(&resolution, path)?;
        let source_id = o.get("sourceId").and_then(Value::as_str);

        if source_id == Some("branch") {
            let status = self.get_status(workspace)?;
            let tracking = status.summary["trackingBranchName"].as_str().map(str::to_string);
            let Some(tracking) = tracking else {
                return Ok(diff_result_value(&absolute, "unavailable", None, None, None, Some("Current branch does not have an upstream branch.".into())));
            };
            let diff = run_git(
                &resolution.repo_root,
                &["diff", "--no-ext-diff", "--no-color", "--binary", "--find-renames",
                  &format!("{tracking}...HEAD"), "--", &repo_relative],
                &[],
                GIT_DIFF_TIMEOUT,
                GIT_DIFF_BYTES,
            )?;
            let parsed = to_diff_result(&absolute, &diff, &[0], "No branch comparison diff is available for this file.");
            let contents = read_branch_diff_contents(&resolution.repo_root, &repo_relative, &tracking);
            return Ok(with_diff_contents(parsed, contents));
        }

        let staged = o.get("staged").and_then(Value::as_bool).unwrap_or(source_id == Some("staged"));
        let diff = if staged {
            run_git(&resolution.repo_root,
                &["diff", "--cached", "--no-ext-diff", "--no-color", "--binary", "--", &repo_relative],
                &[], GIT_DIFF_TIMEOUT, GIT_DIFF_BYTES)?
        } else {
            run_git(&resolution.repo_root,
                &["diff", "--no-ext-diff", "--no-color", "--binary", "--", &repo_relative],
                &[], GIT_DIFF_TIMEOUT, GIT_DIFF_BYTES)?
        };
        let parsed = to_diff_result(&absolute, &diff, &[0], "No Git diff is available for this file.");
        if parsed["availability"] != json!("unavailable") || staged {
            let contents = if staged {
                to_complete_diff_contents(
                    read_git_blob_preview(&resolution.repo_root, "HEAD", &repo_relative),
                    read_git_blob_preview(&resolution.repo_root, "", &repo_relative),
                )
            } else {
                to_complete_diff_contents(
                    read_git_blob_preview(&resolution.repo_root, "", &repo_relative),
                    read_working_tree_preview(&absolute),
                )
            };
            return Ok(with_diff_contents(parsed, contents));
        }
        // Untracked files: stable single-file patch, then --no-index fallback.
        if !Path::new(&absolute).exists() {
            return Ok(parsed);
        }
        if let Some(untracked) = build_untracked_text_diff(&absolute, &repo_relative) {
            return Ok(untracked);
        }
        let null_dev = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let no_index = run_git(
            &resolution.repo_root,
            &["diff", "--no-index", "--no-ext-diff", "--no-color", "--binary", null_dev, &absolute],
            &[],
            GIT_DIFF_TIMEOUT,
            GIT_DIFF_BYTES,
        )?;
        Ok(to_diff_result(&absolute, &no_index, &[0, 1], "No previewable diff is available for this file."))
    }

    fn get_branch_comparison(&self, workspace: &str) -> Result<Value, String> {
        let status = self.get_status(workspace)?;
        let res = status.res().clone();
        let tracking = status.summary["trackingBranchName"].as_str().map(str::to_string);
        if !res.is_git_available || !res.is_repository || tracking.is_none() {
            return Ok(json!({
                "baseRef": tracking,
                "headRef": status.summary["branchName"].as_str().unwrap_or("HEAD"),
                "comparisonLabel": Value::Null,
                "changes": [],
            }));
        }
        let tracking = tracking.unwrap_or_default();
        let result = run_git(
            &res.repo_root,
            &["diff", "--numstat", "-z", "--find-renames", &format!("{tracking}...HEAD"), "--"],
            &[],
            GIT_COMMAND_TIMEOUT,
            GIT_OUTPUT_BYTES,
        )?;
        ensure_ok("git diff --numstat upstream...HEAD", &result, &[0])?;
        let changes: Vec<Value> = parse_numstat(&result.stdout)
            .into_iter()
            .filter(|(path, stat)| matches_scope(&status, path, stat.original_path.as_deref()))
            .map(|(path, stat)| {
                let mut e = StatusEntry {
                    path: path.clone(),
                    original_path: stat.original_path.clone(),
                    kind: infer_kind_from_numstat(&stat),
                    x: None,
                    y: None,
                    is_untracked: false,
                    is_conflicted: false,
                };
                e.kind = infer_kind_from_numstat(&stat);
                let mut v = build_file_change(&status, &e, "branch", stat.added, stat.removed);
                v["isStaged"] = json!(false);
                v
            })
            .collect();
        let branch = status.summary["branchName"].as_str();
        let label = match branch {
            Some(b) => format!("{b} -> {tracking}"),
            None => format!("HEAD -> {tracking}"),
        };
        Ok(json!({
            "baseRef": tracking,
            "headRef": branch.unwrap_or("HEAD"),
            "comparisonLabel": label,
            "changes": changes,
        }))
    }

    fn resolve_push_remote(&self, status: &StatusSnapshot) -> Result<String, String> {
        let res = status.res();
        ensure_repository_available(res, "push changes")?;
        let branch = status.summary["branchName"]
            .as_str()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if branch.is_empty() {
            return Err("Cannot resolve a Git push remote without a current branch.".into());
        }
        if let Some(r) = read_optional_git_config(res, &format!("branch.{branch}.remote"))? {
            return Ok(r);
        }
        if let Some(r) = read_optional_git_config(res, "remote.pushDefault")? {
            return Ok(r);
        }
        let remotes = list_remotes(res)?;
        if remotes.iter().any(|r| r == "origin") {
            return Ok("origin".into());
        }
        if remotes.len() == 1 {
            return Ok(remotes.into_iter().next().unwrap_or_default());
        }
        if remotes.is_empty() {
            return Err("No Git remote is configured for the current repository.".into());
        }
        Err("Multiple Git remotes are configured. Configure branch.<name>.remote or remote.pushDefault first.".into())
    }

    fn commit(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let workspace = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
        let message = o.get("message").and_then(Value::as_str).ok_or("message")?.trim().to_string();
        if message.is_empty() {
            return Err("Commit message cannot be empty".into());
        }
        let paths: Vec<String> = o
            .get("paths")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        let staged_only = o.get("stagedOnly").and_then(Value::as_bool).unwrap_or(false);
        let resolution = resolve_repository(workspace)?;
        ensure_repository_available(&resolution, "commit changes")?;
        let mut repo_paths: Vec<String> = vec![];
        for path in &paths {
            let n = normalize_input_path(&resolution, path)?;
            if !repo_paths.contains(&n) {
                repo_paths.push(n);
            }
        }

        if staged_only && !repo_paths.is_empty() {
            // Original temp-index flow: commit exactly the selected staged paths.
            let scoped = run_git(
                &resolution.repo_root,
                &{
                    let mut a = vec!["status", "--porcelain=v2", "-z", "--"];
                    a.extend(repo_paths.iter().map(String::as_str));
                    a
                },
                &[],
                GIT_COMMAND_TIMEOUT,
                GIT_OUTPUT_BYTES,
            )?;
            ensure_ok("git status selected paths", &scoped, &[0])?;
            let scoped_entries = parse_status_porcelain(&scoped.stdout);
            let mut cleanup: Vec<String> = repo_paths.clone();
            for e in &scoped_entries.entries {
                if repo_paths.contains(&e.path) {
                    if let Some(orig) = &e.original_path {
                        if !cleanup.contains(orig) {
                            cleanup.push(orig.clone());
                        }
                    }
                }
            }
            let staged_entries = run_git(
                &resolution.repo_root,
                &{
                    let mut a = vec!["ls-files", "--stage", "-z", "--"];
                    a.extend(repo_paths.iter().map(String::as_str));
                    a
                },
                &[],
                GIT_COMMAND_TIMEOUT,
                GIT_OUTPUT_BYTES,
            )?;
            ensure_ok("git ls-files selected staged entries", &staged_entries, &[0])?;
            let index_entries = parse_git_index_entries(&staged_entries.stdout);
            if index_entries.iter().any(|e| e.stage != "0") {
                return Err("Cannot commit selected staged paths while index conflicts exist.".into());
            }
            let head = run_git(&resolution.repo_root, &["rev-parse", "--verify", "HEAD"], &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
            let parent = if head.exit_code == Some(0) {
                Some(head.stdout.trim().to_string())
            } else {
                None
            };
            let temp_dir = std::env::temp_dir().join(format!(
                "zcode-git-index-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0)
            ));
            std::fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
            let temp_index = temp_dir.join("index");
            let index_env = [("GIT_INDEX_FILE", temp_index.to_string_lossy().into_owned())];
            let env_refs: Vec<(&str, &str)> = index_env.iter().map(|(k, v)| (*k, v.as_str())).collect();
            let result = (|| -> Result<String, String> {
                let read_tree_args: Vec<&str> = match &parent {
                    Some(p) => vec!["read-tree", p],
                    None => vec!["read-tree", "--empty"],
                };
                let r = run_git(&resolution.repo_root, &read_tree_args, &env_refs, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                ensure_ok("git read-tree selected commit base", &r, &[0])?;
                if !cleanup.is_empty() {
                    let mut a = vec!["update-index", "--force-remove", "--"];
                    a.extend(cleanup.iter().map(String::as_str));
                    let r = run_git(&resolution.repo_root, &a, &env_refs, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                    ensure_ok("git update-index remove selected paths", &r, &[0])?;
                }
                for entry in &index_entries {
                    let r = run_git(
                        &resolution.repo_root,
                        &["update-index", "--add", "--cacheinfo", &entry.mode, &entry.object_hash, &entry.path],
                        &env_refs,
                        GIT_COMMAND_TIMEOUT,
                        GIT_OUTPUT_BYTES,
                    )?;
                    ensure_ok("git update-index add selected paths", &r, &[0])?;
                }
                let r = run_git(&resolution.repo_root, &["commit", "-m", &message], &env_refs, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                ensure_ok("git commit selected staged paths", &r, &[0])?;
                let h = run_git(&resolution.repo_root, &["rev-parse", "HEAD"], &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                ensure_ok("git rev-parse selected commit HEAD", &h, &[0])?;
                let hash = h.stdout.trim().to_string();
                let mut reset_args = vec!["reset", "--quiet", "HEAD", "--"];
                reset_args.extend(cleanup.iter().map(String::as_str));
                let r = run_git(&resolution.repo_root, &reset_args, &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                ensure_ok("git reset selected committed paths", &r, &[0])?;
                Ok(hash)
            })();
            let _ = std::fs::remove_dir_all(&temp_dir);
            let commit_hash = result?;
            let status = self.get_status(workspace)?;
            return Ok(json!({"commitHash": commit_hash, "summary": status.summary}));
        }

        let commit_args: Vec<&str> = if repo_paths.is_empty() {
            vec!["commit", "-m", &message]
        } else {
            let mut a = vec!["commit", "-m", &message, "--"];
            a.extend(repo_paths.iter().map(String::as_str));
            a
        };
        let result = run_git(&resolution.repo_root, &commit_args, &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
        ensure_ok("git commit", &result, &[0])?;
        let h = run_git(&resolution.repo_root, &["rev-parse", "HEAD"], &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
        ensure_ok("git rev-parse HEAD", &h, &[0])?;
        let commit_hash = h.stdout.trim().to_string();
        let status = self.get_status(workspace)?;
        Ok(json!({"commitHash": commit_hash, "summary": status.summary}))
    }
}

struct GitIndexEntry {
    mode: String,
    object_hash: String,
    stage: String,
    path: String,
}

fn parse_git_index_entries(stdout: &str) -> Vec<GitIndexEntry> {
    stdout
        .split('\0')
        .filter(|r| !r.is_empty())
        .filter_map(|rec| {
            let (meta, path) = rec.split_once('\t')?;
            let parts: Vec<&str> = meta.split_whitespace().collect();
            if parts.len() < 3 {
                return None;
            }
            Some(GitIndexEntry {
                mode: parts[0].into(),
                object_hash: parts[1].into(),
                stage: parts[2].into(),
                path: normalize_git_path(path),
            })
        })
        .collect()
}

impl Service for GitService {
    fn channel(&self) -> &'static str {
        "git"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "getRepositorySummary",
            "getWorkspaceRepositoryInfo",
            "getLocalBranches",
            "getCommitGraph",
            "switchBranch",
            "createBranchAndSwitch",
            "getChanges",
            "getIgnoredPaths",
            "getDiff",
            "getBranchComparison",
            "stagePaths",
            "unstagePaths",
            "discardPaths",
            "generateCommitMessage",
            "commit",
            "push",
            "getIdentity",
            "refresh",
            "listConflicts",
            "getConflictHunks",
            "resolveHunk",
            "markResolved",
            "blame",
            "listWorktrees",
            "addWorktree",
            "removeWorktree",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match cmd {
            // Conflict API carries its own error code (git.conflict.error).
            "listConflicts" => return super::git_conflict::list_conflicts(&p),
            "getConflictHunks" => return super::git_conflict::get_conflict_hunks(&p),
            "resolveHunk" => return super::git_conflict::resolve_hunk(&p),
            "markResolved" => return super::git_conflict::mark_resolved(&p),
            "blame" => return super::git_blame_worktree::blame(&p),
            "listWorktrees" => return super::git_blame_worktree::list_worktrees(&p),
            "addWorktree" => return super::git_blame_worktree::add_worktree(&p),
            "removeWorktree" => return super::git_blame_worktree::remove_worktree(&p),
            _ => {}
        }
        self.call_inner(cmd, p).map_err(ferr)
    }
}

impl GitService {
    fn call_inner(&self, cmd: &str, p: Value) -> Result<Value, String> {
        match cmd {
            "getRepositorySummary" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                Ok(self.get_status(&ws)?.summary)
            }
            "getWorkspaceRepositoryInfo" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                let res = resolve_repository(&ws)?;
                if !res.is_git_available || !res.is_repository {
                    return Ok(json!({
                        "workspacePath": ws,
                        "kind": "not-repository",
                        "isGitAvailable": res.is_git_available,
                    }));
                }
                let git_entry = Path::new(&res.repo_root).join(".git");
                let mut kind = "main-tree";
                if let Ok(meta) = std::fs::metadata(&git_entry) {
                    if meta.is_file() {
                        if let Ok(content) = std::fs::read_to_string(&git_entry) {
                            let first = content
                                .replace("\r\n", "\n")
                                .split('\n')
                                .next()
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            if let Some(raw) = first.strip_prefix("gitdir:") {
                                let raw = raw.trim();
                                let resolved = if Path::new(raw).is_absolute() {
                                    raw.to_string()
                                } else {
                                    Path::new(&res.repo_root).join(raw).to_string_lossy().into_owned()
                                };
                                if resolved.replace('\\', "/").contains("/.git/worktrees/") {
                                    kind = "linked-worktree";
                                }
                            }
                        }
                    }
                }
                Ok(json!({
                    "workspacePath": ws,
                    "kind": kind,
                    "isGitAvailable": true,
                }))
            }
            "getLocalBranches" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                let status = self.get_status(&ws)?;
                let head_ref_type = status.summary["headRefType"].as_str().unwrap_or("branch");
                let current = status.summary["branchName"].as_str().map(str::to_string);
                if !status.res().is_git_available || !status.res().is_repository {
                    return Ok(json!({
                        "headRefType": head_ref_type,
                        "currentBranchName": current,
                        "branches": [],
                    }));
                }
                let result = run_git(
                    &status.res().repo_root,
                    &["for-each-ref", "refs/heads",
                      "--format=%(refname:short)%00%(upstream:short)%00%(objectname)%00%(committerdate:unix)"],
                    &[],
                    GIT_COMMAND_TIMEOUT,
                    GIT_OUTPUT_BYTES,
                )?;
                ensure_ok("git for-each-ref refs/heads", &result, &[0])?;
                let current_for_parse = if head_ref_type == "branch" {
                    current.as_deref()
                } else {
                    None
                };
                Ok(json!({
                    "headRefType": head_ref_type,
                    "currentBranchName": current,
                    "branches": parse_branch_ref_records(&result.stdout, current_for_parse),
                }))
            }
            "getCommitGraph" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let max_count = o
                    .get("maxCount")
                    .and_then(Value::as_u64)
                    .map(|n| n.clamp(1, MAX_GIT_GRAPH_MAX_COUNT))
                    .unwrap_or(DEFAULT_GIT_GRAPH_MAX_COUNT);
                let skip = o.get("skip").and_then(Value::as_u64).unwrap_or(0);
                // afterHash (optional, backward-compatible cursor): continue the
                // enumeration strictly below this commit without a --skip re-walk.
                // The walk is seeded at the cursor commit itself with --skip=skip+1
                // (skipping the cursor), which is `git log <hash>^` continuation
                // that also handles a root-commit cursor. skip stays accepted for
                // old clients; when both are sent, skip applies below the cursor.
                let after_hash = match o.get("afterHash") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(raw)) => {
                        let h = raw.trim();
                        if h.is_empty() {
                            None
                        } else if !(4..=64).contains(&h.len())
                            || !h.bytes().all(|b| b.is_ascii_hexdigit())
                        {
                            return Err(invalid("afterHash").1);
                        } else {
                            Some(h)
                        }
                    }
                    Some(_) => return Err(invalid("afterHash").1),
                };
                let resolution = resolve_repository(ws)?;
                if !resolution.is_git_available || !resolution.is_repository {
                    return Ok(json!({"commits": [], "hasMore": false}));
                }
                // NOTE on semantics: a cursor-seeded walk follows the cursor's
                // ancestry. For the visible-refs enumeration this is exact except
                // when a never-merged side lane's commits interleave (by commit
                // date) below the cursor; that interleave is only reproducible by
                // the full --skip walk, which old clients keep using.
                let log_args: Vec<String> = match after_hash {
                    Some(h) => vec![
                        "log".into(),
                        h.to_string(),
                        "--date-order".into(),
                        "--topo-order".into(),
                        format!("--skip={}", skip + 1),
                        format!("--max-count={}", max_count + 1),
                        "--format=%H%x00%P%x00%an%x00%at%x00%s%x00%D%x1e".into(),
                    ],
                    None => vec![
                        "log".into(),
                        "HEAD".into(),
                        "--branches".into(),
                        "--tags".into(),
                        "--remotes".into(),
                        "--date-order".into(),
                        "--topo-order".into(),
                        format!("--skip={skip}"),
                        format!("--max-count={}", max_count + 1),
                        "--format=%H%x00%P%x00%an%x00%at%x00%s%x00%D%x1e".into(),
                    ],
                };
                let arg_refs: Vec<&str> = log_args.iter().map(String::as_str).collect();
                let result = run_git(
                    &resolution.repo_root,
                    &arg_refs,
                    &[],
                    GIT_COMMAND_TIMEOUT,
                    GIT_OUTPUT_BYTES,
                )?;
                if result.exit_code != Some(0) {
                    let stderr = result.stderr.to_lowercase();
                    if stderr.contains("does not have any commits yet")
                        || stderr.contains("your current branch")
                        || stderr.contains("bad default revision")
                        || stderr.contains("ambiguous argument 'head'")
                    {
                        return Ok(json!({"commits": [], "hasMore": false}));
                    }
                    ensure_ok("git log visible refs", &result, &[0])?;
                }
                let parsed = parse_git_graph_records(&result.stdout);
                let has_more = parsed.len() as u64 > max_count;
                let commits: Vec<Value> = parsed.into_iter().take(max_count as usize).collect();
                Ok(json!({"commits": commits, "hasMore": has_more}))
            }
            "switchBranch" | "createBranchAndSwitch" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let is_create = cmd == "createBranchAndSwitch";
                let name_key = if is_create { "branchName" } else { "targetBranchName" };
                let name = o.get(name_key).and_then(Value::as_str).unwrap_or("").trim().to_string();
                let action = if is_create { "create-and-switch" } else { "switch" };
                let status = self.get_status(ws)?;
                ensure_repository_available(status.res(), if is_create { "create and switch branches" } else { "switch branches" })?;
                if name.is_empty() {
                    return Ok(branch_mutation_failure(action, None, status.summary, vec![to_invalid_branch_name_issue(None)], false));
                }
                if !is_create
                    && status.summary["headRefType"] == json!("branch")
                    && status.summary["branchName"] == json!(name)
                {
                    return Ok(branch_mutation_success(action, &name, false, false, status.summary));
                }
                if status.entries.iter().any(|e| e.is_conflicted) {
                    return Ok(branch_mutation_failure(
                        action,
                        Some(name),
                        status.summary,
                        vec![json!({"code": "conflicts-present", "message": "Repository still has unresolved conflicts."})],
                        false,
                    ));
                }
                if has_operation_in_progress(status.res())? {
                    return Ok(branch_mutation_failure(
                        action,
                        Some(name),
                        status.summary,
                        vec![json!({"code": "operation-in-progress", "message": "Another Git operation is still in progress."})],
                        false,
                    ));
                }
                if let Some(issue) = validate_branch_name(status.res(), &name)? {
                    return Ok(branch_mutation_failure(action, Some(name), status.summary, vec![issue], false));
                }
                let result = if is_create {
                    let start_point = o.get("startPoint").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty());
                    match start_point {
                        Some(sp) => run_git(&status.res().repo_root,
                            &["switch", "--no-guess", "-c", &name, "--", sp],
                            &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?,
                        None => run_git(&status.res().repo_root,
                            &["switch", "--no-guess", "-c", &name],
                            &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?,
                    }
                } else {
                    run_git(&status.res().repo_root,
                        &["switch", "--no-guess", &name],
                        &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?
                };
                if result.exit_code != Some(0) {
                    let issues = parse_branch_mutation_issues(&result);
                    return Ok(branch_mutation_failure(action, Some(name), status.summary, issues, false));
                }
                let next = self.get_status(ws)?;
                Ok(branch_mutation_success(action, &name, true, is_create, next.summary))
            }
            "getChanges" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let source = o.get("sourceId").and_then(Value::as_str).ok_or("sourceId")?;
                if source != "unstaged" && source != "staged" {
                    return Err(invalid("sourceId").1);
                }
                let status = self.get_status(ws)?;
                Ok(Value::Array(get_changes_for_source(&status, source)))
            }
            "getIgnoredPaths" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let paths: Vec<String> = o
                    .get("paths")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                if paths.is_empty() {
                    return Ok(json!([]));
                }
                let resolution = resolve_repository(ws)?;
                if !resolution.is_git_available || !resolution.is_repository {
                    return Ok(json!([]));
                }
                let mut pairs: Vec<(String, String)> = vec![];
                for path in &paths {
                    if let Ok(rel) = normalize_input_path(&resolution, path) {
                        let abs = if Path::new(path).is_absolute() {
                            path.clone()
                        } else {
                            join_abs(ws, &path.replace('/', std::path::MAIN_SEPARATOR_STR))
                        };
                        pairs.push((abs, rel));
                    }
                }
                if pairs.is_empty() {
                    return Ok(json!([]));
                }
                let mut args = vec!["check-ignore", "--"];
                args.extend(pairs.iter().map(|(_, r)| r.as_str()));
                let result = run_git(&resolution.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                if result.exit_code == Some(1) {
                    return Ok(json!([]));
                }
                ensure_ok("git check-ignore", &result, &[0])?;
                let ignored: HashSet<String> = result
                    .stdout
                    .replace("\r\n", "\n")
                    .split('\n')
                    .filter(|l| !l.is_empty())
                    .map(|l| l.replace('\\', "/"))
                    .collect();
                Ok(Value::Array(
                    pairs
                        .into_iter()
                        .filter(|(_, rel)| ignored.contains(rel))
                        .map(|(abs, _)| json!(abs))
                        .collect(),
                ))
            }
            "getDiff" => self.get_diff(&p),
            "getBranchComparison" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                self.get_branch_comparison(&ws)
            }
            "stagePaths" | "unstagePaths" | "discardPaths" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let paths: Vec<String> = o
                    .get("paths")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                let label = match cmd {
                    "stagePaths" => "stage paths",
                    "unstagePaths" => "unstage paths",
                    _ => "discard paths",
                };
                let resolution = resolve_repository(ws)?;
                ensure_repository_available(&resolution, label)?;
                let mut repo_paths: Vec<String> = vec![];
                for path in &paths {
                    if let Ok(n) = normalize_input_path(&resolution, path) {
                        if !repo_paths.contains(&n) {
                            repo_paths.push(n);
                        }
                    }
                }
                if repo_paths.is_empty() {
                    return Ok(Value::Null);
                }
                let mut args: Vec<&str> = match cmd {
                    "stagePaths" => vec!["add", "--"],
                    "unstagePaths" => vec!["restore", "--staged", "--"],
                    _ => {
                        let staged = o.get("staged").and_then(Value::as_bool).unwrap_or(false);
                        if staged {
                            vec!["restore", "--source=HEAD", "--staged", "--worktree", "--"]
                        } else {
                            vec!["restore", "--worktree", "--"]
                        }
                    }
                };
                args.extend(repo_paths.iter().map(String::as_str));
                let git_label = match cmd {
                    "stagePaths" => "git add",
                    "unstagePaths" => "git restore --staged",
                    _ => "git restore",
                };
                let result = run_git(&resolution.repo_root, &args, &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                ensure_ok(git_label, &result, &[0])?;
                Ok(Value::Null)
            }
            "generateCommitMessage" => {
                Err("Commit message generation is not available.".into())
            }
            "commit" => self.commit(&p),
            "push" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                let status = self.get_status(&ws)?;
                ensure_repository_available(status.res(), "push changes")?;
                let branch = status.summary["branchName"]
                    .as_str()
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string();
                if status.summary["headRefType"] != json!("branch") || branch.is_empty() {
                    return Err("Cannot push while HEAD is detached.".into());
                }
                let has_tracking = status.summary["trackingBranchName"].as_str().is_some();
                let remote = if has_tracking {
                    parse_tracking_remote_name(status.summary["trackingBranchName"].as_str())
                } else {
                    Some(self.resolve_push_remote(&status)?)
                };
                let result = if has_tracking {
                    run_git(&status.res().repo_root, &["push"], &[], GIT_PUSH_TIMEOUT, GIT_PUSH_OUTPUT_BYTES)?
                } else {
                    run_git(&status.res().repo_root,
                        &["push", "--set-upstream", remote.as_deref().unwrap_or("origin"), &branch],
                        &[], GIT_PUSH_TIMEOUT, GIT_PUSH_OUTPUT_BYTES)?
                };
                ensure_ok("git push", &result, &[0])?;
                let next = self.get_status(&ws)?;
                Ok(json!({
                    "branchName": branch,
                    "trackingBranchName": next.summary["trackingBranchName"].clone(),
                    "remoteName": remote.or_else(|| parse_tracking_remote_name(next.summary["trackingBranchName"].as_str())),
                    "setUpstream": !has_tracking,
                    "summary": next.summary,
                }))
            }
            "getIdentity" => {
                let ws = workspace_param(&p).map_err(|e| e.1)?;
                let res = resolve_repository(&ws)?;
                if !res.is_git_available || !res.is_repository {
                    return Ok(json!({
                        "userName": Value::Null, "userEmail": Value::Null,
                        "nameSource": Value::Null, "emailSource": Value::Null,
                        "scopeLabel": Value::Null,
                    }));
                }
                let name_result = run_git(&res.repo_root,
                    &["config", "--show-scope", "--show-origin", "--get", "user.name"],
                    &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                let email_result = run_git(&res.repo_root,
                    &["config", "--show-scope", "--show-origin", "--get", "user.email"],
                    &[], GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)?;
                let name = parse_git_config_value(&name_result)?;
                let email = parse_git_config_value(&email_result)?;
                Ok(json!({
                    "userName": name.2,
                    "userEmail": email.2,
                    "nameSource": name.1,
                    "emailSource": email.1,
                    "scopeLabel": name.0.or(email.0),
                }))
            }
            "refresh" => {
                let o = p.as_object().ok_or("params")?;
                let ws = o.get("workspacePath").and_then(Value::as_str).ok_or("workspacePath")?;
                let status = self.get_status(ws)?;
                let identity = if o.get("includeIdentity").and_then(Value::as_bool).unwrap_or(false) {
                    self.call_inner("getIdentity", json!({"workspacePath": ws}))?
                } else {
                    Value::Null
                };
                let comparison = if o.get("includeBranchComparison").and_then(Value::as_bool).unwrap_or(false) {
                    self.get_branch_comparison(ws)?
                } else {
                    Value::Null
                };
                Ok(json!({
                    "summary": status.summary,
                    "identity": identity,
                    "unstagedChanges": get_changes_for_source(&status, "unstaged"),
                    "stagedChanges": get_changes_for_source(&status, "staged"),
                    "branchComparison": comparison,
                }))
            }
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}

/// Original `parseGitConfigValue`: "scope\torigin\tvalue..." -> (scope, source, value).
fn parse_git_config_value(result: &GitOutput) -> Result<(Option<String>, Option<String>, Option<String>), String> {
    if result.exit_code == Some(1) {
        return Ok((None, None, None));
    }
    ensure_ok("git config", result, &[0])?;
    let line = result.stdout.trim_end_matches(['\n', '\r']).to_string();
    let parts: Vec<&str> = line.split('\t').collect();
    if parts.len() < 3 {
        let v = if line.is_empty() { None } else { Some(line) };
        return Ok((None, None, v));
    }
    let value = parts[2..].join("\t");
    Ok((
        Some(parts[0].to_string()),
        Some(parts[1].to_string()),
        if value.is_empty() { None } else { Some(value) },
    ))
}
