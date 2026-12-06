//! `git-checkpoint` channel: port of the original `git/gitCheckpointService.ts`,
//! `repo/gitCheckpointRepo.ts`, `repo/gitCheckpointHelpers.ts` and
//! `repo/gitCheckpointStore.ts`. Hidden-ref workspace snapshots built with a
//! temporary GIT_INDEX_FILE (user index untouched), diff between checkpoints,
//! three-way safe restore with conflict detection, and ref/manifest deletion.
//! Same git invocations, manifest layout (`{base}/.zcode/v2/checkpoints/<hash>/<id>.json`)
//! and error messages as the original.
use super::git::{normalize_git_path, resolve_repository, to_workspace_relative_git_path, Resolution};
use super::gitutil::{ensure_ok, run_git, GitOutput, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES, GIT_UNAVAILABLE_MESSAGE};
use super::{svc_err, Service, SvcResult};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn cerr(msg: String) -> (String, String) {
    svc_err("fault.gitCheckpoint.failed", &msg)
}

fn data_base_dir() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("ZCODE_DATA_BASE_DIR") {
        let v = PathBuf::from(v);
        if !v.as_os_str().is_empty() {
            return Ok(v);
        }
    }
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "Home directory is unavailable.".to_string())
}

/// Original `getWorkspaceHash`: sha256(workspacePath) hex, first 12 chars.
fn workspace_hash(workspace_path: &str) -> String {
    let d = Sha256::digest(workspace_path.as_bytes());
    d.iter().map(|b| format!("{b:02x}")).collect::<String>()[..12].to_string()
}

fn checkpoints_dir() -> Result<PathBuf, String> {
    Ok(data_base_dir()?.join(".zcode").join("v2").join("checkpoints"))
}

fn index_root_dir() -> Result<PathBuf, String> {
    Ok(data_base_dir()?.join(".zcode").join("git-checkpoint-index"))
}

fn checkpoint_ref_name(workspace_path: &str, checkpoint_id: &str) -> String {
    format!("refs/zcode/checkpoints/{}/{}", workspace_hash(workspace_path), checkpoint_id)
}

/// UUIDv4-shaped id from sha256(time, pid, counter, /dev/urandom bytes).
fn new_checkpoint_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let mut h = Sha256::new();
    h.update(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
            .to_le_bytes(),
    );
    h.update(std::process::id().to_le_bytes());
    h.update(N.fetch_add(1, Ordering::Relaxed).to_le_bytes());
    if let Ok(mut f) = fs::File::open("/dev/urandom") {
        use std::io::Read;
        let mut buf = [0u8; 16];
        if f.read_exact(&mut buf).is_ok() {
            h.update(buf);
        }
    }
    let mut b: [u8; 16] = h.finalize()[..16].try_into().unwrap();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let x: String = b.iter().map(|v| format!("{v:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &x[0..8], &x[8..12], &x[12..16], &x[16..20], &x[20..32])
}

// ---------------------------------------------------------------- helpers

#[derive(Debug, Clone, PartialEq)]
struct NameStatus {
    kind: &'static str,
    path: String,
    original_path: Option<String>,
}

fn map_kind(status: &str) -> &'static str {
    match status.chars().next().unwrap_or('M') {
        'A' => "added",
        'D' => "deleted",
        'R' | 'C' => "renamed",
        _ => "modified",
    }
}

fn parse_name_status(stdout: &str) -> Vec<NameStatus> {
    let records: Vec<&str> = stdout.split('\0').filter(|r| !r.is_empty()).collect();
    let mut out = vec![];
    let mut i = 0;
    while i < records.len() {
        let kind = map_kind(records[i]);
        if kind == "renamed" {
            let orig = records.get(i + 1).copied();
            let path = records.get(i + 2).copied();
            i += 3;
            if let (Some(o), Some(p)) = (orig, path) {
                if !o.is_empty() && !p.is_empty() {
                    out.push(NameStatus {
                        kind,
                        path: normalize_git_path(p),
                        original_path: Some(normalize_git_path(o)),
                    });
                }
            }
            continue;
        }
        let path = records.get(i + 1).copied();
        i += 2;
        if let Some(p) = path {
            if !p.is_empty() {
                out.push(NameStatus {
                    kind,
                    path: normalize_git_path(p),
                    original_path: None,
                });
            }
        }
    }
    out
}

fn parse_numstat(stdout: &str) -> HashMap<String, (u64, u64)> {
    let records: Vec<&str> = stdout.split('\0').filter(|r| !r.is_empty()).collect();
    let mut stats = HashMap::new();
    let mut i = 0;
    while i < records.len() {
        let fields: Vec<&str> = records[i].split('\t').collect();
        if fields.len() < 3 {
            i += 1;
            continue;
        }
        let num = |s: &str| if s == "-" { 0 } else { s.parse::<u64>().unwrap_or(0) };
        let (added, removed) = (num(fields[0]), num(fields[1]));
        let path_field = fields[2..].join("\t");
        if !path_field.is_empty() {
            stats.insert(normalize_git_path(&path_field), (added, removed));
            i += 1;
            continue;
        }
        let original = records.get(i + 1).copied().unwrap_or("");
        let renamed = records.get(i + 2).copied().unwrap_or("");
        i += 3;
        if renamed.is_empty() {
            continue;
        }
        stats.insert(normalize_git_path(renamed), (added, removed));
        if !original.is_empty() {
            stats.insert(normalize_git_path(original), (added, removed));
        }
    }
    stats
}

struct TreeEntry {
    mode: String,
    object_id: String,
}

fn parse_ls_tree(stdout: &str) -> HashMap<String, TreeEntry> {
    let mut out = HashMap::new();
    for record in stdout.split('\0').filter(|r| !r.is_empty()) {
        let Some(tab) = record.find('\t') else { continue };
        let header: Vec<&str> = record[..tab].split(' ').collect();
        if header.len() < 3 {
            continue;
        }
        out.insert(
            normalize_git_path(&record[tab + 1..]),
            TreeEntry {
                mode: header[0].to_string(),
                object_id: header[2].to_string(),
            },
        );
    }
    out
}

fn to_absolute_path(repo_root: &str, repo_relative: &str) -> String {
    let mut p = PathBuf::from(repo_root);
    for seg in normalize_git_path(repo_relative).split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                p.pop();
            }
            s => p.push(s),
        }
    }
    p.to_string_lossy().into_owned()
}

fn workspace_pathspec(workspace_in_repo: &str) -> String {
    workspace_in_repo.to_string() // "." stays "."
}

struct FileDiff {
    path: String,
    repo_relative_path: String,
    original_path: Option<String>,
    kind: &'static str,
    value: Value,
}

fn merge_diff(
    repo_root: &str,
    workspace_in_repo: &str,
    from_id: &str,
    to_id: &str,
    entries: Vec<NameStatus>,
    numstat: &HashMap<String, (u64, u64)>,
) -> (Value, Vec<FileDiff>) {
    let files: Vec<FileDiff> = entries
        .into_iter()
        .map(|e| {
            let (added, removed) = numstat
                .get(&e.path)
                .or_else(|| e.original_path.as_ref().and_then(|o| numstat.get(o)))
                .copied()
                .unwrap_or((0, 0));
            let path = to_absolute_path(repo_root, &e.path);
            let original = e.original_path.as_ref().map(|o| to_absolute_path(repo_root, o));
            let value = json!({
                "path": path,
                "repoRelativePath": e.path,
                "workspaceRelativePath": to_workspace_relative_git_path(&e.path, workspace_in_repo),
                "originalPath": original,
                "kind": e.kind,
                "added": added,
                "removed": removed,
            });
            FileDiff {
                path,
                repo_relative_path: e.path,
                original_path: original,
                kind: e.kind,
                value,
            }
        })
        .collect();
    let diff = json!({
        "fromCheckpointId": from_id,
        "toCheckpointId": to_id,
        "files": files.iter().map(|f| f.value.clone()).collect::<Vec<_>>(),
    });
    (diff, files)
}

/// Original `normalizeAffectedRepoPath`.
fn normalize_affected(repo_root: &str, path: &str) -> String {
    if Path::new(path).is_absolute() {
        let prefix = format!("{repo_root}{}", std::path::MAIN_SEPARATOR);
        normalize_git_path(&path.replacen(&prefix, "", 1))
    } else {
        normalize_git_path(path)
    }
}

fn git(cwd: &str, args: &[&str], env: &[(&str, &str)]) -> Result<GitOutput, String> {
    run_git(cwd, args, env, GIT_COMMAND_TIMEOUT, GIT_OUTPUT_BYTES)
}

fn ensure_repository(workspace: &str) -> Result<Resolution, String> {
    let r = resolve_repository(workspace)?;
    if !r.is_git_available {
        return Err(GIT_UNAVAILABLE_MESSAGE.into());
    }
    if !r.is_repository {
        return Err("Workspace is not inside a Git repository.".into());
    }
    Ok(r)
}

#[derive(Debug, Clone)]
struct Meta {
    checkpoint_id: String,
    workspace_path: String,
    repo_root: String,
    workspace_in_repo_path: String,
    created_at: u64,
    ref_name: String,
    commit_oid: String,
}

impl Meta {
    fn to_json(&self) -> Value {
        json!({
            "checkpointId": self.checkpoint_id,
            "workspacePath": self.workspace_path,
            "repoRoot": self.repo_root,
            "workspaceInRepoPath": self.workspace_in_repo_path,
            "createdAt": self.created_at,
            "refName": self.ref_name,
            "commitOid": self.commit_oid,
            "scope": "workspace",
        })
    }
    /// Original `isGitCheckpointMeta` type guard.
    fn from_json(v: &Value) -> Option<Meta> {
        let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
        if v.get("scope").and_then(Value::as_str) != Some("workspace") {
            return None;
        }
        Some(Meta {
            checkpoint_id: s("checkpointId")?,
            workspace_path: s("workspacePath")?,
            repo_root: s("repoRoot")?,
            workspace_in_repo_path: s("workspaceInRepoPath")?,
            created_at: v.get("createdAt").and_then(Value::as_f64)? as u64,
            ref_name: s("refName")?,
            commit_oid: s("commitOid")?,
        })
    }
}

// ---------------------------------------------------------------- store

fn manifest_path(workspace_path: &str, id: &str) -> Result<PathBuf, String> {
    Ok(checkpoints_dir()?
        .join(workspace_hash(workspace_path))
        .join(format!("{id}.json")))
}

fn store_save(meta: &Meta) -> Result<(), String> {
    let path = manifest_path(&meta.workspace_path, &meta.checkpoint_id)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let body = format!("{}\n", serde_json::to_string_pretty(&meta.to_json()).map_err(|e| e.to_string())?);
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn store_load(workspace_path: &str, id: &str) -> Option<Meta> {
    let path = manifest_path(workspace_path, id).ok()?;
    let raw = fs::read_to_string(path).ok()?;
    Meta::from_json(&serde_json::from_str::<Value>(&raw).ok()?)
}

/// Every checkpoint this workspace has, newest first.
///
/// The directory is the index: one JSON manifest per checkpoint under
/// `<data>/.zcode/v2/checkpoints/<sha256(workspacePath)[..12]>/<id>.json`, written by `store_save` and
/// until now read only by id (`store_load`). Nothing enumerated it, so a client could not build a
/// timeline: it had no ids to ask about, and the file channel could not help because `readTextFile`
/// needs a path and directory listing is gated to workspace roots while these manifests live under the
/// app's data dir.
///
/// Two files are skipped rather than fatal: one that does not parse, and one whose `workspacePath` is a
/// different workspace (a manifest copied into the wrong hash directory would otherwise offer a restore
/// that must then fail). A single bad write cannot be allowed to hide the timeline that is still there.
fn store_list(workspace_path: &str) -> Result<Vec<Meta>, String> {
    let dir = checkpoints_dir()?.join(workspace_hash(workspace_path));
    let rd = match fs::read_dir(&dir) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let mut out: Vec<Meta> = Vec::new();
    for ent in rd {
        let Ok(ent) = ent else { continue };
        let path = ent.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else { continue };
        let Ok(v) = serde_json::from_str::<Value>(&raw) else { continue };
        let Some(m) = Meta::from_json(&v) else { continue };
        if m.workspace_path != workspace_path {
            continue;
        }
        out.push(m);
    }
    // Newest first, and the id breaks a tie so two checkpoints taken in the same millisecond still have
    // one stable order rather than whatever the directory happened to yield.
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at).then_with(|| a.checkpoint_id.cmp(&b.checkpoint_id)));
    Ok(out)
}

fn store_delete(workspace_path: &str, id: &str) -> Result<(), String> {
    let path = manifest_path(workspace_path, id)?;
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn load_checkpoint(workspace_path: &str, id: &str) -> Result<Meta, String> {
    let meta = store_load(workspace_path, id).ok_or_else(|| format!("Checkpoint does not exist: {id}"))?;
    if meta.workspace_path != workspace_path {
        return Err(format!("Checkpoint workspace mismatch: {}", meta.checkpoint_id));
    }
    Ok(meta)
}

fn ensure_comparable(l: &Meta, r: &Meta) -> Result<(), String> {
    if l.repo_root != r.repo_root {
        return Err("Checkpoint repoRoot mismatch.".into());
    }
    if l.workspace_in_repo_path != r.workspace_in_repo_path {
        return Err("Checkpoint workspace scope mismatch.".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- repo

fn create_checkpoint(workspace_path: &str) -> Result<Meta, String> {
    let checkpoint_id = new_checkpoint_id();
    let res = ensure_repository(workspace_path)?;
    let ref_name = checkpoint_ref_name(workspace_path, &checkpoint_id);
    let root = index_root_dir()?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let temp_dir = root.join(format!("index-{}", &checkpoint_id[..8]));
    fs::create_dir_all(&temp_dir).map_err(|e| e.to_string())?;
    let temp_index = temp_dir.join("index").to_string_lossy().into_owned();
    let env: Vec<(&str, &str)> = vec![
        ("GIT_INDEX_FILE", temp_index.as_str()),
        ("GIT_AUTHOR_NAME", "ZCode Checkpoint"),
        ("GIT_AUTHOR_EMAIL", "checkpoint@zcode.local"),
        ("GIT_COMMITTER_NAME", "ZCode Checkpoint"),
        ("GIT_COMMITTER_EMAIL", "checkpoint@zcode.local"),
    ];
    let pathspec = workspace_pathspec(&res.workspace_in_repo_path);
    let result = (|| -> Result<Meta, String> {
        // Prime the temp index: copy the user's index, else read-tree HEAD, else empty.
        let ip = git(&res.repo_root, &["rev-parse", "--git-path", "index"], &[])?;
        let mut primed = false;
        if ip.exit_code == Some(0) {
            let rel = ip.stdout.trim();
            if !rel.is_empty() {
                let user_index = Path::new(&res.repo_root).join(rel);
                if fs::copy(&user_index, &temp_index).is_ok() {
                    primed = true;
                }
            }
        }
        if !primed {
            let _ = git(&res.repo_root, &["read-tree", "HEAD"], &env)?;
        }
        let add = git(&res.repo_root, &["add", "-A", "--", &pathspec], &env)?;
        ensure_ok("git add checkpoint", &add, &[0])?;
        let tree = git(&res.repo_root, &["write-tree"], &env)?;
        ensure_ok("git write-tree checkpoint", &tree, &[0])?;
        let msg = format!("zcode checkpoint {checkpoint_id}");
        let commit = git(&res.repo_root, &["commit-tree", tree.stdout.trim(), "-m", &msg], &env)?;
        ensure_ok("git commit-tree checkpoint", &commit, &[0])?;
        let oid = commit.stdout.trim().to_string();
        let upd = git(&res.repo_root, &["update-ref", &ref_name, &oid], &[])?;
        ensure_ok("git update-ref checkpoint", &upd, &[0])?;
        Ok(Meta {
            checkpoint_id: checkpoint_id.clone(),
            workspace_path: workspace_path.to_string(),
            repo_root: res.repo_root.clone(),
            workspace_in_repo_path: res.workspace_in_repo_path.clone(),
            created_at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as u64)
                .unwrap_or(0),
            ref_name: ref_name.clone(),
            commit_oid: oid,
        })
    })();
    let _ = fs::remove_dir_all(&temp_dir);
    result
}

fn compute_diff(workspace_path: &str, from: &Meta, to: &Meta) -> Result<(Value, Vec<FileDiff>), String> {
    let res = ensure_repository(workspace_path)?;
    let pathspec = workspace_pathspec(&res.workspace_in_repo_path);
    let ns = git(
        &res.repo_root,
        &["diff", "--name-status", "--find-renames", "-z", &from.commit_oid, &to.commit_oid, "--", &pathspec],
        &[],
    )?;
    let st = git(
        &res.repo_root,
        &["diff", "--numstat", "--find-renames", "-z", &from.commit_oid, &to.commit_oid, "--", &pathspec],
        &[],
    )?;
    ensure_ok("git diff --name-status checkpoint", &ns, &[0])?;
    ensure_ok("git diff --numstat checkpoint", &st, &[0])?;
    Ok(merge_diff(
        &res.repo_root,
        &res.workspace_in_repo_path,
        &from.checkpoint_id,
        &to.checkpoint_id,
        parse_name_status(&ns.stdout),
        &parse_numstat(&st.stdout),
    ))
}

fn collect_conflicts(
    repo_root: &str,
    workspace_in_repo: &str,
    from: &Meta,
    affected: &[String],
) -> Result<Vec<Value>, String> {
    if affected.is_empty() {
        return Ok(vec![]);
    }
    let mut args: Vec<&str> = vec!["ls-tree", "-r", "-z", &from.commit_oid, "--"];
    args.extend(affected.iter().map(String::as_str));
    let tree = git(repo_root, &args, &[])?;
    ensure_ok("git ls-tree checkpoint paths", &tree, &[0])?;
    let entries = parse_ls_tree(&tree.stdout);
    let mut out: Vec<(String, Value)> = vec![];
    for rel in affected {
        let abs = to_absolute_path(repo_root, rel);
        let conflict = |reason: &str| {
            json!({
                "path": abs,
                "repoRelativePath": rel,
                "workspaceRelativePath": to_workspace_relative_git_path(rel, workspace_in_repo),
                "reason": reason,
            })
        };
        let Some(expected) = entries.get(rel) else {
            if fs::symlink_metadata(&abs).is_ok() {
                out.push((rel.clone(), conflict("unexpected-file-in-worktree")));
            }
            continue;
        };
        let Ok(meta) = fs::symlink_metadata(&abs) else {
            out.push((rel.clone(), conflict("missing-in-worktree")));
            continue;
        };
        let expects_symlink = expected.mode == "120000";
        if meta.is_dir() || (expects_symlink && !meta.file_type().is_symlink()) {
            out.push((rel.clone(), conflict("type-mismatch")));
            continue;
        }
        let hash = git(repo_root, &["hash-object", "--no-filters", &abs], &[])?;
        ensure_ok("git hash-object checkpoint verify", &hash, &[0])?;
        if hash.stdout.trim() == expected.object_id {
            continue;
        }
        out.push((rel.clone(), conflict("content-mismatch")));
    }
    // Dedupe by repoRelativePath, last wins, first-seen order (JS Map semantics).
    let mut order: Vec<String> = vec![];
    let mut map: HashMap<String, Value> = HashMap::new();
    for (k, v) in out {
        if !map.contains_key(&k) {
            order.push(k.clone());
        }
        map.insert(k, v);
    }
    Ok(order.into_iter().map(|k| map.remove(&k).unwrap()).collect())
}

fn restore_between(workspace_path: &str, from: &Meta, to: &Meta, force: bool) -> Result<Value, String> {
    let res = ensure_repository(workspace_path)?;
    let (_, files) = compute_diff(workspace_path, from, to)?;
    let mut seen = BTreeSet::new();
    let mut affected: Vec<String> = vec![];
    for f in &files {
        for p in [Some(f.repo_relative_path.clone()), f.original_path.clone()].into_iter().flatten() {
            if seen.insert(p.clone()) {
                affected.push(p);
            }
        }
    }
    let affected: Vec<String> = affected
        .iter()
        .map(|p| normalize_affected(&res.repo_root, p))
        .collect();
    if affected.is_empty() {
        return Ok(json!({"success": true, "restoredPaths": []}));
    }
    let conflicts = collect_conflicts(&res.repo_root, &res.workspace_in_repo_path, from, &affected)?;
    if !conflicts.is_empty() && !force {
        return Ok(json!({"success": false, "conflicts": conflicts}));
    }
    let restore_paths: Vec<&str> = files
        .iter()
        .filter(|f| f.kind != "deleted")
        .map(|f| f.repo_relative_path.as_str())
        .collect();
    if !restore_paths.is_empty() {
        let source = format!("--source={}", to.commit_oid);
        let mut args: Vec<&str> = vec!["restore", &source, "--worktree", "--"];
        args.extend(restore_paths);
        let r = git(&res.repo_root, &args, &[])?;
        ensure_ok("git restore checkpoint", &r, &[0])?;
    }
    let mut deletes: BTreeSet<String> = BTreeSet::new();
    for f in &files {
        if f.kind == "deleted" {
            deletes.insert(f.path.clone());
            continue;
        }
        if f.kind == "renamed" {
            if let Some(o) = &f.original_path {
                deletes.insert(o.clone());
            }
        }
    }
    for p in deletes {
        let path = Path::new(&p);
        match fs::symlink_metadata(path) {
            Ok(m) if m.is_dir() => {
                let _ = fs::remove_dir_all(path);
            }
            Ok(_) => {
                let _ = fs::remove_file(path);
            }
            Err(_) => {}
        }
    }
    let verify = collect_conflicts(&res.repo_root, &res.workspace_in_repo_path, to, &affected)?;
    if !verify.is_empty() {
        return Err("Checkpoint restore verification failed.".into());
    }
    Ok(json!({
        "success": true,
        "restoredPaths": files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(),
    }))
}

fn delete_checkpoint(workspace_path: &str, meta: &Meta) -> Result<(), String> {
    let res = ensure_repository(workspace_path)?;
    let r = git(&res.repo_root, &["update-ref", "-d", &meta.ref_name], &[])?;
    ensure_ok("git update-ref -d checkpoint", &r, &[0, 1])
}

// ---------------------------------------------------------------- service

pub struct GitCheckpointService {
    // The original serializes manifest writes per file; one process-wide lock
    // is equivalent for the hub's volume.
    lock: Mutex<()>,
}

impl Default for GitCheckpointService {
    fn default() -> Self {
        Self::new()
    }
}

impl GitCheckpointService {
    pub fn new() -> Self {
        Self { lock: Mutex::new(()) }
    }
}

fn req<'a>(o: &'a Map<String, Value>, k: &str) -> Result<&'a str, String> {
    o.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Invalid params: {k} must be a string"))
}

impl Service for GitCheckpointService {
    fn channel(&self) -> &'static str {
        "git-checkpoint"
    }

    fn commands(&self) -> &'static [&'static str] {
        &["createCheckpoint", "listCheckpoints", "diffCheckpoints", "restoreBetweenCheckpoints", "deleteCheckpoint"]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        (|| -> Result<Value, String> {
            let o = p.as_object().ok_or("Invalid params: expected object")?;
            let ws = req(o, "workspacePath")?;
            let _g = self.lock.lock().unwrap_or_else(|e| e.into_inner());
            match cmd {
                "createCheckpoint" => {
                    let meta = create_checkpoint(ws)?;
                    store_save(&meta)?;
                    Ok(meta.to_json())
                }
                "listCheckpoints" => {
                    let metas = store_list(ws)?;
                    Ok(Value::Array(metas.iter().map(Meta::to_json).collect()))
                }
                "diffCheckpoints" => {
                    let from = load_checkpoint(ws, req(o, "fromCheckpointId")?)?;
                    let to = load_checkpoint(ws, req(o, "toCheckpointId")?)?;
                    ensure_comparable(&from, &to)?;
                    Ok(compute_diff(ws, &from, &to)?.0)
                }
                "restoreBetweenCheckpoints" => {
                    let from = load_checkpoint(ws, req(o, "fromCheckpointId")?)?;
                    let to = load_checkpoint(ws, req(o, "toCheckpointId")?)?;
                    ensure_comparable(&from, &to)?;
                    let force = o.get("force").and_then(Value::as_bool).unwrap_or(false);
                    restore_between(ws, &from, &to, force)
                }
                "deleteCheckpoint" => {
                    let id = req(o, "checkpointId")?;
                    let meta = load_checkpoint(ws, id)?;
                    delete_checkpoint(ws, &meta)?;
                    store_delete(ws, id)?;
                    Ok(Value::Null)
                }
                _ => Err(format!("unknown command {cmd}")),
            }
        })()
        .map_err(cerr)
    }
}
