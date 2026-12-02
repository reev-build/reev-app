//! In-process `plugins/*` agent methods (the Marketplace backend). Replaces the Node CLI's
//! `plugins/{list,overview,marketplace/*,install,uninstall,update,setEnabled,...}` handlers.
//! State lives under `<home>/.zcode/plugins` (the layout `plugins::plugin_storage_root` reads):
//! `known_marketplaces.json`, `marketplaces/<id>/marketplace.json` (+ source tree for relative
//! plugin sources), `installed_plugins.json` + `cache/` (via `bundles::Registry`).
//! Network is injected (`HttpGet`), so everything is testable offline.
use crate::bundles::{read_manifest, Registry};
use crate::plugin_install::{atomic_replace, http_get_ureq, report_json, stage_from_source, HttpGet};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type PErr = (String, String);
const OFFICIAL_IDS: [&str; 2] = ["zcode-official", "claude-plugins-official"];
const DEFAULTS: [(&str, &str, &str); 2] = [
    ("zcode-official", "https://cdn-zcode.z.ai/zcode/official-plugin/marketplace.json", "Official ZCode plugins marketplace: built-in and community plugins for ZCode."),
    ("claude-plugins-official", "anthropics/claude-plugins-official", "Directory of popular Claude Code extensions including development tools, productivity plugins, and MCP integrations"),
];
const MAX_MANIFEST: usize = 10 * 1024 * 1024;

fn bad(m: impl Into<String>) -> PErr { ("fault.agent.-32602".into(), m.into()) }
fn fail(m: impl Into<String>) -> PErr { ("fault.agent.-32603".into(), m.into()) }
fn now() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // RFC3339 UTC without a date crate.
    let (days, rem) = ((d / 86400) as i64, d % 86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, rem % 3600 / 60, rem % 60)
}
fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 128 && n.chars().next().is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}
fn s<'a>(p: &'a Value, k: &str) -> Option<&'a str> { p.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()) }

/// Marketplace source from the user's input string (`owner/repo[@ref]`, github/git URL, `.json` URL, local path).
pub fn parse_source(input: &str) -> Result<Value, String> {
    let t = input.trim();
    if t.is_empty() { return Err("marketplace source is empty".into()) }
    let split_ref = |x: &str| match x.split_once('@') { Some((r, f)) if !f.is_empty() => (r.to_string(), Some(f.to_string())), _ => (x.to_string(), None) };
    if t.starts_with("http://") || t.starts_with("https://") {
        let no_q = t.split(['?', '#']).next().unwrap_or(t);
        if no_q.ends_with(".json") { return Ok(json!({"source": "url", "url": t})) }
        if let Some(rest) = no_q.strip_prefix("https://github.com/") {
            let repo = rest.trim_end_matches('/').trim_end_matches(".git");
            if repo.split('/').count() == 2 { return Ok(json!({"source": "github", "repo": repo})) }
        }
        return Ok(json!({"source": "git", "url": t}));
    }
    if t.starts_with('/') || t.starts_with("./") || t.starts_with("~/") {
        return Ok(if t.ends_with(".json") { json!({"source": "file", "path": t}) } else { json!({"source": "directory", "path": t}) });
    }
    if t.contains('/') && !t.contains(':') {
        let (repo, r) = split_ref(t);
        if repo.split('/').count() == 2 {
            let mut v = json!({"source": "github", "repo": repo});
            if let Some(r) = r { v["ref"] = json!(r) }
            return Ok(v);
        }
    }
    Err(format!("Unsupported marketplace source: {input}"))
}

fn listing(e: &Map<String, Value>) -> Option<Value> {
    let st = |k: &str| e.get(k).and_then(|v| v.as_str()).filter(|v| !v.trim().is_empty()).map(|v| json!(v));
    let smap = |k: &str| e.get(k).and_then(|v| v.as_object()).map(|m| m.iter().filter(|(_, v)| v.is_string()).map(|(a, b)| (a.clone(), b.clone())).collect::<Map<_, _>>()).filter(|m| !m.is_empty()).map(Value::Object);
    let mut l = Map::new();
    if let Some(p) = e.get("publisherType").filter(|p| *p == "official" || *p == "community") { l.insert("publisherType".into(), p.clone()); }
    for (src, dst) in [("displayName", "displayName"), ("icon", "icon"), ("category", "category"), ("homepage", "homepage"), ("privacyPolicy", "privacyPolicy"), ("termsOfService", "termsOfService"), ("heroImage", "heroImage")] {
        if let Some(v) = st(src) { l.insert(dst.into(), v); }
    }
    if let Some(v) = smap("displayName_i18n") { l.insert("displayNameI18n".into(), v); }
    if let Some(v) = smap("description_i18n") { l.insert("descriptionI18n".into(), v); }
    match e.get("author") {
        Some(Value::String(a)) if !a.trim().is_empty() => { l.insert("author".into(), json!(a)); }
        Some(Value::Object(a)) => {
            if let Some(n) = a.get("name").and_then(|v| v.as_str()) { l.insert("author".into(), json!(n)); }
            if let Some(u) = a.get("url").and_then(|v| v.as_str()) { l.insert("authorUrl".into(), json!(u)); }
        }
        _ => {}
    }
    let ex: Vec<Value> = e.get("examplePrompts").and_then(|v| v.as_array()).into_iter().flatten().filter(|v| v.as_str().is_some_and(|s| !s.trim().is_empty())).cloned().collect();
    if !ex.is_empty() { l.insert("examplePrompts".into(), json!(ex)); }
    if e.get("requiresPaidPlan") == Some(&json!(true)) { l.insert("requiresPaidPlan".into(), json!(true)); }
    (!l.is_empty()).then(|| Value::Object(l))
}

struct Tmp(PathBuf);
impl Tmp {
    fn new(parent: &Path, prefix: &str) -> Result<Self, PErr> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static N: AtomicU64 = AtomicU64::new(0);
        let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let d = parent.join(format!("{prefix}-{ns:x}-{}", N.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&d).map_err(|e| fail(e.to_string()))?;
        Ok(Tmp(d))
    }
}
impl Drop for Tmp { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

pub struct PluginsAgent {
    home: PathBuf,
    http: Arc<HttpGet>,
    cancelled: Mutex<HashSet<String>>,
}

impl PluginsAgent {
    pub fn new(home: &Path) -> Arc<Self> { Self::with_http(home, Arc::new(http_get_ureq)) }
    pub fn with_http(home: &Path, http: Arc<HttpGet>) -> Arc<Self> {
        Arc::new(Self { home: home.to_path_buf(), http, cancelled: Mutex::new(HashSet::new()) })
    }
    fn root(&self) -> PathBuf { self.home.join(".zcode").join("plugins") }
    fn reg(&self) -> Registry { Registry { root: self.root() } }
    fn known_file(&self) -> PathBuf { self.root().join("known_marketplaces.json") }
    fn mp_dir(&self, id: &str) -> PathBuf { self.root().join("marketplaces").join(id) }
    fn config_file(&self) -> PathBuf { self.root().join("plugin-config.json") }

    fn known(&self) -> Vec<Value> {
        let v: Value = fs::read_to_string(self.known_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let m = v.get("marketplaces").cloned().unwrap_or(Value::Null);
        let items: Vec<Value> = match m { Value::Array(a) => a, Value::Object(o) => o.into_values().collect(), _ => vec![] };
        items.into_iter().filter(|r| r.get("id").and_then(|i| i.as_str()).is_some() && r.get("source").is_some()).collect()
    }
    fn save_known(&self, recs: &[Value]) -> Result<(), PErr> {
        crate::mcp::write_text_atomic(&self.known_file(), &serde_json::to_string_pretty(&json!({"marketplaces": recs})).unwrap()).map_err(|e| fail(e.to_string()))
    }
    fn ensure_defaults(&self) -> Vec<Value> {
        let mut known = self.known();
        let mut changed = false;
        for (id, src, desc) in DEFAULTS {
            if known.iter().any(|r| r["id"] == id) { continue }
            let source = parse_source(src).unwrap_or(json!({"source": "url", "url": src}));
            known.push(json!({"id": id, "source": source, "name": id, "description": desc, "addedAt": now(), "pluginCount": 0}));
            changed = true;
        }
        if changed { let _ = self.save_known(&known); }
        known
    }
    fn manifest(&self, id: &str) -> Option<Value> {
        let d = self.mp_dir(id);
        for p in [d.join("marketplace.json"), d.join(".claude-plugin").join("marketplace.json")] {
            if let Some(v) = fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v.get("plugins").is_some_and(|p| p.is_array())) { return Some(v) }
        }
        None
    }

    /// Fetch + validate a marketplace; install its tree atomically; upsert the known record.
    fn add_marketplace(&self, source: Value, trusted_id: Option<&str>) -> Result<Value, PErr> {
        let kind = source["source"].as_str().unwrap_or("");
        let staging = self.root().join(".staging");
        fs::create_dir_all(&staging).map_err(|e| fail(e.to_string()))?;
        let tmp = Tmp::new(&staging, "mp")?;
        let tree = tmp.0.as_path().join("tree");
        fs::create_dir_all(&tree).map_err(|e| fail(e.to_string()))?;
        let find_manifest = |d: &Path| -> Option<PathBuf> {
            [d.join("marketplace.json"), d.join(".claude-plugin").join("marketplace.json")].into_iter().find(|p| p.is_file())
        };
        let manifest_raw: String = match kind {
            "url" => {
                let url = source["url"].as_str().ok_or_else(|| bad("url"))?;
                let b = (self.http)(url).map_err(fail)?;
                if b.len() > MAX_MANIFEST { return Err(fail("marketplace.json exceeds 10 MiB")) }
                String::from_utf8(b).map_err(|_| fail("marketplace.json is not UTF-8"))?
            }
            "file" => {
                let p = crate::plugins::resolve_config_path(&self.home, source["path"].as_str().ok_or_else(|| bad("path"))?);
                fs::read_to_string(&p).map_err(|e| fail(format!("{}: {e}", p.display())))?
            }
            "directory" => {
                let p = crate::plugins::resolve_config_path(&self.home, source["path"].as_str().ok_or_else(|| bad("path"))?);
                let m = find_manifest(&p).ok_or_else(|| fail("no marketplace.json in directory"))?;
                crate::bundles::copy_tree(&p, &tree).map_err(|e| fail(e.to_string()))?;
                fs::read_to_string(m).map_err(|e| fail(e.to_string()))?
            }
            "github" | "git" => {
                let st = stage_from_source(&source, &staging, &*self.http).map_err(fail)?;
                let m = find_manifest(&st.dir).ok_or_else(|| fail("no marketplace.json in repository"))?;
                let raw = fs::read_to_string(&m).map_err(|e| fail(e.to_string()))?;
                crate::bundles::copy_tree(&st.dir, &tree).map_err(|e| fail(e.to_string()))?;
                let _ = fs::remove_dir_all(st.dir.parent().unwrap_or(&st.dir));
                raw
            }
            other => return Err(bad(format!("Unsupported marketplace source kind: {other}"))),
        };
        let m: Value = serde_json::from_str(&manifest_raw).map_err(|e| fail(format!("invalid marketplace.json: {e}")))?;
        let manifest_name = m.get("name").and_then(|n| n.as_str()).map(str::trim).unwrap_or("");
        if !valid_name(manifest_name) { return Err(fail("marketplace.json needs a valid name")) }
        // A built-in marketplace keeps its catalog id even when the remote manifest is named differently
        // (the ZCode CDN manifest is named "zcode-plugins-official", the built-in id is "zcode-official").
        let name = match trusted_id { Some(t) if OFFICIAL_IDS.contains(&t) => t, _ => manifest_name };
        if !m.get("plugins").is_some_and(|p| p.is_array()) { return Err(fail("marketplace.json needs a plugins array")) }
        if OFFICIAL_IDS.contains(&manifest_name) && Some(manifest_name) != trusted_id {
            return Err(fail(format!("Cannot add a marketplace named \"{name}\": that id is reserved for the official marketplace.")));
        }
        fs::write(tree.join("marketplace.json"), serde_json::to_string_pretty(&m).unwrap()).map_err(|e| fail(e.to_string()))?;
        atomic_replace(&tree, &self.mp_dir(name)).map_err(fail)?;
        let count = m["plugins"].as_array().map(|a| a.len()).unwrap_or(0);
        let mut known = self.known();
        let prev_added = known.iter().find(|r| r["id"] == name).and_then(|r| r["addedAt"].as_str().map(String::from));
        known.retain(|r| r["id"] != name);
        let mut rec = json!({"id": name, "source": source, "name": name, "addedAt": prev_added.unwrap_or_else(now), "lastUpdated": now(), "pluginCount": count});
        if let Some(d) = m.get("description").and_then(|d| d.as_str()) { rec["description"] = json!(d) }
        known.push(rec.clone());
        self.save_known(&known)?;
        Ok(rec)
    }

    fn summary(&self, rec: &Value) -> Value {
        let id = rec["id"].as_str().unwrap_or("");
        let manifest = self.manifest(id);
        let mut o = json!({"id": id, "name": rec["name"].as_str().unwrap_or(id), "source": rec["source"], "pluginCount": manifest.as_ref().and_then(|m| m["plugins"].as_array().map(|a| a.len())).unwrap_or(rec["pluginCount"].as_u64().unwrap_or(0) as usize)});
        if let Some(d) = rec.get("description").filter(|d| d.is_string()) { o["description"] = d.clone() }
        if let Some(d) = rec.get("lastUpdated").filter(|d| d.is_string()) { o["lastUpdated"] = d.clone() }
        if OFFICIAL_IDS.contains(&id) { o["isOfficial"] = json!(true) }
        if let Some(f) = manifest.as_ref().and_then(|m| m.get("featured")).and_then(|f| f.as_array()) {
            o["featured"] = json!(f.iter().filter(|x| x.is_string()).collect::<Vec<_>>());
        }
        if let Some(f) = rec.get("lastRefreshFailure").filter(|f| f.is_object()) { o["refreshFailure"] = f.clone() }
        o
    }

    fn enabled_flag(&self, rec: &Value) -> bool { rec["enabled"] != json!(false) }

    fn installed_summary(&self, rec: &Value, latest: Option<&str>) -> Value {
        let id = rec["id"].as_str().unwrap_or("");
        let (name, mk) = id.split_once('@').unwrap_or((id, rec["marketplace"].as_str().unwrap_or("")));
        let ip = rec["installPath"].as_str().unwrap_or("");
        let man = read_manifest(Path::new(ip)).ok();
        let mut o = json!({"id": id, "name": name, "marketplace": rec["marketplace"].as_str().unwrap_or(mk), "enabled": self.enabled_flag(rec), "scope": rec["scope"].as_str().filter(|x| *x == "workspace").unwrap_or("user"), "installPath": ip});
        if let Some(m) = &man { o["version"] = json!(m.version); if !m.description.is_empty() { o["description"] = json!(m.description) } }
        if let Some(t) = rec["installedAt"].as_str() { o["installedAt"] = json!(t) }
        let (mut upd, mut lv) = ("none", None);
        if let (Some(l), Some(cur)) = (latest, man.as_ref().map(|m| m.version.as_str())) { if l != cur { upd = "update-available"; lv = Some(l) } }
        o["updateStatus"] = json!(upd);
        if let Some(l) = lv { o["latestVersion"] = json!(l) }
        if let Some(e) = self.manifest(mk).and_then(|m| m["plugins"].as_array().and_then(|a| a.iter().find(|e| e["name"] == name).cloned())) {
            if let Some(l) = e.as_object().and_then(listing) { o["listing"] = l }
        }
        o
    }

    fn available(&self, mk: &str, e: &Value, installed: &HashSet<String>) -> Option<Value> {
        let name = e.get("name")?.as_str()?;
        let id = format!("{name}@{mk}");
        let mut o = json!({"id": id, "name": name, "marketplace": mk, "installed": installed.contains(&id)});
        if let Some(d) = e["description"].as_str() { o["description"] = json!(d) }
        if let Some(v) = e["version"].as_str() { o["version"] = json!(v) }
        if let Some(l) = e.as_object().and_then(listing) { o["listing"] = l }
        Some(o)
    }

    fn overview(&self) -> Value {
        let known = self.ensure_defaults();
        let mut diags = vec![];
        for r in &known {
            let id = r["id"].as_str().unwrap_or("");
            if self.manifest(id).is_none() {
                if let Err((c, m)) = self.add_marketplace(r["source"].clone(), Some(id)) {
                    diags.push(json!({"code": "marketplace.refreshFailed", "message": format!("{id}: {m} ({c})"), "severity": "warning"}));
                    let mut all = self.known();
                    if let Some(x) = all.iter_mut().find(|x| x["id"] == id) { x["lastRefreshFailure"] = json!({"code": "marketplace.refreshFailed", "failedAt": now(), "message": m}) }
                    let _ = self.save_known(&all);
                }
            }
        }
        let known = self.known();
        let reg = self.reg().list();
        let installed_ids: HashSet<String> = reg.iter().filter_map(|r| r["id"].as_str().map(String::from)).collect();
        let mut avail = vec![];
        let mut latest: std::collections::HashMap<String, String> = Default::default();
        for r in &known {
            let id = r["id"].as_str().unwrap_or("");
            for e in self.manifest(id).iter().flat_map(|m| m["plugins"].as_array().cloned().unwrap_or_default()) {
                if let (Some(n), Some(v)) = (e["name"].as_str(), e["version"].as_str()) { latest.insert(format!("{n}@{id}"), v.to_string()); }
                if let Some(a) = self.available(id, &e, &installed_ids) { avail.push(a) }
            }
        }
        let inst: Vec<Value> = reg.iter().map(|r| self.installed_summary(r, r["id"].as_str().and_then(|i| latest.get(i)).map(String::as_str))).collect();
        json!({"marketplaces": known.iter().map(|r| self.summary(r)).collect::<Vec<_>>(), "availablePlugins": avail, "installedPlugins": inst,
               "restorableBuiltins": [], "diagnostics": diags, "capability": {"supported": true}})
    }

    fn install(&self, mk: &str, name: &str, scope: &str, op: Option<&str>) -> Result<Value, PErr> {
        if !valid_name(name) || !valid_name(mk) { return Err(bad("invalid plugin or marketplace name")) }
        let cancelled = || op.is_some_and(|o| self.cancelled.lock().unwrap_or_else(|e| e.into_inner()).remove(o));
        if self.manifest(mk).is_none() {
            let rec = self.ensure_defaults().into_iter().find(|r| r["id"] == mk).ok_or_else(|| fail(format!("Marketplace not found: {mk}")))?;
            self.add_marketplace(rec["source"].clone(), Some(mk))?;
        }
        let m = self.manifest(mk).ok_or_else(|| fail(format!("Marketplace not found: {mk}")))?;
        let entry = m["plugins"].as_array().and_then(|a| a.iter().find(|e| e["name"] == name)).cloned().ok_or_else(|| fail(format!("Plugin not found: {name}@{mk}")))?;
        let staging = self.root().join(".staging");
        fs::create_dir_all(&staging).map_err(|e| fail(e.to_string()))?;
        let tmp = Tmp::new(&staging, "pl")?;
        let (dir, report): (PathBuf, Value) = match &entry["source"] {
            Value::String(rel) => {
                let base = self.mp_dir(mk);
                let rel_full = match m["metadata"]["pluginRoot"].as_str().or_else(|| m["pluginRoot"].as_str()) {
                    Some(pr) if !rel.starts_with("./") || rel.trim_start_matches("./").is_empty() => format!("{pr}/{rel}"),
                    _ => rel.clone(),
                };
                let src = crate::archive::resolve_within(&base, rel_full.trim_start_matches("./")).map_err(fail)?;
                let dst = tmp.0.as_path().join("tree");
                crate::bundles::copy_tree(&src, &dst).map_err(|e| fail(e.to_string()))?;
                (dst, json!({"method": "marketplace-relative", "resolvedSha": Value::Null, "archiveBytes": 0}))
            }
            Value::Object(_) => {
                let st = stage_from_source(&entry["source"], tmp.0.as_path(), &*self.http).map_err(fail)?;
                let r = report_json(&st);
                (st.dir, r)
            }
            _ => return Err(fail("plugin entry has no source")),
        };
        if cancelled() { return Err(fail("operation cancelled")) }
        // Entries with `strict:false` (or repos without a manifest) get one synthesized from the catalog entry.
        if read_manifest(&dir).is_err() {
            let mf = json!({"name": name, "version": entry["version"].as_str().unwrap_or("0.0.0"), "description": entry["description"].as_str().unwrap_or("")});
            fs::create_dir_all(dir.join(".claude-plugin")).map_err(|e| fail(e.to_string()))?;
            fs::write(dir.join(".claude-plugin").join("plugin.json"), mf.to_string()).map_err(|e| fail(e.to_string()))?;
        }
        let prior_enabled = self.reg().list().into_iter().find(|r| r["id"] == format!("{name}@{mk}")).map(|r| self.enabled_flag(&r));
        let mut rec = self.reg().install_staged(&dir, mk, report).map_err(fail)?;
        // The registry names the record by manifest name; catalog name wins when they differ.
        let want = format!("{name}@{mk}");
        if rec["id"] != want { return Err(fail(format!("plugin manifest name does not match catalog entry {want}"))) }
        let now = now();
        self.patch_record(&want, |r| { r["scope"] = json!(scope); r["installedAt"] = r.get("installedAt").cloned().unwrap_or(json!(now)); r["updatedAt"] = json!(now); r["source"] = entry["source"].clone(); if let Some(false) = prior_enabled { r["enabled"] = json!(false) } });
        rec = self.reg().list().into_iter().find(|r| r["id"] == want).unwrap_or(rec);
        Ok(json!({"installedPlugins": [self.installed_summary(&rec, None)], "dependencyClosure": [want], "diagnostics": []}))
    }

    fn patch_record(&self, id: &str, f: impl FnOnce(&mut Value)) {
        let file = self.root().join("installed_plugins.json");
        let Some(mut v) = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        if let Some(r) = v["plugins"].as_array_mut().and_then(|a| a.iter_mut().find(|r| r["id"] == id)) { f(r) }
        let _ = crate::mcp::write_text_atomic(&file, &serde_json::to_string_pretty(&v).unwrap());
    }

    fn plugin_info(&self, rec: &Value) -> Value {
        let id = rec["id"].as_str().unwrap_or("");
        let (name, mk) = id.split_once('@').unwrap_or((id, ""));
        let ip = rec["installPath"].as_str().unwrap_or("");
        let root = Path::new(ip);
        let man = read_manifest(root).ok();
        let pr = crate::plugins::PluginRoot { plugin_id: id.into(), name: name.into(), marketplace: mk.into(), root: root.to_path_buf() };
        let cfg: Value = fs::read_to_string(self.config_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
        let mut o = json!({"id": id, "name": name, "enabled": self.enabled_flag(rec), "source": rec["source"].as_str().map(String::from).unwrap_or_else(|| format!("marketplace:{mk}")),
            "marketplace": mk, "skillRootCount": pr.skill_roots().len(), "commandRootCount": pr.command_roots().len(), "mcpServerNames": [], "rootPath": ip});
        if let Some(m) = man { o["version"] = json!(m.version); if !m.description.is_empty() { o["description"] = json!(m.description) } }
        if let Some(c) = cfg.get(id).and_then(|c| c.as_object()).filter(|c| !c.is_empty()) { o["configuredOptions"] = Value::Object(c.clone()) }
        o
    }

    pub fn handle(&self, method: &str, p: &Value) -> Option<Result<Value, PErr>> {
        if !method.starts_with("plugins/") { return None }
        Some(self.dispatch(method, p))
    }

    fn dispatch(&self, method: &str, p: &Value) -> Result<Value, PErr> {
        let reg = self.reg();
        match method {
            "plugins/list" => {
                self.ensure_defaults();
                Ok(json!({"plugins": reg.list().iter().map(|r| self.plugin_info(r)).collect::<Vec<_>>(), "diagnostics": []}))
            }
            "plugins/overview" => Ok(self.overview()),
            "plugins/referenceCatalog" => Ok(json!({"plugins": []})),
            "plugins/listUiSurfaces" => Ok(json!({"surfaces": []})),
            "plugins/marketplace/add" => {
                let src = parse_source(s(p, "source").ok_or_else(|| bad("source"))?).map_err(bad)?;
                if p["dryRun"] == json!(true) { return Ok(json!({"diagnostics": []})) }
                let rec = self.add_marketplace(src, None)?;
                Ok(json!({"marketplace": self.summary(&rec), "marketplaces": self.known().iter().map(|r| self.summary(r)).collect::<Vec<_>>(), "diagnostics": []}))
            }
            "plugins/marketplace/remove" => {
                let id = s(p, "marketplace").ok_or_else(|| bad("marketplace"))?;
                if OFFICIAL_IDS.contains(&id) { return Err(fail("the official marketplace cannot be removed")) }
                let mut k = self.known();
                if !k.iter().any(|r| r["id"] == id) { return Err(fail(format!("Marketplace not found: {id}"))) }
                k.retain(|r| r["id"] != id);
                self.save_known(&k)?;
                let _ = fs::remove_dir_all(self.mp_dir(id));
                Ok(json!({"marketplaces": k.iter().map(|r| self.summary(r)).collect::<Vec<_>>(), "diagnostics": []}))
            }
            "plugins/marketplace/update" => {
                let known = self.ensure_defaults();
                let targets: Vec<Value> = match s(p, "marketplace") { Some(id) => known.into_iter().filter(|r| r["id"] == id).collect(), None => known };
                if targets.is_empty() { return Err(fail("Marketplace not found")) }
                let mut diags = vec![];
                for r in &targets {
                    let id = r["id"].as_str().unwrap_or("");
                    if let Err((_, m)) = self.add_marketplace(r["source"].clone(), Some(id)) {
                        diags.push(json!({"code": "marketplace.refreshFailed", "message": format!("{id}: {m}"), "severity": "error"}));
                        let mut all = self.known();
                        if let Some(x) = all.iter_mut().find(|x| x["id"] == id) { x["lastRefreshFailure"] = json!({"code": "marketplace.refreshFailed", "failedAt": now(), "message": m}) }
                        let _ = self.save_known(&all);
                    }
                }
                if s(p, "marketplace").is_some() && diags.len() == targets.len() { return Err(fail(diags[0]["message"].as_str().unwrap_or("refresh failed").to_string())) }
                let k = self.known();
                Ok(json!({"marketplaces": k.iter().map(|r| self.summary(r)).collect::<Vec<_>>(), "diagnostics": diags}))
            }
            "plugins/install" => {
                let (name, mk) = (s(p, "pluginName").ok_or_else(|| bad("pluginName"))?, s(p, "marketplace").ok_or_else(|| bad("marketplace"))?);
                if p["dryRun"] == json!(true) { return Ok(json!({"installedPlugins": [], "dependencyClosure": [format!("{name}@{mk}")], "diagnostics": []})) }
                self.install(mk, name, s(p, "scope").unwrap_or("user"), s(p, "operationId"))
            }
            "plugins/update" => {
                let id = match s(p, "pluginId") { Some(i) => i.to_string(), None => format!("{}@{}", s(p, "pluginName").ok_or_else(|| bad("pluginId"))?, s(p, "marketplace").ok_or_else(|| bad("marketplace"))?) };
                let (name, mk) = id.split_once('@').ok_or_else(|| bad("pluginId must be name@marketplace"))?;
                if !reg.list().iter().any(|r| r["id"] == id) { return Err(fail(format!("Plugin not installed: {id}"))) }
                let _ = self.add_marketplace(self.known().into_iter().find(|r| r["id"] == mk).map(|r| r["source"].clone()).ok_or_else(|| fail("marketplace unknown"))?, Some(mk));
                self.install(mk, name, "user", s(p, "operationId"))
            }
            "plugins/uninstall" => {
                let id = match s(p, "pluginId") { Some(i) => i.to_string(), None => format!("{}@{}", s(p, "pluginName").ok_or_else(|| bad("pluginId"))?, s(p, "marketplace").ok_or_else(|| bad("marketplace"))?) };
                let rec = reg.list().into_iter().find(|r| r["id"] == id);
                let removed = reg.uninstall(&id, p["removeCache"] != json!(false)).map_err(|e| fail(e.to_string()))?;
                let mut o = json!({"diagnostics": []});
                if let (true, Some(r)) = (removed, rec) { o["removedPlugin"] = self.installed_summary(&r, None) }
                Ok(o)
            }
            "plugins/setEnabled" => {
                let id = s(p, "pluginId").ok_or_else(|| bad("pluginId"))?;
                let en = p.get("enabled").and_then(|e| e.as_bool()).ok_or_else(|| bad("enabled"))?;
                if !reg.set_enabled(id, en).map_err(|e| fail(e.to_string()))? { return Err(fail(format!("Plugin not installed: {id}"))) }
                let rec = reg.list().into_iter().find(|r| r["id"] == id).ok_or_else(|| fail("plugin vanished"))?;
                Ok(json!({"plugin": self.plugin_info(&rec)}))
            }
            "plugins/configure" | "plugins/resetConfig" => {
                let id = s(p, "pluginId").ok_or_else(|| bad("pluginId"))?;
                let rec = reg.list().into_iter().find(|r| r["id"] == id).ok_or_else(|| fail(format!("Plugin not installed: {id}")))?;
                let mut cfg: Value = fs::read_to_string(self.config_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(|v: &Value| v.is_object()).unwrap_or(json!({}));
                if method == "plugins/resetConfig" { cfg.as_object_mut().unwrap().remove(id); }
                else {
                    let opts = p.get("options").or_else(|| p.get("values")).and_then(|o| o.as_object()).ok_or_else(|| bad("options"))?;
                    let cur = cfg.as_object_mut().unwrap().entry(id.to_string()).or_insert(json!({}));
                    for (k, v) in opts { if v.is_null() { cur.as_object_mut().unwrap().remove(k); } else { cur[k] = v.clone(); } }
                }
                crate::mcp::write_text_atomic(&self.config_file(), &serde_json::to_string_pretty(&cfg).unwrap()).map_err(|e| fail(e.to_string()))?;
                Ok(json!({"plugin": self.plugin_info(&rec)}))
            }
            "plugins/cancelOperation" => {
                let op = s(p, "operationId").ok_or_else(|| bad("operationId"))?;
                self.cancelled.lock().unwrap_or_else(|e| e.into_inner()).insert(op.to_string());
                Ok(json!({"operationId": op, "cancelled": true}))
            }
            "plugins/validate" | "plugins/describe" => {
                let (id, root) = match (s(p, "pluginId"), s(p, "path")) {
                    (Some(i), _) => (i.to_string(), reg.list().into_iter().find(|r| r["id"] == i).and_then(|r| r["installPath"].as_str().map(PathBuf::from)).ok_or_else(|| fail(format!("Plugin not installed: {i}")))?),
                    (None, Some(path)) => (path.to_string(), crate::plugins::resolve_config_path(&self.home, path)),
                    _ => return Err(bad("pluginId or path")),
                };
                let diags = match read_manifest(&root) { Ok(_) => vec![], Err(e) => vec![json!({"code": "plugin.manifestInvalid", "message": e, "severity": "error", "pluginId": id})] };
                Ok(json!({"components": crate::bundles::components(&root), "diagnostics": diags}))
            }
            "plugins/restoreBuiltin" => Err(fail("no builtin plugins are bundled in this build")),
            other => Err(("fault.agent.-32601".into(), format!("method not found: {other}"))),
        }
    }
}
