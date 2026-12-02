//! Plugin sync (port of `plugin-sync/pluginSyncService.ts`): list user inline-plugin candidates, check what a remote
//! already has, export selected plugins as tar.gz, import an archive without overwriting. Import is all-or-nothing per
//! plugin: staged copy, rename into place, then register the dir in `~/.zcode/cli/config.json`; a failed registration
//! removes the directory again so a retry is not mistaken for "already installed".
use crate::{archive, mcp::write_text_atomic};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}};

pub const MAX_ARCHIVE: u64 = 50 * 1024 * 1024;
pub const METADATA_PATH: &str = ".zcode-plugin-sync.json";
const MANIFESTS: [[&str; 2]; 3] = [[".zcode-plugin", "plugin.json"], [".claude-plugin", "plugin.json"], [".codex-plugin", "plugin.json"]];

pub(crate) struct TmpDir(pub(crate) PathBuf);
impl TmpDir {
    pub(crate) fn new() -> Result<Self, String> {
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let p = std::env::temp_dir().join(format!("reev-plugin-sync-{}-{t}-{n}", std::process::id()));
        fs::create_dir_all(&p).map_err(|e| e.to_string())?;
        Ok(TmpDir(p))
    }
}
impl Drop for TmpDir { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

pub fn config_path(home: &Path) -> PathBuf { home.join(".zcode").join("cli").join("config.json") }
pub fn plugin_root(home: &Path) -> PathBuf { home.join(".zcode").join("plugins") }

pub(crate) fn hash(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
fn id_key(id: &str) -> String { id.trim().to_lowercase() }
fn norm_id(id: &str) -> Result<String, String> {
    let n = id.trim();
    if n.is_empty() || n.contains('/') || n.contains('\\') { return Err(format!("invalid plugin id: {id}")) }
    Ok(n.to_string())
}
pub(crate) fn safe_dir_name(v: &str) -> String {
    let s: String = v.trim().chars().map(|c| if matches!(c, '\\' | '/' | ':') { '-' } else { c }).collect();
    let s = if s.is_empty() { "plugin".to_string() } else { s };
    archive::normalize_rel(&s).unwrap_or_else(|_| format!("plugin-{}", &hash(v)[..8]))
}

pub(crate) struct Manifest { name: String, plugin_id: String, description: Option<String>, version: Option<String>, components: Vec<&'static str> }

pub(crate) fn read_manifest(root: &Path) -> Option<Manifest> {
    for m in MANIFESTS {
        let Ok(raw) = fs::read_to_string(root.join(m[0]).join(m[1])) else { continue };
        let v: Value = serde_json::from_str(&raw).ok()?;
        let o = v.as_object()?;
        let name = o.get("name").and_then(|n| n.as_str()).map(str::trim).filter(|n| !n.is_empty())?.to_string();
        let s = |k: &str| o.get(k).and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty()).map(String::from);
        let mut components = vec![];
        if o.contains_key("skills") || root.join("skills").exists() { components.push("skills") }
        if o.contains_key("commands") || root.join("commands").exists() { components.push("commands") }
        if o.contains_key("hooks") || root.join("hooks").join("hooks.json").exists() { components.push("hooks") }
        if o.contains_key("mcpServers") || root.join(".mcp.json").exists() { components.push("mcp") }
        return Some(Manifest { plugin_id: format!("{name}@inline"), description: s("description"), version: s("version"), name, components });
    }
    None
}

fn read_json_or_empty(p: &Path) -> Map<String, Value> {
    fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}
fn str_list(v: Option<&Value>) -> Vec<String> { v.and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect() }

struct Cfg { dirs: Vec<String>, enabled: HashMap<String, bool> }
fn read_cfg(home: &Path) -> Cfg {
    let c = read_json_or_empty(&config_path(home));
    let p = c.get("plugins").and_then(|p| p.as_object()).cloned().unwrap_or_default();
    let enabled = p.get("enabledPlugins").and_then(|e| e.as_object()).map(|e| e.iter().filter_map(|(k, v)| Some((id_key(k), v.as_bool()?))).collect()).unwrap_or_default();
    Cfg { dirs: str_list(p.get("dirs")), enabled }
}
fn canon(p: &str) -> PathBuf { fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p)) }

pub(crate) fn size_of(p: &Path) -> u64 {
    let Ok(md) = fs::symlink_metadata(p) else { return 0 };
    if md.is_file() { md.len() } else if md.is_dir() { fs::read_dir(p).map(|rd| rd.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0) } else { 0 }
}

pub fn candidates(home: &Path) -> Vec<Value> {
    let cfg = read_cfg(home);
    let (mut seen, mut used) = (HashSet::new(), HashSet::new());
    let mut out = vec![];
    for raw in &cfg.dirs {
        let root = canon(raw);
        if !seen.insert(root.clone()) { continue }
        let Some(m) = read_manifest(&root) else { continue };
        let ov = cfg.enabled.get(&id_key(&m.plugin_id)).copied();
        let base = safe_dir_name(root.file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).unwrap_or(&m.name));
        let dn = if used.contains(&base) { safe_dir_name(&format!("{base}-{}", &hash(&root.to_string_lossy())[..8])) } else { base };
        used.insert(dn.clone());
        let mut c = json!({"id": hash(&format!("{}:{}", m.plugin_id, root.to_string_lossy())), "name": m.name, "pluginId": m.plugin_id, "directoryName": dn,
            "path": root.to_string_lossy(), "sizeBytes": size_of(&root), "enabled": ov.unwrap_or(true), "componentTypes": m.components});
        if let Some(d) = m.description { c["description"] = json!(d) }
        if let Some(v) = m.version { c["version"] = json!(v) }
        if let Some(o) = ov { c["enabledOverride"] = json!(o) }
        out.push(c);
    }
    out.sort_by(|a, b| a["name"].as_str().unwrap_or("").to_lowercase().cmp(&b["name"].as_str().unwrap_or("").to_lowercase()));
    out
}

fn configured_by_id(home: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    for raw in read_cfg(home).dirs {
        let root = canon(&raw);
        if let Some(mf) = read_manifest(&root) { m.entry(id_key(&mf.plugin_id)).or_insert(root); }
    }
    m
}

pub fn remote_statuses(home: &Path, plugins: &[(String, String)]) -> Result<Vec<Value>, String> {
    let target = plugin_root(home);
    let existing = configured_by_id(home);
    plugins.iter().map(|(plugin_id, dir)| {
        let dn = archive::normalize_rel(dir)?;
        let pid = norm_id(plugin_id)?;
        let tp = archive::resolve_within(&target, &dn)?;
        if tp.exists() { return Ok(json!({"pluginId": pid, "directoryName": dn, "exists": true, "path": tp.to_string_lossy(), "reason": "targetExists"})) }
        Ok(match existing.get(&id_key(&pid)) {
            Some(p) => json!({"pluginId": pid, "directoryName": dn, "exists": true, "path": p.to_string_lossy(), "reason": "samePluginId"}),
            None => json!({"pluginId": pid, "directoryName": dn, "exists": false}),
        })
    }).collect()
}

/// Err(`sizeLimit:<phase>:<actual>:<max>`) when over the cap.
pub fn export(home: &Path, ids: &[String], max: u64) -> Result<Value, String> {
    let cands = candidates(home);
    let mut sel = vec![];
    for id in ids { sel.push(cands.iter().find(|c| c["id"] == id.as_str()).ok_or_else(|| format!("plugin sync candidate not found: {id}"))?.clone()); }
    let bytes: u64 = sel.iter().map(|c| c["sizeBytes"].as_u64().unwrap_or(0)).sum();
    if bytes > max { return Err(format!("sizeLimit:selected:{bytes}:{max}")) }
    let meta_items: Vec<Value> = sel.iter().map(|c| { let mut o = json!({"name": c["name"], "pluginId": c["pluginId"], "directoryName": c["directoryName"]}); if let Some(e) = c.get("enabledOverride") { o["enabled"] = e.clone() } o }).collect();
    let tmp = TmpDir::new()?;
    let mp = tmp.0.as_path().join(METADATA_PATH);
    fs::write(&mp, format!("{}\n", serde_json::to_string_pretty(&json!({"plugins": meta_items})).unwrap())).map_err(|e| e.to_string())?;
    let mut entries: Vec<(PathBuf, String)> = sel.iter().map(|c| (PathBuf::from(c["path"].as_str().unwrap()), c["directoryName"].as_str().unwrap().to_string())).collect();
    entries.push((mp, METADATA_PATH.to_string()));
    let tar = archive::create(&entries)?;
    if tar.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", tar.len())) }
    let plugins: Vec<Value> = sel.iter().map(|c| { let mut o = json!({"id": c["id"], "name": c["name"], "pluginId": c["pluginId"], "directoryName": c["directoryName"]}); if let Some(e) = c.get("enabledOverride") { o["enabled"] = e.clone() } o }).collect();
    Ok(json!({"archive": B64.encode(&tar), "archiveBytes": tar.len(), "plugins": plugins}))
}

pub(crate) fn copy_dir(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for e in fs::read_dir(src).map_err(|e| e.to_string())?.flatten() {
        let (s, d) = (e.path(), dst.join(e.file_name()));
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_dir() { copy_dir(&s, &d)? } else if ft.is_file() { fs::copy(&s, &d).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

fn add_dir_to_config(home: &Path, path: &Path, plugin_id: &str, enabled: Option<bool>) -> Result<(), String> {
    let cp = config_path(home);
    let mut root = read_json_or_empty(&cp);
    let mut plugins = root.get("plugins").and_then(|p| p.as_object()).cloned().unwrap_or_default();
    let mut dirs = str_list(plugins.get("dirs"));
    let ps = path.to_string_lossy().to_string();
    if !dirs.contains(&ps) { dirs.push(ps) }
    plugins.insert("dirs".into(), json!(dirs));
    if let Some(e) = enabled {
        let mut ep = plugins.get("enabledPlugins").and_then(|x| x.as_object()).cloned().unwrap_or_default();
        ep.insert(plugin_id.to_string(), json!(e));
        plugins.insert("enabledPlugins".into(), Value::Object(ep));
    }
    root.insert("plugins".into(), Value::Object(plugins));
    if let Some(p) = cp.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    write_text_atomic(&cp, &format!("{}\n", serde_json::to_string_pretty(&Value::Object(root)).unwrap())).map_err(|e| e.to_string())?;
    #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; let _ = fs::set_permissions(&cp, fs::Permissions::from_mode(0o600)); }
    Ok(())
}

#[allow(clippy::type_complexity)] // metadata rows (id, dir, version, enabled)
fn read_metadata(tmp: &Path) -> Result<Vec<(String, String, String, Option<bool>)>, String> {
    let raw = fs::read_to_string(tmp.join(METADATA_PATH)).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let arr = v.get("plugins").and_then(|p| p.as_array()).ok_or("invalid plugin sync archive metadata")?;
    arr.iter().map(|i| {
        let req = |k: &str| i.get(k).and_then(|x| x.as_str()).map(str::trim).filter(|x| !x.is_empty()).map(String::from).ok_or_else(|| format!("invalid plugin metadata {k}"));
        Ok((req("name")?, norm_id(&req("pluginId")?)?, archive::normalize_rel(&req("directoryName")?)?, i.get("enabled").and_then(|e| e.as_bool())))
    }).collect()
}

/// Import a base64 tar.gz. Never overwrites: an existing target dir or an already-configured plugin id is `skipped`.
pub fn import(home: &Path, archive_b64: &str, max: u64) -> Result<Value, String> {
    let bytes = B64.decode(archive_b64.trim()).map_err(|_| "invalid archive encoding".to_string())?;
    if bytes.len() as u64 > max { return Err(format!("sizeLimit:archive:{}:{max}", bytes.len())) }
    let tmp = TmpDir::new()?;
    archive::extract(&bytes, tmp.0.as_path(), max).map_err(|e| match e { archive::ExtractError::SizeLimit { actual, max } => format!("sizeLimit:extracted:{actual}:{max}"), archive::ExtractError::Other(s) => s })?;
    let meta = read_metadata(tmp.0.as_path())?;
    let target_root = plugin_root(home);
    let mut existing = configured_by_id(home);
    let mut results = vec![];
    for (name, pid, dn, enabled) in meta {
        let one = (|| -> Result<Value, (String, Option<PathBuf>)> {
            let ext = archive::resolve_within(tmp.0.as_path(), &dn).map_err(|e| (e, None))?;
            let tp = archive::resolve_within(&target_root, &dn).map_err(|e| (e, None))?;
            let m = read_manifest(&ext).ok_or_else(|| (format!("plugin manifest not found: {dn}"), None))?;
            if id_key(&m.plugin_id) != id_key(&pid) { return Err((format!("plugin manifest id mismatch: {} !== {pid}", m.plugin_id), None)) }
            if tp.exists() { return Ok(json!({"name": m.name, "pluginId": pid, "directoryName": dn, "status": "skipped", "path": tp.to_string_lossy()})) }
            if let Some(p) = existing.get(&id_key(&pid)) { return Ok(json!({"name": m.name, "pluginId": pid, "directoryName": dn, "status": "skipped", "path": p.to_string_lossy()})) }
            fs::create_dir_all(&target_root).map_err(|e| (e.to_string(), None))?;
            let staging = target_root.join(format!(".importing-{}-{}", safe_dir_name(&dn), &hash(&format!("{dn}{:?}", std::time::SystemTime::now()))[..12]));
            let fail = |e: String, s: &Path| { let _ = fs::remove_dir_all(s); (e, None) };
            copy_dir(&ext, &staging).map_err(|e| fail(e, &staging))?;
            if tp.exists() { return Err(fail(format!("plugin target already exists: {}", tp.display()), &staging)) }
            if let Some(p) = tp.parent() { fs::create_dir_all(p).map_err(|e| fail(e.to_string(), &staging))?; }
            fs::rename(&staging, &tp).map_err(|e| fail(e.to_string(), &staging))?;
            if let Err(e) = add_dir_to_config(home, &tp, &pid, enabled) {
                let _ = fs::remove_dir_all(&tp); // rollback: a half-synced dir would look "already installed" on retry
                return Err((e, None));
            }
            existing.insert(id_key(&pid), tp.clone());
            Ok(json!({"name": m.name, "pluginId": pid, "directoryName": dn, "status": "synced", "path": tp.to_string_lossy()}))
        })();
        results.push(one.unwrap_or_else(|(e, _)| json!({"name": name, "pluginId": pid, "directoryName": dn, "status": "failed", "error": e})));
    }
    Ok(json!({"results": results}))
}

pub fn check_write_access(home: &Path) -> Value {
    let dirs = [plugin_root(home), config_path(home).parent().unwrap().to_path_buf()];
    for d in &dirs {
        let r = fs::create_dir_all(d).and_then(|_| { let f = d.join(".write-probe"); fs::write(&f, b"")?; fs::remove_file(f) });
        if let Err(e) = r { return json!({"writable": false, "path": d.to_string_lossy(), "error": e.to_string()}) }
    }
    json!({"writable": true, "path": dirs[0].to_string_lossy()})
}
