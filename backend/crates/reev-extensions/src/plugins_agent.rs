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
/// Official marketplace, either spelling: plugin ids carry `zcode-plugins-official`, the built-in
/// marketplace record is `zcode-official`, and the Claude directory is `claude-plugins-official`.
fn is_official_marketplace(id: &str) -> bool {
    id == crate::plugins::OFFICIAL_MARKETPLACE || OFFICIAL_IDS.contains(&id)
}
/// The marketplace record a plugin id's marketplace is cached under.
fn official_record_id(id: &str) -> Option<&str> {
    match id {
        "zcode-plugins-official" | "zcode-official" => Some("zcode-official"),
        "claude-plugins-official" => Some("claude-plugins-official"),
        _ => None,
    }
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

/// Server-to-client push (the reference's `plugins/operationProgress`). The host installs one; with none
/// installed the agent stays silent rather than buffering progress nobody will ever read.
pub type NotifySink = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub struct PluginsAgent {
    home: PathBuf,
    http: Arc<HttpGet>,
    cancelled: Mutex<HashSet<String>>,
    notify: Option<NotifySink>,
}

impl PluginsAgent {
    pub fn new(home: &Path) -> Arc<Self> { Self::with_http(home, Arc::new(http_get_ureq)) }
    pub fn with_http(home: &Path, http: Arc<HttpGet>) -> Arc<Self> { Self::with_parts(home, http, None) }
    pub fn with_parts(home: &Path, http: Arc<HttpGet>, notify: Option<NotifySink>) -> Arc<Self> {
        Arc::new(Self { home: home.to_path_buf(), http, cancelled: Mutex::new(HashSet::new()), notify })
    }
    /// One `plugins/operationProgress` notification, when a host sink is installed.
    fn progress(&self, operation_id: Option<&str>, state: &str) {
        if let (Some(n), Some(op)) = (&self.notify, operation_id) {
            n("plugins/operationProgress", json!({"operationId": op, "state": state}));
        }
    }
    fn take_cancelled(&self, operation_id: Option<&str>) -> bool {
        operation_id.is_some_and(|o| self.cancelled.lock().unwrap_or_else(|e| e.into_inner()).remove(o))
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

    /// The marketplace entry for a plugin id (`name@marketplace`) in that marketplace's cached manifest.
    fn marketplace_entry(&self, id: &str) -> Option<Value> {
        let (name, mk) = id.split_once('@')?;
        let find = |mk: &str| -> Option<Value> {
            self.manifest(mk)?.get("plugins")?.as_array()?.iter().find(|e| e["name"] == name).cloned()
        };
        // The official marketplace is known by two ids: the catalog id plugins are installed under
        // (`zcode-plugins-official`) and the built-in marketplace record the manifest is cached under
        // (`zcode-official`). A plugin id may name either, so both are tried.
        find(mk).or_else(|| official_record_id(mk).and_then(find))
    }

    /// Store-listing projection of a plugin's marketplace entry (icon, display name, i18n strings).
    fn listing_for(&self, id: &str) -> Option<Value> {
        self.marketplace_entry(id).and_then(|e| e.as_object().and_then(listing))
    }

    /// `plugins/referenceCatalog`: every resolvable plugin, enabled or not, with the capabilities it
    /// declares. The page's picker and the model's plugin reference surface both read this, so it is
    /// built from the same resolver the engine loads roots from (`plugins::plugin_roots_with_enabled`).
    fn reference_catalog(&self, include_category: bool, p: &Value) -> Result<Value, PErr> {
        // A caller holding a session must get that session's catalog. This agent keeps no resident
        // sessions, so answering with the workspace catalog would silently widen what the model is
        // offered inside a running session. Fail closed, as the reference does.
        if let Some(sid) = s(p, "sessionId") {
            return Err(fail(format!("unknown session: {sid}")));
        }
        let config = crate::plugins::read_plugin_config(&self.home);
        let resolved = crate::plugins::plugin_roots_with_enabled(&self.home, &config);
        // V1 conflict rule: two enabled plugins sharing a manifest name make each other unusable, and
        // the picker has to say so instead of letting the runtime skip one silently.
        let mut enabled_by_name: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (r, on) in &resolved {
            if *on {
                enabled_by_name.entry(r.name.clone()).or_default().push(r.plugin_id.clone());
            }
        }
        let mut plugins = vec![];
        for (root, enabled) in &resolved {
            let mut skills: Vec<String> = vec![];
            for sr in root.skill_roots() {
                for path in crate::skills::walk_skill_paths(&sr) {
                    if let Ok(text) = fs::read_to_string(&path) {
                        let name = crate::skills::parse_skill(&text, &path, "plugin").name.trim().to_string();
                        if !name.is_empty() {
                            skills.push(format!("{}:{name}", root.name));
                        }
                    }
                }
            }
            skills.sort();
            skills.dedup();
            let mut subagents: Vec<String> = vec![];
            for ar in root.agent_roots() {
                for e in fs::read_dir(&ar).into_iter().flatten().flatten() {
                    let path = e.path();
                    if path.extension().is_some_and(|x| x == "md") {
                        let stem = path.file_stem().map(|x| x.to_string_lossy().trim().to_string()).unwrap_or_default();
                        if !stem.is_empty() {
                            subagents.push(format!("{}:{stem}", root.name));
                        }
                    }
                }
            }
            subagents.sort();
            subagents.dedup();
            // Runtime MCP names exist only for an enabled plugin; a disabled one contributes no server,
            // so its list is empty rather than a list of names the model will never see.
            let mut mcp: Vec<String> = if *enabled {
                crate::bundles::bundle_mcp(&root.root).keys().map(|k| format!("plugin:{}:{}", root.name, k)).collect()
            } else {
                vec![]
            };
            mcp.sort();
            let mut conflicting: Vec<String> = if *enabled {
                enabled_by_name.get(&root.name).cloned().unwrap_or_default().into_iter().filter(|i| i != &root.plugin_id).collect()
            } else {
                vec![]
            };
            conflicting.sort();
            let display = self.listing_for(&root.plugin_id);
            let mut e = json!({
                "pluginId": root.plugin_id.clone(), "name": root.name.clone(), "marketplace": root.marketplace.clone(),
                "enabled": *enabled, "conflictingPluginIds": conflicting,
                "skillQualifiedNames": skills, "mcpServerNames": mcp, "subagentNames": subagents,
                "rootPath": root.root.to_string_lossy().to_string(),
            });
            if include_category {
                e["category"] = json!(display.as_ref().and_then(|d| d.get("category")).and_then(|c| c.as_str()).unwrap_or("other"));
            }
            if let Some(d) = &display {
                for k in ["icon", "displayName", "displayNameI18n", "descriptionI18n"] {
                    if let Some(v) = d.get(k) {
                        e[k] = v.clone();
                    }
                }
            }
            if let Some(desc) = self.marketplace_entry(&root.plugin_id).and_then(|m| m["description"].as_str().map(String::from)) {
                e["description"] = json!(desc);
            }
            plugins.push(e);
        }
        Ok(json!({"authority": "workspace", "plugins": plugins}))
    }

    /// One catalog entry by plugin id, reusing the catalog builder so the two can never disagree.
    fn catalog_entry(&self, id: &str) -> Option<Value> {
        self.reference_catalog(false, &json!({})).ok()?.get("plugins")?.as_array()?.iter().find(|e| e["pluginId"] == id).cloned()
    }

    /// `plugins/resolveSuggestedReference`: a plugin the model suggested, resolved against the official
    /// marketplace only. Anything from another marketplace is untrusted and never auto-installed.
    fn resolve_suggested_reference(&self, p: &Value) -> Result<Value, PErr> {
        let stable = s(p, "stableId").ok_or_else(|| bad("stableId"))?.to_string();
        let op = s(p, "operationId");
        let unavailable = |code: &str, msg: &str| {
            json!({"stableId": stable.clone(), "status": "unavailable",
                   "diagnostics": [{"code": code, "message": msg, "severity": "error", "pluginId": stable.clone()}]})
        };
        let (name, mk) = match stable.split_once('@') {
            Some((n, m)) if valid_name(n) && valid_name(m) => (n.to_string(), m.to_string()),
            _ => (String::new(), String::new()),
        };
        if name.is_empty() || !is_official_marketplace(&mk) {
            return Ok(unavailable("plugin_suggested_reference_untrusted_source", "the suggested plugin is not from the trusted official marketplace"));
        }
        let to_result = |entry: &Value| {
            let conflicting = entry["conflictingPluginIds"].as_array().map(|a| !a.is_empty()).unwrap_or(false);
            let status = if conflicting { "conflict" } else if entry["enabled"] == json!(true) { "ready" } else { "disabled" };
            let mut o = json!({"stableId": stable.clone(), "status": status, "marketplace": mk.clone(), "pluginName": name.clone(), "sourceTrust": "official", "diagnostics": []});
            if conflicting {
                o["diagnostics"] = json!([{"code": "plugin_suggested_reference_conflict", "severity": "error", "pluginId": stable.clone(),
                    "message": "another enabled plugin shares this plugin's name, so it cannot be referenced or installed automatically"}]);
            }
            if let Some(icon) = self.listing_for(&stable).and_then(|l| l.get("icon").cloned()) {
                o["icon"] = icon;
            }
            o
        };
        if let Some(entry) = self.catalog_entry(&stable) {
            return Ok(to_result(&entry));
        }
        // Not resolvable yet: refresh the official marketplace, saying so first so the picker can show
        // why it is waiting.
        self.progress(op, "refreshing");
        if self.take_cancelled(op) {
            return Ok(unavailable("plugin_operation_cancelled", "the plugin operation was cancelled"));
        }
        let known_id = official_record_id(&mk).unwrap_or(&mk);
        let rec = self.ensure_defaults().into_iter().find(|r| r["id"] == known_id);
        let Some(rec) = rec else {
            return Ok(unavailable("marketplace_refresh_failed", "the official marketplace is not configured"));
        };
        if let Err((_, m)) = self.add_marketplace(rec["source"].clone(), Some(known_id)) {
            return Ok(unavailable("marketplace_refresh_failed", &m));
        }
        if self.take_cancelled(op) {
            return Ok(unavailable("plugin_operation_cancelled", "the plugin operation was cancelled"));
        }
        if let Some(entry) = self.catalog_entry(&stable) {
            return Ok(to_result(&entry));
        }
        if let Some(entry) = self.marketplace_entry(&stable) {
            let mut o = json!({"stableId": stable.clone(), "status": "missing", "marketplace": mk.clone(), "pluginName": name.clone(),
                               "sourceTrust": "official", "diagnostics": []});
            if let Some(desc) = entry["description"].as_str() {
                o["description"] = json!(desc);
            }
            if let Some(l) = entry.as_object().and_then(listing) {
                if let Some(i) = l.get("icon") {
                    o["icon"] = i.clone();
                }
                o["listing"] = l;
            }
            return Ok(o);
        }
        Ok(unavailable("plugin_suggested_reference_not_listed", "the plugin is not in the official catalog after a refresh"))
    }

    /// `plugins/restoreBuiltin`: undo a built-in plugin's suppression in the user's CLI config. The
    /// resolver skips suppressed official plugins (`plugins::enabled_plugin_roots`), so clearing the
    /// entry is what brings the plugin back.
    fn restore_builtin(&self, p: &Value) -> Result<Value, PErr> {
        let id = s(p, "pluginId").ok_or_else(|| bad("pluginId"))?.to_string();
        let file = self.home.join(".zcode").join("cli").join("config.json");
        let mut root: Value = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or(json!({}));
        {
            let obj = root.as_object_mut().unwrap();
            let plugins = obj.entry("plugins").or_insert(json!({}));
            if !plugins.is_object() {
                *plugins = json!({});
            }
            if let Some(list) = plugins.get_mut("suppressedBuiltins").and_then(|v| v.as_array_mut()) {
                list.retain(|v| v.as_str() != Some(id.as_str()));
            }
        }
        crate::mcp::write_text_atomic(&file, &serde_json::to_string_pretty(&root).unwrap()).map_err(|e| fail(e.to_string()))?;
        Ok(json!({"pluginId": id, "diagnostics": []}))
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
            "plugins/referenceCatalog" => self.reference_catalog(false, p),
            "plugins/referenceCatalogWithCategory" => self.reference_catalog(true, p),
            "plugins/resolveSuggestedReference" => self.resolve_suggested_reference(p),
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
                // `components` is the old counts-and-names shape, kept for its other readers;
                // `componentGroups` is what the detail card draws, and a kind this plugin does not ship is
                // absent from it rather than present and empty.
                Ok(json!({
                    "components": crate::bundles::components(&root),
                    "componentGroups": crate::bundles::component_groups(&root),
                    "diagnostics": diags
                }))
            }
            "plugins/restoreBuiltin" => self.restore_builtin(p),
            other => Err(("fault.agent.-32601".into(), format!("method not found: {other}"))),
        }
    }
}
