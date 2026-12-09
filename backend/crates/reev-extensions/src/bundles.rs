//! Plugins as installable bundles: manifest, component discovery, local registry (install/uninstall/enable).
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const MANIFESTS: &[&str] = &[".zcode-plugin/plugin.json", ".claude-plugin/plugin.json", ".codex-plugin/plugin.json"];

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest { pub name: String, pub version: String, pub description: String }

pub fn read_manifest(root: &Path) -> Result<Manifest, String> {
    for m in MANIFESTS {
        let p = root.join(m);
        let Ok(t) = fs::read_to_string(&p) else { continue };
        let v: Value = serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))?;
        let name = v.get("name").and_then(|n| n.as_str()).map(str::trim).filter(|n| !n.is_empty()).ok_or("manifest needs a name")?;
        if name.contains(['/', '\\']) || name.starts_with('.') { return Err("invalid plugin name".into()) }
        let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        return Ok(Manifest { name: name.to_string(), version: if g("version").is_empty() { "0.0.0".into() } else { g("version") }, description: g("description") });
    }
    Err("no plugin manifest found".into())
}

/// Components a bundle contributes: skills, agents, commands, hooks, MCP servers, rules.
///
/// `agents` and `commands` are projected from `component_groups` - the enumeration the detail card
/// draws and the loaders produce - so a count or a name read here cannot disagree with what the card
/// shows or with what actually loads. They used to be a flat `read_dir` of the two directories, which
/// counted any subdirectory as a component and could not see anything the loader reaches through a
/// manifest entry, so this payload described components the runtime never loaded and named the ones it
/// did load differently from every other surface.
///
/// `skills`, `rules`, `hooks` and `mcp` keep their own sources: skills already walk the loader's paths,
/// hooks and mcp read the same files the loader reads (bundle_hooks / bundle_mcp), and rules has no
/// loader at all - nothing in the runtime reads a plugin's rules/ directory - so it stays the raw
/// listing rather than being dropped or invented as a group.
pub fn components(root: &Path) -> Value {
    let list = |d: &str, ext: Option<&str>| -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(root.join(d)).into_iter().flatten().flatten()
            .filter(|e| ext.is_none_or(|x| e.path().extension().is_some_and(|y| y == x)) || e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    };
    let groups = component_groups(root);
    let names = |kind: &str| -> Vec<Value> {
        groups
            .iter()
            .find(|g| g["kind"] == kind)
            .and_then(|g| g["items"].as_array())
            .map(|items| items.iter().map(|i| i["name"].clone()).collect())
            .unwrap_or_default()
    };
    json!({
        "skills": crate::skills::walk_skill_paths(&root.join("skills")).len(),
        "agents": names("agent"),
        "commands": names("command"),
        "rules": list("rules", Some("md")),
        "hooks": root.join("hooks/hooks.json").exists() || root.join("hooks.json").exists(),
        "mcp": root.join(".mcp.json").exists() || root.join("mcp.json").exists() || !bundle_mcp(root).is_empty(),
    })
}

/// Components a bundle contributes, in the shape the plugin detail's component card consumes: one group per
/// kind, each with the authoritative count and one item per component (the reference's
/// packages/ui/src/settings/PluginComponentGroups.tsx:7-22 - `{kind, count, items:[{name, description}]}`).
///
/// A kind the bundle does not contribute is ABSENT, not an empty group. "This plugin ships no MCP servers" and
/// "we could not read its MCP servers" are different facts, and a card that draws them the same is lying about
/// one of them. Kinds we have no producer for (`lsp`) are therefore absent too, never invented.
///
/// Cost: one small file read per component - the SKILL.md the walk has already located, the frontmatter of each
/// agent and command - plus one JSON read each for hooks and MCP servers. No recursion beyond the existing
/// skill walk, no network, nothing cached.
pub fn component_groups(root: &Path) -> Vec<Value> {
    let by_name = |a: &Value, b: &Value| {
        a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or(""))
    };
    // Groups come out in the reference's fixed kind order (packages/ui/src/settings/pluginManagedResourceGroups.ts:22-28:
    // agent, command, skill, hook, mcp), not in discovery order, so the card reads the same way on
    // every plugin. A kind with nothing in it is absent, never an empty group.
    let plugin = crate::plugins::PluginRoot::at(root);
    let plugin_name = read_manifest(root).map(|m| m.name).unwrap_or_default();
    let mut groups: Vec<Value> = vec![];

    // Agents: the runtime's own discovery. agent_roots() is `<root>/agents` plus the manifest entries,
    // collect_agent_md_paths walks it recursively, and parse_subagent is the parser the loader uses -
    // so an agent the card lists is an agent the Agent tool offers, and one the loader rejects with a
    // diagnostic is not drawn as a card row.
    //
    // The name shown is the one dispatch accepts, not the frontmatter's bare name:
    // discover_plugin_agents renames every plugin agent to "pluginName:agentName" (subagents.rs:511)
    // and only adds a bare alias when that bare name is unique across every plugin and unreserved
    // (:531-537), with a diagnostic telling the reader to use the qualified form otherwise (:540-548).
    // A card that printed the bare name would name something that sometimes does not resolve.
    let mut agents: Vec<Value> = vec![];
    let mut seen: std::collections::HashSet<std::path::PathBuf> = Default::default();
    for r in plugin.agent_roots() {
        for p in crate::subagents::collect_agent_md_paths(&r, true) {
            // One file can be reached twice when a manifest entry points inside <root>/agents, so
            // identity is the canonical path and not the string the walk happened to build.
            let key = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if !seen.insert(key) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else { continue };
            if let crate::subagents::Parsed::Agent(a) =
                crate::subagents::parse_subagent(&text, &p.to_string_lossy(), "plugin")
            {
                let bare = a["name"].as_str().unwrap_or("");
                let name = if plugin_name.is_empty() {
                    bare.to_string()
                } else {
                    format!("{plugin_name}:{bare}")
                };
                agents.push(json!({"name": name, "description": a["description"]}));
            }
        }
    }
    agents.sort_by(by_name);
    if !agents.is_empty() {
        // Two different files can declare the same name. The runtime loads both under that one
        // qualified name and only withholds the bare alias (subagents.rs:531-548), so the rows stay -
        // dropping them would hide agents that do load - and the repeated names are recorded here so
        // the collision is visible rather than looking like a card that lost a row.
        let mut duplicate_names: Vec<Value> = vec![];
        for w in agents.windows(2) {
            if w[0]["name"] == w[1]["name"] && duplicate_names.iter().all(|d| d != &w[0]["name"]) {
                duplicate_names.push(w[0]["name"].clone());
            }
        }
        let mut g = json!({"kind": "agent", "count": agents.len(), "items": agents});
        if !duplicate_names.is_empty() {
            g["duplicateNames"] = json!(duplicate_names);
        }
        groups.push(g);
    }

    // Commands: command_roots() and the slash catalog's own walk, so a command the card lists is a
    // command you can type. The name keeps the leading "/" the parser produces, which is the form the
    // reference draws too (settings/CommandsSection.tsx:242) and the form its own filename builder
    // assumes (:212 strips a leading slash before appending .md).
    let mut cmds: Vec<Value> = vec![];
    let mut seen_cmd: std::collections::HashSet<std::path::PathBuf> = Default::default();
    for r in plugin.command_roots() {
        for c in crate::commands::list_commands(&r, &std::collections::HashSet::new()) {
            let path = c["filePath"].as_str().unwrap_or("");
            let key = fs::canonicalize(path).unwrap_or_else(|_| std::path::PathBuf::from(path));
            if !seen_cmd.insert(key) {
                continue;
            }
            cmds.push(json!({
                "name": c["name"].as_str().unwrap_or(""),
                "description": c["description"].as_str().unwrap_or(""),
            }));
        }
    }
    cmds.sort_by(by_name);
    if !cmds.is_empty() {
        groups.push(json!({"kind": "command", "count": cmds.len(), "items": cmds}));
    }

    // walk_skill_paths is the loader's own walk (skills.rs:59 pushes the SKILL.md path itself), so the
    // paths it yields are read as files - joining the name again would ask for
    // ".../SKILL.md/SKILL.md", fail, and leave every bundle describing zero skills without saying so.
    let mut skills: Vec<Value> = crate::skills::walk_skill_paths(&root.join("skills"))
        .into_iter()
        .filter_map(|p| {
            let text = fs::read_to_string(&p).ok()?;
            let s = crate::skills::parse_skill(&text, &p, "plugin");
            Some(json!({"name": s.name, "description": s.description}))
        })
        .collect();
    skills.sort_by(by_name);
    if !skills.is_empty() {
        groups.push(json!({"kind": "skill", "count": skills.len(), "items": skills}));
    }

    if let Some(cfg) = bundle_hooks(root) {
        let items: Vec<Value> = crate::hooks::from_legacy(&cfg, "plugin", "plugin")
            .into_iter()
            .map(|h| {
                let event = h["event"].as_str().unwrap_or("");
                let command = h["command"].as_str().unwrap_or("");
                // Runnable is a fact about the handler, not about the field we happen to print: an http,
                // prompt or builtin handler runs without a command line.
                let runnable = !command.is_empty()
                    || h.get("url").is_some()
                    || h.get("prompt").is_some()
                    || h.get("builtin").is_some();
                let mut o = json!({
                    "name": event,
                    "description": command,
                    "event": event,
                    "command": command,
                    "runnable": runnable,
                });
                if let Some(m) = h.get("matcher") {
                    o["matcher"] = m.clone();
                }
                o
            })
            .collect();
        if !items.is_empty() {
            groups.push(json!({"kind": "hook", "count": items.len(), "items": items}));
        }
    }

    let mcp = bundle_mcp(root);
    if !mcp.is_empty() {
        let mut items: Vec<Value> = mcp
            .iter()
            .map(|(name, cfg)| {
                let d = cfg
                    .get("url")
                    .and_then(|v| v.as_str())
                    .or_else(|| cfg.get("command").and_then(|v| v.as_str()))
                    .unwrap_or("");
                json!({"name": name, "description": d})
            })
            .collect();
        items.sort_by(by_name);
        groups.push(json!({"kind": "mcp", "count": items.len(), "items": items}));
    }

    groups
}

/// Hook config shipped by the bundle (`hooks/hooks.json` or `hooks.json`).
pub fn bundle_hooks(root: &Path) -> Option<Value> {
    for p in ["hooks/hooks.json", "hooks.json"] { if let Ok(t) = fs::read_to_string(root.join(p)) { return serde_json::from_str(&t).ok() } }
    None
}
/// MCP servers shipped by the bundle: the `.mcp.json` / `mcp.json` file, then the manifest's own
/// `mcpServers`, which wins on a shared name.
///
/// Reference: apps/zcode-cli/packages/adapters/src/plugins/mcp.ts:23-30 (`{ ...fromFile, ...fromManifest }`),
/// :80-106 (the manifest value is a path inside the plugin root, a list of those, or the map itself),
/// :130-148 (a `mcpServers` key is unwrapped, otherwise the object is the map; non-object entries
/// are dropped). A path that leaves the plugin root is refused (helpers.ts:6-12 `resolveInside`).
pub fn bundle_mcp(root: &Path) -> serde_json::Map<String, Value> {
    let mut out = serde_json::Map::new();
    for p in [".mcp.json", "mcp.json"] {
        if let Ok(t) = fs::read_to_string(root.join(p)) {
            if let Ok(v @ Value::Object(_)) = serde_json::from_str::<Value>(&t) {
                out.extend(mcp_shape(&v));
                break;
            }
        }
    }
    if let Some(spec) = manifest_value(root).and_then(|m| m.get("mcpServers").cloned()) {
        out.extend(mcp_spec(root, &spec));
    }
    out
}

fn mcp_shape(v: &Value) -> serde_json::Map<String, Value> {
    let Some(o) = v.as_object() else { return Default::default() };
    let servers = o.get("mcpServers").and_then(|m| m.as_object()).unwrap_or(o);
    servers.iter().filter(|(_, c)| c.is_object()).map(|(k, c)| (k.clone(), c.clone())).collect()
}

fn mcp_spec(root: &Path, spec: &Value) -> serde_json::Map<String, Value> {
    match spec {
        Value::String(rel) => {
            let r = Path::new(rel);
            if r.is_absolute() || r.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
                return Default::default();
            }
            fs::read_to_string(root.join(r)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| mcp_shape(&v)).unwrap_or_default()
        }
        Value::Array(items) => items.iter().flat_map(|i| mcp_spec(root, i)).collect(),
        Value::Object(_) => mcp_shape(spec),
        _ => Default::default(),
    }
}

/// `userConfig.<key>.default` values (mcp.ts:177-183): what `${user_config.key}` falls back to when
/// the port has no option values to offer.
pub(crate) fn manifest_user_config_defaults(root: &Path) -> serde_json::Map<String, Value> {
    manifest_value(root)
        .and_then(|m| m.get("userConfig").and_then(|u| u.as_object()).cloned())
        .map(|u| u.into_iter().filter_map(|(k, o)| o.get("default").filter(|d| d.is_string() || d.is_number() || d.is_boolean()).map(|d| (k, d.clone()))).collect())
        .unwrap_or_default()
}

/// The manifest as JSON, from the first of the manifest paths that exists (`read_manifest` order).
fn manifest_value(root: &Path) -> Option<Value> {
    MANIFESTS.iter().find_map(|m| fs::read_to_string(root.join(m)).ok()).and_then(|t| serde_json::from_str(&t).ok())
}

pub(crate) fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let n = e.file_name();
        if n == ".git" || n == "node_modules" { continue }
        let t = e.file_type()?;
        if t.is_dir() { copy_tree(&e.path(), &dst.join(&n))? } else if t.is_file() { fs::copy(e.path(), dst.join(&n))?; }
    }
    Ok(())
}

/// Local registry at `<storage>/plugins`: `installed_plugins.json` + `cache/<marketplace>/<name>/<version>`.
pub struct Registry { pub root: PathBuf }
impl Registry {
    fn file(&self) -> PathBuf { self.root.join("installed_plugins.json") }
    fn load(&self) -> Vec<Value> {
        fs::read_to_string(self.file()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.get("plugins").and_then(|p| p.as_array().cloned())).unwrap_or_default()
    }
    fn save(&self, plugins: Vec<Value>) -> std::io::Result<()> {
        fs::create_dir_all(&self.root)?;
        crate::mcp::write_text_atomic(&self.file(), &serde_json::to_string_pretty(&json!({"plugins": plugins}))?)
    }
    pub fn list(&self) -> Vec<Value> { self.load() }
    /// Install from a local directory into the cache; replaces an older version of the same id.
    pub fn install_local(&self, src: &Path, marketplace: &str) -> Result<Value, String> {
        let m = read_manifest(src)?;
        if marketplace.is_empty() || marketplace.contains(['/', '\\']) || marketplace.starts_with('.') { return Err("invalid marketplace".into()) }
        let dest = self.root.join("cache").join(marketplace).join(&m.name).join(&m.version);
        if dest.exists() { fs::remove_dir_all(&dest).map_err(|e| e.to_string())? }
        copy_tree(src, &dest).map_err(|e| e.to_string())?;
        let id = format!("{}@{}", m.name, marketplace);
        let rec = json!({"id": id, "marketplace": marketplace, "version": m.version, "installPath": dest.to_string_lossy(), "enabled": true,
            "review": {"executable": exec_summary(&dest), "allow": {"hooks": false, "mcp": false, "scripts": false}, "reviewed": false}});
        let mut all = self.load();
        all.retain(|p| p["id"] != rec["id"]);
        all.push(rec.clone());
        self.save(all).map_err(|e| e.to_string())?;
        Ok(rec)
    }
    /// Atomic install of a pre-staged plugin tree (remote installer): rename over a backup,
    /// rollback on failure. Returns the registry record with the install report merged in.
    pub fn install_staged(&self, staged: &Path, marketplace: &str, report: Value) -> Result<Value, String> {
        let m = read_manifest(staged)?;
        if marketplace.is_empty() || marketplace.contains(['/', '\\']) || marketplace.starts_with('.') { return Err("invalid marketplace".into()) }
        let dest = self.root.join("cache").join(marketplace).join(&m.name).join(&m.version);
        crate::plugin_install::atomic_replace(staged, &dest)?;
        let id = format!("{}@{}", m.name, marketplace);
        let mut rec = json!({"id": id, "marketplace": marketplace, "version": m.version, "installPath": dest.to_string_lossy(), "enabled": true,
            "review": {"executable": exec_summary(&dest), "allow": {"hooks": false, "mcp": false, "scripts": false}, "reviewed": false}});
        rec["install"] = report;
        let mut all = self.load();
        all.retain(|p| p["id"] != rec["id"]);
        all.push(rec.clone());
        self.save(all).map_err(|e| e.to_string())?;
        Ok(rec)
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> std::io::Result<bool> {
        let mut all = self.load();
        let Some(p) = all.iter_mut().find(|p| p["id"] == id) else { return Ok(false) };
        p["enabled"] = json!(enabled);
        self.save(all)?;
        Ok(true)
    }
    pub fn uninstall(&self, id: &str, remove_cache: bool) -> std::io::Result<bool> {
        let mut all = self.load();
        let Some(i) = all.iter().position(|p| p["id"] == id) else { return Ok(false) };
        let rec = all.remove(i);
        if remove_cache {
            if let Some(ip) = rec["installPath"].as_str() {
                let ip = Path::new(ip);
                if ip.starts_with(self.root.join("cache")) { let _ = fs::remove_dir_all(ip); }
            }
        }
        self.save(all)?;
        Ok(true)
    }
    /// Approve or revoke one executable kind ("hooks" | "mcp" | "scripts"). Marks the bundle reviewed.
    pub fn set_allow(&self, id: &str, kind: &str, allow: bool) -> Result<bool, String> {
        if !["hooks", "mcp", "scripts"].contains(&kind) { return Err(format!("unknown kind {kind}")) }
        let mut all = self.load();
        let Some(p) = all.iter_mut().find(|p| p["id"] == id) else { return Ok(false) };
        p["review"]["allow"][kind] = json!(allow);
        p["review"]["reviewed"] = json!(true);
        self.save(all).map_err(|e| e.to_string())?;
        Ok(true)
    }
    fn allowed(p: &Value, kind: &str) -> bool { p["enabled"] != false && p["review"]["allow"][kind] == true }
    /// Hooks of enabled bundles whose hooks were approved.
    pub fn approved_hooks(&self) -> Vec<Value> {
        self.load().iter().filter(|p| Self::allowed(p, "hooks")).filter_map(|p| p["installPath"].as_str().and_then(|i| bundle_hooks(Path::new(i)))).collect()
    }
    /// MCP servers of enabled bundles whose MCP was approved, keyed `server` (already namespaced by caller if desired).
    pub fn approved_mcp(&self) -> serde_json::Map<String, Value> {
        let mut out = serde_json::Map::new();
        for p in self.load().iter().filter(|p| Self::allowed(p, "mcp")) {
            if let Some(i) = p["installPath"].as_str() { out.extend(bundle_mcp(Path::new(i))); }
        }
        out
    }
    /// MCP servers of enabled bundles whose MCP was approved, grouped by plugin id: a caller that
    /// surfaces them must be able to tell two plugins' servers apart instead of merging them into one
    /// map keyed by bare server name.
    pub fn approved_mcp_by_plugin(&self) -> Vec<(String, serde_json::Map<String, Value>)> {
        self.approved_mcp_with_root().into_iter().map(|(id, _, m)| (id, m)).collect()
    }
    /// Same, with each plugin's install root: the root is what `${ZCODE_PLUGIN_ROOT}` expands to.
    pub fn approved_mcp_with_root(&self) -> Vec<(String, PathBuf, serde_json::Map<String, Value>)> {
        self.load()
            .iter()
            .filter(|p| Self::allowed(p, "mcp"))
            .filter_map(|p| {
                let id = p["id"].as_str()?.to_string();
                let root = Path::new(p["installPath"].as_str()?);
                Some((id, root.to_path_buf(), bundle_mcp(root)))
            })
            .collect()
    }
    /// Enabled bundles' roots.
    pub fn enabled_roots(&self) -> Vec<PathBuf> {
        self.load().iter().filter(|p| p["enabled"] != false).filter_map(|p| p["installPath"].as_str().map(PathBuf::from)).collect()
    }
}

/// What a reviewer must see before allowing a bundle to run code.
pub fn exec_summary(root: &Path) -> Value {
    let hooks = bundle_hooks(root).is_some();
    let mcp: Vec<String> = bundle_mcp(root).keys().cloned().collect();
    let mut scripts = vec![];
    fn walk(d: &Path, root: &Path, out: &mut Vec<String>, depth: usize) {
        if depth > 6 { return }
        let Ok(rd) = fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, root, out, depth + 1) }
            else if matches!(p.extension().and_then(|x| x.to_str()), Some("sh" | "py" | "js" | "mjs" | "ts" | "ps1" | "bat"))
                || fs::metadata(&p).map(|m| { use std::os::unix::fs::PermissionsExt; m.permissions().mode() & 0o111 != 0 }).unwrap_or(false) {
                out.push(p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string());
            }
        }
    }
    walk(root, root, &mut scripts, 0);
    scripts.sort();
    json!({"hooks": hooks, "mcpServers": mcp, "scripts": scripts})
}
