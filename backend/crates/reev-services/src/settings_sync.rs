//! settings-sync/settingsSyncService.ts: discover and import skills / commands / plugins / MCP
//! servers from other coding agents (claudeCode, codexCli, openCode, ...) into zcode, plus the
//! CLAUDE.md -> AGENTS.md migration and the first-run prompt flag.
//!
//! The home directory and the first-run flag store are injected so the service is testable.

use crate::command_file_parser::parse_command_file;
use crate::skill_sync::walk_skill_markdown_paths;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

// ---------- source tables ----------

struct PathSource {
    agent: &'static str,
    project: &'static [&'static str],
    global: &'static [&'static str],
}

macro_rules! ps {
    ($a:expr, [$($p:expr),*], [$($g:expr),*]) => {
        PathSource { agent: $a, project: &[$($p),*], global: &[$($g),*] }
    };
}

fn path_sources(kind: &str) -> Vec<PathSource> {
    // (agent, project dir, global dir); `kind` is the leaf directory name.
    let leaf: &'static str = match kind {
        "skills" => "skills",
        "commands" => "commands",
        _ => "plugins",
    };
    let mut v = vec![
        ps!("claudeCode", [".claude", "x"], [".claude", "x"]),
        ps!("codexCli", [".codex", "x"], [".codex", "x"]),
        ps!("openCode", [".opencode", "x"], [".config", "opencode", "x"]),
        ps!("openClaw", ["x"], [".openclaw", "x"]),
        ps!("augment", [".augment", "x"], [".augment", "x"]),
        ps!("continue", [".continue", "x"], [".continue", "x"]),
        ps!("goose", [".goose", "x"], [".config", "goose", "x"]),
        ps!("qwenCode", [".qwen", "x"], [".qwen", "x"]),
        ps!("qode", [".qoder", "x"], [".qoder", "x"]),
        ps!("qodeCn", [".qoder", "x"], [".qoder-cn", "x"]),
        ps!("windsurf", [".windsurf", "x"], [".codeium", "windsurf", "x"]),
        ps!("trae", [".trae", "x"], [".trae", "x"]),
    ];
    if kind == "skills" {
        v.push(ps!("traeCn", [".trae", "x"], [".trae-cn", "x"]));
    }
    v.push(ps!("kiroCli", [".kiro", "x"], [".kiro", "x"]));
    v.push(ps!("roo", [".roo", "x"], [".roo", "x"]));
    v.push(ps!("codeBuddy", [".codebuddy", "x"], [".codebuddy", "x"]));
    // The `x` placeholder is replaced by the leaf name when roots are built (see `leaf_path`).
    let _ = leaf;
    v
}

fn leaf_path(parts: &[&str], kind: &str) -> Vec<String> {
    parts.iter().map(|p| if *p == "x" { kind.to_string() } else { p.to_string() }).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum McpFormat {
    McpServersJson,
    McpJson,
    CodexToml,
}

struct McpSource {
    agent: &'static str,
    project_files: &'static [&'static [&'static str]],
    global_files: &'static [&'static [&'static str]],
    format: McpFormat,
}

const MCP_SOURCES: &[McpSource] = &[
    McpSource { agent: "claudeCode", project_files: &[&[".claude", "settings.json"], &[".mcp.json"]], global_files: &[&[".claude", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "codexCli", project_files: &[&[".codex", "config.toml"]], global_files: &[&[".codex", "config.toml"]], format: McpFormat::CodexToml },
    McpSource { agent: "openCode", project_files: &[&[".opencode", "opencode.json"]], global_files: &[&[".config", "opencode", "opencode.json"]], format: McpFormat::McpJson },
    McpSource { agent: "openClaw", project_files: &[&["settings.json"]], global_files: &[&[".openclaw", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "qwenCode", project_files: &[&[".qwen", "settings.json"]], global_files: &[&[".qwen", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "qode", project_files: &[&[".qoder", "settings.json"]], global_files: &[&[".qoder", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "qodeCn", project_files: &[&[".qoder", "settings.json"]], global_files: &[&[".qoder-cn", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "trae", project_files: &[&[".trae", "settings.json"]], global_files: &[&[".trae", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "kiroCli", project_files: &[&[".kiro", "settings.json"]], global_files: &[&[".kiro", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "roo", project_files: &[&[".roo", "settings.json"]], global_files: &[&[".roo", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "codeBuddy", project_files: &[&[".codebuddy", "settings.json"]], global_files: &[&[".codebuddy", "settings.json"]], format: McpFormat::McpServersJson },
    McpSource { agent: "agents", project_files: &[&[".agents", "mcp.json"]], global_files: &[&[".agents", "mcp.json"]], format: McpFormat::McpServersJson },
];

const INLINE_PLUGIN_MARKETPLACE: &str = "inline";
const PLUGIN_MANIFESTS: [[&str; 2]; 3] = [
    [".zcode-plugin", "plugin.json"],
    [".claude-plugin", "plugin.json"],
    [".codex-plugin", "plugin.json"],
];

// ---------- injected dependencies ----------

/// `ISettingService` subset used by the first-run prompt flag (`settingsSyncFirstRunPromptHandled`).
pub trait SettingsSyncFlagStore: Send + Sync {
    fn first_run_prompt_handled(&self) -> bool;
    fn mark_first_run_prompt_handled(&self);
}

/// Simple in-memory store (tests / hosts without persisted settings).
#[derive(Default)]
pub struct MemoryFlagStore(std::sync::atomic::AtomicBool);

impl SettingsSyncFlagStore for MemoryFlagStore {
    fn first_run_prompt_handled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
    fn mark_first_run_prompt_handled(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

// ---------- small helpers ----------

fn locale_cmp(a: &str, b: &str) -> Ordering {
    a.to_lowercase().cmp(&b.to_lowercase()).then_with(|| b.cmp(a))
}

fn join_parts(base: &Path, parts: &[String]) -> PathBuf {
    let mut p = base.to_path_buf();
    for part in parts {
        p.push(part);
    }
    p
}

fn path_str(p: &Path) -> String {
    p.to_string_lossy().to_string()
}

fn abs_path(p: &Path) -> PathBuf {
    let joined = if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().unwrap_or_default().join(p) };
    // node `resolve` normalizes `.` and `..` lexically.
    let mut out = PathBuf::new();
    for c in joined.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `exists()` in the original: true only when the path is readable as a directory.
fn dir_exists(p: &Path) -> bool {
    fs::read_dir(p).is_ok()
}

/// `pathExists()`: lstat succeeds (dangling symlinks count).
fn path_exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn normalize_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn read_json_or_empty(p: &Path) -> Map<String, Value> {
    match fs::read_to_string(p).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()) {
        Some(Value::Object(m)) => m,
        _ => Map::new(),
    }
}

fn write_json_file(p: &Path, value: &Map<String, Value>) -> std::io::Result<()> {
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(value.clone())).map_err(std::io::Error::other)?;
    text.push('\n');
    fs::write(p, text)
}

fn string_array(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

fn normalize_mcp_server_map(v: Option<&Value>) -> Vec<(String, Value)> {
    match v {
        Some(Value::Object(m)) => m
            .iter()
            .filter(|(name, cfg)| !name.trim().is_empty() && cfg.is_object())
            .map(|(n, c)| (n.clone(), c.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

fn strip_yaml_scalar_quotes(value: &str) -> String {
    let t = value.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        return t[1..t.len() - 1].trim().to_string();
    }
    t.to_string()
}

fn read_loose_key(frontmatter: &str, key: &str) -> Option<String> {
    for line in frontmatter.split('\n') {
        if let Some(rest) = line.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(v) = rest.strip_prefix(':') {
                return Some(v.trim_start().to_string());
            }
        }
    }
    None
}

/// `readSkillMetadataFromMarkdown`: frontmatter name/version with loose regex-style fallbacks.
pub fn read_skill_metadata_from_markdown(content: &str, fallback_name: &str) -> (String, Option<String>) {
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let Some(rest) = normalized.strip_prefix("---\n") else {
        return (fallback_name.to_string(), None);
    };
    let end = match rest.find("\n---\n") {
        Some(i) => Some(i),
        None => rest.strip_suffix("\n---").map(|s| s.len()),
    };
    let Some(end) = end else {
        return (fallback_name.to_string(), None);
    };
    let fm = &rest[..end];
    let loose_name = || {
        let n = strip_yaml_scalar_quotes(&read_loose_key(fm, "name").unwrap_or_else(|| fallback_name.to_string()));
        if n.is_empty() { fallback_name.to_string() } else { n }
    };
    let loose_version = || {
        let v = strip_yaml_scalar_quotes(&read_loose_key(fm, "version").unwrap_or_default());
        if v.is_empty() { None } else { Some(v) }
    };
    (loose_name(), loose_version())
}

fn read_skill_metadata(skill_path: &Path) -> (String, Option<String>) {
    let fallback = skill_path.parent().and_then(|p| p.file_name()).map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    match fs::read_to_string(skill_path) {
        Ok(c) => read_skill_metadata_from_markdown(&c, &fallback),
        Err(_) => (fallback, None),
    }
}

fn collect_skill_markdown_paths(root: &Path) -> Vec<PathBuf> {
    let set: HashSet<PathBuf> = walk_skill_markdown_paths(root).into_iter().collect();
    let mut v: Vec<PathBuf> = set.into_iter().collect();
    v.sort_by(|a, b| locale_cmp(&path_str(a), &path_str(b)));
    v
}

fn collect_command_markdown_paths(root: &Path) -> Vec<PathBuf> {
    let mut found: HashSet<PathBuf> = HashSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let full = dir.join(&name);
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                stack.push(full);
            } else if ft.is_file() && name.to_lowercase().ends_with(".md") {
                found.insert(full);
            }
        }
    }
    let mut v: Vec<PathBuf> = found.into_iter().collect();
    v.sort_by(|a, b| locale_cmp(&path_str(a), &path_str(b)));
    v
}

fn find_plugin_manifest_path(plugin: &Path) -> Option<PathBuf> {
    for m in PLUGIN_MANIFESTS.iter() {
        let p = plugin.join(m[0]).join(m[1]);
        if path_exists(&p) {
            return Some(p);
        }
    }
    None
}

fn collect_plugin_paths(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else { return Vec::new() };
    let mut found = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(ft) = entry.file_type() else { continue };
        if !ft.is_dir() && !ft.is_symlink() {
            continue;
        }
        if name.starts_with('.') {
            continue;
        }
        let p = root.join(&name);
        if find_plugin_manifest_path(&p).is_some() {
            found.push(p);
        }
    }
    found.sort_by(|a, b| locale_cmp(&path_str(a), &path_str(b)));
    found
}

fn command_name_from_path(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).map(path_str).unwrap_or_else(|_| path_str(file));
    let rel = if rel.to_lowercase().ends_with(".md") { rel[..rel.len() - 3].to_string() } else { rel };
    let parts: Vec<&str> = rel.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    format!("/{}", parts.join("/"))
}

/// (name, description, argumentHint)
fn read_command_metadata(file: &Path, root: &Path) -> (String, Option<String>, Option<String>) {
    let name = command_name_from_path(root, file);
    match fs::read_to_string(file) {
        Ok(content) => match parse_command_file(&content, &path_str(file)) {
            Some(p) => (name, p.description.filter(|d| !d.is_empty()), p.argument_hint.filter(|d| !d.is_empty())),
            None => (name, None, None),
        },
        Err(_) => (name, None, None),
    }
}

/// (id, name, version)
fn read_plugin_metadata(plugin: &Path) -> Option<(String, String, Option<String>)> {
    let manifest = find_plugin_manifest_path(plugin)?;
    let parsed: Value = serde_json::from_str(&fs::read_to_string(manifest).ok()?).ok()?;
    let obj = parsed.as_object()?;
    let name = obj.get("name").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).unwrap_or_default();
    if name.is_empty() {
        return None;
    }
    let version = obj.get("version").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Some((format!("{name}@{INLINE_PLUGIN_MARKETPLACE}"), name, version))
}

// ---------- MCP readers ----------

fn strip_external_mcp_timeout_fields(config: &Value) -> Value {
    let mut m = config.as_object().cloned().unwrap_or_default();
    m.remove("timeout");
    m.remove("startup_timeout_sec");
    Value::Object(m)
}

fn read_zcode_mcp_servers(parsed: &Map<String, Value>) -> Vec<(String, Value)> {
    match parsed.get("mcp") {
        Some(Value::Object(m)) => normalize_mcp_server_map(m.get("servers")),
        _ => Vec::new(),
    }
}

fn normalize_open_code_mcp_config(config: &Value) -> Value {
    let Some(obj) = config.as_object() else { return config.clone() };
    let raw_command = obj.get("command");
    if let Some(Value::Array(items)) = raw_command {
        let strs: Vec<String> = items.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        if let Some((first, args)) = strs.split_first() {
            if !first.is_empty() {
                let ty = obj.get("type").cloned();
                let mut rest: Map<String, Value> = obj.clone();
                rest.remove("command");
                rest.remove("type");
                rest.insert("command".into(), json!(first));
                rest.insert("args".into(), json!(args));
                match ty.as_ref().and_then(|t| t.as_str()) {
                    Some("local") => {
                        rest.insert("type".into(), json!("stdio"));
                    }
                    Some("remote") => {
                        rest.insert("type".into(), json!("http"));
                    }
                    _ => {}
                }
                return Value::Object(rest);
            }
        }
    }
    if obj.get("type").and_then(|t| t.as_str()) == Some("local") {
        if let Some(Value::String(cmd)) = raw_command {
            if !cmd.trim().is_empty() {
                let mut m = obj.clone();
                m.insert("type".into(), json!("stdio"));
                m.insert("command".into(), json!(cmd.trim()));
                return Value::Object(m);
            }
        }
    }
    config.clone()
}

fn read_mcp_servers_from_source_file(path: &Path, format: McpFormat) -> Vec<(String, Value)> {
    let Ok(raw) = fs::read_to_string(path) else { return Vec::new() };
    if format == McpFormat::CodexToml {
        return match parse_toml(&raw) {
            Some(Value::Object(m)) => normalize_mcp_server_map(m.get("mcp_servers").or_else(|| m.get("mcpServers"))),
            _ => Vec::new(),
        };
    }
    let Ok(Value::Object(parsed)) = serde_json::from_str::<Value>(&raw) else { return Vec::new() };
    if format == McpFormat::McpJson {
        normalize_mcp_server_map(parsed.get("mcp"))
            .into_iter()
            .map(|(n, c)| (n, normalize_open_code_mcp_config(&c)))
            .collect()
    } else {
        normalize_mcp_server_map(parsed.get("mcpServers"))
    }
}

// ---------- minimal TOML (subset used by codex config.toml) ----------

/// Parses tables, dotted headers, strings (basic/literal), ints, floats, bools, arrays and inline
/// tables. Multi-line strings and datetimes are not supported (parse failure => None, which the
/// reader treats as "no servers", matching the original's catch-all).
pub fn parse_toml(src: &str) -> Option<Value> {
    let mut root = Map::new();
    let mut current: Vec<String> = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        skip_ws_nl(&chars, &mut i);
        if i >= chars.len() {
            break;
        }
        if chars[i] == '#' {
            skip_line(&chars, &mut i);
            continue;
        }
        if chars[i] == '[' {
            let array_table = chars.get(i + 1) == Some(&'[');
            i += if array_table { 2 } else { 1 };
            let path = parse_key_path(&chars, &mut i, ']')?;
            if chars.get(i) != Some(&']') {
                return None;
            }
            i += 1;
            if array_table {
                if chars.get(i) != Some(&']') {
                    return None;
                }
                i += 1;
                let (last, parents) = path.split_last()?;
                let parent = descend(&mut root, parents)?;
                let arr = parent.entry(last.clone()).or_insert_with(|| Value::Array(vec![]));
                match arr {
                    Value::Array(a) => a.push(Value::Object(Map::new())),
                    _ => return None,
                }
                // Array tables are addressed by their parent path; nested assignments are rare here.
                current = path;
            } else {
                descend(&mut root, &path)?;
                current = path;
            }
            skip_line_rest(&chars, &mut i)?;
            continue;
        }
        let key_path = parse_key_path(&chars, &mut i, '=')?;
        skip_inline_ws(&chars, &mut i);
        if chars.get(i) != Some(&'=') {
            return None;
        }
        i += 1;
        skip_inline_ws(&chars, &mut i);
        let value = parse_toml_value(&chars, &mut i)?;
        let table = descend_current(&mut root, &current)?;
        let (last, parents) = key_path.split_last()?;
        let target = descend(table, parents)?;
        target.insert(last.clone(), value);
        skip_line_rest(&chars, &mut i)?;
    }
    Some(Value::Object(root))
}

fn descend<'a>(table: &'a mut Map<String, Value>, path: &[String]) -> Option<&'a mut Map<String, Value>> {
    let mut cur = table;
    for part in path {
        let entry = cur.entry(part.clone()).or_insert_with(|| Value::Object(Map::new()));
        cur = match entry {
            Value::Object(m) => m,
            Value::Array(a) => match a.last_mut() {
                Some(Value::Object(m)) => m,
                _ => return None,
            },
            _ => return None,
        };
    }
    Some(cur)
}

fn descend_current<'a>(root: &'a mut Map<String, Value>, current: &[String]) -> Option<&'a mut Map<String, Value>> {
    descend(root, current)
}

fn skip_inline_ws(c: &[char], i: &mut usize) {
    while *i < c.len() && (c[*i] == ' ' || c[*i] == '\t') {
        *i += 1;
    }
}
fn skip_ws_nl(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i].is_whitespace() {
        *i += 1;
    }
}
fn skip_line(c: &[char], i: &mut usize) {
    while *i < c.len() && c[*i] != '\n' {
        *i += 1;
    }
}
fn skip_line_rest(c: &[char], i: &mut usize) -> Option<()> {
    skip_inline_ws(c, i);
    if *i < c.len() && c[*i] == '#' {
        skip_line(c, i);
    }
    if *i < c.len() && c[*i] == '\r' {
        *i += 1;
    }
    if *i < c.len() && c[*i] != '\n' {
        return None;
    }
    Some(())
}

fn parse_key_path(c: &[char], i: &mut usize, stop: char) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    loop {
        skip_inline_ws(c, i);
        let part = match c.get(*i)? {
            '"' => parse_basic_string(c, i)?,
            '\'' => parse_literal_string(c, i)?,
            _ => {
                let start = *i;
                while *i < c.len() && (c[*i].is_alphanumeric() || c[*i] == '_' || c[*i] == '-') {
                    *i += 1;
                }
                if start == *i {
                    return None;
                }
                c[start..*i].iter().collect()
            }
        };
        parts.push(part);
        skip_inline_ws(c, i);
        match c.get(*i) {
            Some('.') => {
                *i += 1;
            }
            Some(&ch) if ch == stop => return Some(parts),
            _ => return None,
        }
    }
}

fn parse_basic_string(c: &[char], i: &mut usize) -> Option<String> {
    if c.get(*i + 1) == Some(&'"') && c.get(*i + 2) == Some(&'"') {
        return None; // multi-line strings unsupported
    }
    *i += 1;
    let mut out = String::new();
    loop {
        let ch = *c.get(*i)?;
        *i += 1;
        match ch {
            '"' => return Some(out),
            '\n' => return None,
            '\\' => {
                let e = *c.get(*i)?;
                *i += 1;
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    'u' | 'U' => {
                        let n = if e == 'u' { 4 } else { 8 };
                        let hex: String = c.get(*i..*i + n)?.iter().collect();
                        *i += n;
                        out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                    }
                    _ => return None,
                }
            }
            other => out.push(other),
        }
    }
}

fn parse_literal_string(c: &[char], i: &mut usize) -> Option<String> {
    if c.get(*i + 1) == Some(&'\'') && c.get(*i + 2) == Some(&'\'') {
        return None;
    }
    *i += 1;
    let start = *i;
    while *i < c.len() && c[*i] != '\'' {
        if c[*i] == '\n' {
            return None;
        }
        *i += 1;
    }
    if *i >= c.len() {
        return None;
    }
    let s: String = c[start..*i].iter().collect();
    *i += 1;
    Some(s)
}

fn skip_ws_comments(c: &[char], i: &mut usize) {
    loop {
        skip_ws_nl(c, i);
        if *i < c.len() && c[*i] == '#' {
            skip_line(c, i);
        } else {
            break;
        }
    }
}

fn parse_toml_value(c: &[char], i: &mut usize) -> Option<Value> {
    match *c.get(*i)? {
        '"' => parse_basic_string(c, i).map(Value::String),
        '\'' => parse_literal_string(c, i).map(Value::String),
        '[' => {
            *i += 1;
            let mut items = Vec::new();
            loop {
                skip_ws_comments(c, i);
                if c.get(*i)? == &']' {
                    *i += 1;
                    return Some(Value::Array(items));
                }
                items.push(parse_toml_value(c, i)?);
                skip_ws_comments(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    ']' => {}
                    _ => return None,
                }
            }
        }
        '{' => {
            *i += 1;
            let mut table = Map::new();
            loop {
                skip_inline_ws(c, i);
                if c.get(*i)? == &'}' {
                    *i += 1;
                    return Some(Value::Object(table));
                }
                let path = parse_key_path(c, i, '=')?;
                *i += 1; // '='
                skip_inline_ws(c, i);
                let v = parse_toml_value(c, i)?;
                let (last, parents) = path.split_last()?;
                descend(&mut table, parents)?.insert(last.clone(), v);
                skip_inline_ws(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    '}' => {}
                    _ => return None,
                }
            }
        }
        _ => {
            let start = *i;
            while *i < c.len() && !matches!(c[*i], ',' | ']' | '}' | '\n' | '#' | ' ' | '\t' | '\r') {
                *i += 1;
            }
            let tok: String = c[start..*i].iter().collect();
            match tok.as_str() {
                "true" => Some(Value::Bool(true)),
                "false" => Some(Value::Bool(false)),
                _ => {
                    let clean = tok.replace('_', "");
                    if let Ok(n) = clean.parse::<i64>() {
                        Some(json!(n))
                    } else if let Ok(f) = clean.parse::<f64>() {
                        serde_json::Number::from_f64(f).map(Value::Number)
                    } else {
                        None
                    }
                }
            }
        }
    }
}

// ---------- candidates ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Skills,
    Commands,
    Plugins,
    McpServers,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Skills => "skills",
            Category::Commands => "commands",
            Category::Plugins => "plugins",
            Category::McpServers => "mcpServers",
        }
    }
    fn result_key(self) -> &'static str {
        match self {
            Category::Skills => "skillResults",
            Category::Commands => "commandResults",
            Category::Plugins => "pluginResults",
            Category::McpServers => "mcpServerResults",
        }
    }
    fn summary_key(self) -> &'static str {
        match self {
            Category::Skills => "skills",
            Category::Commands => "commands",
            Category::Plugins => "plugins",
            Category::McpServers => "mcpServers",
        }
    }
}

#[derive(Clone, Debug)]
struct Candidate {
    agent: &'static str,
    name: String,
    name_key: String,
    id: String,
    version: Option<String>,
    description: Option<String>,
    argument_hint: Option<String>,
    config: Value,
    /// "global" | "project"
    source_scope: &'static str,
    source_root_path: String,
    source_path: String,
    source_relative_path: String,
    target_root: PathBuf,
    target_path: PathBuf,
}

#[derive(Default)]
struct SkipCache {
    name_keys_by_root: HashMap<String, HashSet<String>>,
    plugin_ids_by_config: HashMap<String, HashSet<String>>,
    mcp_keys_by_scope: HashMap<String, HashSet<String>>,
}

pub struct SettingsSyncService {
    home_dir: PathBuf,
    store: Box<dyn SettingsSyncFlagStore>,
}

fn scope_label(user: bool) -> &'static str {
    if user { "global" } else { "project" }
}

impl SettingsSyncService {
    pub fn new(home_dir: PathBuf, store: Box<dyn SettingsSyncFlagStore>) -> Self {
        Self { home_dir, store }
    }

    // ----- roots / targets -----

    fn target_root_for_scope(&self, cat: Category, scope: &str, workspace: Option<&Path>) -> Option<PathBuf> {
        let leaf = match cat {
            Category::Skills => "skills",
            Category::Commands => "commands",
            Category::Plugins => "plugins",
            Category::McpServers => return None,
        };
        if scope == "global" {
            Some(self.home_dir.join(".zcode").join(leaf))
        } else {
            workspace.map(|w| w.join(".zcode").join(leaf))
        }
    }

    fn config_path_for_scope(&self, scope: &str, workspace: Option<&Path>) -> Option<PathBuf> {
        if scope == "global" {
            Some(self.home_dir.join(".zcode").join("cli").join("config.json"))
        } else {
            workspace.map(|w| w.join(".zcode").join("config.json"))
        }
    }

    fn claude_agents_source(&self) -> PathBuf {
        self.home_dir.join(".claude").join("CLAUDE.md")
    }

    fn zcode_agents_target(&self) -> PathBuf {
        self.home_dir.join(".zcode").join("AGENTS.md")
    }

    /// (agent, root path, user?) in original order: all user roots, then workspace roots.
    fn external_roots(&self, cat: Category, workspace: Option<&Path>) -> Vec<(&'static str, PathBuf, bool)> {
        let leaf = cat.summary_key();
        let sources = path_sources(leaf);
        let mut roots: Vec<(&'static str, PathBuf, bool)> = sources
            .iter()
            .map(|s| (s.agent, join_parts(&self.home_dir, &leaf_path(s.global, leaf)), true))
            .collect();
        if let Some(w) = workspace {
            roots.extend(sources.iter().map(|s| (s.agent, join_parts(w, &leaf_path(s.project, leaf)), false)));
        }
        roots
    }

    fn external_mcp_roots(&self, workspace: Option<&Path>) -> Vec<(&'static str, PathBuf, bool, McpFormat)> {
        let mut roots = Vec::new();
        for s in MCP_SOURCES {
            for f in s.global_files {
                let parts: Vec<String> = f.iter().map(|p| p.to_string()).collect();
                roots.push((s.agent, join_parts(&self.home_dir, &parts), true, s.format));
            }
        }
        if let Some(w) = workspace {
            for s in MCP_SOURCES {
                for f in s.project_files {
                    let parts: Vec<String> = f.iter().map(|p| p.to_string()).collect();
                    roots.push((s.agent, join_parts(w, &parts), false, s.format));
                }
            }
        }
        roots
    }

    // ----- candidate collection -----

    fn collect_candidates(&self, cat: Category, workspace: Option<&Path>) -> Vec<Candidate> {
        let mut out = Vec::new();
        let blank = |agent: &'static str| Candidate {
            agent,
            name: String::new(),
            name_key: String::new(),
            id: String::new(),
            version: None,
            description: None,
            argument_hint: None,
            config: Value::Null,
            source_scope: "global",
            source_root_path: String::new(),
            source_path: String::new(),
            source_relative_path: String::new(),
            target_root: PathBuf::new(),
            target_path: PathBuf::new(),
        };
        if cat == Category::McpServers {
            let mut seen: HashSet<String> = HashSet::new();
            for (agent, root_path, user, format) in self.external_mcp_roots(workspace) {
                if !path_exists(&root_path) {
                    continue;
                }
                for (name, config) in read_mcp_servers_from_source_file(&root_path, format) {
                    let source_path = format!("{}#{}", path_str(&root_path), name);
                    if !seen.insert(format!("{agent}:{source_path}")) {
                        continue;
                    }
                    let mut c = blank(agent);
                    c.name_key = normalize_key(&name);
                    c.name = name;
                    c.config = strip_external_mcp_timeout_fields(&config);
                    c.source_scope = scope_label(user);
                    c.source_root_path = path_str(&root_path);
                    c.source_path = source_path;
                    out.push(c);
                }
            }
            return out;
        }
        let mut seen: HashSet<String> = HashSet::new();
        for (agent, root_path, user) in self.external_roots(cat, workspace) {
            if !dir_exists(&root_path) {
                continue;
            }
            let scope = scope_label(user);
            let Some(target_root) = self.target_root_for_scope(cat, if user { "global" } else { "project" }, workspace) else {
                continue;
            };
            let paths = match cat {
                Category::Skills => collect_skill_markdown_paths(&root_path),
                Category::Commands => collect_command_markdown_paths(&root_path),
                _ => collect_plugin_paths(&root_path),
            };
            for p in paths {
                let ps = path_str(&p);
                if !seen.insert(ps.clone()) {
                    continue;
                }
                let mut c = blank(agent);
                c.source_scope = scope;
                c.source_root_path = path_str(&root_path);
                c.target_root = target_root.clone();
                match cat {
                    Category::Skills => {
                        let source_dir = p.parent().unwrap_or(&p).to_path_buf();
                        let (name, version) = read_skill_metadata(&p);
                        c.name_key = normalize_key(&name);
                        c.name = name;
                        c.version = version;
                        c.source_path = path_str(&source_dir);
                        c.target_path = target_root.join(source_dir.file_name().unwrap_or_default());
                    }
                    Category::Commands => {
                        let (name, description, hint) = read_command_metadata(&p, &root_path);
                        let rel = p.strip_prefix(&root_path).map(path_str).unwrap_or_default();
                        c.name_key = normalize_key(&name);
                        c.name = name;
                        c.description = description;
                        c.argument_hint = hint;
                        c.source_path = ps;
                        c.target_path = target_root.join(&rel);
                        c.source_relative_path = rel;
                    }
                    _ => {
                        let Some((id, name, version)) = read_plugin_metadata(&p) else { continue };
                        c.id = id;
                        c.name = name;
                        c.version = version;
                        c.source_path = ps;
                        c.target_path = target_root.join(p.file_name().unwrap_or_default());
                    }
                }
                out.push(c);
            }
        }
        out
    }

    // ----- skip reasons -----

    fn existing_name_keys(cat: Category, root: &Path) -> HashSet<String> {
        let mut keys = HashSet::new();
        if !dir_exists(root) {
            return keys;
        }
        match cat {
            Category::Skills => {
                for p in collect_skill_markdown_paths(root) {
                    keys.insert(normalize_key(&read_skill_metadata(&p).0));
                }
            }
            _ => {
                for p in collect_command_markdown_paths(root) {
                    keys.insert(normalize_key(&command_name_from_path(root, &p)));
                }
            }
        }
        keys
    }

    fn collect_configured_plugin_ids(config_path: &Path) -> HashSet<String> {
        let parsed = read_json_or_empty(config_path);
        let mut ids = HashSet::new();
        if let Some(Value::Object(plugins)) = parsed.get("plugins") {
            for dir in string_array(plugins.get("dirs")) {
                if let Some((id, _, _)) = read_plugin_metadata(&abs_path(Path::new(&dir))) {
                    ids.insert(id.to_lowercase());
                }
            }
        }
        ids
    }

    fn skip_reason(
        &self,
        cat: Category,
        c: &Candidate,
        cache: &mut SkipCache,
        workspace: Option<&Path>,
        target_scope: &str,
    ) -> Option<&'static str> {
        match cat {
            Category::Skills | Category::Commands => {
                let exists = if cat == Category::Skills { dir_exists(&c.target_path) } else { path_exists(&c.target_path) };
                if exists {
                    return Some("targetExists");
                }
                let key = path_str(&c.target_root);
                let keys = cache.name_keys_by_root.entry(key).or_insert_with(|| Self::existing_name_keys(cat, &c.target_root));
                if keys.contains(&c.name_key) { Some("sameNameExists") } else { None }
            }
            Category::Plugins => {
                if path_exists(&c.target_path) {
                    return Some("targetExists");
                }
                let Some(config_path) = self.config_path_for_scope(target_scope, workspace) else {
                    return Some("targetExists");
                };
                let ids = cache
                    .plugin_ids_by_config
                    .entry(path_str(&config_path))
                    .or_insert_with(|| Self::collect_configured_plugin_ids(&config_path));
                if ids.contains(&c.id.to_lowercase()) { Some("sameNameExists") } else { None }
            }
            Category::McpServers => {
                let keys = cache.mcp_keys_by_scope.entry(target_scope.to_string()).or_insert_with(|| {
                    let mut set = HashSet::new();
                    if let Some(cp) = self.config_path_for_scope(target_scope, workspace) {
                        for (name, _) in read_zcode_mcp_servers(&read_json_or_empty(&cp)) {
                            set.insert(normalize_key(&name));
                        }
                    }
                    set
                });
                if keys.contains(&c.name_key) { Some("sameNameExists") } else { None }
            }
        }
    }

    // ----- discovery -----

    fn build_source_root_summaries(&self, cat: Category, candidates: &[&Candidate], workspace: Option<&Path>) -> Vec<Value> {
        let mut cache = SkipCache::default();
        let mut order: Vec<String> = Vec::new();
        let mut grouped: HashMap<String, Vec<&Candidate>> = HashMap::new();
        for c in candidates {
            let key = format!("{}:{}", c.source_scope, c.source_root_path);
            if !grouped.contains_key(&key) {
                order.push(key.clone());
            }
            grouped.entry(key).or_default().push(c);
        }
        let mut summaries: Vec<(String, String, Value)> = Vec::new();
        for key in order {
            let group = &grouped[&key];
            let first = group[0];
            let mut importable_count = 0usize;
            let mut items: Vec<(String, Value)> = Vec::new();
            for c in group {
                let skip = self.skip_reason(cat, c, &mut cache, workspace, c.source_scope);
                if skip.is_none() {
                    importable_count += 1;
                }
                let mut m = Map::new();
                m.insert("name".into(), json!(c.name));
                m.insert("path".into(), json!(c.source_path));
                m.insert("importable".into(), json!(skip.is_none()));
                if let Some(s) = skip {
                    m.insert("skipReason".into(), json!(s));
                }
                match cat {
                    Category::Skills | Category::Plugins => {
                        if let Some(v) = &c.version {
                            m.insert("version".into(), json!(v));
                        }
                    }
                    Category::Commands => {
                        if let Some(d) = &c.description {
                            m.insert("description".into(), json!(d));
                        }
                        if let Some(h) = &c.argument_hint {
                            m.insert("argumentHint".into(), json!(h));
                        }
                    }
                    Category::McpServers => {}
                }
                items.push((c.name.clone(), Value::Object(m)));
            }
            items.sort_by(|a, b| locale_cmp(&a.0, &b.0));
            let mut summary = Map::new();
            summary.insert("scope".into(), json!(first.source_scope));
            summary.insert("path".into(), json!(first.source_root_path));
            summary.insert("discoveredCount".into(), json!(group.len()));
            summary.insert("importableCount".into(), json!(importable_count));
            summary.insert("skippedCount".into(), json!(group.len() - importable_count));
            summary.insert(cat.summary_key().into(), Value::Array(items.into_iter().map(|(_, v)| v).collect()));
            summaries.push((first.source_scope.to_string(), first.source_root_path.clone(), Value::Object(summary)));
        }
        summaries.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| locale_cmp(&a.1, &b.1)));
        summaries.into_iter().map(|s| s.2).collect()
    }

    fn build_discovery(&self, cat: Category, workspace: Option<&Path>) -> Value {
        let candidates = self.collect_candidates(cat, workspace);
        let agents_order: Vec<&'static str> = if cat == Category::McpServers {
            MCP_SOURCES.iter().map(|s| s.agent).collect()
        } else {
            path_sources(cat.summary_key()).iter().map(|s| s.agent).collect()
        };
        let mut agents = Vec::new();
        for agent in agents_order {
            let agent_candidates: Vec<&Candidate> = candidates.iter().filter(|c| c.agent == agent).collect();
            let discovered = agent_candidates.len();
            if discovered == 0 {
                continue;
            }
            let mut source_paths: Vec<String> = agent_candidates.iter().map(|c| c.source_root_path.clone()).collect::<HashSet<_>>().into_iter().collect();
            source_paths.sort_by(|a, b| locale_cmp(a, b));
            let source_roots = self.build_source_root_summaries(cat, &agent_candidates, workspace);
            let mut cache = SkipCache::default();
            let importable = agent_candidates
                .iter()
                .filter(|c| self.skip_reason(cat, c, &mut cache, workspace, c.source_scope).is_none())
                .count();
            agents.push(json!({
                "agent": agent,
                "discovered": true,
                "categories": [{
                    "category": cat.as_str(),
                    "discoveredCount": discovered,
                    "importableCount": importable,
                    "skippedCount": discovered - importable,
                    "sourcePaths": source_paths,
                    "sourceRoots": source_roots,
                    "selectedByDefault": cat == Category::Skills && importable > 0,
                }],
            }));
        }
        json!({ "agents": agents })
    }

    /// `detect`: only a manualImport request for exactly one scanned category produces results.
    pub fn detect(&self, workspace: Option<&Path>, categories: &[String], intent: Option<&str>) -> Value {
        if intent == Some("manualImport") {
            for cat in [Category::Skills, Category::Commands, Category::Plugins, Category::McpServers] {
                if categories.iter().any(|c| c == cat.as_str()) {
                    return self.build_discovery(cat, workspace);
                }
            }
        }
        json!({ "agents": [] })
    }

    // ----- import -----

    fn import_for_agent(
        &self,
        cat: Category,
        workspace: Option<&Path>,
        agent: &str,
        source_scope: Option<&str>,
        target_scope: Option<&str>,
        import_mode: &str,
        paths: Option<&[String]>,
    ) -> Value {
        let selected: Option<HashSet<&String>> = paths.map(|p| p.iter().collect());
        let candidates: Vec<Candidate> = self
            .collect_candidates(cat, workspace)
            .into_iter()
            .filter(|c| c.agent == agent && source_scope.map_or(true, |s| s == c.source_scope) && selected.as_ref().map_or(true, |s| s.contains(&c.source_path)))
            .collect();
        let (mut imported, mut skipped, mut failed) = (0usize, 0usize, 0usize);
        let mut results: Vec<Value> = Vec::new();
        let mut cache = SkipCache::default();
        let entry = |c: &Candidate, status: &str, reason: Option<&str>| {
            let mut m = Map::new();
            m.insert("name".into(), json!(c.name));
            m.insert("path".into(), json!(c.source_path));
            m.insert("sourceScope".into(), json!(c.source_scope));
            m.insert("status".into(), json!(status));
            if let Some(r) = reason {
                m.insert("skipReason".into(), json!(r));
            }
            if matches!(cat, Category::Skills | Category::Plugins) {
                if let Some(v) = &c.version {
                    m.insert("version".into(), json!(v));
                }
            }
            Value::Object(m)
        };
        for candidate in candidates {
            let tscope = target_scope.unwrap_or(candidate.source_scope);
            let mut tc = candidate.clone();
            let missing_reason = if cat == Category::McpServers { "sameNameExists" } else { "targetExists" };
            let config_path = self.config_path_for_scope(tscope, workspace);
            if cat == Category::McpServers {
                if config_path.is_none() {
                    skipped += 1;
                    results.push(entry(&candidate, "skipped", Some(missing_reason)));
                    continue;
                }
            } else {
                let target_root = if target_scope.is_some() || cat == Category::Plugins {
                    self.target_root_for_scope(cat, tscope, workspace)
                } else {
                    Some(candidate.target_root.clone())
                };
                let Some(target_root) = target_root else {
                    skipped += 1;
                    results.push(entry(&candidate, "skipped", Some(missing_reason)));
                    continue;
                };
                if cat == Category::Plugins && config_path.is_none() {
                    skipped += 1;
                    results.push(entry(&candidate, "skipped", Some(missing_reason)));
                    continue;
                }
                tc.target_path = match cat {
                    Category::Commands => target_root.join(&candidate.source_relative_path),
                    _ => target_root.join(Path::new(&candidate.source_path).file_name().unwrap_or_default()),
                };
                tc.target_root = target_root;
            }
            if let Some(reason) = self.skip_reason(cat, &tc, &mut cache, workspace, tscope) {
                skipped += 1;
                results.push(entry(&candidate, "skipped", Some(reason)));
                continue;
            }
            let outcome: std::io::Result<()> = (|| {
                match cat {
                    Category::McpServers => {
                        add_mcp_server_to_zcode_config(config_path.as_ref().unwrap(), &candidate.name, &candidate.config)
                    }
                    Category::Skills => {
                        if let Some(parent) = tc.target_path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        import_directory(Path::new(&candidate.source_path), &tc.target_path, import_mode)
                    }
                    Category::Commands => {
                        if let Some(parent) = tc.target_path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        import_command_file(Path::new(&candidate.source_path), &tc.target_path, import_mode)
                    }
                    Category::Plugins => {
                        if let Some(parent) = tc.target_path.parent() {
                            fs::create_dir_all(parent)?;
                        }
                        import_directory(Path::new(&candidate.source_path), &tc.target_path, import_mode)?;
                        add_plugin_dir_to_config(config_path.as_ref().unwrap(), &tc.target_path)
                    }
                }
            })();
            match outcome {
                Ok(()) => {
                    imported += 1;
                    match cat {
                        Category::Skills | Category::Commands => {
                            if let Some(keys) = cache.name_keys_by_root.get_mut(&path_str(&tc.target_root)) {
                                keys.insert(candidate.name_key.clone());
                            }
                        }
                        Category::Plugins => {
                            if let Some(ids) = cache.plugin_ids_by_config.get_mut(&path_str(config_path.as_ref().unwrap())) {
                                ids.insert(candidate.id.to_lowercase());
                            }
                        }
                        Category::McpServers => {
                            if let Some(keys) = cache.mcp_keys_by_scope.get_mut(tscope) {
                                keys.insert(candidate.name_key.clone());
                            }
                        }
                    }
                    results.push(entry(&candidate, "imported", None));
                }
                Err(_) => {
                    failed += 1;
                    results.push(entry(&candidate, "failed", None));
                }
            }
        }
        let mut m = Map::new();
        m.insert("agent".into(), json!(agent));
        m.insert("category".into(), json!(cat.as_str()));
        m.insert("status".into(), json!(if failed > 0 { "failed" } else if imported > 0 { "success" } else { "skipped" }));
        m.insert("importedCount".into(), json!(imported));
        m.insert("skippedCount".into(), json!(skipped));
        m.insert("failedCount".into(), json!(failed));
        m.insert(cat.result_key().into(), Value::Array(results));
        Value::Object(m)
    }

    /// `importSelected`: selections is the JSON array of SettingsSyncSelection.
    pub fn import_selected(&self, workspace: Option<&Path>, selections: &[Value]) -> Value {
        let mut task_results: Vec<Value> = Vec::new();
        for sel in selections {
            let agent = sel.get("agent").and_then(|v| v.as_str()).unwrap_or("");
            let category = sel.get("category").and_then(|v| v.as_str()).unwrap_or("");
            let source_scope = sel.get("sourceScope").and_then(|v| v.as_str());
            let target_scope = sel.get("targetScope").and_then(|v| v.as_str());
            let mode = sel.get("importMode").and_then(|v| v.as_str()).unwrap_or("symlink");
            let list = |key: &str| -> Option<Vec<String>> {
                sel.get(key).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            };
            let (cat, key) = match category {
                "skills" => (Some(Category::Skills), "skillPaths"),
                "commands" => (Some(Category::Commands), "commandPaths"),
                "plugins" => (Some(Category::Plugins), "pluginPaths"),
                "mcpServers" => (Some(Category::McpServers), "mcpServerPaths"),
                _ => (None, ""),
            };
            match cat {
                Some(cat) => {
                    let paths = list(key);
                    task_results.push(self.import_for_agent(cat, workspace, agent, source_scope, target_scope, mode, paths.as_deref()));
                }
                None => task_results.push(json!({
                    "agent": agent,
                    "category": category,
                    "status": "skipped",
                    "importedCount": 0,
                    "skippedCount": 1,
                    "failedCount": 0,
                })),
            }
        }
        let sum = |k: &str| task_results.iter().map(|r| r.get(k).and_then(|v| v.as_u64()).unwrap_or(0)).sum::<u64>();
        json!({
            "successCount": sum("importedCount"),
            "skippedCount": sum("skippedCount"),
            "failedCount": sum("failedCount"),
            "taskResults": task_results,
        })
    }

    // ----- CLAUDE.md migration -----

    pub fn get_claude_agents_file_migration_status(&self) -> Value {
        let source = self.claude_agents_source();
        let target = self.zcode_agents_target();
        let source_exists = path_exists(&source);
        let mut m = Map::new();
        m.insert("sourcePath".into(), json!(path_str(&source)));
        m.insert("targetPath".into(), json!(path_str(&target)));
        m.insert("sourceExists".into(), json!(source_exists));
        m.insert("targetExists".into(), json!(path_exists(&target)));
        m.insert("supported".into(), json!(source_exists));
        if !source_exists {
            m.insert("unavailableReason".into(), json!("missingSource"));
        }
        Value::Object(m)
    }

    pub fn copy_claude_agents_file_to_zcode_agents_file(&self, overwrite: bool) -> std::io::Result<Value> {
        let source = self.claude_agents_source();
        let target = self.zcode_agents_target();
        let skipped = |reason: &str| {
            json!({
                "sourcePath": path_str(&source),
                "targetPath": path_str(&target),
                "status": "skipped",
                "overwritten": false,
                "skippedReason": reason,
            })
        };
        if !path_exists(&source) {
            return Ok(skipped("missingSource"));
        }
        let target_exists = path_exists(&target);
        if target_exists && !overwrite {
            return Ok(skipped("targetExists"));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(&source, &target)?;
        Ok(json!({
            "sourcePath": path_str(&source),
            "targetPath": path_str(&target),
            "status": "copied",
            "overwritten": target_exists,
        }))
    }

    pub fn get_first_run_prompt_state(&self) -> Value {
        json!({ "handled": self.store.first_run_prompt_handled() })
    }

    pub fn mark_first_run_prompt_handled(&self) {
        self.store.mark_first_run_prompt_handled();
    }
}

// ---------- filesystem import primitives ----------

fn copy_dir_fresh(source: &Path, target: &Path) -> std::io::Result<()> {
    if path_exists(target) {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "target exists"));
    }
    fs::create_dir_all(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let to = target.join(entry.file_name());
        // Node `cp` defaults to verbatimSymlinks: false - symlinks are DEREFERENCED, so an
        // imported bundle cannot plant a link that later reads outside the imported tree.
        let ft = fs::metadata(entry.path())?.file_type();
        if ft.is_dir() {
            copy_dir_fresh(&entry.path(), &to)?;
        } else if ft.is_file() {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

fn symlink_dir(source: &Path, target: &Path) -> std::io::Result<()> {
    let src = abs_path(source);
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, target)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(src, target)
    }
}

fn import_directory(source: &Path, target: &Path, mode: &str) -> std::io::Result<()> {
    if mode == "symlink" {
        return symlink_dir(source, target);
    }
    copy_dir_fresh(source, target)
}

fn import_command_file(source: &Path, target: &Path, mode: &str) -> std::io::Result<()> {
    if mode == "symlink" {
        #[cfg(windows)]
        {
            if fs::hard_link(abs_path(source), target).is_ok() {
                return Ok(());
            }
        }
        #[cfg(unix)]
        {
            return std::os::unix::fs::symlink(abs_path(source), target);
        }
    }
    if path_exists(target) {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "target exists"));
    }
    fs::copy(source, target).map(|_| ())
}

fn add_mcp_server_to_zcode_config(path: &Path, name: &str, config: &Value) -> std::io::Result<()> {
    let mut parsed = read_json_or_empty(path);
    let mut mcp = match parsed.get("mcp") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let mut servers: Map<String, Value> = read_zcode_mcp_servers(&parsed).into_iter().collect();
    servers.insert(name.to_string(), config.clone());
    mcp.insert("servers".into(), Value::Object(servers));
    parsed.insert("mcp".into(), Value::Object(mcp));
    write_json_file(path, &parsed)
}

fn add_plugin_dir_to_config(path: &Path, plugin_path: &Path) -> std::io::Result<()> {
    let mut parsed = read_json_or_empty(path);
    let mut plugins = match parsed.get("plugins") {
        Some(Value::Object(m)) => m.clone(),
        _ => Map::new(),
    };
    let mut dirs = string_array(plugins.get("dirs"));
    let resolved = abs_path(plugin_path);
    if dirs.iter().any(|d| abs_path(Path::new(d)) == resolved) {
        return Ok(());
    }
    dirs.push(path_str(&resolved));
    plugins.insert("dirs".into(), json!(dirs));
    parsed.insert("plugins".into(), Value::Object(plugins));
    write_json_file(path, &parsed)
}

#[cfg(test)]
mod copy_deref_tests {
    use super::copy_dir_fresh;
    #[test]
    fn symlinks_are_dereferenced_like_node_cp() {
        let t = tempfile::tempdir().unwrap();
        let source = t.path().join("src");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("real.txt"), b"real").unwrap();
        std::os::unix::fs::symlink(source.join("real.txt"), source.join("link.txt")).unwrap();
        let target = t.path().join("dst");
        copy_dir_fresh(&source, &target).unwrap();
        assert!(!std::fs::symlink_metadata(target.join("link.txt")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read(target.join("link.txt")).unwrap(), b"real");
    }
}
