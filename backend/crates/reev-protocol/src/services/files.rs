//! `file` channel: port of the original `file/fileService.ts` (+ `workspaceFileIgnore.ts`,
//! `workspaceFileMentionFilter.ts`, `fs/atomicFileUtils.ts`). Same caps, same binary
//! detection, same revision semantics, same packed index codec
//! (`packages/shared/src/workspaceFileEntriesCodec.ts`).
use super::{invalid, svc_err, Service, SvcResult};
use crate::fsearch;
use ignore::gitignore::GitignoreBuilder;
use serde_json::{json, Value};
use sha2::Digest;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const DEFAULT_TEXT_READ_BYTES: usize = 128 * 1024;
const MAX_TEXT_READ_BYTES: usize = 256 * 1024;
const DEFAULT_MEDIA_PREVIEW_BYTES: usize = 4 * 1024 * 1024;
const MAX_MEDIA_PREVIEW_BYTES: usize = 8 * 1024 * 1024;
const DEFAULT_BINARY_READ_BYTES: usize = 256 * 1024;
const MAX_BINARY_READ_BYTES: usize = 1024 * 1024;
const MAX_BINARY_PREVIEW_BYTES: usize = 25 * 1024 * 1024;
const FILE_EXISTENCE_CACHE_TTL: Duration = Duration::from_secs(60);
const FILE_EXISTENCE_CACHE_MAX: usize = 100;
const FILE_EXISTENCE_BATCH_LIMIT: usize = 15;
const INDEX_TTL: Duration = Duration::from_secs(60);
const INDEX_CACHE_MAX: usize = 4;
const SCRATCH_WORKSPACE_ROOT_NAME: &str = "ZCodeProject";
const IGNORE_FILE_NAME: &str = ".zcodeignore";
const GITIGNORE_FILE_NAME: &str = ".gitignore";

fn ferr(msg: String) -> (String, String) {
    svc_err("fault.file.failed", &msg)
}

fn image_media_type(ext: &str) -> Option<&'static str> {
    Some(match ext {
        ".apng" => "image/apng",
        ".avif" => "image/avif",
        ".bmp" => "image/bmp",
        ".gif" => "image/gif",
        ".ico" => "image/x-icon",
        ".jpeg" => "image/jpeg",
        ".jpg" => "image/jpeg",
        ".png" => "image/png",
        ".svg" => "image/svg+xml",
        ".webp" => "image/webp",
        _ => return None,
    })
}

fn extra_media_type(path: &str) -> Option<&'static str> {
    let n = path.replace('\\', "/").to_lowercase();
    Some(match () {
        _ if n.ends_with(".mp4") => "video/mp4",
        _ if n.ends_with(".mov") => "video/quicktime",
        _ if n.ends_with(".webm") => "video/webm",
        _ if n.ends_with(".m4v") => "video/x-m4v",
        _ if n.ends_with(".mp3") => "audio/mpeg",
        _ if n.ends_with(".wav") => "audio/wav",
        _ if n.ends_with(".m4a") => "audio/mp4",
        _ if n.ends_with(".ogg") => "audio/ogg",
        _ if n.ends_with(".opus") => "audio/opus",
        _ if n.ends_with(".flac") => "audio/flac",
        _ if n.ends_with(".weba") => "audio/webm",
        _ => return None,
    })
}

fn infer_media_type(path: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default();
    image_media_type(&ext)
        .or_else(|| extra_media_type(path))
        .unwrap_or("application/octet-stream")
        .to_string()
}

/// Original `isProbablyBinary`: NUL -> binary; >30% suspicious control bytes -> binary.
pub fn is_probably_binary(buffer: &[u8]) -> bool {
    if buffer.is_empty() {
        return false;
    }
    let mut suspicious = 0usize;
    for &b in buffer {
        if b == 0 {
            return true;
        }
        let ws = matches!(b, 9 | 10 | 12 | 13);
        let control = (1..=8).contains(&b) || (14..=31).contains(&b) || b == 127;
        if !ws && control {
            suspicious += 1;
        }
    }
    (suspicious as f64) / (buffer.len() as f64) > 0.3
}

fn file_revision(bytes: &[u8]) -> String {
    let mut h = sha2::Sha256::new();
    h.update(bytes);
    hex(&h.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn assert_editable_text(bytes: &[u8]) -> Result<(), String> {
    if is_probably_binary(bytes) {
        return Err("Binary files cannot be edited as text.".into());
    }
    if bytes.len() > MAX_TEXT_READ_BYTES {
        return Err(format!(
            "Text file exceeds the {MAX_TEXT_READ_BYTES}-byte edit limit."
        ));
    }
    Ok(())
}

fn home_dir() -> Result<PathBuf, String> {
    // On Android HOME is not the app sandbox; ZCODE_DATA_BASE_DIR (set to files_dir at boot) keeps the
    // workspace helpers inside the app data dir, which is also a tool sandbox root. Desktop keeps HOME.
    std::env::var_os("ZCODE_DATA_BASE_DIR")
        .map(PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from).filter(|p| !p.as_os_str().is_empty()))
        .ok_or_else(|| "Home directory is unavailable.".to_string())
}

/// Original atomic write: temp file in the same dir, flush+sync, rename.
fn atomic_write(path: &Path, content: &[u8], mode: Option<u32>) -> Result<(), String> {
    use std::io::Write;
    let dir = path.parent().ok_or("no parent dir")?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let temp = dir.join(format!(
        ".{name}.{}.{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let result = (|| -> Result<(), String> {
        {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)
                .map_err(|e| e.to_string())?;
            f.write_all(content).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
            #[cfg(unix)]
            if let Some(m) = mode {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(m));
            }
        }
        std::fs::rename(&temp, path).map_err(|e| e.to_string())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn resolve_entry_type(path: &Path, is_dir: bool, is_symlink: bool) -> &'static str {
    if is_dir {
        return "directory";
    }
    if !is_symlink {
        return "file";
    }
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => "directory",
        _ => "file",
    }
}

// ---------------------------------------------------------------- ignore rules
// (port of workspaceFileIgnore.ts)

const BUILTIN_IGNORE_LINES: &[&str] = &[
    ".git/", ".hg/", ".svn/", "node_modules/", "bower_components/", "jspm_packages/",
    "__pycache__/", "site-packages/", "venv/", "coverage/", "htmlcov/", "lcov-report/",
    "cmakefiles/", "cmake-build-*/", "bazel-*/", "pods/", "deriveddata/",
    "storybook-static/", "playwright-report/", "test-results/", "allure-results/",
    "allure-report/", "cdk.out/", "*.egg-info/", "*.dist-info/", "eggs/",
    "pip-wheel-metadata/", "wheels/",
];

const TEMPLATE_HEADER: &[&str] = &[
    "# ZCode 工作区文件搜索忽略规则（.zcodeignore）",
    "# 语法与 .gitignore 一致，只影响 ZCode 的 @ 文件候选 / Command Center / 文件树搜索，",
    "# 不影响文件树浏览、上传或 Agent 文件访问。",
    "# 修改 .gitignore 不会自动同步到本文件；可在设置页「从 .gitignore 同步」。",
    "",
];

const SYNC_MARKER: &str = "# ===== ↑ 以上同步自 .gitignore（「从 .gitignore 同步」只重写以上部分）=====";
const DEFAULTS_MARKER: &str = "# ----- ↑ 以上为 ZCode 默认排除规则（自定义规则请写在本行下方，不会被同步/恢复改动）-----";
const CUSTOM_SECTION_HINT: &str = "# 自定义规则写在下方（本行提示可删除）";

fn build_builtin_defaults_section(gitignore_content: Option<&str>) -> String {
    let Some(content) = gitignore_content else {
        return BUILTIN_IGNORE_LINES.join("\n");
    };
    let mut declared: Vec<String> = vec![];
    for raw in content.split('\n') {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        declared.push(line.to_string());
        declared.push(line.trim_end_matches('/').to_string());
    }
    BUILTIN_IGNORE_LINES
        .iter()
        .filter(|line| {
            let bare = line.trim_end_matches('/');
            !declared.iter().any(|d| d.as_str() == **line) && !declared.iter().any(|d| d.as_str() == bare)
        })
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

fn build_ignore_template(gitignore_content: Option<&str>) -> String {
    let gitignore_section = match gitignore_content {
        Some(c) if !c.trim().is_empty() => {
            if c.ends_with('\n') {
                c.to_string()
            } else {
                format!("{c}\n")
            }
        }
        _ => format!("{}\n", TEMPLATE_HEADER.join("\n")),
    };
    [
        gitignore_section,
        SYNC_MARKER.to_string(),
        build_builtin_defaults_section(gitignore_content),
        DEFAULTS_MARKER.to_string(),
        CUSTOM_SECTION_HINT.to_string(),
        String::new(),
    ]
    .join("\n")
}

fn split_ignore_sections(content: &str) -> Option<(String, String, String)> {
    let lines: Vec<&str> = content.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let sync = lines.iter().position(|l| l.trim() == SYNC_MARKER)?;
    let defaults = lines.iter().position(|l| l.trim() == DEFAULTS_MARKER)?;
    if defaults <= sync {
        return None;
    }
    let gitignore_section = lines[..sync].join("\n");
    let defaults_section = lines[sync + 1..defaults].join("\n").trim().to_string();
    let custom = lines[defaults + 1..].join("\n");
    let custom = custom.trim_start_matches('\n').to_string();
    Some((gitignore_section, defaults_section, custom))
}

fn sync_ignore_from_gitignore(current: &str, gitignore: Option<&str>) -> String {
    let Some((_, defaults_section, custom)) = split_ignore_sections(current) else {
        return build_ignore_template(gitignore);
    };
    let gitignore_section = match gitignore {
        Some(c) if !c.trim().is_empty() => {
            if c.ends_with('\n') {
                c.to_string()
            } else {
                format!("{c}\n")
            }
        }
        _ => format!("{}\n", TEMPLATE_HEADER.join("\n")),
    };
    let joined = [
        gitignore_section,
        SYNC_MARKER.to_string(),
        defaults_section,
        DEFAULTS_MARKER.to_string(),
        custom,
    ]
    .join("\n");
    let trimmed = joined.trim_end_matches('\n');
    format!("{trimmed}\n")
}

fn reset_ignore_defaults(current: &str, gitignore: Option<&str>) -> String {
    let Some((gitignore_section, _, custom)) = split_ignore_sections(current) else {
        return build_ignore_template(gitignore);
    };
    let joined = [
        gitignore_section.clone(),
        SYNC_MARKER.to_string(),
        build_builtin_defaults_section(Some(&gitignore_section)),
        DEFAULTS_MARKER.to_string(),
        custom,
    ]
    .join("\n");
    let trimmed = joined.trim_end_matches('\n');
    format!("{trimmed}\n")
}

fn read_optional(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Rules used for scanning (original `loadWorkspaceFileSearchIgnoreRules`):
/// `.zcodeignore` when present, else the in-memory template (.gitignore copy +
/// builtin defaults). Never fails the scan.
fn load_ignore_rules(root: &Path) -> String {
    let ignore_path = root.join(IGNORE_FILE_NAME);
    if let Some(existing) = read_optional(&ignore_path) {
        return existing;
    }
    let gitignore = read_optional(&root.join(GITIGNORE_FILE_NAME));
    build_ignore_template(gitignore.as_deref())
}

// ---------------------------------------------------------------- mention filter
// (port of workspaceFileMentionFilter.ts; ignoreRulesActive is always true on the
// original call site, so the builtin directory blacklist lives in the rules file)

const SKIPPED_FILE_NAMES: &[&str] = &["coverage.out", "lcov.info"];
const SKIPPED_FILE_EXTENSIONS: &[&str] = &[
    ".a", ".aar", ".beam", ".class", ".dll", ".dylib", ".ear", ".exe", ".gcda", ".gcno",
    ".gem", ".hi", ".idb", ".ilk", ".jar", ".lib", ".node", ".nupkg", ".o", ".obj",
    ".pdb", ".profdata", ".profraw", ".pyc", ".pyo", ".rlib", ".so", ".tsbuildinfo", ".war",
];

fn should_skip_file(name: &str) -> bool {
    let n = name.to_lowercase();
    if n == ".env" || n.starts_with(".env.") || SKIPPED_FILE_NAMES.contains(&n.as_str()) {
        return true;
    }
    let ext = Path::new(&n)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    SKIPPED_FILE_EXTENSIONS.contains(&ext.as_str())
}

fn is_inside_hidden_directory(relative_path: &str) -> bool {
    let segments: Vec<&str> = relative_path.split('/').collect();
    segments[..segments.len().saturating_sub(1)]
        .iter()
        .any(|s| s.starts_with('.'))
}

// ---------------------------------------------------------------- packed codec
// (port of workspaceFileEntriesCodec.ts)

fn escape_field(v: &str) -> String {
    v.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn pack_entries(entries: &[fsearch::Entry]) -> String {
    entries
        .iter()
        .map(|e| {
            format!(
                "{}\t{}",
                if e.directory { "directory" } else { "file" },
                escape_field(&e.relative_path)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------------------------------------------------------------- index cache

struct WorkspaceIndex {
    at: Instant,
    signature: String,
    packed: String,
    entries: Vec<fsearch::Entry>,
}

fn ignore_fingerprint(root: &Path) -> String {
    match std::fs::metadata(root.join(IGNORE_FILE_NAME)) {
        Ok(m) => {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis())
                .unwrap_or(0);
            format!("{mtime}:{}", m.len())
        }
        Err(_) => "none".into(),
    }
}

/// Scan one workspace with the original's filter semantics.
fn scan_workspace(root: &Path) -> Vec<fsearch::Entry> {
    let rules_content = load_ignore_rules(root);
    let mut builder = GitignoreBuilder::new(root);
    for line in rules_content.lines() {
        let _ = builder.add_line(None, line);
    }
    let matcher = builder.build().ok();

    let mut out: Vec<fsearch::Entry> = vec![];
    let mut stack: Vec<PathBuf> = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if rel == IGNORE_FILE_NAME {
                continue;
            }
            let ft = match e.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            let is_dir = resolve_entry_type(&path, ft.is_dir(), ft.is_symlink()) == "directory";
            // .zcodeignore / fallback matcher (original isWorkspaceFileSearchPathIgnored)
            if let Some(m) = &matcher {
                let ignored = if is_dir {
                    m.matched(&path, true).is_ignore()
                } else {
                    m.matched(&path, false).is_ignore()
                };
                if ignored {
                    continue;
                }
            }
            let (include, traverse) = if is_dir {
                let hidden = name.starts_with('.') || is_inside_hidden_directory(&rel);
                (!hidden, true)
            } else {
                (!should_skip_file(&name), false)
            };
            if include {
                out.push(fsearch::Entry {
                    name,
                    path: path.to_string_lossy().to_string(),
                    relative_path: rel,
                    directory: is_dir,
                });
            }
            if is_dir && !ft.is_symlink() && traverse {
                stack.push(path);
            }
        }
    }
    out.sort_by(|a, b| {
        b.directory
            .cmp(&a.directory)
            .then_with(|| a.relative_path.cmp(&b.relative_path))
    });
    out
}

// ---------------------------------------------------------------- service

pub struct FileService {
    existence: Mutex<HashMap<String, (bool, Instant)>>,
    existence_order: Mutex<Vec<String>>,
    indices: Mutex<HashMap<String, WorkspaceIndex>>,
    index_order: Mutex<Vec<String>>,
    write_locks: Mutex<HashMap<PathBuf, std::sync::Arc<Mutex<()>>>>,
}

impl Default for FileService {
    fn default() -> Self {
        Self::new()
    }
}

impl FileService {
    pub fn new() -> Self {
        Self {
            existence: Mutex::new(HashMap::new()),
            existence_order: Mutex::new(Vec::new()),
            indices: Mutex::new(HashMap::new()),
            index_order: Mutex::new(Vec::new()),
            write_locks: Mutex::new(HashMap::new()),
        }
    }

    fn check_file_exists(&self, path: &str) -> bool {
        let now = Instant::now();
        {
            let cache = crate::lock_recover(&self.existence);
            if let Some((exists, at)) = cache.get(path) {
                if now.duration_since(*at) < FILE_EXISTENCE_CACHE_TTL {
                    return *exists;
                }
            }
        }
        let exists = std::fs::metadata(path).map(|m| m.is_file()).unwrap_or(false);
        let mut cache = crate::lock_recover(&self.existence);
        let mut order = crate::lock_recover(&self.existence_order);
        cache.retain(|_, (_, at)| now.duration_since(*at) < FILE_EXISTENCE_CACHE_TTL);
        order.retain(|p| cache.contains_key(p));
        cache.insert(path.to_string(), (exists, now));
        order.push(path.to_string());
        while order.len() > FILE_EXISTENCE_CACHE_MAX {
            if let Some(oldest) = order.first().cloned() {
                cache.remove(&oldest);
                order.remove(0);
            } else {
                break;
            }
        }
        exists
    }

    fn ensure_index(&self, root: &Path, key: &str, refresh: bool) -> Result<(), String> {
        let signature = format!("{}\n{}", root.display(), ignore_fingerprint(root));
        {
            let indices = crate::lock_recover(&self.indices);
            if let Some(index) = indices.get(key) {
                if !refresh && index.signature == signature && index.at.elapsed() < INDEX_TTL {
                    return Ok(());
                }
            }
        }
        let entries = scan_workspace(root);
        let packed = pack_entries(&entries);
        let index = WorkspaceIndex {
            at: Instant::now(),
            signature,
            packed,
            entries,
        };
        let mut indices = crate::lock_recover(&self.indices);
        indices.retain(|_, i| i.at.elapsed() < INDEX_TTL);
        let mut order = crate::lock_recover(&self.index_order);
        order.retain(|k| indices.contains_key(k));
        order.retain(|k| k != key);
        indices.insert(key.to_string(), index);
        order.push(key.to_string());
        while order.len() > INDEX_CACHE_MAX {
            if let Some(oldest) = order.first().cloned() {
                indices.remove(&oldest);
                order.remove(0);
            } else {
                break;
            }
        }
        Ok(())
    }

    fn with_index<R>(&self, key: &str, f: impl FnOnce(&WorkspaceIndex) -> R) -> Result<R, String> {
        let indices = crate::lock_recover(&self.indices);
        let index = indices
            .get(key)
            .ok_or_else(|| "workspace file index missing".to_string())?;
        Ok(f(index))
    }

    fn readdir(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let include_hidden = o.get("includeHidden").and_then(Value::as_bool).unwrap_or(false);
        let rd = std::fs::read_dir(path).map_err(|e| e.to_string())?;
        let mut entries: Vec<Value> = vec![];
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if !include_hidden && name.starts_with('.') {
                continue;
            }
            let entry_path = e.path();
            let ft = match e.file_type() {
                Ok(t) => t,
                Err(_) => continue,
            };
            entries.push(json!({
                "name": name,
                "path": entry_path.to_string_lossy(),
                "type": resolve_entry_type(&entry_path, ft.is_dir(), ft.is_symlink()),
                "isSymbolicLink": ft.is_symlink(),
            }));
        }
        entries.sort_by(|a, b| {
            let da = a["type"] == json!("directory");
            let db = b["type"] == json!("directory");
            db.cmp(&da).then_with(|| {
                a["name"]
                    .as_str()
                    .unwrap_or("")
                    .cmp(b["name"].as_str().unwrap_or(""))
            })
        });
        Ok(Value::Array(entries))
    }

    fn read_text_file(&self, p: &Value) -> Result<Value, String> {
        use std::io::{Read, Seek, SeekFrom};
        let o = p.as_object().ok_or("params")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err(format!("Path is not a file: {path}"));
        }
        let total = meta.len() as usize;
        let offset = o.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        if offset >= total {
            let mut v = json!({
                "path": path, "content": "", "offset": offset,
                "bytesRead": 0, "totalBytes": total, "truncated": false, "isBinary": false,
            });
            if offset == 0 {
                v["revision"] = json!(file_revision(&[]));
            }
            return Ok(v);
        }
        let target = o
            .get("length")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(1, MAX_TEXT_READ_BYTES))
            .unwrap_or(DEFAULT_TEXT_READ_BYTES);
        let read_len = target.min(total - offset);
        let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(offset as u64)).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; read_len];
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(n);
        let is_binary = is_probably_binary(&buf);
        let content = if is_binary {
            String::new()
        } else {
            String::from_utf8_lossy(&buf).into_owned()
        };
        let mut v = json!({
            "path": path,
            "content": content,
            "offset": offset,
            "bytesRead": n,
            "totalBytes": total,
            "truncated": offset + n < total,
            "isBinary": is_binary,
        });
        if offset == 0 && n == total {
            v["revision"] = json!(file_revision(&buf));
        }
        Ok(v)
    }

    fn write_text_file(&self, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let content = o.get("content").and_then(Value::as_str).ok_or("content")?;
        // Original contract: expectedRevision null = create-only (file must not
        // exist); a string = optimistic concurrency against the current revision.
        let expected = o.get("expectedRevision").and_then(Value::as_str);
        let path_buf = PathBuf::from(path);
        assert_editable_text(content.as_bytes())?;
        let lock = {
            let mut locks = crate::lock_recover(&self.write_locks);
            locks
                .entry(path_buf.clone())
                .or_insert_with(|| std::sync::Arc::new(Mutex::new(())))
                .clone()
        };
        let _guard = crate::lock_recover(&lock);
        let meta = std::fs::metadata(&path_buf).ok();
        match expected {
            None => {
                if meta.is_some() {
                    return Err(format!("Path already exists: {path}"));
                }
            }
            Some(exp) => {
                let meta = meta.ok_or_else(|| format!("Path is not a regular file: {path}"))?;
                if !meta.is_file() {
                    return Err(format!("Path is not a regular file: {path}"));
                }
                let current = std::fs::read(&path_buf).map_err(|e| e.to_string())?;
                assert_editable_text(&current)?;
                if file_revision(&current) != exp {
                    return Err(format!(
                        "File changed since it was loaded; reload before saving: {path}"
                    ));
                }
            }
        }
        // Preserve mode for existing files (original behavior); new files get defaults.
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(&path_buf)
                .ok()
                .map(|m| m.permissions().mode() & 0o777)
        };
        #[cfg(not(unix))]
        let mode: Option<u32> = None;
        // Re-check under the same lock right before the rename (original beforeRename).
        if let Some(exp) = expected {
            let latest = std::fs::read(&path_buf).map_err(|e| e.to_string())?;
            if file_revision(&latest) != exp {
                return Err(format!(
                    "File changed since it was loaded; reload before saving: {path}"
                ));
            }
        }
        atomic_write(&path_buf, content.as_bytes(), mode)?;
        Ok(Value::Null)
    }

    fn read_file_range(&self, p: &Value) -> Result<Value, String> {
        use std::io::{Read, Seek, SeekFrom};
        let o = p.as_object().ok_or("params")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err(format!("Path is not a file: {path}"));
        }
        let total = meta.len() as usize;
        let offset = o.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
        if offset >= total {
            return Ok(json!({"path": path, "dataBase64": "", "bytesRead": 0}));
        }
        let target = o
            .get("length")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(1, MAX_BINARY_READ_BYTES))
            .unwrap_or(DEFAULT_BINARY_READ_BYTES);
        let read_len = target.min(total - offset);
        let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(offset as u64)).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; read_len];
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        buf.truncate(n);
        use base64::Engine;
        Ok(json!({
            "path": path,
            "dataBase64": base64::engine::general_purpose::STANDARD.encode(&buf),
            "bytesRead": n,
        }))
    }

    fn read_preview(&self, p: &Value, media: bool) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() {
            return Err(format!("Path is not a file: {path}"));
        }
        let (default_cap, max_cap) = if media {
            (DEFAULT_MEDIA_PREVIEW_BYTES, MAX_MEDIA_PREVIEW_BYTES)
        } else {
            (MAX_BINARY_PREVIEW_BYTES, MAX_BINARY_PREVIEW_BYTES)
        };
        let cap = o
            .get("maxBytes")
            .and_then(Value::as_u64)
            .map(|n| (n as usize).clamp(1, max_cap))
            .unwrap_or(default_cap);
        if meta.len() as usize > cap {
            return Err(format!("File is too large to preview: {path}"));
        }
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        use base64::Engine;
        let mut v = json!({
            "path": path,
            "dataBase64": base64::engine::general_purpose::STANDARD.encode(&data),
            "totalBytes": meta.len(),
        });
        if media {
            v["mediaType"] = json!(infer_media_type(path));
            return Ok(json!({
                "path": path,
                "mediaType": infer_media_type(path),
                "dataBase64": v["dataBase64"],
                "totalBytes": meta.len(),
            }));
        }
        Ok(v)
    }
}

impl Service for FileService {
    fn channel(&self) -> &'static str {
        "file"
    }

    fn commands(&self) -> &'static [&'static str] {
        &[
            "readdir",
            "stat",
            "checkFilesExist",
            "resolvePath",
            "createDefaultWorkspace",
            "ensureConversationWorkspace",
            "createScratchWorkspace",
            "readTextFile",
            "writeTextFile",
            "readFileRange",
            "readMediaPreview",
            "readBinaryPreview",
            "searchWorkspaceFiles",
            "listWorkspaceFilesLength",
            "listWorkspaceFilesRange",
            "readWorkspaceFileSearchIgnore",
            "applyWorkspaceFileSearchIgnoreTransform",
            "writeWorkspaceFileSearchIgnore",
            "createDirectory",
            "mkdir",
            "createFolder",
            "createFile",
            "deletePath",
            "deleteFile",
            "deleteEntry",
            "removePath",
            "remove",
            "renamePath",
            "rename",
            "movePath",
        ]
    }

    fn call(&self, cmd: &str, p: Value) -> SvcResult {
        self.call_inner(cmd, p).map_err(ferr)
    }
}

impl FileService {
    /// Files-tab mutations (create folder/file, delete, rename). Absolute paths, `..` refused.
    fn mutate_path(&self, cmd: &str, p: &Value) -> Result<Value, String> {
        let o = p.as_object().ok_or("params")?;
        let get = |ks: &[&str]| ks.iter().find_map(|k| o.get(*k).and_then(Value::as_str)).map(str::to_string);
        let abs = |s: String| -> Result<PathBuf, String> {
            let pb = PathBuf::from(&s);
            if !pb.is_absolute() {
                return Err(format!("path must be absolute: {s}"));
            }
            if pb.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Err("'..' is not allowed".into());
            }
            Ok(pb)
        };
        let path = abs(get(&["path", "directory", "dir", "filePath", "from", "oldPath"]).ok_or("path")?)?;
        let ok = |p: &std::path::Path| json!({"path": p.to_string_lossy(), "type": if p.is_dir() { "directory" } else { "file" }});
        match cmd {
            "createDirectory" | "mkdir" | "createFolder" => {
                if path.exists() {
                    return Err(format!("Path already exists: {}", path.display()));
                }
                std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
                Ok(ok(&path))
            }
            "createFile" => {
                if path.exists() {
                    return Err(format!("Path already exists: {}", path.display()));
                }
                if let Some(d) = path.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                std::fs::write(&path, o.get("content").and_then(Value::as_str).unwrap_or("")).map_err(|e| e.to_string())?;
                Ok(ok(&path))
            }
            "deletePath" | "deleteFile" | "deleteEntry" | "removePath" | "remove" => {
                let md = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
                if md.is_dir() {
                    std::fs::remove_dir_all(&path).map_err(|e| e.to_string())?;
                } else {
                    std::fs::remove_file(&path).map_err(|e| e.to_string())?;
                }
                Ok(json!({"path": path.to_string_lossy(), "deleted": true}))
            }
            _ => {
                let to = abs(get(&["newPath", "to", "target", "targetPath", "destination", "destPath"]).ok_or("newPath")?)?;
                if to.exists() {
                    return Err(format!("Path already exists: {}", to.display()));
                }
                std::fs::rename(&path, &to).map_err(|e| e.to_string())?;
                Ok(ok(&to))
            }
        }
    }

    fn call_inner(&self, cmd: &str, p: Value) -> Result<Value, String> {
        match cmd {
            "readdir" => self.readdir(&p),
            "createDirectory" | "mkdir" | "createFolder" | "createFile" | "deletePath" | "deleteFile" | "deleteEntry" | "removePath" | "remove" | "renamePath" | "rename" | "movePath" => {
                self.mutate_path(cmd, &p)
            }
            "stat" => {
                let o = p.as_object().ok_or("params")?;
                let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
                let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
                let is_dir = meta.is_dir();
                let mut v = json!({
                    "path": path,
                    "type": if is_dir { "directory" } else { "file" },
                });
                if !is_dir {
                    v["size"] = json!(meta.len());
                    v["mtimeMs"] = json!(meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0));
                }
                Ok(v)
            }
            "checkFilesExist" => {
                let o = p.as_object().ok_or("params")?;
                let paths = o
                    .get("paths")
                    .and_then(Value::as_array)
                    .ok_or("paths")?;
                if paths.len() > FILE_EXISTENCE_BATCH_LIMIT {
                    return Err(format!(
                        "File existence check supports at most {FILE_EXISTENCE_BATCH_LIMIT} paths."
                    ));
                }
                let mut out = vec![];
                for item in paths {
                    let path = item.as_str().ok_or("paths")?;
                    out.push(json!({"path": path, "exists": self.check_file_exists(path)}));
                }
                Ok(Value::Array(out))
            }
            "resolvePath" => {
                let o = p.as_object().ok_or("params")?;
                let path = o.get("path").and_then(Value::as_str).ok_or("path")?;
                let resolved = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
                Ok(json!(resolved.to_string_lossy()))
            }
            "createDefaultWorkspace" => {
                let workspace = home_dir()?.join(SCRATCH_WORKSPACE_ROOT_NAME);
                std::fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
                if !workspace.is_dir() {
                    return Err(format!("Workspace path is not a directory: {}", workspace.display()));
                }
                Ok(json!({"path": workspace.to_string_lossy()}))
            }
            "ensureConversationWorkspace" => {
                let workspace = home_dir()?.join(".zcode").join("workspace").join("default");
                let created = !workspace.exists();
                std::fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
                if !workspace.is_dir() {
                    return Err(format!("Workspace path is not a directory: {}", workspace.display()));
                }
                Ok(json!({
                    "path": workspace.to_string_lossy(),
                    "created": created,
                    "workspacePurpose": "conversation",
                }))
            }
            "createScratchWorkspace" => {
                let o = p.as_object().ok_or("params")?;
                let name = o.get("name").and_then(Value::as_str).ok_or("name")?.trim().to_string();
                if name.is_empty() {
                    return Err("Workspace name is required.".into());
                }
                if name.contains('/') || name.contains('\\') {
                    return Err("Workspace name cannot contain path separators.".into());
                }
                let workspace = home_dir()?.join(SCRATCH_WORKSPACE_ROOT_NAME).join(&name);
                std::fs::create_dir_all(&workspace).map_err(|e| e.to_string())?;
                if !workspace.is_dir() {
                    return Err(format!("Workspace path is not a directory: {}", workspace.display()));
                }
                Ok(json!({"path": workspace.to_string_lossy()}))
            }
            "readTextFile" => self.read_text_file(&p),
            "writeTextFile" => self.write_text_file(&p),
            "readFileRange" => self.read_file_range(&p),
            "readMediaPreview" => self.read_preview(&p, true),
            "readBinaryPreview" => self.read_preview(&p, false),
            "searchWorkspaceFiles" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let query = o.get("query").and_then(Value::as_str).ok_or("query")?;
                let limit = o
                    .get("limit")
                    .and_then(Value::as_u64)
                    .map(|n| (n as usize).min(fsearch::DISPLAY_CAP))
                    .unwrap_or(fsearch::DISPLAY_CAP);
                if limit == 0 {
                    return Ok(json!([]));
                }
                let refresh = o.get("refresh").and_then(Value::as_bool).unwrap_or(false);
                let key = o
                    .get("workspaceIdentity")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(root)
                    .to_string();
                let root_path = PathBuf::from(root);
                self.ensure_index(&root_path, &key, refresh)?;
                self.with_index(&key, |index| {
                    Value::Array(
                        fsearch::search(&index.entries, query, limit)
                            .into_iter()
                            .map(|e| e.to_value())
                            .collect(),
                    )
                })
            }
            "listWorkspaceFilesLength" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let root_path = PathBuf::from(root);
                self.ensure_index(&root_path, root, false)?;
                self.with_index(root, |i| json!(i.packed.len()))
            }
            "listWorkspaceFilesRange" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let offset = o.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
                let length = o.get("length").and_then(Value::as_u64).unwrap_or(0) as usize;
                let root_path = PathBuf::from(root);
                self.ensure_index(&root_path, root, false)?;
                self.with_index(root, |i| {
                    let chars: Vec<char> = i.packed.chars().collect();
                    if offset >= chars.len() {
                        return json!("");
                    }
                    let end = chars.len().min(offset.saturating_add(length));
                    json!(chars[offset..end].iter().collect::<String>())
                })
            }
            "readWorkspaceFileSearchIgnore" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let root_path = PathBuf::from(root);
                let ignore_path = root_path.join(IGNORE_FILE_NAME);
                if let Some(existing) = read_optional(&ignore_path) {
                    return Ok(json!({"content": existing, "source": "file"}));
                }
                let gitignore = read_optional(&root_path.join(GITIGNORE_FILE_NAME));
                Ok(json!({
                    "content": build_ignore_template(gitignore.as_deref()),
                    "source": "template",
                }))
            }
            "applyWorkspaceFileSearchIgnoreTransform" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let transform = o.get("transform").and_then(Value::as_str).ok_or("transform")?;
                if transform != "sync-gitignore" && transform != "reset-defaults" {
                    return Err(invalid("transform").1);
                }
                let root_path = PathBuf::from(root);
                let existing = read_optional(&root_path.join(IGNORE_FILE_NAME));
                let gitignore = read_optional(&root_path.join(GITIGNORE_FILE_NAME));
                let current = existing
                    .clone()
                    .unwrap_or_else(|| build_ignore_template(gitignore.as_deref()));
                let content = if transform == "sync-gitignore" {
                    sync_ignore_from_gitignore(&current, gitignore.as_deref())
                } else {
                    reset_ignore_defaults(&current, gitignore.as_deref())
                };
                Ok(json!({"content": content}))
            }
            "writeWorkspaceFileSearchIgnore" => {
                let o = p.as_object().ok_or("params")?;
                let root = o.get("rootPath").and_then(Value::as_str).ok_or("rootPath")?;
                let content = o.get("content").and_then(Value::as_str).ok_or("content")?;
                let ignore_path = PathBuf::from(root).join(IGNORE_FILE_NAME);
                atomic_write(&ignore_path, content.as_bytes(), None)?;
                Ok(Value::Null)
            }
            _ => Err(format!("unknown command {cmd}")),
        }
    }
}
