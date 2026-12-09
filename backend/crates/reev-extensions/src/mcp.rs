//! MCP server config files. Mirrors mcpSyncService.ts (zcode `mcp.servers` in cli/config.json, agents `mcpServers` in mcp.json).
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Zcode,
    Agents,
    /// Servers shipped by an installed plugin. Read-only here: they live in the plugin's own
    /// `.mcp.json`, not in a config file this service writes.
    Plugin,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Zcode => "zcode",
            Source::Agents => "agents",
            Source::Plugin => "plugin",
        }
    }
    fn dir(self) -> &'static [&'static str] {
        match self {
            Source::Zcode => &[".zcode", "cli"],
            Source::Agents => &[".agents"],
            Source::Plugin => &[],
        }
    }
    fn ws_dir(self) -> &'static [&'static str] {
        match self {
            Source::Zcode => &[".zcode"],
            Source::Agents => &[".agents"],
            Source::Plugin => &[],
        }
    }
    fn file(self) -> &'static str {
        match self {
            Source::Zcode => "config.json",
            Source::Agents => "mcp.json",
            Source::Plugin => "",
        }
    }
}

pub fn config_path(src: Source, home: &Path, workspace: Option<&Path>) -> PathBuf {
    match workspace {
        Some(w) => src
            .ws_dir()
            .iter()
            .fold(w.to_path_buf(), |p, s| p.join(s))
            .join(src.file()),
        None => src
            .dir()
            .iter()
            .fold(home.to_path_buf(), |p, s| p.join(s))
            .join(src.file()),
    }
}

fn read_obj(p: &Path) -> Option<Map<String, Value>> {
    match serde_json::from_str::<Value>(&fs::read_to_string(p).ok()?).ok()? {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

fn server_map(root: &Map<String, Value>, src: Source) -> Map<String, Value> {
    let v = match src {
        Source::Zcode => root.get("mcp").and_then(|m| m.get("servers")),
        Source::Agents => root.get("mcpServers"),
        Source::Plugin => None,
    };
    v.and_then(|v| v.as_object()).cloned().unwrap_or_default()
}

/// Legacy `enable` flag migrates to `enabled` (enabled=true is the default and not stored).
pub fn normalize_enabled(cfg: &Value) -> Value {
    let mut o = cfg.as_object().cloned().unwrap_or_default();
    if let Some(legacy) = o.remove("enable") {
        if !o.contains_key("enabled") && legacy == json!(false) {
            o.insert("enabled".into(), json!(false));
        }
    }
    Value::Object(o)
}
pub fn is_enabled(cfg: &Value) -> bool {
    cfg.get("enabled") != Some(&json!(false))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    pub name: String,
    pub config: Value,
    pub enabled: bool,
    pub source: Source,
    pub path: PathBuf,
}

pub fn read_servers(src: Source, home: &Path, workspace: Option<&Path>) -> Vec<Record> {
    // Plugin servers come from the plugin's own manifest, never from a config file this service owns.
    if src == Source::Plugin {
        return vec![];
    }
    let path = config_path(src, home, workspace);
    let Some(root) = read_obj(&path) else {
        return vec![];
    };
    server_map(&root, src)
        .into_iter()
        .filter(|(_, c)| c.is_object())
        .map(|(name, c)| {
            let config = normalize_enabled(&c);
            Record {
                name,
                enabled: is_enabled(&config),
                config,
                source: src,
                path: path.clone(),
            }
        })
        .collect()
}

/// Effective servers for a session: the project's own config wins over the user's on the same
/// (case-insensitive) name, zcode wins over agents within a scope, and the result is sorted by name.
/// Passing no workspace gives the user-scope list, which is what a caller with no session needs.
pub fn effective_servers(home: &Path, workspace: Option<&Path>) -> Vec<Record> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    let mut scopes: Vec<Option<&Path>> = vec![];
    if let Some(w) = workspace {
        scopes.push(Some(w));
    }
    scopes.push(None);
    for scope in scopes {
        for src in [Source::Zcode, Source::Agents] {
            for r in read_servers(src, home, scope) {
                if seen.insert(r.name.trim().to_lowercase()) {
                    out.push(r);
                }
            }
        }
    }
    // Servers a plugin ships run only after that plugin's MCP component was reviewed and allowed
    // (`bundles::Registry::approved_mcp`), and only where the name is free: a server the user declared
    // always wins over one a plugin brought. A plugin whose MCP component was not approved contributes
    // nothing here - its servers do not appear at all, rather than appearing disabled.
    let plugin_root = crate::plugins::plugin_storage_root(home, &crate::plugins::read_plugin_config(home));
    let mut plugin_seen: HashSet<String> = HashSet::new();
    let data_root = plugin_root.join("data");
    for (plugin_id, install_root, servers) in (crate::bundles::Registry { root: plugin_root }).approved_mcp_with_root() {
        let ctx = TemplateCtx {
            plugin_id: &plugin_id,
            root: &install_root,
            data: data_root.join(sanitize_plugin_id(&plugin_id)),
            working_dir: workspace,
            user_config_defaults: crate::bundles::manifest_user_config_defaults(&install_root),
        };
        for (name, cfg) in servers {
            let bare = name.trim().to_lowercase();
            // A server the user declared wins on the bare name: the plugin's is shadowed, not renamed
            // into something the user never asked for.
            if seen.contains(&bare) {
                continue;
            }
            // Qualified by plugin id, so two plugins may ship a server of the same name - including
            // one differing only in case - without either silently disappearing.
            let qualified = format!("{plugin_id}:{}", name.trim());
            if !plugin_seen.insert(qualified.to_lowercase()) {
                continue;
            }
            // A server whose variables cannot be resolved is not offered (reference mcp.ts:53-70
            // records an error diagnostic and omits it).
            let Ok(cfg) = resolve_server_config(&cfg, &ctx) else { continue };
            let config = normalize_enabled(&cfg);
            out.push(Record {
                name: qualified,
                enabled: is_enabled(&config),
                config,
                source: Source::Plugin,
                path: PathBuf::new(),
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// User-scope servers only (no session workspace).
pub fn effective_user_servers(home: &Path) -> Vec<Record> {
    effective_servers(home, None)
}

pub fn write_text_atomic(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let res = (|| {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        let mut f = opts.open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

/// Replace the server map in the zcode config, preserving every other key.
pub fn write_servers(
    src: Source,
    home: &Path,
    workspace: Option<&Path>,
    servers: Map<String, Value>,
) -> std::io::Result<()> {
    let path = config_path(src, home, workspace);
    let mut root = read_obj(&path).unwrap_or_default();
    match src {
        Source::Plugin => {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "a plugin's MCP servers are read-only: edit the plugin or its marketplace source",
            ))
        }
        Source::Agents => {
            root.insert("mcpServers".into(), Value::Object(servers));
        }
        Source::Zcode => {
            let mut mcp = root
                .get("mcp")
                .and_then(|m| m.as_object())
                .cloned()
                .unwrap_or_default();
            mcp.insert("servers".into(), Value::Object(servers));
            root.insert("mcp".into(), Value::Object(mcp));
        }
    }
    write_text_atomic(
        &path,
        &format!("{}\n", serde_json::to_string_pretty(&Value::Object(root))?),
    )
}

pub fn set_enabled(
    src: Source,
    home: &Path,
    workspace: Option<&Path>,
    name: &str,
    enabled: bool,
) -> std::io::Result<bool> {
    let path = config_path(src, home, workspace);
    let Some(root) = read_obj(&path) else {
        return Ok(false);
    };
    let mut map = server_map(&root, src);
    let Some(cfg) = map.get(name).cloned() else {
        return Ok(false);
    };
    let mut o = cfg.as_object().cloned().unwrap_or_default();
    o.remove("enable");
    o.remove("enabled");
    if !enabled {
        o.insert("enabled".into(), json!(false));
    }
    map.insert(name.to_string(), Value::Object(o));
    write_servers(src, home, workspace, map)?;
    Ok(true)
}

/// Remove a server by name.
pub fn remove_server(
    src: Source,
    home: &Path,
    workspace: Option<&Path>,
    name: &str,
) -> std::io::Result<bool> {
    let path = config_path(src, home, workspace);
    let Some(root) = read_obj(&path) else {
        return Ok(false);
    };
    let mut map = server_map(&root, src);
    if map.remove(name).is_none() {
        return Ok(false);
    }
    write_servers(src, home, workspace, map)?;
    Ok(true)
}

/// `saveMcpToUserDirectory`: upsert / delete / set-enabled on the zcode config (workspace when `project` is set).
pub fn save(home: &Path, project: Option<&Path>, action: &str, name: &str, config: Option<&Value>, enabled: Option<bool>) -> Result<(), String> {
    let ioe = |e: std::io::Error| e.to_string();
    match action {
        "set-enabled" => {
            let en = enabled.ok_or("Missing enabled value for MCP set-enabled action")?;
            set_enabled(Source::Zcode, home, project, name, en).map_err(ioe)?;
            Ok(())
        }
        "upsert" | "delete" => {
            let path = config_path(Source::Zcode, home, project);
            let root = read_obj(&path).unwrap_or_default();
            let mut map = server_map(&root, Source::Zcode);
            if action == "upsert" {
                let mut next = config.filter(|c| c.is_object()).ok_or("Missing MCP config for upsert action")?.clone();
                // `enabled` is a sibling of the config keys in the stored entry, and the settings form
                // edits only config. Replacing the entry wholesale would drop a stored disable and
                // silently re-enable a server the user turned off (a disabled server can still carry
                // credentials and a remote endpoint). Precedence: the call's `enabled` argument, then
                // an `enabled`/`enable` flag inside the incoming config, then the stored value.
                let stored_disabled = map.get(name).map(|c| !is_enabled(c)).unwrap_or(false);
                let incoming_flag = next.get("enabled").or_else(|| next.get("enable")).and_then(|v| v.as_bool());
                let keep_disabled = match (enabled, incoming_flag) {
                    (Some(e), _) => !e,
                    (None, Some(f)) => !f,
                    (None, None) => stored_disabled,
                };
                if let Some(o) = next.as_object_mut() {
                    o.remove("enable");
                    o.remove("enabled");
                    if keep_disabled {
                        o.insert("enabled".into(), json!(false));
                    }
                }
                map.insert(name.to_string(), next);
            } else {
                map.remove(name);
            }
            write_servers(Source::Zcode, home, project, map).map_err(ioe)
        }
        other => Err(format!("unknown action {other}")),
    }
}

fn norm(p: &str) -> String { p.replace('\\', "/").trim_end_matches('/').to_string() }

/// Relative path when `candidate` equals or lies within `base` (separator and case-insensitive on drive letters).
pub fn relative_if_within(base: Option<&str>, candidate: &str) -> Option<String> {
    let b = norm(base?.trim());
    let c = norm(candidate);
    if b.is_empty() { return None }
    if c == b { return Some(String::new()) }
    let prefix = format!("{b}/");
    let (cl, pl) = (c.to_lowercase(), prefix.to_lowercase());
    let win = b.as_bytes().get(1) == Some(&b':');
    if (win && cl.starts_with(&pl)) || c.starts_with(&prefix) { Some(c[prefix.len()..].to_string()) } else { None }
}

fn join_remote(base: &str, rel: &str) -> String {
    let win = base.as_bytes().get(1) == Some(&b':') || base.contains('\\');
    let b = norm(base);
    let j = if rel.is_empty() { b } else { format!("{b}/{rel}") };
    if win { j.replace('/', "\\") } else { j }
}

pub fn is_filesystem_server(name: &str, cfg: &Value) -> bool {
    let n = name.trim().to_lowercase();
    if matches!(n.as_str(), "filesystem" | "file-system" | "fs") { return true }
    let mut hay = vec![cfg.get("command").and_then(|c| c.as_str()).unwrap_or("").to_string()];
    hay.extend(cfg.get("args").and_then(|a| a.as_array()).into_iter().flatten().filter_map(|a| a.as_str().map(String::from)));
    let h = hay.join(" ").to_lowercase();
    h.contains("@modelcontextprotocol/server-filesystem") || h.contains("mcp-server-filesystem")
}

fn is_stdio(cfg: &Value) -> bool {
    let t = cfg.get("type").and_then(|t| t.as_str()).map(|s| s.trim().to_lowercase()).unwrap_or_default();
    (t.is_empty() && cfg.get("command").and_then(|c| c.as_str()).is_some_and(|c| !c.trim().is_empty())) || t == "stdio"
}

pub struct RewritePaths<'a> { pub local_home: &'a str, pub local_ws: Option<&'a str>, pub remote_home: &'a str, pub remote_ws: Option<&'a str> }

/// Rewrite filesystem-server path args from the local machine to the remote one.
pub fn rewrite_filesystem_config(name: &str, cfg: &Value, p: &RewritePaths) -> Value {
    if !is_stdio(cfg) || !is_filesystem_server(name, cfg) { return cfg.clone() }
    let Some(args) = cfg.get("args").and_then(|a| a.as_array()) else { return cfg.clone() };
    let new: Vec<Value> = args.iter().map(|a| {
        let Some(s) = a.as_str() else { return a.clone() };
        if let (Some(rel), Some(rw)) = (relative_if_within(p.local_ws, s), p.remote_ws.filter(|r| !r.trim().is_empty())) { return json!(join_remote(rw, &rel)) }
        if let Some(rel) = relative_if_within(Some(p.local_home), s) { return json!(join_remote(p.remote_home, &rel)) }
        a.clone()
    }).collect();
    let mut o = cfg.as_object().cloned().unwrap_or_default();
    o.insert("args".into(), Value::Array(new));
    Value::Object(o)
}

/// `importMcpServers`: add servers missing by name (case-insensitive); existing ones are skipped. Returns per-server results.
pub fn import(home: &Path, servers: &[Value], local_home: &str, local_ws: Option<&str>, remote_ws: Option<&str>) -> std::io::Result<Vec<Value>> {
    let target = config_path(Source::Zcode, home, None);
    let mut map = read_obj(&target).map(|r| server_map(&r, Source::Zcode)).unwrap_or_default();
    let mut existing: std::collections::HashMap<String, PathBuf> = effective_user_servers(home).into_iter().map(|r| (r.name.trim().to_lowercase(), r.path)).collect();
    let home_s = home.to_string_lossy().to_string();
    let mut out = vec![];
    let mut changed = false;
    for s in servers {
        let name = s.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
        let p = target.to_string_lossy();
        if name.is_empty() { out.push(json!({"name": name, "status": "failed", "path": p, "error": "missing name"})); continue }
        if map.contains_key(&name) { out.push(json!({"name": name, "status": "skipped", "path": p})); continue }
        if let Some(ep) = existing.get(&name.trim().to_lowercase()) { out.push(json!({"name": name, "status": "skipped", "path": ep.to_string_lossy()})); continue }
        let Some(cfg) = s.get("config").filter(|c| c.is_object()) else { out.push(json!({"name": name, "status": "failed", "path": p, "error": "missing config"})); continue };
        let mut cfg = normalize_enabled(cfg);
        let en = s.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
        if let Some(o) = cfg.as_object_mut() { o.remove("enabled"); if !en { o.insert("enabled".into(), json!(false)); } }
        let cfg = rewrite_filesystem_config(&name, &cfg, &RewritePaths { local_home, local_ws, remote_home: &home_s, remote_ws });
        map.insert(name.clone(), cfg);
        existing.insert(name.trim().to_lowercase(), target.clone());
        out.push(json!({"name": name, "status": "synced", "path": p}));
        changed = true;
    }
    if changed { write_servers(Source::Zcode, home, None, map)?; }
    Ok(out)
}

/// `Some(message)` when the config file exists but cannot be read or parsed. `read_obj` folds that
/// case into "no servers", which on screen is indistinguishable from "you have none"; callers that
/// show a status need to tell them apart.
pub fn config_error(src: Source, home: &Path, workspace: Option<&Path>) -> Option<String> {
    let path = config_path(src, home, workspace);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(format!("{}: {e}", path.display())),
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(_)) => None,
        Ok(_) => Some(format!("{}: not a JSON object", path.display())),
        Err(e) => Some(format!("{}: {e}", path.display())),
    }
}

// ---- plugin MCP variable expansion -------------------------------------------------------------
// Mirrors apps/zcode-cli/packages/adapters/src/plugins/mcp.ts:185-303 (resolveMcpServerConfig) and
// :392-454 (resolveTemplate); data path from adapters/src/plugins/index.ts:141,181; id sanitising
// from helpers.ts:14-16.

/// helpers.ts:14-16 `sanitizePluginId`.
pub fn sanitize_plugin_id(id: &str) -> String {
    id.chars().map(|c| if c.is_ascii_alphanumeric() || "_.@-".contains(c) { c } else { '-' }).collect()
}

struct TemplateCtx<'a> {
    plugin_id: &'a str,
    root: &'a Path,
    data: PathBuf,
    /// The session workspace. The reference always has one (mcp.ts:48-50); a caller with no session
    /// (the status screen) has none, and `${ZCODE_PROJECT_DIR}` is then left as written.
    working_dir: Option<&'a Path>,
    user_config_defaults: Map<String, Value>,
}

/// mcp.ts:397-453. `Err` is the reference's PluginVariableError.
fn resolve_template(v: &str, c: &TemplateCtx, allow_sensitive: bool) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = v;
    while let Some(i) = rest.find("${") {
        let after = &rest[i + 2..];
        // TEMPLATE_PATTERN = /\$\{([^}]+)\}/g: a name is one or more non-`}` chars then `}`.
        let Some(j) = after.find('}').filter(|j| *j > 0) else {
            out.push_str(&rest[..i + 2]);
            rest = after;
            continue;
        };
        let name = &after[..j];
        out.push_str(&rest[..i]);
        let whole = &rest[i..i + 2 + j + 1];
        match name {
            "CLAUDE_PLUGIN_ROOT" | "ZCODE_PLUGIN_ROOT" => out.push_str(&c.root.to_string_lossy()),
            "CLAUDE_PLUGIN_DATA" | "ZCODE_PLUGIN_DATA" => out.push_str(&c.data.to_string_lossy()),
            "CLAUDE_PROJECT_DIR" | "ZCODE_PROJECT_DIR" => match c.working_dir {
                Some(w) => out.push_str(&w.to_string_lossy()),
                None => out.push_str(whole),
            },
            "CLAUDE_CODE_SESSION_ID" | "CLAUDE_SESSION_ID" | "ZCODE_SESSION_ID" => {
                return Err(format!("Plugin variable requires a runtime session context: {name}"))
            }
            "CLAUDE_SKILL_DIR" | "ZCODE_SKILL_DIR" => {
                return Err(format!("Plugin variable requires a skill context: {name}"))
            }
            _ if name.starts_with("user_config.") => {
                let key = &name["user_config.".len()..];
                match c.user_config_defaults.get(key) {
                    Some(Value::String(s)) => out.push_str(s),
                    Some(x) if !x.is_null() && !x.is_object() && !x.is_array() => out.push_str(&x.to_string()),
                    _ => return Err(format!("Missing plugin user_config value: {key}")),
                }
            }
            _ if name.starts_with("ZCODE_") => match std::env::var(name) {
                Ok(e) => out.push_str(&e),
                Err(_) => return Err(format!("Missing environment variable: {name}")),
            },
            _ if allow_sensitive && is_env_name(name) => match std::env::var(name) {
                Ok(e) => out.push_str(&e),
                Err(_) => return Err(format!("Missing environment variable: {name}")),
            },
            _ => out.push_str(whole),
        }
        rest = &rest[i + 2 + j + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

fn is_env_name(n: &str) -> bool {
    let mut ch = n.chars();
    matches!(ch.next(), Some(c) if c.is_ascii_alphabetic() || c == '_') && ch.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// mcp.ts:215-262 for stdio (env defaults :223-235, plugin id :239, command/args/cwd :243-252) and
/// :296-301 for the remote transports (url and headers; oauth is not carried by this port).
fn resolve_server_config(server: &Value, c: &TemplateCtx) -> Result<Value, String> {
    let mut o = server.as_object().cloned().ok_or("MCP server config must be an object")?;
    let ty = match o.get("type").and_then(Value::as_str) {
        Some(t) => t.to_string(),
        None => if o.get("command").map_or(false, Value::is_string) { "stdio".into() } else { "http".into() },
    };
    if !["stdio", "http", "sse"].contains(&ty.as_str()) {
        return Err(format!("Unsupported MCP transport: {ty}"));
    }
    let s = |v: &str, sensitive: bool| resolve_template(v, c, sensitive);
    if ty == "stdio" {
        let command = o.get("command").and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or("stdio MCP server requires command")?.to_string();
        let wd = c.working_dir.map(|w| w.to_string_lossy().to_string());
        let mut env: Vec<(String, Value)> = vec![];
        let mut put = |k: &str, v: Value| {
            env.retain(|(x, _)| x != k);
            env.push((k.to_string(), v));
        };
        let root = c.root.to_string_lossy().to_string();
        let data = c.data.to_string_lossy().to_string();
        if let Some(w) = &wd {
            put("CLAUDE_PROJECT_DIR", json!(w));
            put("ZCODE_PROJECT_DIR", json!(w));
        }
        put("ZCODE_PLUGIN_DATA", json!(data));
        put("ZCODE_PLUGIN_ROOT", json!(root));
        put("CLAUDE_PLUGIN_DATA", json!(data));
        put("CLAUDE_PLUGIN_ROOT", json!(root));
        if let Some(e) = o.get("env").and_then(Value::as_object) {
            for (k, v) in e {
                if v.is_string() {
                    put(k, v.clone());
                }
            }
        }
        let mut resolved = Map::new();
        for (k, v) in env {
            resolved.insert(k, json!(s(v.as_str().unwrap_or(""), true)?));
        }
        // mcp.ts:239 - the plugin's identity is written last, so the manifest cannot override it.
        resolved.insert("ZCODE_PLUGIN_ID".into(), json!(c.plugin_id));
        o.insert("command".into(), json!(s(&command, false)?));
        if let Some(a) = o.get("args").and_then(Value::as_array) {
            let args: Result<Vec<Value>, String> = a.iter().filter_map(Value::as_str).map(|x| s(x, false).map(Value::from)).collect();
            o.insert("args".into(), Value::Array(args?));
        }
        if let Some(cwd) = o.get("cwd").and_then(Value::as_str) {
            let r = s(cwd, false)?;
            o.insert("cwd".into(), json!(r));
        }
        o.insert("env".into(), Value::Object(resolved));
    } else {
        let url = o.get("url").and_then(Value::as_str).filter(|x| !x.is_empty()).ok_or(format!("{ty} MCP server requires url"))?.to_string();
        o.insert("url".into(), json!(s(&url, false)?));
        if let Some(h) = o.get("headers").and_then(Value::as_object) {
            let mut r = Map::new();
            for (k, v) in h {
                if let Some(x) = v.as_str() {
                    r.insert(k.clone(), json!(s(x, true)?));
                }
            }
            o.insert("headers".into(), Value::Object(r));
        }
    }
    Ok(Value::Object(o))
}
