//! `settings-sync` channel: external agent source discovery + import for
//! skills/commands/plugins/MCP servers, CLAUDE.md → AGENTS.md migration,
//! first-run prompt state. Mirrors settingsSyncService.ts.
use crate::{commands, frontmatter, skills};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const INLINE_PLUGIN_MARKETPLACE: &str = "inline";

#[derive(Clone, Copy)]
struct AgentPaths {
    agent: &'static str,
    project: &'static [&'static str],
    global: &'static [&'static str],
}
const SKILL_SOURCES: &[AgentPaths] = &[
    AgentPaths { agent: "claudeCode", project: &[".claude", "skills"], global: &[".claude", "skills"] },
    AgentPaths { agent: "codexCli", project: &[".codex", "skills"], global: &[".codex", "skills"] },
    AgentPaths { agent: "openCode", project: &[".opencode", "skills"], global: &[".config", "opencode", "skills"] },
    AgentPaths { agent: "openClaw", project: &["skills"], global: &[".openclaw", "skills"] },
    AgentPaths { agent: "augment", project: &[".augment", "skills"], global: &[".augment", "skills"] },
    AgentPaths { agent: "continue", project: &[".continue", "skills"], global: &[".continue", "skills"] },
    AgentPaths { agent: "goose", project: &[".goose", "skills"], global: &[".config", "goose", "skills"] },
    AgentPaths { agent: "qwenCode", project: &[".qwen", "skills"], global: &[".qwen", "skills"] },
    AgentPaths { agent: "qode", project: &[".qoder", "skills"], global: &[".qoder", "skills"] },
    AgentPaths { agent: "qodeCn", project: &[".qoder", "skills"], global: &[".qoder-cn", "skills"] },
    AgentPaths { agent: "windsurf", project: &[".windsurf", "skills"], global: &[".codeium", "windsurf", "skills"] },
    AgentPaths { agent: "trae", project: &[".trae", "skills"], global: &[".trae", "skills"] },
    AgentPaths { agent: "traeCn", project: &[".trae", "skills"], global: &[".trae-cn", "skills"] },
    AgentPaths { agent: "kiroCli", project: &[".kiro", "skills"], global: &[".kiro", "skills"] },
    AgentPaths { agent: "roo", project: &[".roo", "skills"], global: &[".roo", "skills"] },
    AgentPaths { agent: "codeBuddy", project: &[".codebuddy", "skills"], global: &[".codebuddy", "skills"] },
];
const COMMAND_SOURCES: &[AgentPaths] = &[
    AgentPaths { agent: "claudeCode", project: &[".claude", "commands"], global: &[".claude", "commands"] },
    AgentPaths { agent: "codexCli", project: &[".codex", "commands"], global: &[".codex", "commands"] },
    AgentPaths { agent: "openCode", project: &[".opencode", "commands"], global: &[".config", "opencode", "commands"] },
    AgentPaths { agent: "openClaw", project: &["commands"], global: &[".openclaw", "commands"] },
    AgentPaths { agent: "augment", project: &[".augment", "commands"], global: &[".augment", "commands"] },
    AgentPaths { agent: "continue", project: &[".continue", "commands"], global: &[".continue", "commands"] },
    AgentPaths { agent: "goose", project: &[".goose", "commands"], global: &[".config", "goose", "commands"] },
    AgentPaths { agent: "qwenCode", project: &[".qwen", "commands"], global: &[".qwen", "commands"] },
    AgentPaths { agent: "qode", project: &[".qoder", "commands"], global: &[".qoder", "commands"] },
    AgentPaths { agent: "qodeCn", project: &[".qoder", "commands"], global: &[".qoder-cn", "commands"] },
    AgentPaths { agent: "windsurf", project: &[".windsurf", "commands"], global: &[".codeium", "windsurf", "commands"] },
    AgentPaths { agent: "trae", project: &[".trae", "commands"], global: &[".trae", "commands"] },
    AgentPaths { agent: "kiroCli", project: &[".kiro", "commands"], global: &[".kiro", "commands"] },
    AgentPaths { agent: "roo", project: &[".roo", "commands"], global: &[".roo", "commands"] },
    AgentPaths { agent: "codeBuddy", project: &[".codebuddy", "commands"], global: &[".codebuddy", "commands"] },
];
const PLUGIN_SOURCES: &[AgentPaths] = &[
    AgentPaths { agent: "claudeCode", project: &[".claude", "plugins"], global: &[".claude", "plugins"] },
    AgentPaths { agent: "codexCli", project: &[".codex", "plugins"], global: &[".codex", "plugins"] },
    AgentPaths { agent: "openCode", project: &[".opencode", "plugins"], global: &[".config", "opencode", "plugins"] },
    AgentPaths { agent: "openClaw", project: &["plugins"], global: &[".openclaw", "plugins"] },
    AgentPaths { agent: "augment", project: &[".augment", "plugins"], global: &[".augment", "plugins"] },
    AgentPaths { agent: "continue", project: &[".continue", "plugins"], global: &[".continue", "plugins"] },
    AgentPaths { agent: "goose", project: &[".goose", "plugins"], global: &[".config", "goose", "plugins"] },
    AgentPaths { agent: "qwenCode", project: &[".qwen", "plugins"], global: &[".qwen", "plugins"] },
    AgentPaths { agent: "qode", project: &[".qoder", "plugins"], global: &[".qoder", "plugins"] },
    AgentPaths { agent: "qodeCn", project: &[".qoder", "plugins"], global: &[".qoder-cn", "plugins"] },
    AgentPaths { agent: "windsurf", project: &[".windsurf", "plugins"], global: &[".codeium", "windsurf", "plugins"] },
    AgentPaths { agent: "trae", project: &[".trae", "plugins"], global: &[".trae", "plugins"] },
    AgentPaths { agent: "traeCn", project: &[".trae", "plugins"], global: &[".trae-cn", "plugins"] },
    AgentPaths { agent: "kiroCli", project: &[".kiro", "plugins"], global: &[".kiro", "plugins"] },
    AgentPaths { agent: "roo", project: &[".roo", "plugins"], global: &[".roo", "plugins"] },
    AgentPaths { agent: "codeBuddy", project: &[".codebuddy", "plugins"], global: &[".codebuddy", "plugins"] },
];

#[derive(Clone, Copy, PartialEq)]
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

fn join_under(base: &Path, segs: &[&str]) -> PathBuf {
    segs.iter().fold(base.to_path_buf(), |p, s| p.join(s))
}
fn scope_of(user_scope: &str) -> &'static str {
    if user_scope == "workspace" { "project" } else { "global" }
}

// ------------------------------------------------------------- path helpers
fn user_skill_root(home: &Path) -> PathBuf { home.join(".zcode").join("skills") }
fn ws_skill_root(ws: &Path) -> PathBuf { ws.join(".zcode").join("skills") }
fn user_command_root(home: &Path) -> PathBuf { home.join(".zcode").join("commands") }
fn ws_command_root(ws: &Path) -> PathBuf { ws.join(".zcode").join("commands") }
fn user_plugin_root(home: &Path) -> PathBuf { home.join(".zcode").join("plugins") }
fn ws_plugin_root(ws: &Path) -> PathBuf { ws.join(".zcode").join("plugins") }
fn user_cli_config(home: &Path) -> PathBuf { home.join(".zcode").join("cli").join("config.json") }
fn ws_config(ws: &Path) -> PathBuf { ws.join(".zcode").join("config.json") }

fn target_root_for_scope<'a>(home: &'a Path, ws: Option<&'a Path>, scope: &str, kind: &str) -> Option<PathBuf> {
    if scope == "global" {
        return Some(match kind {
            "skills" => user_skill_root(home),
            "commands" => user_command_root(home),
            _ => user_plugin_root(home),
        });
    }
    ws.map(|w| match kind {
        "skills" => ws_skill_root(w),
        "commands" => ws_command_root(w),
        _ => ws_plugin_root(w),
    })
}
fn candidate_target_root(home: &Path, ws: Option<&Path>, source_scope: &str, kind: &str) -> Option<PathBuf> {
    if source_scope == "workspace" {
        ws.map(|w| match kind {
            "skills" => ws_skill_root(w),
            "commands" => ws_command_root(w),
            _ => ws_plugin_root(w),
        })
    } else {
        Some(match kind {
            "skills" => user_skill_root(home),
            "commands" => user_command_root(home),
            _ => user_plugin_root(home),
        })
    }
}
fn config_path_for_scope(home: &Path, ws: Option<&Path>, scope: &str) -> Option<PathBuf> {
    if scope == "global" {
        Some(user_cli_config(home))
    } else {
        ws.map(ws_config)
    }
}

// ------------------------------------------------------------- candidates
#[derive(Clone)]
struct SkillCandidate {
    agent: &'static str,
    name: String,
    name_key: String,
    version: Option<String>,
    source_root_scope: &'static str,
    source_root_path: PathBuf,
    source_path: PathBuf,
    target_root: PathBuf,
    target_path: PathBuf,
}
#[derive(Clone)]
struct CommandCandidate {
    agent: &'static str,
    name: String,
    name_key: String,
    description: Option<String>,
    argument_hint: Option<String>,
    source_root_scope: &'static str,
    source_root_path: PathBuf,
    source_path: PathBuf,
    source_relative_path: PathBuf,
    target_root: PathBuf,
    target_path: PathBuf,
}
#[derive(Clone)]
struct PluginCandidate {
    agent: &'static str,
    id: String,
    name: String,
    version: Option<String>,
    source_root_scope: &'static str,
    source_root_path: PathBuf,
    source_path: PathBuf,
    target_root: PathBuf,
    target_path: PathBuf,
}
#[derive(Clone)]
struct McpCandidate {
    agent: &'static str,
    name: String,
    name_key: String,
    config: Value,
    source_root_scope: &'static str,
    source_root_path: PathBuf,
    source_path: String,
}

fn external_roots<'a>(home: &'a Path, ws: Option<&'a Path>, sources: &'static [AgentPaths]) -> Vec<(&'static str, PathBuf, &'static str)> {
    let mut out: Vec<(&'static str, PathBuf, &'static str)> = sources
        .iter()
        .map(|s| (s.agent, join_under(home, s.global), "user"))
        .collect();
    if let Some(w) = ws {
        out.extend(sources.iter().map(|s| (s.agent, join_under(w, s.project), "workspace")));
    }
    out
}
fn external_mcp_roots(home: &Path, ws: Option<&Path>) -> Vec<(&'static str, PathBuf, &'static str, McpFormat)> {
    let mut out: Vec<(&'static str, PathBuf, &'static str, McpFormat)> = MCP_SOURCES
        .iter()
        .flat_map(|s| s.global_files.iter().map(move |f| (s.agent, join_under(home, f), "user", s.format)))
        .collect();
    if let Some(w) = ws {
        out.extend(MCP_SOURCES.iter().flat_map(|s| s.project_files.iter().map(move |f| (s.agent, join_under(w, f), "workspace", s.format))));
    }
    out
}

fn dir_exists(p: &Path) -> bool { p.is_dir() }

fn collect_command_markdown_paths(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if name.to_lowercase().ends_with(".md") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

fn find_plugin_manifest_path(plugin_path: &Path) -> Option<PathBuf> {
    for rel in [".zcode-plugin/plugin.json", ".claude-plugin/plugin.json", ".codex-plugin/plugin.json"] {
        let p = plugin_path.join(rel);
        if p.exists() {
            return Some(p);
        }
    }
    None
}
fn collect_plugin_paths(root: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(root) else { return vec![] };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            !name.starts_with('.') && (e.path().is_dir() || e.file_type().map(|t| t.is_symlink()).unwrap_or(false))
        })
        .map(|e| e.path())
        .filter(|p| find_plugin_manifest_path(p).is_some())
        .collect();
    out.sort();
    out
}

fn normalize_key(name: &str) -> String { name.trim().to_lowercase() }

fn strip_yaml_quotes(v: &str) -> String {
    let t = v.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}
fn loose_scalar(fm: &str, key: &str) -> Option<String> {
    for line in fm.lines() {
        if let Some(rest) = line.trim_start().strip_prefix(key).and_then(|r| r.strip_prefix(':')) {
            let v = strip_yaml_quotes(rest.trim());
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    None
}

fn read_skill_metadata_from_markdown(content: &str, fallback: &str) -> (String, Option<String>) {
    let (fm, _) = frontmatter::split(content);
    let Some(fm) = fm else {
        return (fallback.to_string(), None);
    };
    let parsed = frontmatter::parse_loose(&fm);
    let name = parsed
        .get("name")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| loose_scalar(&fm, "name").unwrap_or_else(|| fallback.to_string()));
    let version = parsed
        .get("version")
        .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_f64().map(|n| n.to_string())))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| loose_scalar(&fm, "version"));
    (name, version)
}
fn read_skill_metadata(skill_path: &Path) -> (String, Option<String>) {
    let fallback = skill_path
        .parent()
        .and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    match fs::read_to_string(skill_path) {
        Ok(c) => read_skill_metadata_from_markdown(&c, &fallback),
        Err(_) => (fallback, None),
    }
}

fn collect_existing_skill_name_keys(root: &Path) -> HashSet<String> {
    if !dir_exists(root) {
        return HashSet::new();
    }
    skills::walk_skill_paths(root)
        .iter()
        .map(|p| normalize_key(&read_skill_metadata(p).0))
        .collect()
}

fn command_name_from_path(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let s = rel.to_string_lossy();
    let s = s.trim_start_matches(['/', '\\']);
    let s = if s.to_lowercase().ends_with(".md") { &s[..s.len() - 3] } else { s };
    format!("/{}", s.split(['/', '\\']).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/"))
}
fn read_command_metadata(root: &Path, file: &Path) -> (String, Option<String>, Option<String>) {
    let name = command_name_from_path(root, file);
    match fs::read_to_string(file) {
        Ok(c) => {
            let parsed = commands::parse_command_file(&c, &file.to_string_lossy());
            (name, parsed.as_ref().and_then(|p| p.description.clone()), parsed.and_then(|p| p.argument_hint))
        }
        Err(_) => (name, None, None),
    }
}
fn collect_existing_command_name_keys(root: &Path) -> HashSet<String> {
    if !dir_exists(root) {
        return HashSet::new();
    }
    collect_command_markdown_paths(root)
        .iter()
        .map(|p| normalize_key(&command_name_from_path(root, p)))
        .collect()
}

fn read_plugin_metadata(plugin_path: &Path) -> Option<(String, String, Option<String>)> {
    let manifest = find_plugin_manifest_path(plugin_path)?;
    let v: Value = serde_json::from_str(&fs::read_to_string(manifest).ok()?).ok()?;
    let name = v.get("name")?.as_str()?.trim().to_string();
    if name.is_empty() {
        return None;
    }
    let version = v.get("version").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Some((format!("{name}@{INLINE_PLUGIN_MARKETPLACE}"), name, version))
}

fn read_json_or_empty(path: &Path) -> Map<String, Value> {
    fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn normalize_mcp_server_map(v: Option<&Value>) -> Map<String, Value> {
    v.and_then(|v| v.as_object()).cloned().unwrap_or_default()
}
fn strip_external_mcp_timeout_fields(config: &Value) -> Value {
    let mut c = config.as_object().cloned().unwrap_or_default();
    c.remove("timeout");
    c.remove("startup_timeout_sec");
    Value::Object(c)
}
fn read_zcode_mcp_servers(parsed: &Map<String, Value>) -> Map<String, Value> {
    normalize_mcp_server_map(parsed.get("mcp").and_then(|m| m.get("servers")))
}
fn normalize_opencode_mcp_config(config: &Value) -> Value {
    let mut c = config.as_object().cloned().unwrap_or_default();
    if let Some(arr) = c.get("command").and_then(|v| v.as_array()).cloned() {
        let strs: Vec<String> = arr.iter().filter_map(|v| v.as_str().map(String::from)).collect();
        if let Some(first) = strs.first().cloned() {
            c.remove("command");
            c.insert("command".into(), json!(first));
            c.insert("args".into(), json!(strs[1..].to_vec()));
            match c.get("type").and_then(|t| t.as_str()) {
                Some("local") => {
                    c.insert("type".into(), json!("stdio"));
                }
                Some("remote") => {
                    c.insert("type".into(), json!("http"));
                }
                _ => {}
            }
            return Value::Object(c);
        }
    }
    if c.get("type").and_then(|t| t.as_str()) == Some("local") {
        if let Some(cmd) = c.get("command").and_then(|v| v.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            c.insert("type".into(), json!("stdio"));
            c.insert("command".into(), json!(cmd));
        }
    }
    Value::Object(c)
}
fn read_mcp_servers_from_source_file(path: &Path, format: McpFormat) -> Map<String, Value> {
    let Ok(raw) = fs::read_to_string(path) else { return Map::new() };
    match format {
        McpFormat::CodexToml => {
            let Ok(t) = raw.parse::<toml::Value>() else { return Map::new() };
            let v = serde_json::to_value(t).unwrap_or(Value::Null);
            let obj = v.as_object().cloned().unwrap_or_default();
            normalize_mcp_server_map(obj.get("mcp_servers").or_else(|| obj.get("mcpServers")))
        }
        McpFormat::McpJson => {
            let Ok(v) = serde_json::from_str::<Value>(&raw) else { return Map::new() };
            let Some(obj) = v.as_object() else { return Map::new() };
            normalize_mcp_server_map(obj.get("mcp"))
                .into_iter()
                .map(|(k, c)| (k, normalize_opencode_mcp_config(&c)))
                .collect()
        }
        McpFormat::McpServersJson => {
            let Ok(v) = serde_json::from_str::<Value>(&raw) else { return Map::new() };
            let Some(obj) = v.as_object() else { return Map::new() };
            normalize_mcp_server_map(obj.get("mcpServers"))
        }
    }
}

fn collect_skill_candidates(home: &Path, ws: Option<&Path>) -> Vec<SkillCandidate> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    for (agent, root, scope) in external_roots(home, ws, SKILL_SOURCES) {
        if !dir_exists(&root) {
            continue;
        }
        for skill_path in skills::walk_skill_paths(&root) {
            if !seen.insert(skill_path.clone()) {
                continue;
            }
            let Some(source_dir) = skill_path.parent().map(|p| p.to_path_buf()) else { continue };
            let Some(target_root) = candidate_target_root(home, ws, scope, "skills") else { continue };
            let (name, version) = read_skill_metadata(&skill_path);
            let base = source_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            out.push(SkillCandidate {
                agent,
                name_key: normalize_key(&name),
                name,
                version,
                source_root_scope: scope_of(scope),
                source_root_path: root.clone(),
                target_path: target_root.join(&base),
                target_root,
                source_path: source_dir,
            });
        }
    }
    out
}
fn collect_command_candidates(home: &Path, ws: Option<&Path>) -> Vec<CommandCandidate> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    for (agent, root, scope) in external_roots(home, ws, COMMAND_SOURCES) {
        if !dir_exists(&root) {
            continue;
        }
        for cmd_path in collect_command_markdown_paths(&root) {
            if !seen.insert(cmd_path.clone()) {
                continue;
            }
            let Some(target_root) = candidate_target_root(home, ws, scope, "commands") else { continue };
            let (name, description, argument_hint) = read_command_metadata(&root, &cmd_path);
            let rel = cmd_path.strip_prefix(&root).unwrap_or(&cmd_path).to_path_buf();
            out.push(CommandCandidate {
                agent,
                name_key: normalize_key(&name),
                name,
                description,
                argument_hint,
                source_root_scope: scope_of(scope),
                source_root_path: root.clone(),
                target_path: target_root.join(&rel),
                target_root,
                source_path: cmd_path,
                source_relative_path: rel,
            });
        }
    }
    out
}
fn collect_plugin_candidates(home: &Path, ws: Option<&Path>) -> Vec<PluginCandidate> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    for (agent, root, scope) in external_roots(home, ws, PLUGIN_SOURCES) {
        if !dir_exists(&root) {
            continue;
        }
        for plugin_path in collect_plugin_paths(&root) {
            if !seen.insert(plugin_path.clone()) {
                continue;
            }
            let Some(target_root) = candidate_target_root(home, ws, scope, "plugins") else { continue };
            let Some((id, name, version)) = read_plugin_metadata(&plugin_path) else { continue };
            let base = plugin_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            out.push(PluginCandidate {
                agent,
                id,
                name,
                version,
                source_root_scope: scope_of(scope),
                source_root_path: root.clone(),
                target_path: target_root.join(&base),
                target_root,
                source_path: plugin_path,
            });
        }
    }
    out
}
fn collect_mcp_candidates(home: &Path, ws: Option<&Path>) -> Vec<McpCandidate> {
    let mut out = vec![];
    let mut seen = HashSet::new();
    for (agent, root, scope, format) in external_mcp_roots(home, ws) {
        if !root.exists() {
            continue;
        }
        for (name, config) in read_mcp_servers_from_source_file(&root, format) {
            let source_path = format!("{}#{}", root.to_string_lossy(), name);
            if !seen.insert(format!("{agent}:{source_path}")) {
                continue;
            }
            out.push(McpCandidate {
                agent,
                name_key: normalize_key(&name),
                name,
                config: strip_external_mcp_timeout_fields(&config),
                source_root_scope: scope_of(scope),
                source_root_path: root.clone(),
                source_path,
            });
        }
    }
    out
}

// ------------------------------------------------------------- skip reasons
fn skill_skip_reason(c: &SkillCandidate, cache: &mut HashMap<PathBuf, HashSet<String>>) -> Option<&'static str> {
    if c.target_path.is_dir() {
        return Some("targetExists");
    }
    let keys = cache.entry(c.target_root.clone()).or_insert_with(|| collect_existing_skill_name_keys(&c.target_root));
    keys.contains(&c.name_key).then_some("sameNameExists")
}
fn command_skip_reason(c: &CommandCandidate, cache: &mut HashMap<PathBuf, HashSet<String>>) -> Option<&'static str> {
    if c.target_path.exists() {
        return Some("targetExists");
    }
    let keys = cache.entry(c.target_root.clone()).or_insert_with(|| collect_existing_command_name_keys(&c.target_root));
    keys.contains(&c.name_key).then_some("sameNameExists")
}
fn collect_configured_plugin_ids(config_path: &Path) -> HashSet<String> {
    let parsed = read_json_or_empty(config_path);
    let mut ids = HashSet::new();
    for d in parsed.get("plugins").and_then(|p| p.get("dirs")).and_then(|d| d.as_array()).cloned().unwrap_or_default() {
        if let Some(s) = d.as_str() {
            if let Some((id, _, _)) = read_plugin_metadata(Path::new(s)) {
                ids.insert(id.to_lowercase());
            }
        }
    }
    ids
}
fn plugin_skip_reason(
    c: &PluginCandidate,
    cache: &mut HashMap<PathBuf, HashSet<String>>,
    home: &Path,
    ws: Option<&Path>,
    target_scope: &str,
) -> Option<&'static str> {
    if c.target_path.exists() {
        return Some("targetExists");
    }
    let config_path = config_path_for_scope(home, ws, target_scope)?;
    let ids = cache.entry(config_path.clone()).or_insert_with(|| collect_configured_plugin_ids(&config_path));
    ids.contains(&c.id.to_lowercase()).then_some("sameNameExists")
}
fn collect_existing_mcp_name_keys(home: &Path, ws: Option<&Path>, scope: &str) -> HashSet<String> {
    let Some(p) = config_path_for_scope(home, ws, scope) else { return HashSet::new() };
    read_zcode_mcp_servers(&read_json_or_empty(&p)).keys().map(|k| normalize_key(k)).collect()
}
fn mcp_skip_reason(
    c: &McpCandidate,
    cache: &mut HashMap<String, HashSet<String>>,
    home: &Path,
    ws: Option<&Path>,
    target_scope: &str,
) -> Option<&'static str> {
    let keys = cache
        .entry(target_scope.to_string())
        .or_insert_with(|| collect_existing_mcp_name_keys(home, ws, target_scope));
    keys.contains(&c.name_key).then_some("sameNameExists")
}

// ------------------------------------------------------------- discovery
fn group_key(scope: &str, path: &Path) -> String { format!("{}:{}", scope, path.to_string_lossy()) }

fn discovery(home: &Path, ws: Option<&Path>, category: &str) -> Value {
    let mut agents_out = vec![];
    match category {
        "skills" => {
            let candidates = collect_skill_candidates(home, ws);
            let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
            for s in SKILL_SOURCES {
                let mine: Vec<&SkillCandidate> = candidates.iter().filter(|c| c.agent == s.agent).collect();
                let discovered = !mine.is_empty();
                let mut source_paths: Vec<String> = mine.iter().map(|c| c.source_root_path.to_string_lossy().to_string()).collect();
                source_paths.sort();
                source_paths.dedup();
                // root summaries grouped by (scope, root)
                let mut groups: HashMap<String, Vec<&SkillCandidate>> = HashMap::new();
                for c in &mine {
                    groups.entry(group_key(c.source_root_scope, &c.source_root_path)).or_default().push(c);
                }
                let mut roots = vec![];
                let mut importable_count = 0usize;
                for g in groups.values() {
                    let mut importable = 0usize;
                    let mut items = vec![];
                    for c in g {
                        let skip = skill_skip_reason(c, &mut cache);
                        if skip.is_none() {
                            importable += 1;
                        }
                        let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "importable": skip.is_none()});
                        if let Some(r) = skip { item["skipReason"] = json!(r); }
                        if let Some(v) = &c.version { item["version"] = json!(v); }
                        items.push(item);
                    }
                    items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                    importable_count += importable;
                    let first = g[0];
                    roots.push(json!({"scope": first.source_root_scope, "path": first.source_root_path.to_string_lossy(),
                        "discoveredCount": g.len(), "importableCount": importable, "skippedCount": g.len() - importable, "skills": items}));
                }
                roots.sort_by(|a, b| a["scope"].as_str().cmp(&b["scope"].as_str()).then(a["path"].as_str().cmp(&b["path"].as_str())));
                agents_out.push(json!({"agent": s.agent, "discovered": discovered, "categories": [{
                    "category": "skills", "discoveredCount": mine.len(), "importableCount": importable_count,
                    "skippedCount": mine.len() - importable_count, "sourcePaths": source_paths, "sourceRoots": roots,
                    "selectedByDefault": importable_count > 0 }]}));
            }
        }
        "commands" => {
            let candidates = collect_command_candidates(home, ws);
            let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
            for s in COMMAND_SOURCES {
                let mine: Vec<&CommandCandidate> = candidates.iter().filter(|c| c.agent == s.agent).collect();
                let discovered = !mine.is_empty();
                let mut source_paths: Vec<String> = mine.iter().map(|c| c.source_root_path.to_string_lossy().to_string()).collect();
                source_paths.sort();
                source_paths.dedup();
                let mut groups: HashMap<String, Vec<&CommandCandidate>> = HashMap::new();
                for c in &mine {
                    groups.entry(group_key(c.source_root_scope, &c.source_root_path)).or_default().push(c);
                }
                let mut roots = vec![];
                let mut importable_count = 0usize;
                for g in groups.values() {
                    let mut importable = 0usize;
                    let mut items = vec![];
                    for c in g {
                        let skip = command_skip_reason(c, &mut cache);
                        if skip.is_none() {
                            importable += 1;
                        }
                        let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "importable": skip.is_none()});
                        if let Some(r) = skip { item["skipReason"] = json!(r); }
                        if let Some(d) = &c.description { item["description"] = json!(d); }
                        if let Some(h) = &c.argument_hint { item["argumentHint"] = json!(h); }
                        items.push(item);
                    }
                    items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                    importable_count += importable;
                    let first = g[0];
                    roots.push(json!({"scope": first.source_root_scope, "path": first.source_root_path.to_string_lossy(),
                        "discoveredCount": g.len(), "importableCount": importable, "skippedCount": g.len() - importable, "commands": items}));
                }
                roots.sort_by(|a, b| a["scope"].as_str().cmp(&b["scope"].as_str()).then(a["path"].as_str().cmp(&b["path"].as_str())));
                agents_out.push(json!({"agent": s.agent, "discovered": discovered, "categories": [{
                    "category": "commands", "discoveredCount": mine.len(), "importableCount": importable_count,
                    "skippedCount": mine.len() - importable_count, "sourcePaths": source_paths, "sourceRoots": roots,
                    "selectedByDefault": false }]}));
            }
        }
        "plugins" => {
            let candidates = collect_plugin_candidates(home, ws);
            let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
            for s in PLUGIN_SOURCES {
                let mine: Vec<&PluginCandidate> = candidates.iter().filter(|c| c.agent == s.agent).collect();
                let discovered = !mine.is_empty();
                let mut source_paths: Vec<String> = mine.iter().map(|c| c.source_root_path.to_string_lossy().to_string()).collect();
                source_paths.sort();
                source_paths.dedup();
                let mut groups: HashMap<String, Vec<&PluginCandidate>> = HashMap::new();
                for c in &mine {
                    groups.entry(group_key(c.source_root_scope, &c.source_root_path)).or_default().push(c);
                }
                let mut roots = vec![];
                let mut importable_count = 0usize;
                for g in groups.values() {
                    let mut importable = 0usize;
                    let mut items = vec![];
                    for c in g {
                        let scope = c.source_root_scope;
                        let skip = plugin_skip_reason(c, &mut cache, home, ws, scope);
                        if skip.is_none() {
                            importable += 1;
                        }
                        let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "importable": skip.is_none()});
                        if let Some(r) = skip { item["skipReason"] = json!(r); }
                        if let Some(v) = &c.version { item["version"] = json!(v); }
                        items.push(item);
                    }
                    items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                    importable_count += importable;
                    let first = g[0];
                    roots.push(json!({"scope": first.source_root_scope, "path": first.source_root_path.to_string_lossy(),
                        "discoveredCount": g.len(), "importableCount": importable, "skippedCount": g.len() - importable, "plugins": items}));
                }
                roots.sort_by(|a, b| a["scope"].as_str().cmp(&b["scope"].as_str()).then(a["path"].as_str().cmp(&b["path"].as_str())));
                agents_out.push(json!({"agent": s.agent, "discovered": discovered, "categories": [{
                    "category": "plugins", "discoveredCount": mine.len(), "importableCount": importable_count,
                    "skippedCount": mine.len() - importable_count, "sourcePaths": source_paths, "sourceRoots": roots,
                    "selectedByDefault": false }]}));
            }
        }
        "mcpServers" => {
            let candidates = collect_mcp_candidates(home, ws);
            let mut cache: HashMap<String, HashSet<String>> = HashMap::new();
            for s in MCP_SOURCES {
                let mine: Vec<&McpCandidate> = candidates.iter().filter(|c| c.agent == s.agent).collect();
                let discovered = !mine.is_empty();
                let mut source_paths: Vec<String> = mine.iter().map(|c| c.source_root_path.to_string_lossy().to_string()).collect();
                source_paths.sort();
                source_paths.dedup();
                let mut groups: HashMap<String, Vec<&McpCandidate>> = HashMap::new();
                for c in &mine {
                    groups.entry(group_key(c.source_root_scope, &c.source_root_path)).or_default().push(c);
                }
                let mut roots = vec![];
                let mut importable_count = 0usize;
                for g in groups.values() {
                    let mut importable = 0usize;
                    let mut items = vec![];
                    for c in g {
                        let scope = c.source_root_scope;
                        let skip = mcp_skip_reason(c, &mut cache, home, ws, scope);
                        if skip.is_none() {
                            importable += 1;
                        }
                        let mut item = json!({"name": c.name, "path": c.source_path, "importable": skip.is_none()});
                        if let Some(r) = skip { item["skipReason"] = json!(r); }
                        items.push(item);
                    }
                    items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
                    importable_count += importable;
                    let first = g[0];
                    roots.push(json!({"scope": first.source_root_scope, "path": first.source_root_path.to_string_lossy(),
                        "discoveredCount": g.len(), "importableCount": importable, "skippedCount": g.len() - importable, "mcpServers": items}));
                }
                roots.sort_by(|a, b| a["scope"].as_str().cmp(&b["scope"].as_str()).then(a["path"].as_str().cmp(&b["path"].as_str())));
                agents_out.push(json!({"agent": s.agent, "discovered": discovered, "categories": [{
                    "category": "mcpServers", "discoveredCount": mine.len(), "importableCount": importable_count,
                    "skippedCount": mine.len() - importable_count, "sourcePaths": source_paths, "sourceRoots": roots,
                    "selectedByDefault": false }]}));
            }
        }
        _ => {}
    }
    let agents: Vec<Value> = agents_out.into_iter().filter(|a| a["discovered"] == true).collect();
    json!({"agents": agents})
}

// ------------------------------------------------------------- import
fn symlink_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_dir(src, dst)
    }
}
fn symlink_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(src, dst)
    }
    #[cfg(windows)]
    {
        std::os::windows::fs::symlink_file(src, dst)
    }
}
fn copy_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    if dst.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "target exists"));
    }
    let md = fs::metadata(src)?;
    if md.is_file() {
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(src, dst)?;
        return Ok(());
    }
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        copy_recursive(&e.path(), &dst.join(e.file_name()))?;
    }
    Ok(())
}
fn import_dir(src: &Path, dst: &Path, mode: &str) -> std::io::Result<()> {
    if mode == "symlink" {
        let abs = fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
        return symlink_dir(&abs, dst);
    }
    copy_recursive(src, dst)
}
fn import_file(src: &Path, dst: &Path, mode: &str) -> std::io::Result<()> {
    if mode == "symlink" {
        let abs = fs::canonicalize(src).unwrap_or_else(|_| src.to_path_buf());
        if symlink_file(&abs, dst).is_ok() {
            return Ok(());
        }
        // fall back to copy (e.g. cross-device / permission failure)
    }
    if dst.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "target exists"));
    }
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    fs::copy(src, dst).map(|_| ())
}
fn write_json_file(path: &Path, v: &Value) -> std::io::Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(path, format!("{}\n", serde_json::to_string_pretty(v).unwrap_or_default()))
}
fn add_plugin_dir_to_config(config_path: &Path, plugin_path: &Path) -> std::io::Result<()> {
    let mut parsed = read_json_or_empty(config_path);
    let mut plugins = parsed.get("plugins").and_then(|p| p.as_object()).cloned().unwrap_or_default();
    let mut dirs: Vec<String> = plugins
        .get("dirs")
        .and_then(|d| d.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let resolved = fs::canonicalize(plugin_path).unwrap_or_else(|_| plugin_path.to_path_buf()).to_string_lossy().to_string();
    let resolved_norm = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p)).to_string_lossy().to_string();
    if dirs.iter().map(|d| resolved_norm(d)).any(|d| d == resolved) {
        return Ok(());
    }
    dirs.push(resolved);
    plugins.insert("dirs".into(), json!(dirs));
    parsed.insert("plugins".into(), Value::Object(plugins));
    write_json_file(config_path, &Value::Object(parsed))
}
fn add_mcp_server_to_zcode_config(config_path: &Path, name: &str, config: &Value) -> std::io::Result<()> {
    let mut parsed = read_json_or_empty(config_path);
    let mut mcp = parsed.get("mcp").and_then(|m| m.as_object()).cloned().unwrap_or_default();
    let mut servers = read_zcode_mcp_servers(&parsed);
    servers.insert(name.to_string(), config.clone());
    mcp.insert("servers".into(), Value::Object(servers));
    parsed.insert("mcp".into(), Value::Object(mcp));
    write_json_file(config_path, &Value::Object(parsed))
}

fn task_result(agent: &str, category: &str, imported: usize, skipped: usize, failed: usize, items_key: &str, items: Vec<Value>) -> Value {
    let status = if failed > 0 { "failed" } else if imported > 0 { "success" } else { "skipped" };
    let mut v = json!({"agent": agent, "category": category, "status": status,
        "importedCount": imported, "skippedCount": skipped, "failedCount": failed});
    if !items.is_empty() {
        v[items_key] = json!(items);
    }
    v
}
fn str_list(v: Option<&Value>) -> Option<HashSet<String>> {
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
}

#[allow(clippy::too_many_arguments)]
pub fn import_selected(home: &Path, ws: Option<&Path>, selections: &[Value]) -> Value {
    let mut task_results = vec![];
    for sel in selections {
        let agent = sel.get("agent").and_then(|a| a.as_str()).unwrap_or("");
        let category = sel.get("category").and_then(|c| c.as_str()).unwrap_or("");
        let source_scope = sel.get("sourceScope").and_then(|s| s.as_str());
        let target_scope = sel.get("targetScope").and_then(|s| s.as_str());
        let import_mode = sel.get("importMode").and_then(|s| s.as_str()).unwrap_or("symlink");
        match category {
            "skills" => {
                let selected = str_list(sel.get("skillPaths"));
                let candidates: Vec<SkillCandidate> = collect_skill_candidates(home, ws)
                    .into_iter()
                    .filter(|c| c.agent == agent
                        && source_scope.map(|s| c.source_root_scope == s).unwrap_or(true)
                        && selected.as_ref().map(|set| set.contains(&c.source_path.to_string_lossy().to_string())).unwrap_or(true))
                    .collect();
                let (mut imported, mut skipped, mut failed) = (0, 0, 0);
                let mut items = vec![];
                let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
                for c in candidates {
                    let target_root = match target_scope {
                        Some(scope) => match target_root_for_scope(home, ws, scope, "skills") {
                            Some(r) => r,
                            None => {
                                skipped += 1;
                                items.push(json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": "targetExists"}));
                                continue;
                            }
                        },
                        None => c.target_root.clone(),
                    };
                    let base = c.source_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let tc = SkillCandidate { target_path: target_root.join(&base), target_root: target_root.clone(), ..c.clone() };
                    if let Some(reason) = skill_skip_reason(&tc, &mut cache) {
                        skipped += 1;
                        let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": reason});
                        if let Some(v) = &c.version { item["version"] = json!(v); }
                        items.push(item);
                        continue;
                    }
                    let res = fs::create_dir_all(target_root.join(&base).parent().unwrap_or(&target_root))
                        .and_then(|_| import_dir(&c.source_path, &target_root.join(&base), import_mode));
                    match res {
                        Ok(()) => {
                            imported += 1;
                            if let Some(keys) = cache.get_mut(&target_root) {
                                keys.insert(c.name_key.clone());
                            }
                            let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "imported"});
                            if let Some(v) = &c.version { item["version"] = json!(v); }
                            items.push(item);
                        }
                        Err(_) => {
                            failed += 1;
                            let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "failed"});
                            if let Some(v) = &c.version { item["version"] = json!(v); }
                            items.push(item);
                        }
                    }
                }
                task_results.push(task_result(agent, "skills", imported, skipped, failed, "skillResults", items));
            }
            "commands" => {
                let selected = str_list(sel.get("commandPaths"));
                let candidates: Vec<CommandCandidate> = collect_command_candidates(home, ws)
                    .into_iter()
                    .filter(|c| c.agent == agent
                        && source_scope.map(|s| c.source_root_scope == s).unwrap_or(true)
                        && selected.as_ref().map(|set| set.contains(&c.source_path.to_string_lossy().to_string())).unwrap_or(true))
                    .collect();
                let (mut imported, mut skipped, mut failed) = (0, 0, 0);
                let mut items = vec![];
                let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
                for c in candidates {
                    let target_root = match target_scope {
                        Some(scope) => match target_root_for_scope(home, ws, scope, "commands") {
                            Some(r) => r,
                            None => {
                                skipped += 1;
                                items.push(json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": "targetExists"}));
                                continue;
                            }
                        },
                        None => c.target_root.clone(),
                    };
                    let tc = CommandCandidate { target_path: target_root.join(&c.source_relative_path), target_root: target_root.clone(), ..c.clone() };
                    if let Some(reason) = command_skip_reason(&tc, &mut cache) {
                        skipped += 1;
                        items.push(json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": reason}));
                        continue;
                    }
                    let target = target_root.join(&c.source_relative_path);
                    let res = target
                        .parent()
                        .map(|p| fs::create_dir_all(p))
                        .unwrap_or(Ok(()))
                        .and_then(|_| import_file(&c.source_path, &target, import_mode));
                    match res {
                        Ok(()) => {
                            imported += 1;
                            if let Some(keys) = cache.get_mut(&target_root) {
                                keys.insert(c.name_key.clone());
                            }
                            items.push(json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "imported"}));
                        }
                        Err(_) => {
                            failed += 1;
                            items.push(json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "failed"}));
                        }
                    }
                }
                task_results.push(task_result(agent, "commands", imported, skipped, failed, "commandResults", items));
            }
            "plugins" => {
                let selected = str_list(sel.get("pluginPaths"));
                let candidates: Vec<PluginCandidate> = collect_plugin_candidates(home, ws)
                    .into_iter()
                    .filter(|c| c.agent == agent
                        && source_scope.map(|s| c.source_root_scope == s).unwrap_or(true)
                        && selected.as_ref().map(|set| set.contains(&c.source_path.to_string_lossy().to_string())).unwrap_or(true))
                    .collect();
                let (mut imported, mut skipped, mut failed) = (0, 0, 0);
                let mut items = vec![];
                let mut cache: HashMap<PathBuf, HashSet<String>> = HashMap::new();
                for c in candidates {
                    let scope = target_scope.unwrap_or(c.source_root_scope);
                    let (target_root, config_path) = match (target_root_for_scope(home, ws, scope, "plugins"), config_path_for_scope(home, ws, scope)) {
                        (Some(r), Some(cp)) => (r, cp),
                        _ => {
                            skipped += 1;
                            let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": "targetExists"});
                            if let Some(v) = &c.version { item["version"] = json!(v); }
                            items.push(item);
                            continue;
                        }
                    };
                    let base = c.source_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    let tc = PluginCandidate { target_path: target_root.join(&base), target_root: target_root.clone(), ..c.clone() };
                    if let Some(reason) = plugin_skip_reason(&tc, &mut cache, home, ws, scope) {
                        skipped += 1;
                        let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": reason});
                        if let Some(v) = &c.version { item["version"] = json!(v); }
                        items.push(item);
                        continue;
                    }
                    let res = import_dir(&c.source_path, &tc.target_path, import_mode)
                        .and_then(|_| add_plugin_dir_to_config(&config_path, &tc.target_path));
                    match res {
                        Ok(()) => {
                            imported += 1;
                            if let Some(ids) = cache.get_mut(&config_path) {
                                ids.insert(c.id.to_lowercase());
                            }
                            let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "imported"});
                            if let Some(v) = &c.version { item["version"] = json!(v); }
                            items.push(item);
                        }
                        Err(_) => {
                            failed += 1;
                            let mut item = json!({"name": c.name, "path": c.source_path.to_string_lossy(), "sourceScope": c.source_root_scope, "status": "failed"});
                            if let Some(v) = &c.version { item["version"] = json!(v); }
                            items.push(item);
                        }
                    }
                }
                task_results.push(task_result(agent, "plugins", imported, skipped, failed, "pluginResults", items));
            }
            "mcpServers" => {
                let selected = str_list(sel.get("mcpServerPaths"));
                let candidates: Vec<McpCandidate> = collect_mcp_candidates(home, ws)
                    .into_iter()
                    .filter(|c| c.agent == agent
                        && source_scope.map(|s| c.source_root_scope == s).unwrap_or(true)
                        && selected.as_ref().map(|set| set.contains(&c.source_path)).unwrap_or(true))
                    .collect();
                let (mut imported, mut skipped, mut failed) = (0, 0, 0);
                let mut items = vec![];
                let mut cache: HashMap<String, HashSet<String>> = HashMap::new();
                for c in candidates {
                    let scope = target_scope.unwrap_or(c.source_root_scope);
                    let Some(config_path) = config_path_for_scope(home, ws, scope) else {
                        skipped += 1;
                        items.push(json!({"name": c.name, "path": c.source_path, "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": "sameNameExists"}));
                        continue;
                    };
                    if let Some(reason) = mcp_skip_reason(&c, &mut cache, home, ws, scope) {
                        skipped += 1;
                        items.push(json!({"name": c.name, "path": c.source_path, "sourceScope": c.source_root_scope, "status": "skipped", "skipReason": reason}));
                        continue;
                    }
                    match add_mcp_server_to_zcode_config(&config_path, &c.name, &c.config) {
                        Ok(()) => {
                            imported += 1;
                            if let Some(keys) = cache.get_mut(scope) {
                                keys.insert(c.name_key.clone());
                            }
                            items.push(json!({"name": c.name, "path": c.source_path, "sourceScope": c.source_root_scope, "status": "imported"}));
                        }
                        Err(_) => {
                            failed += 1;
                            items.push(json!({"name": c.name, "path": c.source_path, "sourceScope": c.source_root_scope, "status": "failed"}));
                        }
                    }
                }
                task_results.push(task_result(agent, "mcpServers", imported, skipped, failed, "mcpServerResults", items));
            }
            _ => {
                task_results.push(json!({"agent": agent, "category": category, "status": "skipped",
                    "importedCount": 0, "skippedCount": 1, "failedCount": 0}));
            }
        }
    }
    let sum = |k: &str| task_results.iter().map(|t| t[k].as_u64().unwrap_or(0)).sum::<u64>();
    json!({"successCount": sum("importedCount"), "skippedCount": sum("skippedCount"), "failedCount": sum("failedCount"), "taskResults": task_results})
}

// ------------------------------------------------------------- service
pub struct SettingsSyncSvc(pub crate::rpc::Env);

impl SettingsSyncSvc {
    fn home(&self) -> &Path { &self.0.home }
}

impl reev_protocol::services::Service for SettingsSyncSvc {
    fn channel(&self) -> &'static str { "settings-sync" }
    fn commands(&self) -> &'static [&'static str] {
        &[
            "getClaudeAgentsFileMigrationStatus",
            "copyClaudeAgentsFileToZcodeAgentsFile",
            "detect",
            "importSelected",
            "getFirstRunPromptState",
            "markFirstRunPromptHandled",
        ]
    }
    fn call(&self, c: &str, p: Value) -> reev_protocol::services::SvcResult {
        use reev_protocol::services::svc_err;
        let home = self.home();
        let ws = p
            .get("workspacePath")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        match c {
            "getClaudeAgentsFileMigrationStatus" => {
                let source = home.join(".claude").join("CLAUDE.md");
                let target = home.join(".zcode").join("AGENTS.md");
                let (se, te) = (source.exists(), target.exists());
                let mut v = json!({"sourcePath": source.to_string_lossy(), "targetPath": target.to_string_lossy(),
                    "sourceExists": se, "targetExists": te, "supported": se});
                if !se {
                    v["unavailableReason"] = json!("missingSource");
                }
                Ok(v)
            }
            "copyClaudeAgentsFileToZcodeAgentsFile" => {
                let source = home.join(".claude").join("CLAUDE.md");
                let target = home.join(".zcode").join("AGENTS.md");
                let (se, te) = (source.exists(), target.exists());
                let overwrite = p.get("overwrite").and_then(|v| v.as_bool()).unwrap_or(false);
                if !se {
                    return Ok(json!({"sourcePath": source.to_string_lossy(), "targetPath": target.to_string_lossy(),
                        "status": "skipped", "overwritten": false, "skippedReason": "missingSource"}));
                }
                if te && !overwrite {
                    return Ok(json!({"sourcePath": source.to_string_lossy(), "targetPath": target.to_string_lossy(),
                        "status": "skipped", "overwritten": false, "skippedReason": "targetExists"}));
                }
                if let Some(dir) = target.parent() {
                    fs::create_dir_all(dir).map_err(|e| svc_err("fault.service.io", &e.to_string()))?;
                }
                fs::copy(&source, &target).map_err(|e| svc_err("fault.service.io", &e.to_string()))?;
                Ok(json!({"sourcePath": source.to_string_lossy(), "targetPath": target.to_string_lossy(),
                    "status": "copied", "overwritten": te}))
            }
            "detect" => {
                let intent = p.get("intent").and_then(|v| v.as_str());
                let cats: Vec<&str> = p
                    .get("categories")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                    .unwrap_or_default();
                let scan = |k: &str| intent == Some("manualImport") && cats.contains(&k);
                for cat in ["skills", "commands", "plugins", "mcpServers"] {
                    if scan(cat) {
                        return Ok(discovery(home, ws.as_deref(), cat));
                    }
                }
                Ok(json!({"agents": []}))
            }
            "importSelected" => {
                let sels = p.get("selections").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                Ok(import_selected(home, ws.as_deref(), &sels))
            }
            "getFirstRunPromptState" => {
                let svc = reev_services::settings::SettingService::new(crate::rpc::env_settings_file(home));
                let handled = svc
                    .get()
                    .ok()
                    .and_then(|v| v.get("settingsSyncFirstRunPromptHandled").and_then(|b| b.as_bool()))
                    .unwrap_or(false);
                Ok(json!({"handled": handled}))
            }
            "markFirstRunPromptHandled" => {
                let svc = reev_services::settings::SettingService::new(crate::rpc::env_settings_file(home));
                svc.update(&json!({"settingsSyncFirstRunPromptHandled": true}), None)
                    .map_err(|e| svc_err("fault.service.io", &e.to_string()))?;
                Ok(Value::Null)
            }
            _ => Err(svc_err("fault.service.unknownCommand", c)),
        }
    }
}
