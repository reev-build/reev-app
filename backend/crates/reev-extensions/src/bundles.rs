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
pub fn components(root: &Path) -> Value {
    let list = |d: &str, ext: Option<&str>| -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(root.join(d)).into_iter().flatten().flatten()
            .filter(|e| ext.is_none_or(|x| e.path().extension().is_some_and(|y| y == x)) || e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    };
    json!({
        "skills": crate::skills::walk_skill_paths(&root.join("skills")).len(),
        "agents": list("agents", Some("md")),
        "commands": list("commands", Some("md")),
        "rules": list("rules", Some("md")),
        "hooks": root.join("hooks/hooks.json").exists() || root.join("hooks.json").exists(),
        "mcp": root.join(".mcp.json").exists() || root.join("mcp.json").exists(),
    })
}

/// Hook config shipped by the bundle (`hooks/hooks.json` or `hooks.json`).
pub fn bundle_hooks(root: &Path) -> Option<Value> {
    for p in ["hooks/hooks.json", "hooks.json"] { if let Ok(t) = fs::read_to_string(root.join(p)) { return serde_json::from_str(&t).ok() } }
    None
}
/// MCP servers shipped by the bundle (`.mcp.json` / `mcp.json`, `mcpServers` map or bare map).
pub fn bundle_mcp(root: &Path) -> serde_json::Map<String, Value> {
    for p in [".mcp.json", "mcp.json"] {
        if let Ok(t) = fs::read_to_string(root.join(p)) {
            if let Ok(Value::Object(o)) = serde_json::from_str::<Value>(&t) {
                return o.get("mcpServers").and_then(|m| m.as_object()).cloned().unwrap_or(o);
            }
        }
    }
    Default::default()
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
        self.load()
            .iter()
            .filter(|p| Self::allowed(p, "mcp"))
            .filter_map(|p| {
                let id = p["id"].as_str()?.to_string();
                let root = Path::new(p["installPath"].as_str()?);
                Some((id, bundle_mcp(root)))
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
