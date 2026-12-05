//! `memory` channel: port of the original `memory/memoryService.ts`.
//! User memory lives at `~/.claude/memory/MEMORY.md`; project memories under
//! `{dataBaseDir}/.zcode/cli/memories/projects/<workspaceId>/memory/*.md` with the
//! original symlink, exact-name and containment checks, and the stable-handle
//! read (5 MiB cap, PROJECT_MEMORY_FILE_CHANGED / PROJECT_MEMORY_PREVIEW_LIMIT_EXCEEDED).
use super::{svc_err, Service, SvcResult};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const INDEX_FILE: &str = "MEMORY.md";
const MEMORY_DIR_NAME: &str = "memory";
const PREVIEW_MAX_BYTES: u64 = 5 * 1024 * 1024;

fn merr(msg: String) -> (String, String) {
    svc_err("fault.memory.failed", &msg)
}
fn coded(code: &str, msg: String) -> (String, String) {
    svc_err(code, &msg)
}

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "Home directory is unavailable.".to_string())
}

/// Original `getDataBaseDir` (paths.ts): env ZCODE_DATA_BASE_DIR > $HOME.
fn data_base_dir() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("ZCODE_DATA_BASE_DIR") {
        let v = PathBuf::from(v);
        if !v.as_os_str().is_empty() {
            return Ok(v);
        }
    }
    home_dir()
}

fn project_memories_root() -> Result<PathBuf, String> {
    Ok(data_base_dir()?
        .join(".zcode")
        .join("cli")
        .join("memories")
        .join("projects"))
}

fn user_memory_dir() -> Result<PathBuf, String> {
    // `data_base_dir`, not `$HOME`: on Android HOME is not the app sandbox, and the boot code points
    // ZCODE_DATA_BASE_DIR at it (reev-android/src/lib.rs). Desktop keeps HOME because the env var is
    // unset there. Same rule as `files.rs`; without it the user-memory half of this channel answers
    // "Home directory is unavailable" on device, or writes outside the sandbox.
    Ok(data_base_dir()?.join(".claude").join("memory"))
}

/// Where the phone agent's own memory lives: `FileMemoryStore` over `<data>/agent/memory/<ws>-<hash>/<topic>.md`
/// (reev-android/src/instr_glue.rs). This is what the agent actually remembers; `user_memory_dir` above
/// is the Claude-layout store and `project_memories_root` the desktop CLI's, neither of which anything
/// on device writes.
fn agent_memory_root() -> Result<PathBuf, String> {
    Ok(data_base_dir()?.join("agent").join("memory"))
}

/// Caps for `listAgentMemory`: enough for a real memory tree, small enough to answer on a phone.
const AGENT_MEMORY_MAX_FILES: usize = 500;
const AGENT_MEMORY_MAX_FILE_BYTES: u64 = 256 * 1024;
const AGENT_MEMORY_MAX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;

/// Files under `agent_memory_root`, newest first, each `{path, updatedAt, body}` — the shape
/// `MemoryFileItem` in the settings package takes. `path` is relative to the root with `/`
/// separators, so the screen shows `notes-<hash>/topic.md` and not a sandbox path. A body over the
/// per-file cap is cut and the entry says `truncated: true` rather than pretending it is whole;
/// the same for the overall cap at the top level.
fn list_agent_memory() -> Result<Value, String> {
    let root = agent_memory_root()?;
    let mut files: Vec<Value> = vec![];
    let mut total: u64 = 0;
    let mut truncated = false;
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.to_string()),
        };
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            // Symlinks are skipped, not followed: a link could point out of the memory tree.
            let Ok(meta) = fs::symlink_metadata(&path) else { continue };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|x| x.to_str()) != Some("md") {
                continue;
            }
            if files.len() >= AGENT_MEMORY_MAX_FILES || total >= AGENT_MEMORY_MAX_TOTAL_BYTES {
                truncated = true;
                continue;
            }
            let rel = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
            let updated_at = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as f64)
                .unwrap_or(0.0);
            let cap = AGENT_MEMORY_MAX_FILE_BYTES.min(AGENT_MEMORY_MAX_TOTAL_BYTES - total);
            let (body, cut) = match fs::read(&path) {
                Ok(bytes) => {
                    let cut = bytes.len() as u64 > cap;
                    let take = if cut { cap as usize } else { bytes.len() };
                    (String::from_utf8_lossy(&bytes[..take]).into_owned(), cut)
                }
                Err(_) => continue,
            };
            total += body.len() as u64;
            let mut item = json!({"path": rel, "updatedAt": updated_at, "body": body});
            if cut {
                item["truncated"] = json!(true);
                truncated = true;
            }
            files.push(item);
        }
    }
    files.sort_by(|a, b| {
        b["updatedAt"].as_f64().unwrap_or(0.0).partial_cmp(&a["updatedAt"].as_f64().unwrap_or(0.0)).unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(json!({"files": files, "truncated": truncated, "root": "agent/memory"}))
}

fn is_valid_path_segment(v: &str) -> bool {
    !v.is_empty()
        && v != "."
        && v != ".."
        && !v.contains('/')
        && !v.contains('\\')
        && Path::new(v).file_name().map(|f| f == v).unwrap_or(false)
}

fn is_project_memory_file_name(name: &str) -> bool {
    name == INDEX_FILE || name.ends_with(".md")
}

/// Original `resolveWorkspaceLabel`: strip the trailing `-<16 hex>` project key suffix.
fn resolve_workspace_label(workspace_id: &str) -> String {
    if workspace_id.len() > 17 {
        let (stem, suffix) = workspace_id.split_at(workspace_id.len() - 17);
        let hex = &suffix[1..];
        if suffix.starts_with('-')
            && hex.len() == 16
            && hex.chars().all(|c| c.is_ascii_hexdigit())
        {
            let trimmed = stem.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
    }
    workspace_id.to_string()
}

fn is_plain_directory(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(m) => Ok(m.is_dir() && !m.file_type().is_symlink()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

fn require_plain_directory(path: &Path) -> Result<(), String> {
    let m = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !m.is_dir() || m.file_type().is_symlink() {
        return Err(format!(
            "Project Memory directory is not a regular directory: {}",
            path.display()
        ));
    }
    Ok(())
}

fn require_projects_root() -> Result<PathBuf, String> {
    let root = project_memories_root()?;
    require_plain_directory(&root)?;
    Ok(root)
}

/// Original `requireExactProjectMemoryFile`: case-insensitive alias hits are rejected.
fn require_exact_file(memory_root: &Path, file_name: &str) -> Result<PathBuf, String> {
    let entries = fs::read_dir(memory_root).map_err(|e| e.to_string())?;
    let mut found = None;
    for e in entries {
        let e = e.map_err(|e| e.to_string())?;
        if e.file_name().to_string_lossy() == file_name {
            found = Some(e);
            break;
        }
    }
    let requested = memory_root.join(file_name);
    let Some(entry) = found else {
        // Preserve the original ENOENT when the name truly does not exist.
        fs::symlink_metadata(&requested).map_err(|e| e.to_string())?;
        return Err(format!(
            "Project Memory file name does not match exactly: {file_name}"
        ));
    };
    let ft = entry.file_type().map_err(|e| e.to_string())?;
    if !ft.is_file() || ft.is_symlink() {
        return Err(format!(
            "Project Memory file is not a regular file: {file_name}"
        ));
    }
    Ok(requested)
}

fn assert_contained(projects_root: &Path, target: &Path) -> Result<(), String> {
    let root_real = fs::canonicalize(projects_root).map_err(|e| e.to_string())?;
    let target_real = fs::canonicalize(target).map_err(|e| e.to_string())?;
    if !target_real.starts_with(&root_real) {
        return Err(format!(
            "Project Memory path is outside the local profile: {}",
            target.display()
        ));
    }
    Ok(())
}

/// Original `readProjectMemoryFileFromStableHandle`: identity-checked read with the
/// 5 MiB preview cap. Rust: metadata snapshots before/after a single open+read.
fn stable_read(file_name: &str, file_path: &Path) -> Result<(String, f64), (String, String)> {
    use std::os::unix::fs::MetadataExt;
    let snap = |m: &fs::Metadata| (m.dev(), m.ino(), m.size(), m.mtime(), m.ctime());
    let inner = || -> Result<(String, f64), String> {
        let pre = fs::symlink_metadata(file_path).map_err(|e| e.to_string())?;
        if !pre.is_file() || pre.file_type().is_symlink() {
            return Err(format!(
                "Project Memory file is not a regular file: {}",
                file_path.display()
            ));
        }
        let data = fs::read(file_path).map_err(|e| e.to_string())?;
        let post = fs::symlink_metadata(file_path).map_err(|e| e.to_string())?;
        if snap(&pre) != snap(&post) {
            return Err("CHANGED".into());
        }
        if post.size() > PREVIEW_MAX_BYTES || data.len() as u64 > PREVIEW_MAX_BYTES {
            return Err("TOO_BIG".into());
        }
        let content = String::from_utf8_lossy(&data).into_owned();
        Ok((content, post.mtime() as f64))
    };
    match inner() {
        Ok(v) => Ok(v),
        Err(e) if e == "CHANGED" => Err(coded(
            "PROJECT_MEMORY_FILE_CHANGED",
            format!("Project Memory file changed during preview: {file_name}"),
        )),
        Err(e) if e == "TOO_BIG" => Err(coded(
            "PROJECT_MEMORY_PREVIEW_LIMIT_EXCEEDED",
            format!("Project Memory file exceeds the 5 MiB preview limit: {file_name}"),
        )),
        Err(e) => Err(merr(e)),
    }
}

pub struct MemoryService;

impl Default for MemoryService {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryService {
    pub fn new() -> Self {
        Self
    }

    fn list_project_memories(&self) -> Result<Value, String> {
        let root = match require_projects_root() {
            Ok(r) => r,
            Err(e) => {
                // Missing root -> empty catalog (original ENOENT branch).
                if project_memories_root()?.exists() {
                    return Err(e);
                }
                return Ok(json!([]));
            }
        };
        let mut workspaces: Vec<Value> = vec![];
        for entry in fs::read_dir(&root).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let ft = entry.file_type().map_err(|e| e.to_string())?;
            if !ft.is_dir() || ft.is_symlink() {
                continue;
            }
            let workspace_id = entry.file_name().to_string_lossy().into_owned();
            let workspace_root = root.join(&workspace_id);
            let memory_root = workspace_root.join(MEMORY_DIR_NAME);
            if !is_plain_directory(&workspace_root)? || !is_plain_directory(&memory_root)? {
                continue;
            }
            let mut files: Vec<Value> = vec![];
            let read = match fs::read_dir(&memory_root) {
                Ok(r) => r,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.to_string()),
            };
            for e in read {
                let e = e.map_err(|e| e.to_string())?;
                let name = e.file_name().to_string_lossy().into_owned();
                let ft = e.file_type().map_err(|e| e.to_string())?;
                if !ft.is_file() || ft.is_symlink() || !is_project_memory_file_name(&name) {
                    continue;
                }
                let path = memory_root.join(&name);
                let meta = match fs::symlink_metadata(&path) {
                    Ok(m) => m,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                    Err(e) => return Err(e.to_string()),
                };
                if !meta.is_file() || meta.file_type().is_symlink() {
                    continue;
                }
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs_f64() * 1000.0)
                    .unwrap_or(0.0);
                files.push(json!({
                    "name": name,
                    "path": path.to_string_lossy(),
                    "kind": if name == INDEX_FILE { "index" } else { "item" },
                    "size": meta.len(),
                    "updatedAt": mtime,
                }));
            }
            if files.is_empty() {
                continue;
            }
            // index first, then name order (original compareProjectMemoryFiles).
            files.sort_by(|a, b| {
                let ai = a["kind"] == json!("index");
                let bi = b["kind"] == json!("index");
                bi.cmp(&ai)
                    .then_with(|| a["name"].as_str().cmp(&b["name"].as_str()))
            });
            let updated = files
                .iter()
                .map(|f| f["updatedAt"].as_f64().unwrap_or(0.0))
                .fold(0.0_f64, f64::max);
            workspaces.push(json!({
                "id": workspace_id,
                "label": resolve_workspace_label(&workspace_id),
                "updatedAt": updated,
                "files": files,
            }));
        }
        // updatedAt desc, then id asc (original sort).
        workspaces.sort_by(|a, b| {
            b["updatedAt"]
                .as_f64()
                .partial_cmp(&a["updatedAt"].as_f64())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
        });
        Ok(Value::Array(workspaces))
    }
}

impl Service for MemoryService {
    fn channel(&self) -> &'static str {
        "memory"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "loadMemory",
            "saveMemory",
            "clearMemory",
            "getUserMemoryDirectory",
            "listProjectMemories",
            "readProjectMemoryFile",
            "listAgentMemory",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        match cmd {
            "loadMemory" => {
                // Original reads the fixed MEMORY.md; missing file -> {memory: null}.
                let dir = match user_memory_dir() {
                    Ok(d) => d,
                    Err(e) => return Err(merr(e)),
                };
                match fs::read_to_string(dir.join(INDEX_FILE)) {
                    Ok(content) => Ok(json!({"memory": {"content": content, "enabled": true}})),
                    Err(_) => Ok(json!({"memory": Value::Null})),
                }
            }
            "saveMemory" => (|| -> Result<Value, String> {
                let o = p.as_object().ok_or("params")?;
                let content = o
                    .get("config")
                    .and_then(|c| c.get("content"))
                    .and_then(Value::as_str)
                    .ok_or("config.content")?;
                let dir = user_memory_dir()?;
                fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                fs::write(dir.join(INDEX_FILE), content).map_err(|e| e.to_string())?;
                Ok(Value::Null)
            })()
            .map_err(merr),
            "clearMemory" => (|| -> Result<Value, String> {
                let dir = user_memory_dir()?;
                // Original ignores a missing file.
                let _ = fs::write(dir.join(INDEX_FILE), "");
                Ok(Value::Null)
            })()
            .map_err(merr),
            "getUserMemoryDirectory" => (|| -> Result<Value, String> {
                let dir = user_memory_dir()?;
                let _ = fs::create_dir_all(&dir);
                Ok(json!({"path": dir.to_string_lossy()}))
            })()
            .map_err(merr),
            "listProjectMemories" => self.list_project_memories().map_err(merr),
            "listAgentMemory" => list_agent_memory().map_err(merr),
            "readProjectMemoryFile" => {
                let inner = || -> Result<(String, f64), (String, String)> {
                    let o = p.as_object().ok_or_else(|| merr("params".into()))?;
                    let workspace_id = o
                        .get("workspaceId")
                        .and_then(Value::as_str)
                        .ok_or_else(|| merr("workspaceId".into()))?;
                    let file_name = o
                        .get("fileName")
                        .and_then(Value::as_str)
                        .ok_or_else(|| merr("fileName".into()))?;
                    if !is_valid_path_segment(workspace_id)
                        || !is_valid_path_segment(file_name)
                        || !is_project_memory_file_name(file_name)
                    {
                        return Err(merr("Invalid Project Memory path".into()));
                    }
                    let root = require_projects_root().map_err(merr)?;
                    let workspace_root = root.join(workspace_id);
                    let memory_root = workspace_root.join(MEMORY_DIR_NAME);
                    require_plain_directory(&workspace_root).map_err(merr)?;
                    require_plain_directory(&memory_root).map_err(merr)?;
                    let file_path = require_exact_file(&memory_root, file_name).map_err(merr)?;
                    assert_contained(&root, &file_path).map_err(merr)?;
                    stable_read(file_name, &file_path)
                };
                inner().map(|(content, updated_at)| json!({"content": content, "updatedAt": updated_at}))
            }
            _ => Err(merr(format!("unknown command {cmd}"))),
        }
    }
}
