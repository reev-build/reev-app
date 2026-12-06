//! Provider directory (hot-reloadable): finds the provider rule (endpoint + access) and model id for a model string.
//! Sources: the personal provider-config file written by `ProviderConfigService` (keeps API keys), merged with the
//! built-in templates, plus the built-in account providers (`account:*`, OAuth).
//! Model strings accepted: `providerId/modelId`, `providerId::modelId`, `providerId:modelId`, a bare model id
//! (first provider that lists it), or `None` for the saved default selection.
use crate::rules::deep_merge;
use crate::types::{ApiType, ModelError};
use serde_json::Value;
use std::path::PathBuf;

/// ChatGPT subscription via the Codex backend (Responses API). Model ids are defaults; the remote catalog should
/// refresh them. Auth: OAuth session of provider `chatgpt` (reev-agent-auth) as bearer + chatgpt-account-id.
pub const CHATGPT_PLAN: &str = r#"{"providerId":"account:chatgpt-plan","providerName":"ChatGPT plan","config":{"group":"standard-personal","builtinModelIds":[],"access":{"type":"chatgpt-account","accountType":"chatgpt"},"api":{"type":"openai-responses","baseUrl":"https://chatgpt.com/backend-api/codex"}}}"#;
pub const BUILTIN_PROVIDERS: &str = include_str!("builtin_providers.json");

#[derive(Debug, Clone)]
pub struct Found {
    /// Effective provider rule: `{providerId, config:{api, access, ...}}` (template merged in).
    pub rule: Value,
    pub model_id: String,
    pub reasoning_level: Option<String>,
}

/// Change notification for hot reload (settings UI refresh, cached clients).
#[derive(Debug, Clone, PartialEq)]
pub enum ChangeEvent {
    ProviderUpserted(String),
    ProviderRemoved(String),
    CatalogRefreshed { providers: usize, rules: bool },
    /// The external (registry) provider set was replaced.
    ExternalSynced { providers: usize },
}
type Listener = Box<dyn Fn(&ChangeEvent) + Send + Sync>;

#[derive(Default)]
struct Dynamic {
    /// Providers mirrored from an external registry (reev-agent-auth); replaced wholesale by `set_external`, never persisted here.
    external: Vec<Value>,
    /// Account provider rules from the runtime's account source (see `runtime`); kept apart from `external`.
    accounts: Vec<Value>,
    /// Providers added/edited at runtime (by the agent or settings UI): `agent-providers.json`.
    managed: Vec<Value>,
    /// Remote catalog cache: `provider-catalog-cache.json`.
    remote_providers: Vec<Value>,
    /// Ruleset from the live client-configs release (`rules_feed`), merged over the bundled rules. Kept apart
    /// from `remote_rules` so a catalog refresh cannot drop it.
    release_rules: Option<crate::rules::ModelRules>,
    /// Revision of that release and when it landed (`rules_feed`); 0 / 0 until a feed is installed.
    release_revision: i64,
    rules_fetched_at_ms: u64,
    remote_templates: Vec<Value>,
    remote_rules: Option<crate::rules::ModelRules>,
    /// Per-model rules from the account source's live catalog (see `set_account_model_rules`).
    account_rules: Option<crate::rules::ModelRules>,
    /// User capability overrides, already translated to site-rule JSON (see `capabilities`).
    cap_overrides: Vec<Value>,
    etag: Option<String>,
    fetched_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fetched {
    pub status: u16,
    pub body: Vec<u8>,
    pub etag: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RefreshSummary {
    pub changed: bool,
    pub providers: usize,
    pub skipped_invalid: usize,
    pub has_rules: bool,
}

/// Lookup order (first match wins): personal provider-config file, agent-managed, remote catalog, built-in.
/// Everything is re-read per lookup or held behind a lock, so changes are live without restarting.
pub struct ProviderDirectory {
    file: Option<PathBuf>,
    managed_file: Option<PathBuf>,
    remote_file: Option<PathBuf>,
    builtin: Value,
    fixed: Option<(Vec<Value>, Option<Value>)>,
    dynamic: std::sync::RwLock<Dynamic>,
    generation: std::sync::atomic::AtomicU64,
    listeners: std::sync::Mutex<Vec<Listener>>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
fn write_private(path: &std::path::Path, data: &[u8]) -> Result<(), ModelError> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    let io = |e: std::io::Error| ModelError::Config(format!("write {}: {e}", path.display()));
    if let Some(dir) = path.parent() { std::fs::create_dir_all(dir).map_err(io)?; }
    let r = write_tmp_0600(&tmp, data).and_then(|_| std::fs::rename(&tmp, path));
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r.map_err(io)
}
/// Create with 0600 from the start (no window where the file is world-readable).
pub(crate) fn write_tmp_0600(tmp: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(tmp)?.write_all(data)
}

/// Validate a provider rule before it is stored: id, supported api type, http(s) base URL, known access type.
/// Every `access.type` a provider rule may carry. One list: validation reads it here and
/// `auth::from_provider_rule` has to handle all of it, with a test that fails naming the string.
pub const ACCESS_TYPES: &[&str] = &["api-key", "zhipu-coding-plan-api-key", "zhipu-account", "chatgpt-account", "token-source"];

pub fn validate_rule(rule: &Value) -> Result<(), ModelError> {
    let bad = |m: &str| Err(ModelError::Config(format!("invalid provider: {m}")));
    let id = rule["providerId"].as_str().unwrap_or("").trim();
    if id.is_empty() { return bad("providerId is required"); }
    let cfg = &rule["config"];
    if !cfg.is_object() { return bad("config must be an object"); }
    if cfg["api"]["type"].as_str().and_then(ApiType::parse).is_none() { return bad("api.type must be anthropic-messages, openai-chat-completions, openai-responses or google-liveapi"); }
    let url = cfg["api"]["baseUrl"].as_str().unwrap_or("");
    if !(url.starts_with("https://") || url.starts_with("http://")) || url.len() < 10 { return bad("api.baseUrl must be an http(s) URL"); }
    match cfg["access"]["type"].as_str() {
        Some(t) if ACCESS_TYPES.contains(&t) => {}
        _ => return bad(&format!("access.type must be one of {}", ACCESS_TYPES.join(", "))),
    }
    if cfg["builtinModelIds"].is_array() { return bad("builtinModelIds is reserved for built-in providers (use personalModelIds)"); }
    Ok(())
}
fn redact(v: &Value) -> Value {
    let mut v = v.clone();
    if v["config"]["access"]["apiKey"].is_string() { v["config"]["access"]["apiKey"] = Value::String("***".into()); }
    if let Some(h) = v["config"]["api"]["headers"].as_object_mut() { for x in h.values_mut() { *x = Value::String("***".into()); } }
    v
}

impl ProviderDirectory {
    fn base(file: Option<PathBuf>, fixed: Option<(Vec<Value>, Option<Value>)>) -> Self {
        let dir = file.as_ref().and_then(|f| f.parent().map(|p| p.to_path_buf()));
        let d = Self {
            managed_file: dir.as_ref().map(|d| d.join("agent-providers.json")),
            remote_file: dir.as_ref().map(|d| d.join("provider-catalog-cache.json")),
            file,
            builtin: if fixed.is_some() { Value::Null } else { serde_json::from_str(BUILTIN_PROVIDERS).unwrap_or(Value::Null) },
            fixed,
            dynamic: Default::default(),
            generation: Default::default(),
            listeners: Default::default(),
        };
        d.load_dynamic();
        d
    }
    pub fn from_file(file: PathBuf) -> Self { Self::base(Some(file), None) }
    /// Fixed provider rules + default selection (tests, headless embedding). Runtime edits stay in memory.
    pub fn fixed(rules: Vec<Value>, default_selection: Option<Value>) -> Self { Self::base(None, Some((rules, default_selection))) }

    fn load_dynamic(&self) {
        let rd = |p: &Option<PathBuf>| p.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|r| serde_json::from_str::<Value>(&r).ok());
        let mut dy = Dynamic::default();
        if let Some(v) = rd(&self.managed_file) { dy.managed = v["providers"].as_array().cloned().unwrap_or_default().into_iter().filter(|p| validate_rule(p).is_ok()).collect(); }
        if let Some(v) = rd(&self.remote_file) { Self::fill_remote(&mut dy, &v); }
        *self.dynamic.write().unwrap_or_else(|e| e.into_inner()) = dy;
    }
    fn fill_remote(dy: &mut Dynamic, v: &Value) -> (usize, usize) {
        let (mut ok, mut skipped) = (0, 0);
        dy.remote_providers.clear();
        for p in v["providers"].as_array().into_iter().flatten() {
            if validate_rule_remote(p).is_ok() { dy.remote_providers.push(p.clone()); ok += 1 } else { skipped += 1 }
        }
        dy.remote_templates = v["templates"].as_array().cloned().unwrap_or_default();
        dy.remote_rules = v["modelConfigRules"].is_object().then(|| crate::rules::ModelRules::from_json(&v["modelConfigRules"]).ok()).flatten();
        dy.etag = v["_etag"].as_str().map(String::from);
        dy.fetched_at_ms = v["_fetchedAtMs"].as_u64().unwrap_or(0);
        (ok, skipped)
    }
    fn persist_managed(&self, managed: &[Value]) -> Result<(), ModelError> {
        match &self.managed_file {
            Some(p) => write_private(p, serde_json::to_string_pretty(&serde_json::json!({"version":1,"providers":managed})).unwrap().as_bytes()),
            None => Ok(()),
        }
    }
    fn notify(&self, ev: ChangeEvent) {
        self.generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        for l in self.listeners.lock().unwrap_or_else(|e| e.into_inner()).iter() { l(&ev); }
    }
    /// Increments on every provider/catalog change; cached clients compare it to know when to rebuild.
    /// Replace the account provider set published by the runtime's account source. Only account rules with a usable
    /// api type and providerId are kept (they carry `builtinModelIds`, so `validate_rule` does not apply).
    pub fn set_external_accounts(&self, rules: Vec<Value>) -> usize {
        let ok: Vec<Value> = rules.into_iter().filter(|r| crate::runtime::is_account_rule(r) && r["providerId"].as_str().is_some_and(|i| !i.is_empty()) && r["config"]["api"]["type"].as_str().and_then(crate::types::ApiType::parse).is_some()).collect();
        let n = ok.len();
        self.dynamic.write().unwrap_or_else(|e| e.into_inner()).accounts = ok;
        self.notify(ChangeEvent::ExternalSynced { providers: n });
        n
    }
    /// Install the per-model rules an account source publishes from its live catalog. Each rule carries a
    /// `discovery` section (display name, context window, level default); nothing in it overwrites a field the user
    /// edits, and the user's own model config still wins in `catalog`.
    pub fn set_account_model_rules(&self, rules: Option<crate::rules::ModelRules>) {
        self.dynamic.write().unwrap_or_else(|e| e.into_inner()).account_rules = rules;
        self.notify(ChangeEvent::CatalogRefreshed { providers: 0, rules: true });
    }
    /// Built-in account provider rules (`account:*`), unmodified. Source for the fail-closed snapshot.
    pub fn builtin_account_rules(&self) -> Vec<Value> {
        let chatgpt: Value = serde_json::from_str(CHATGPT_PLAN).unwrap();
        self.builtin["providerRules"].as_array().into_iter().flatten().chain(std::iter::once(&chatgpt)).filter(|p| crate::runtime::is_account_rule(p)).cloned().collect()
    }
    pub fn generation(&self) -> u64 { self.generation.load(std::sync::atomic::Ordering::SeqCst) }
    pub fn on_change(&self, f: impl Fn(&ChangeEvent) + Send + Sync + 'static) { self.listeners.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(f)); }

    // ---- agent / UI managed providers (hot reload) ----
    /// Add or replace a provider by `providerId`. IDs starting with `account:` are reserved for built-ins.
    pub fn upsert_provider(&self, rule: Value) -> Result<(), ModelError> {
        validate_rule(&rule)?;
        let id = rule["providerId"].as_str().unwrap().trim().to_string();
        if id.starts_with("account:") { return Err(ModelError::Config("provider ids starting with \"account:\" are reserved".into())); }
        let mut rule = rule;
        rule["providerId"] = Value::String(id.clone());
        {
            let mut dy = self.dynamic.write().unwrap_or_else(|e| e.into_inner());
            let mut next = dy.managed.clone();
            match next.iter_mut().find(|p| p["providerId"] == id.as_str()) { Some(p) => *p = rule, None => next.push(rule) }
            self.persist_managed(&next)?;
            dy.managed = next;
        }
        self.notify(ChangeEvent::ProviderUpserted(id));
        Ok(())
    }
    /// Merge-patch an existing managed provider's `config` (null deletes a key). Re-validated before it is stored.
    pub fn update_provider(&self, provider_id: &str, config_patch: &Value) -> Result<(), ModelError> {
        let mut cur = self.dynamic.read().unwrap_or_else(|e| e.into_inner()).managed.iter().find(|p| p["providerId"] == provider_id).cloned()
            .ok_or_else(|| ModelError::Config(format!("no agent-managed provider {provider_id:?}")))?;
        deep_merge(&mut cur["config"], config_patch);
        self.upsert_provider(cur)
    }
    pub fn remove_provider(&self, provider_id: &str) -> Result<bool, ModelError> {
        let removed = {
            let mut dy = self.dynamic.write().unwrap_or_else(|e| e.into_inner());
            let next: Vec<Value> = dy.managed.iter().filter(|p| p["providerId"] != provider_id).cloned().collect();
            let removed = next.len() != dy.managed.len();
            if removed { self.persist_managed(&next)?; dy.managed = next; }
            removed
        };
        if removed { self.notify(ChangeEvent::ProviderRemoved(provider_id.into())); }
        Ok(removed)
    }
    /// Managed providers with API keys and header values masked (safe to show to the model or the UI).
    pub fn list_managed(&self) -> Vec<Value> {
        self.dynamic.read().unwrap_or_else(|e| e.into_inner()).managed.iter().map(redact).collect()
    }

    /// Replace the externally managed provider set (mirror of the auth registry). Invalid rules are skipped.
    /// Returns how many were accepted. Not persisted: the registry owns its own storage.
    pub fn set_external(&self, rules: Vec<Value>) -> usize {
        let ok: Vec<Value> = rules.into_iter().filter(|r| validate_rule(r).is_ok()).collect();
        let n = ok.len();
        self.dynamic.write().unwrap_or_else(|e| e.into_inner()).external = ok;
        self.notify(ChangeEvent::ExternalSynced { providers: n });
        n
    }

    // ---- remote catalog ----
    /// Apply a catalog document: `{providers:[rule..], templates:[..], modelConfigRules:{modelRules,modelApiRules,providerSiteRules}}`.
    /// Invalid providers are skipped (counted). Persisted as the offline cache.
    pub fn apply_catalog(&self, catalog: &Value, etag: Option<&str>) -> Result<RefreshSummary, ModelError> {
        if !catalog.is_object() { return Err(ModelError::Config("catalog must be a JSON object".into())); }
        let mut doc = catalog.clone();
        doc["_etag"] = etag.map(|e| Value::String(e.into())).unwrap_or(Value::Null);
        doc["_fetchedAtMs"] = Value::from(now_ms());
        let mut next = Dynamic::default();
        let (ok, skipped) = Self::fill_remote(&mut next, &doc);
        if let Some(p) = &self.remote_file { write_private(p, serde_json::to_string(&doc).unwrap().as_bytes())?; }
        let has_rules = next.remote_rules.is_some();
        {
            let mut dy = self.dynamic.write().unwrap_or_else(|e| e.into_inner());
            dy.remote_providers = next.remote_providers; dy.remote_templates = next.remote_templates;
            dy.remote_rules = next.remote_rules; dy.etag = next.etag; dy.fetched_at_ms = next.fetched_at_ms;
        }
        self.notify(ChangeEvent::CatalogRefreshed { providers: ok, rules: has_rules });
        Ok(RefreshSummary { changed: true, providers: ok, skipped_invalid: skipped, has_rules })
    }
    /// Conditional refresh. `fetch(url, etag)` does the HTTP GET (see `transport::ureq_get`). 304 keeps the cache.
    #[allow(clippy::type_complexity)] // catalog fetch callback (url, etag) -> fetched
    pub fn refresh_remote(&self, url: &str, fetch: &dyn Fn(&str, Option<&str>) -> Result<Fetched, String>) -> Result<RefreshSummary, ModelError> {
        if !url.starts_with("https://") { return Err(ModelError::Config("catalog URL must be https".into())); }
        let etag = self.dynamic.read().unwrap_or_else(|e| e.into_inner()).etag.clone();
        let r = fetch(url, etag.as_deref()).map_err(ModelError::Network)?;
        match r.status {
            304 => Ok(RefreshSummary { changed: false, providers: 0, skipped_invalid: 0, has_rules: false }),
            200 => {
                let v: Value = serde_json::from_slice(&r.body).map_err(|e| ModelError::Config(format!("catalog is not valid JSON: {e}")))?;
                self.apply_catalog(&v, r.etag.as_deref())
            }
            s => Err(ModelError::Unavailable { status: s, message: "catalog fetch failed".into(), retry_after: None }),
        }
    }
    pub fn catalog_fetched_at_ms(&self) -> u64 { self.dynamic.read().unwrap_or_else(|e| e.into_inner()).fetched_at_ms }
    /// Built-in model rules plus the remote catalog's rules (remote wins).
    pub fn rules(&self) -> crate::rules::ModelRules {
        let mut r = crate::rules::ModelRules::builtin();
        let dy = self.dynamic.read().unwrap_or_else(|e| e.into_inner());
        if let Some(x) = &dy.release_rules { r.extend(x); }
        if let Some(x) = &dy.remote_rules { r.extend(x); }
        // The account's own catalog describes its models better than any bundled rule does, so it goes on top of
        // the static layers; the user's capability overrides still win over both.
        if let Some(x) = &dy.account_rules { r.extend(x); }
        if dy.cap_overrides.is_empty() { r } else { r.with_overrides(dy.cap_overrides.clone()) }
    }
    /// Install a fetched client-configs ruleset as the active rules (see `rules_feed`). A revision that is not
    /// newer than the one in force is ignored, so a stale answer can never roll the rules back. Returns the
    /// revision in force after the call.
    pub fn install_release_rules(&self, revision: i64, rules: crate::rules::ModelRules) -> i64 {
        let mut dy = self.dynamic.write().unwrap_or_else(|e| e.into_inner());
        if revision != 0 && revision <= dy.release_revision {
            return dy.release_revision;
        }
        dy.release_rules = Some(rules);
        dy.release_revision = revision;
        dy.rules_fetched_at_ms = now_ms();
        let rev = dy.release_revision;
        drop(dy);
        self.notify(ChangeEvent::CatalogRefreshed { providers: 0, rules: true });
        rev
    }
    /// `{revision, fetchedAtMs}` of the ruleset in force: 0 / 0 while only the bundled snapshot is in use.
    pub fn release_rules_info(&self) -> Value {
        let dy = self.dynamic.read().unwrap_or_else(|e| e.into_inner());
        serde_json::json!({"revision": dy.release_revision, "fetchedAtMs": dy.rules_fetched_at_ms})
    }
    /// Install the user's capability overrides (site-rule JSON, applied last so they win). Live: bumps the generation.
    pub fn set_capability_overrides(&self, rules: Vec<Value>) {
        self.dynamic.write().unwrap_or_else(|e| e.into_inner()).cap_overrides = rules;
        self.notify(ChangeEvent::CatalogRefreshed { providers: 0, rules: true });
    }

    fn with_template(&self, p: &Value, remote_templates: &[Value]) -> Value {
        let mut cfg = serde_json::json!({});
        if let Some(t) = p["templateId"].as_str() {
            let tpl = remote_templates.iter().chain(self.builtin["templateRules"].as_array().into_iter().flatten()).find(|x| x["templateId"] == t);
            if let Some(tpl) = tpl { deep_merge(&mut cfg, &tpl["config"]); }
        }
        deep_merge(&mut cfg, &p["config"]);
        let mut r = p.clone();
        r["config"] = cfg;
        r
    }
    /// The built-in rule a personal entry overlays, if any: the built-in provider table (or the ChatGPT
    /// plan), with the runtime's account rule for the same id merged over it (that copy carries
    /// entitlement and the live model list), template applied. `None` when the provider exists only in
    /// the personal doc, which is the ordinary case for a Custom endpoint provider.
    fn builtin_base(&self, provider_id: &str, accounts: &[Value], remote_templates: &[Value]) -> Option<Value> {
        let chatgpt: Value = serde_json::from_str(CHATGPT_PLAN).unwrap();
        let base = self.builtin["providerRules"].as_array().into_iter().flatten().chain(std::iter::once(&chatgpt)).find(|p| p["providerId"].as_str() == Some(provider_id)).cloned();
        let account = accounts.iter().find(|p| p["providerId"].as_str() == Some(provider_id)).cloned();
        let rule = match (base, account) {
            (None, None) => return None,
            (Some(mut b), Some(a)) => {
                let mut cfg = b["config"].clone();
                deep_merge(&mut cfg, &a["config"]);
                b["config"] = cfg;
                if b["providerName"].is_null() { b["providerName"] = a["providerName"].clone(); }
                b
            }
            (Some(b), None) => b,
            (None, Some(a)) => a,
        };
        Some(self.with_template(&rule, remote_templates))
    }
    fn load(&self) -> (Vec<Value>, Option<Value>) {
        if let Some(f) = &self.fixed {
            let dy = self.dynamic.read().unwrap_or_else(|e| e.into_inner());
            let mut v = f.0.clone();
            v.extend(dy.external.iter().cloned());
            v.extend(dy.managed.iter().cloned());
            for a in &dy.accounts { if !v.iter().any(|r| r["providerId"] == a["providerId"]) { v.push(a.clone()); } }
            return (v, f.1.clone());
        }
        let dy = self.dynamic.read().unwrap_or_else(|e| e.into_inner());
        let mut rules: Vec<Value> = vec![];
        let mut sel = None;
        let mut provider_order: Vec<String> = vec![];
        if let Some(file) = &self.file {
            if let Ok(raw) = std::fs::read_to_string(file) {
                if let Some(doc) = serde_json::from_str::<Value>(&raw).ok().and_then(|v| reev_services::provider_config::Doc::decode(&v).ok()) {
                    if let Some(order) = &doc.provider_order { provider_order = order.clone(); }
                    for p in doc.providers {
                        // Reference resolver.ts: account providers ignore a stale `enabled:false`
                        // (accounts have no global disable; other eligibility checks still apply).
                        if p["enabled"] == false && !crate::runtime::is_account_rule(&p) { continue; }
                        let mut r = self.with_template(&p, &dy.remote_templates);
                        // Reference resolver.ts: `effectiveBuiltinProviders.overlay(personal)`. A personal entry
                        // for a built-in/account provider merges over the built-in rule, so the built-in api,
                        // access and model list survive an overlay that only carries a model list, and the
                        // built-in group (family blocks, ordering) wins over the standard-personal group the
                        // settings save writes - the reference drops it the same way (`withoutGroup()`).
                        if let Some(b) = self.builtin_base(p["providerId"].as_str().unwrap_or(""), &dy.accounts, &dy.remote_templates) {
                            let mut cfg = b["config"].clone();
                            let mut personal = r["config"].clone();
                            if let Some(o) = personal.as_object_mut() { o.remove("group"); }
                            deep_merge(&mut cfg, &personal);
                            r["config"] = cfg;
                        }
                        rules.push(r);
                    }
                    sel = doc.default_model_selection;
                }
            }
        }
        for p in dy.external.iter().chain(dy.managed.iter()).chain(dy.accounts.iter()).chain(dy.remote_providers.iter()) {
            if (p["enabled"] == false && !crate::runtime::is_account_rule(p)) || rules.iter().any(|r| r["providerId"] == p["providerId"]) { continue; }
            rules.push(self.with_template(p, &dy.remote_templates));
        }
        let chatgpt: Value = serde_json::from_str(CHATGPT_PLAN).unwrap();
        let builtin_ids: std::collections::HashSet<&str> = self.builtin["providerRules"].as_array().into_iter().flatten().chain(std::iter::once(&chatgpt)).filter_map(|p| p["providerId"].as_str()).collect();
        for p in self.builtin["providerRules"].as_array().into_iter().flatten().chain(std::iter::once(&chatgpt)) {
            if !rules.iter().any(|r| r["providerId"] == p["providerId"]) { rules.push(p.clone()); }
        }
        // Reference resolver.ts resolveProviderOrder: family-group providers first (source order), then
        // resolveOwnedOrder over the rest — unsorted built-ins before the user's providerOrder, unsorted
        // personal/external providers after.
        fn move_matching(pred: impl Fn(&Value) -> bool, rest: &mut Vec<Value>, out: &mut Vec<Value>) {
            let mut i = 0;
            while i < rest.len() { if pred(&rest[i]) { out.push(rest.remove(i)); } else { i += 1; } }
        }
        let (family, mut rest): (Vec<Value>, Vec<Value>) = rules.into_iter().partition(|p| matches!(p["config"]["group"].as_str(), Some("zai-family") | Some("bigmodel-family")));
        let mut ordered: Vec<Value> = vec![];
        move_matching(|p| { let id = p["providerId"].as_str().unwrap_or(""); builtin_ids.contains(id) && !provider_order.iter().any(|o| o == id) }, &mut rest, &mut ordered);
        for o in &provider_order { move_matching(|p| p["providerId"].as_str() == Some(o.as_str()), &mut rest, &mut ordered); }
        ordered.extend(rest);
        let mut rules = family;
        rules.extend(ordered);
        (rules, sel)
    }
    /// Models for `settings.model.available`: one entry per enabled provider model, ordered by provider then
    /// `modelOrder`/declared order: `{ref:{providerId,modelId}, label, description, providerLabel,
    /// reasoning:{levels:[{value,label}], defaultLevel}?, contextWindow, supportsImage}`.
    /// Per-model overrides saved by the Settings page (`providerModelRules` then `manualProviderModelRules`).
    fn model_overrides(&self) -> Vec<Value> {
        let Some(file) = &self.file else { return vec![] };
        let Ok(raw) = std::fs::read_to_string(file) else { return vec![] };
        let Some(doc) = serde_json::from_str::<Value>(&raw).ok().and_then(|v| reev_services::provider_config::Doc::decode(&v).ok()) else { return vec![] };
        doc.provider_model_rules.into_iter().chain(doc.manual_model_rules).collect()
    }
    /// User-configured reasoning levels for a provider model (Settings model editor, flat
    /// `reasoningLevels` key). Same lookup order the catalog uses (manual rules win). The send path
    /// (core_adapter) validates against these when present, so a level the composer offered is accepted.
    pub fn model_level_override(&self, provider_id: &str, model_id: &str) -> Option<Vec<String>> {
        let ov = self.model_overrides();
        ov.iter().rev().find(|o| o["providerId"] == provider_id && o["modelId"] == model_id).and_then(|o| configured_reasoning_levels(&o["config"]))
    }
    /// User-configured reasoning map expression for a provider model (flat `reasoningMapping` key),
    /// same lookup order as model_level_override. Empty/blank counts as absent.
    pub fn model_mapping_override(&self, provider_id: &str, model_id: &str) -> Option<String> {
        let ov = self.model_overrides();
        ov.iter().rev().find(|o| o["providerId"] == provider_id && o["modelId"] == model_id)
            .and_then(|o| o["config"]["reasoningMapping"].as_str().map(str::trim).filter(|m| !m.is_empty()).map(String::from))
    }
    pub fn catalog(&self, rules: &crate::rules::ModelRules) -> Vec<Value> {
        let (providers, _) = self.load();
        let overrides = self.model_overrides();
        let mut out = vec![];
        for p in providers {
            let pid = p["providerId"].as_str().unwrap_or("");
            let cfg = &p["config"];
            let strs = |k: &str| -> Vec<String> { cfg[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
            let personal_ids = strs("personalModelIds");
            // Reference owned-order.ts resolveOwnedOrder: unsorted builtin models stay BEFORE the user's
            // order, unsorted personal stay AFTER — a remote-added builtin model must not land at the end.
            // Ids are unique-in-order (reference uniqueInOrder).
            let mut seen = std::collections::HashSet::new();
            let builtin: Vec<String> = strs("builtinModelIds").into_iter().filter(|m| seen.insert(m.clone())).collect();
            // Borrow, never consume: later passes over personal_ids exist (reference order view; CI tree line ~426).
            let personal: Vec<String> = personal_ids.iter().filter(|m| !builtin.contains(*m) && seen.insert((*m).clone())).cloned().collect();
            let order = strs("modelOrder");
            let mut ids: Vec<String> = builtin.iter().filter(|m| !order.contains(m)).cloned().collect();
            for o in &order {
                if (builtin.contains(o) || personal.contains(o)) && !ids.contains(o) { ids.push(o.clone()); }
            }
            for m in &personal { if !order.contains(m) && !ids.contains(m) { ids.push(m.clone()); } }
            let Some(api) = cfg["api"]["type"].as_str().and_then(crate::types::ApiType::parse) else { continue };
            if cfg["access"]["entitled"] == false { continue; }
            let base = cfg["api"]["baseUrl"].as_str().unwrap_or("");
            let label = p["providerName"].as_str().unwrap_or(pid);
            for m in ids {
                let Ok(r) = rules.resolve(&m, api, base) else { continue };
                let ov = overrides.iter().rev().find(|o| o["providerId"] == pid && o["modelId"] == m).map(|o| &o["config"]);
                if r.config["enabled"] == false || ov.is_some_and(|c| c["enabled"] == false) { continue; }
                // Precedence (reference resolver: manual model config overlays the rule spec): user-configured
                // levels from the model editor first, then the resolved rule/provider levels. The send path
                // (core_adapter) applies the same order via model_level_override.
                let configured = ov.and_then(|c| configured_reasoning_levels(c));
                // The account's own catalog for this model, when discovery published one. It is a separate
                // section of the model rule config, so it can never be confused with a field the user edited;
                // the order below is his edit, then discovery, then the bundled rule, then the raw id.
                let disc = r.config["discovery"].as_object();
                let d_str = |k: &str| disc.and_then(|d| d.get(k)).and_then(Value::as_str).map(String::from).filter(|v| !v.trim().is_empty());
                let d_cw = disc.and_then(|d| d.get("contextWindow")).and_then(Value::as_u64);
                let d_levels: Option<Vec<String>> = disc
                    .and_then(|d| d.get("reasoningLevels"))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .filter(|l: &Vec<String>| !l.is_empty());
                let lv: &Vec<String> = match (&configured, &d_levels) {
                    (Some(c), _) => c,
                    (None, Some(d)) => d,
                    (None, None) => &r.info.reasoning_levels,
                };
                let mut e = serde_json::json!({"ref":{"providerId":pid,"modelId":m},
                    "label": d_str("displayName").unwrap_or_else(|| m.clone()), "providerLabel":label,
                    "contextWindow": d_cw.unwrap_or(r.info.context_window),"supportsImage":r.info.supports_image});
                // `inheritedConfig` = the builtin resolution for this provider identity, with no
                // personal layer. The settings page diffs a personal draft against it, so it must
                // never include the personal overlay (that would diff a draft against itself).
                let tid = p["templateId"].as_str();
                if let Ok(inh) = rules.resolve_inherited(&m, api, base, Some(pid), tid) {
                    e["inheritedConfig"] = inh.config;
                }
                // `useRecommendedConfig`: the switch as the user stored it, not a second opinion
                // derived from whether an override happens to exist. A manually added model
                // (`personalModelIds` / manualProviderModelRules) is a fixed config and reports false;
                // anything else follows unless the stored rule says otherwise. Reference:
                // personalModelRule.type !== "manual-provider-model". The stored flag used to be
                // accepted and validated and then ignored, so the value the user set and the
                // behaviour were two sources of truth and the one he set was the one that lost.
                let manual = personal_ids.iter().any(|x| x == &m);
                let stored_flag = ov.and_then(|c| c["useRecommendedConfig"].as_bool());
                let use_recommended = !manual && stored_flag.unwrap_or(ov.is_some());
                e["useRecommendedConfig"] = serde_json::json!(use_recommended);
                // `inheritedConfig` stays on every row: it is a fact about the model identity, not a
                // consequence of the switch. Whether the model follows it is `useRecommendedConfig`,
                // and the difference is applied where the config is resolved (resolveModelConfig),
                // not by hiding the baseline the editor diffs a draft against.
                if let Some(c) = ov {
                    if let Some(n) = c["displayName"].as_str().filter(|n| !n.trim().is_empty()) { e["label"] = serde_json::json!(n); }
                    if let Some(w) = c["contextWindow"].as_u64() { e["contextWindow"] = serde_json::json!(w); }
                    if let Some(i) = c["supportsImage"].as_bool() { e["supportsImage"] = serde_json::json!(i); }
                }
                if !lv.is_empty() {
                    // Reference completeNewModelSelection takes the highest declared value (`values.at(-1)`):
                    // ["low","high","max"] resolves to "max", ["disabled","enabled"] to "enabled".
                    // The catalog's own default when it names a level the model offers (the endpoint sends
                    // `default_reasoning_level` but no allowed-levels array, so the list itself still comes from the
                    // rules); otherwise the highest declared value.
                    let def = d_str("defaultReasoningLevel").filter(|x| lv.iter().any(|v| v == x)).unwrap_or_else(|| lv[lv.len() - 1].clone());
                    e["reasoning"] = serde_json::json!({"levels": lv.iter().map(|v| serde_json::json!({"value":v,"label":v})).collect::<Vec<_>>(), "defaultLevel": def});
                }
                out.push(e);
            }
        }
        out
    }
    /// Out-of-the-box default model selection (`{providerId, modelId, options:{reasoningLevel}?}`), used when the user
    /// never picked one. Only providers that can actually answer: entitled sign-in accounts first, then providers
    /// with a saved API key, then keyless/token-source endpoints. `None` when nothing is connected.
    pub fn default_selection(&self, rules: &crate::rules::ModelRules) -> Option<Value> {
        let (providers, _) = self.load();
        let rank = |pid: &str| usable_rank(&providers, pid);
        let mut best: Option<(u8, usize, Value)> = None;
        for (i, e) in self.catalog(rules).into_iter().enumerate() {
            let Some(rk) = e["ref"]["providerId"].as_str().and_then(rank) else { continue };
            if best.as_ref().is_none_or(|(b, _, _)| rk < *b) { best = Some((rk, i, e)); }
        }
        let (_, _, e) = best?;
        let mut sel = serde_json::json!({"providerId": e["ref"]["providerId"], "modelId": e["ref"]["modelId"]});
        if let Some(l) = e["reasoning"]["defaultLevel"].as_str() { sel["options"] = serde_json::json!({"reasoningLevel": l}); }
        Some(sel)
    }
    /// `catalog` entries of providers that can answer right now (connected account, saved key, or keyless), in catalog order.
    pub fn usable_catalog(&self, rules: &crate::rules::ModelRules) -> Vec<Value> {
        let (providers, _) = self.load();
        self.catalog(rules).into_iter().filter(|e| e["ref"]["providerId"].as_str().and_then(|p| usable_rank(&providers, p)).is_some()).collect()
    }
    /// Resolve a protocol `modelSelection` (`{providerId, modelId, options:{reasoningLevel}}`) exactly.
    pub fn find_selection(&self, sel: &Value) -> Result<Found, ModelError> {
        let (rules, _) = self.load();
        let pid = sel["providerId"].as_str().unwrap_or("");
        let mid = sel["modelId"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| ModelError::Config("modelSelection.modelId missing".into()))?;
        let rule = rules.into_iter().find(|r| r["providerId"] == pid).ok_or_else(|| ModelError::Config(format!("unknown provider {pid:?}")))?;
        if rule["config"]["access"]["entitled"] == false { return Err(ModelError::Auth { status: 401, message: format!("account provider {pid:?} is not connected or not entitled") }); }
        crate::selection_guard::check(&rule, mid)?; // a saved model the account no longer lists is unset, not sent
        Ok(Found { rule, model_id: mid.into(), reasoning_level: sel["options"]["reasoningLevel"].as_str().map(String::from) })
    }
    /// Providers that can answer right now (same rule as the default selection), secrets masked, in load order.
    pub fn usable_providers(&self) -> Vec<Value> {
        let (providers, _) = self.load();
        providers.iter().filter(|r| r["providerId"].as_str().and_then(|p| usable_rank(&providers, p)).is_some()).map(redact).collect()
    }
    /// All effective providers (built-in, remote, managed), secrets masked.
    pub fn list_all(&self) -> Vec<Value> { self.load().0.iter().map(redact).collect() }
    /// Effective rule (managed, remote or built-in) by provider id, secrets included. Internal use only.
    pub fn find_raw(&self, id: &str) -> Option<Value> { self.load().0.into_iter().find(|r| r["providerId"] == id) }
    pub fn find(&self, model: Option<&str>) -> Result<Found, ModelError> {
        let (mut rules, sel) = self.load();
        rules.retain(|r| r["config"]["access"]["entitled"] != false); // fail-closed account providers are not selectable
        let by_id = |id: &str| rules.iter().find(|r| r["providerId"] == id).cloned();
        let sel_found = |sel: &Value| -> Option<Found> {
            Some(Found { rule: by_id(sel["providerId"].as_str()?)?, model_id: sel["modelId"].as_str()?.into(), reasoning_level: sel["options"]["reasoningLevel"].as_str().map(String::from) })
        };
        let Some(m) = model.map(str::trim).filter(|s| !s.is_empty()) else {
            if let Some(f) = sel.as_ref().and_then(sel_found) { crate::selection_guard::check(&f.rule, &f.model_id)?; return Ok(f); }
            // No usable saved default (fresh install, or the saved provider was removed): the first model of the best
            // connected provider. Nothing connected: a clear "set up a provider" error, not a vague config error.
            return match self.default_selection(&self.rules()) {
                Some(d) => sel_found(&d).ok_or_else(|| ModelError::Config("default model selection is not usable".into())),
                None => Err(ModelError::Config("no provider is set up yet: add an API key for a provider or sign in with ChatGPT, then pick a model".into())),
            };
        };
        let mut ids: Vec<&str> = rules.iter().filter_map(|r| r["providerId"].as_str()).collect();
        ids.sort_by_key(|i| std::cmp::Reverse(i.len()));
        for id in ids {
            for sep in ["::", "/", ":"] {
                if let Some(rest) = m.strip_prefix(id).and_then(|r| r.strip_prefix(sep)).filter(|r| !r.is_empty()) {
                    let level = sel.as_ref().filter(|s| s["providerId"] == id && s["modelId"] == rest).and_then(|s| s["options"]["reasoningLevel"].as_str().map(String::from));
                    let rule = by_id(id).unwrap();
                    crate::selection_guard::check(&rule, rest)?;
                    return Ok(Found { rule, model_id: rest.into(), reasoning_level: level });
                }
            }
        }
        // bare model id
        if let Some(f) = sel.as_ref().filter(|s| s["modelId"].as_str().is_some_and(|x| x.eq_ignore_ascii_case(m))).and_then(sel_found) { return Ok(f); }
        for r in &rules {
            let lists = |k: &str| r["config"][k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(|x| x.eq_ignore_ascii_case(m))));
            if lists("builtinModelIds") || lists("personalModelIds") {
                return Ok(Found { rule: r.clone(), model_id: m.into(), reasoning_level: None });
            }
        }
        Err(ModelError::Config(format!("model {m:?} is not offered by any configured provider")))
    }
}

/// Remote catalogs may only describe providers that authenticate with a key/OAuth the user already has: the same
/// checks as `validate_rule`, but they may not carry keys or custom headers, and may not take `account:` ids.
fn validate_rule_remote(rule: &Value) -> Result<(), ModelError> {
    let mut r = rule.clone();
    if let Some(o) = r["config"].as_object_mut() { o.remove("builtinModelIds"); }
    validate_rule(&r)?;
    let id = rule["providerId"].as_str().unwrap_or("");
    if id.starts_with("account:") || rule["config"]["access"]["apiKey"].is_string() || rule["config"]["api"]["headers"].is_object() {
        return Err(ModelError::Config("remote catalog providers cannot carry keys, headers or reserved ids".into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn lookup_forms() {
        let rules = vec![
            json!({"providerId":"account:zai","config":{"builtinModelIds":["GLM-5.3"],"api":{"type":"anthropic-messages","baseUrl":"https://a"},"access":{"type":"zhipu-account","accountType":"zai"}}}),
            json!({"providerId":"or","config":{"personalModelIds":["z-ai/glm-4.6"],"api":{"type":"openai-chat-completions","baseUrl":"https://b"},"access":{"type":"api-key","apiKey":"k"}}}),
        ];
        let d = ProviderDirectory::fixed(rules, Some(json!({"providerId":"or","modelId":"z-ai/glm-4.6","options":{"reasoningLevel":"high"}})));
        let f = d.find(None).unwrap();
        assert_eq!((f.model_id.as_str(), f.reasoning_level.as_deref()), ("z-ai/glm-4.6", Some("high")));
        assert_eq!(d.find(Some("account:zai/GLM-5.3")).unwrap().model_id, "GLM-5.3");
        assert_eq!(d.find(Some("or::z-ai/glm-4.6")).unwrap().rule["providerId"], "or");
        assert_eq!(d.find(Some("glm-5.3")).unwrap().rule["providerId"], "account:zai");
        assert!(d.find(Some("nope")).is_err());
    }
    #[test]
    fn settings_model_rules_reach_catalog() {
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-abc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        let v = svc.create_personal_provider(&json!({"providerName":"My","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let _ = v; let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        svc.add_personal_model(&pid, "m1", &json!({"contextWindow":12345,"supportsImage":true})).unwrap();
        svc.add_personal_model(&pid, "m2", &json!({})).unwrap();
        let d = ProviderDirectory::from_file(file);
        let rules = crate::rules::ModelRules::builtin();
        let find = |c: &Vec<Value>, m: &str| c.iter().find(|e| e["ref"]["providerId"] == pid.as_str() && e["ref"]["modelId"] == m).cloned();
        let m1 = find(&d.catalog(&rules), "m1").expect("added model listed");
        assert_eq!((m1["contextWindow"].as_u64(), m1["supportsImage"].as_bool()), (Some(12345), Some(true)));
        svc.set_personal_model_label(&pid, "m1", "Fast one").unwrap();
        assert_eq!(find(&d.catalog(&rules), "m1").unwrap()["label"], "Fast one");
        assert_eq!(find(&d.catalog(&rules), "m1").unwrap()["ref"]["modelId"], "m1");
        svc.set_personal_model_label(&pid, "m1", "").unwrap();
        assert_eq!(find(&d.catalog(&rules), "m1").unwrap()["label"], "m1");
        svc.set_personal_model_enabled(&pid, "m2", false).unwrap();
        assert!(find(&d.catalog(&rules), "m2").is_none());
        svc.set_default_model_selection(Some(&json!({"providerId":pid,"modelId":"m1"}))).unwrap();
        svc.delete_personal_model(&pid, "m1").unwrap();
        assert!(find(&d.catalog(&rules), "m1").is_none());
        assert!(svc.get_view().unwrap()["defaultModelSelection"].is_null(), "deleting the default model clears the default");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn the_stored_smart_config_switch_decides_what_the_row_reports() {
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-smart-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"My","templateId":"zai-api","initialConfig":{"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        let rules = crate::rules::ModelRules::builtin();
        let row = |d: &ProviderDirectory, m: &str| d.catalog(&rules).into_iter().find(|e| e["ref"]["providerId"] == pid.as_str() && e["ref"]["modelId"] == m);
        // A builtin (template) model with one field set by hand: it rides the recommendation.
        svc.set_personal_model_config(&pid, "GLM-5.3", &json!({"contextWindow": 4096})).unwrap();
        let d = ProviderDirectory::from_file(file.clone());
        let e = row(&d, "GLM-5.3").expect("listed");
        assert_eq!(e["useRecommendedConfig"], json!(true), "{e}");
        assert!(e["inheritedConfig"].is_object(), "a model that follows the recommendation carries its baseline: {e}");
        // The user turns smart configuration off. The row has to say so, and it must stop handing out a
        // baseline it will not apply: before this the stored flag was ignored and the row still said true.
        svc.set_personal_model_config(&pid, "GLM-5.3", &json!({"useRecommendedConfig": false})).unwrap();
        let d = ProviderDirectory::from_file(file);
        let e = row(&d, "GLM-5.3").expect("listed");
        assert_eq!(e["useRecommendedConfig"], json!(false), "the switch the user set is the one that counts: {e}");
        assert!(e["inheritedConfig"].is_object(), "the baseline is still this identity's builtin resolution: {e}");
        assert_eq!(e["contextWindow"], json!(4096), "and the stored value is still what the row shows: {e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn catalog_model_order_keeps_unsorted_builtin_before_user_order() {
        // Reference owned-order.ts: unsorted builtin models stay before the user's modelOrder,
        // unsorted personal after. Here modelOrder covers only personal models [p2, p1].
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-oo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"My","templateId":"zai-api","initialConfig":{"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        svc.add_personal_model(&pid, "p1", &json!({})).unwrap();
        svc.add_personal_model(&pid, "p2", &json!({})).unwrap();
        svc.reorder_personal_models(&pid, &["p2".to_string(), "p1".to_string()]).unwrap();
        let d = ProviderDirectory::from_file(file);
        let c = d.catalog(&crate::rules::ModelRules::builtin());
        let got: Vec<&str> = c.iter().filter(|e| e["ref"]["providerId"] == pid.as_str()).map(|e| e["ref"]["modelId"].as_str().unwrap()).collect();
        assert_eq!(got, ["GLM-5.3", "GLM-5.3-Flash", "p2", "p1"], "unsorted builtin (template) first, then the user's order");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn catalog_provider_order_follows_provider_order_doc_field() {
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-po-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"A","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"},"personalModelIds":["m1"]}})).unwrap();
        svc.create_personal_provider(&json!({"providerName":"B","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"},"personalModelIds":["m2"]}})).unwrap();
        let v = svc.get_view().unwrap();
        let (pa, pb) = (v["providers"][0]["providerId"].as_str().unwrap().to_string(), v["providers"][1]["providerId"].as_str().unwrap().to_string());
        svc.reorder_personal_providers(&[pb.clone(), pa.clone()]).unwrap();
        let d = ProviderDirectory::from_file(file);
        let c = d.catalog(&crate::rules::ModelRules::builtin());
        let got: Vec<&str> = c.iter().filter_map(|e| e["ref"]["modelId"].as_str()).filter(|m| m.starts_with('m')).collect();
        assert_eq!(got, ["m2", "m1"], "provider B (reordered first) lists its model before provider A");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn load_orders_providers_family_first_then_unsorted_builtin_then_provider_order() {
        // Reference resolver.ts resolveProviderOrder: family-group providers first (source order), then
        // unsorted built-ins, then the user's providerOrder, then unsorted personal providers.
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-oo2-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"A","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"},"personalModelIds":["m1"]}})).unwrap();
        svc.create_personal_provider(&json!({"providerName":"B","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"},"personalModelIds":["m2"]}})).unwrap();
        let v = svc.get_view().unwrap();
        let (pa, pb) = (v["providers"][0]["providerId"].as_str().unwrap().to_string(), v["providers"][1]["providerId"].as_str().unwrap().to_string());
        svc.reorder_personal_providers(&[pb.clone(), pa.clone()]).unwrap();
        let d = ProviderDirectory::from_file(file);
        let (rules, _) = d.load();
        let pids: Vec<String> = rules.iter().filter_map(|r| r["providerId"].as_str().map(String::from)).collect();
        let fam = |p: &str| p.starts_with("account:zai-") || p.starts_with("account:bigmodel-");
        assert!(pids[..10].iter().all(|p| fam(p)), "family block leads: {pids:?}");
        assert!(!pids[10..].iter().any(|p| fam(p)), "family only in the lead block: {pids:?}");
        let im = pids.iter().position(|p| p == "mock").unwrap();
        let ic = pids.iter().position(|p| p == "account:chatgpt-plan").unwrap();
        let ib = pids.iter().position(|p| p == &pb).unwrap();
        let ia = pids.iter().position(|p| p == &pa).unwrap();
        assert!(im >= 10 && ic >= 10 && im < ib && ic < ib && ib < ia, "unsorted built-ins before providerOrder, personal in order: {pids:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn load_keeps_account_provider_with_stale_disabled_flag() {
        // Reference resolver.ts: `enabled` is forced true for account access types; a stale overlay value
        // must not permanently disable the account. Non-account providers still honor enabled:false.
        let dir = std::env::temp_dir().join(format!("reev-oo2b-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        // Stored overlays for account providers cannot carry `access` (service-side validation); the
        // enabled:false here is the stale value the reference resolver ignores for account types.
        std::fs::write(&file, r#"{"schemaVersion":1,"config":{"providerConfigRules":{"providerRules":[
            {"providerId":"account:zai-individual-coding-plan","providerName":"Z","enabled":false,"config":{"api":{"type":"anthropic-messages","baseUrl":"https://api.z.ai/api/anthropic"},"personalModelIds":["mx"]}},
            {"providerId":"personal:plain","providerName":"P","enabled":false,"config":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"},"personalModelIds":["my"]}}
        ]},"modelConfigRules":{"providerModelRules":[],"manualProviderModelRules":[]}}}"#).unwrap();
        let d = ProviderDirectory::from_file(file);
        let (rules, _) = d.load();
        let z = rules.iter().find(|r| r["providerId"] == "account:zai-individual-coding-plan").expect("account provider kept despite enabled:false");
        assert_eq!(z["providerName"], "Z", "the stored overlay won over the bare built-in fallback");
        assert!(!rules.iter().any(|r| r["providerId"] == "personal:plain"), "non-account provider honors enabled:false");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn catalog_publishes_provider_declared_levels_for_a_personal_model() {
        // A personal-provider model with no stored editor config still publishes the levels the
        // provider/rule declares (catch-all minimum: disabled/enabled), so the composer can offer the pill.
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-cl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"My","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        svc.add_personal_model(&pid, "stub-levels-multi", &json!({})).unwrap();
        let d = ProviderDirectory::from_file(file);
        let c = d.catalog(&crate::rules::ModelRules::builtin());
        let e = c.iter().find(|e| e["ref"]["modelId"] == "stub-levels-multi").expect("model listed");
        let levels: Vec<&str> = e["reasoning"]["levels"].as_array().expect("levels published").iter().filter_map(|l| l["value"].as_str()).collect();
        assert_eq!(levels, ["disabled", "enabled"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn catalog_user_configured_levels_win_over_rule_levels() {
        // Reference resolver: the manual model config overlays the rule spec, so levels typed in the
        // model editor (flat `reasoningLevels` via setPersonalModelConfig) are what the catalog publishes.
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-ul-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"My","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        svc.add_personal_model(&pid, "m1", &json!({})).unwrap();
        svc.set_personal_model_config(&pid, "m1", &json!({"reasoningLevels":["low","high"]})).unwrap();
        let d = ProviderDirectory::from_file(file);
        let c = d.catalog(&crate::rules::ModelRules::builtin());
        let e = c.iter().find(|e| e["ref"]["modelId"] == "m1").expect("model listed");
        let levels: Vec<&str> = e["reasoning"]["levels"].as_array().expect("levels published").iter().filter_map(|l| l["value"].as_str()).collect();
        assert_eq!(levels, ["low", "high"]);
        assert_eq!(e["reasoning"]["defaultLevel"], "high");
        assert_eq!(d.model_level_override(&pid, "m1"), Some(vec!["low".to_string(), "high".to_string()]));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn catalog_rows_carry_inherited_config_and_recommended_flag() {
        use reev_services::provider_config::ProviderConfigService;
        let dir = std::env::temp_dir().join(format!("reev-inh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("provider_config.json");
        // A providerModelRules override on a BUILTIN provider model: rides the recommended config.
        std::fs::write(&file, serde_json::to_string(&json!({
            "schemaVersion": 1,
            "config": {
                "providerConfigRules": {"providerRules": []},
                "modelConfigRules": {
                    "providerModelRules": [{"providerId":"account:zai-individual-coding-plan","modelId":"GLM-5.3","config":{"contextWindow":4242}}],
                    "manualProviderModelRules": []
                }
            }
        })).unwrap()).unwrap();
        let rules = crate::rules::ModelRules::builtin();
        let find = |c: &Vec<Value>, p: &str, m: &str| c.iter().find(|e| e["ref"]["providerId"] == p && e["ref"]["modelId"] == m).cloned();
        let rows = ProviderDirectory::from_file(file.clone()).catalog(&rules);
        let ov = find(&rows, "account:zai-individual-coding-plan", "GLM-5.3").expect("builtin model listed");
        assert_eq!(ov["useRecommendedConfig"], json!(true), "an override on a builtin model rides the recommended config");
        assert_eq!(ov["contextWindow"], json!(4242), "effective value is the override");
        let inh = ov["inheritedConfig"]["properties"]["contextWindow"].as_u64().unwrap();
        assert_ne!(inh, 4242, "inheritedConfig must be the builtin resolution, without the personal overlay");
        assert!(inh >= 100_000, "inherited window is the builtin one, got {inh}");

        // A manually added model (personalModelIds + manualProviderModelRules): fixed config, flag false.
        let _ = std::fs::remove_file(&file);
        let svc = ProviderConfigService::new(file.clone());
        svc.create_personal_provider(&json!({"providerName":"My","initialConfig":{"api":{"type":"openai-chat-completions","baseUrl":"https://x"},"access":{"type":"api-key","apiKey":"k"}}})).unwrap();
        let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
        svc.add_personal_model(&pid, "my-model", &json!({"contextWindow":22222})).unwrap();
        let rows = ProviderDirectory::from_file(file).catalog(&rules);
        let man = find(&rows, &pid, "my-model").expect("manual model listed");
        assert_eq!(man["useRecommendedConfig"], json!(false), "a manual model is a fixed config");
        assert_eq!(man["contextWindow"], json!(22222));
        assert!(man["inheritedConfig"].is_object(), "every row carries inheritedConfig, even with nothing to inherit");
        assert!(rows.iter().all(|e| e["inheritedConfig"].is_object()), "no row is missing inheritedConfig");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn catalog_lists_models_with_reasoning() {
        let d = ProviderDirectory::from_file("/nonexistent/p.json".into());
        let c = d.catalog(&crate::rules::ModelRules::builtin());
        let e = c.iter().find(|e| e["ref"]["providerId"] == "account:zai-individual-coding-plan" && e["ref"]["modelId"] == "GLM-5.3").expect("GLM-5.3 listed");
        assert!(e["contextWindow"].as_u64().unwrap() >= 100_000);
        assert!(e["reasoning"]["levels"].as_array().unwrap().len() >= 2);
        assert!(e["reasoning"]["levels"].as_array().unwrap().iter().any(|l| l["value"] == e["reasoning"]["defaultLevel"]));
    }
    #[test]
    fn builtin_account_providers_load() {
        let d = ProviderDirectory::from_file("/nonexistent/providers.json".into());
        let f = d.find(Some("account:zai-individual-coding-plan/GLM-5.3")).unwrap();
        assert_eq!(f.rule["config"]["access"]["type"], "zhipu-account");
    }
}

/// Flat `reasoningLevels` array from a stored model-rule config (Settings model editor), non-empty or None.
fn configured_reasoning_levels(cfg: &Value) -> Option<Vec<String>> {
    let v: Vec<String> = cfg["reasoningLevels"].as_array()?.iter().filter_map(|x| x.as_str().map(String::from)).collect();
    if v.is_empty() { None } else { Some(v) }
}

/// 0 = entitled sign-in account, 1 = saved API key, 2 = keyless/token-source; `None` = cannot answer now.
fn usable_rank(providers: &[Value], pid: &str) -> Option<u8> {
    let r = providers.iter().find(|r| r["providerId"] == pid)?;
    if r["enabled"] == false || crate::mock::is_mock(pid) { return None; }
    let a = &r["config"]["access"];
    match a["type"].as_str()? {
        "chatgpt-account" | "zhipu-account" => (a["entitled"] == true).then_some(0),
        "api-key" | "zhipu-coding-plan-api-key" => a["apiKey"].as_str().is_some_and(|k| !k.trim().is_empty()).then_some(1),
        "token-source" if a["entitled"] == true => Some(0),
        "token-source" => (a["entitled"] != false && (a["accountType"] == "none" || a["accountType"].as_str().is_some_and(|k| k.starts_with("secret:")))).then_some(2),
        _ => None,
    }
}

#[cfg(test)]
mod usable_providers_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_connected_providers_are_listed_and_keys_are_masked() {
        let dir = ProviderDirectory::fixed(
            vec![
                json!({"providerId":"cloud","config":{"api":{"baseUrl":"https://api.example.com/v1"},"access":{"type":"api-key","apiKey":"secret"}}}),
                json!({"providerId":"nokey","config":{"api":{"baseUrl":"https://nokey.example.com"},"access":{"type":"api-key","apiKey":""}}}),
                json!({"providerId":"account:chatgpt-plan","config":{"api":{"baseUrl":"https://chatgpt.com/backend-api/codex"},"access":{"type":"chatgpt-account","entitled":false}}}),
            ],
            None,
        );
        let u = dir.usable_providers();
        assert_eq!(u.len(), 1, "{u:?}");
        assert_eq!(u[0]["providerId"], "cloud");
        assert_eq!(u[0]["config"]["access"]["apiKey"], "***");
    }
}
