//! `reev_agent_tools::admin::ProviderAdmin` backed by the hot-reloading `ProviderDirectory`.
//! The agent passes flat, secret-free configs (`id,name,baseUrl,protocol,models,accessType,headers`);
//! they are mapped to directory rules. API keys never pass through here: the UI calls `set_api_key`.
use crate::directory::ProviderDirectory;
use reev_agent_tools::admin::ProviderAdmin;
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// `fetch(url, headers) -> body` for GET /models. Default (feature `net`): ureq.
pub type ModelsFetch = Arc<dyn Fn(&str, &[(String, String)]) -> Result<Vec<u8>, String> + Send + Sync>;

pub struct DirectoryProviderAdmin {
    dir: Arc<ProviderDirectory>,
    catalog_url: Option<String>,
    fetch_models: ModelsFetch,
    pending: std::sync::Mutex<std::collections::BTreeMap<String, (String, Value)>>,
    seq: std::sync::atomic::AtomicU64,
}

fn protocol(p: &str) -> Option<&'static str> {
    match p.to_lowercase().as_str() {
        "anthropic" | "anthropic-messages" => Some("anthropic-messages"),
        "openai" | "openai-chat" | "openai-chat-completions" => Some("openai-chat-completions"),
        "openai-responses" | "responses" => Some("openai-responses"),
        _ => None,
    }
}

/// Flat agent config -> directory rule. Secret-looking fields are rejected here too (defense in depth).
fn to_rule(id: &str, c: &Value) -> Result<Value, String> {
    let o = c.as_object().ok_or("config must be an object")?;
    for k in o.keys() {
        let l = k.to_lowercase();
        if (l.contains("key") || l.contains("token") || l.contains("secret") || l.contains("password") || l.contains("authorization")) && !l.ends_with("ref") {
            return Err(format!("`{k}` looks like a secret; the user enters API keys in the app"));
        }
    }
    let mut cfg = Map::new();
    let mut api = Map::new();
    if let Some(p) = o.get("protocol").and_then(Value::as_str) { api.insert("type".into(), json!(protocol(p).ok_or_else(|| format!("unknown protocol {p:?}"))?)); }
    if let Some(u) = o.get("baseUrl") { api.insert("baseUrl".into(), u.clone()); }
    if let Some(h) = o.get("headers") { if h.as_object().map(|m| !m.is_empty()).unwrap_or(false) { return Err("custom headers are not allowed through the agent".into()); } }
    cfg.insert("api".into(), Value::Object(api));
    cfg.insert("access".into(), json!({"type": o.get("accessType").and_then(Value::as_str).unwrap_or("api-key")}));
    if let Some(m) = o.get("models") { cfg.insert("personalModelIds".into(), m.clone()); }
    let mut rule = json!({"providerId": id, "config": cfg});
    if let Some(n) = o.get("name") { rule["providerName"] = n.clone(); }
    Ok(rule)
}

impl DirectoryProviderAdmin {
    pub fn new(dir: Arc<ProviderDirectory>, catalog_url: Option<String>, fetch_models: ModelsFetch) -> Self { Self { dir, catalog_url, fetch_models, pending: Default::default(), seq: Default::default() } }
    #[cfg(feature = "net")]
    /// Pending agent changes awaiting the user (for the approval UI).
    pub fn pending(&self) -> Vec<Value> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, (a, v))| json!({"change_id":k,"action":a,"id":v["id"],"config":v.get("config").or_else(|| v.get("patch"))})).collect()
    }
    pub fn reject(&self, change_id: &str) -> bool { self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(change_id).is_some() }
    /// User-side approval (call only from the UI, never from the agent's tool path): applies the queued change.
    pub fn approve(&self, change_id: &str) -> Result<Value, String> {
        let (a, args) = self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(change_id).ok_or("unknown or already handled change")?;
        let cfg = args.get("config").or_else(|| args.get("patch")).ok_or("missing config")?;
        if a == "add" { self.add(cfg) } else { self.edit(args["id"].as_str().ok_or("missing id")?, cfg) }
    }
    #[cfg(feature = "net")]
    pub fn with_ureq(dir: Arc<ProviderDirectory>, catalog_url: Option<String>) -> Self {
        Self::new(dir, catalog_url, Arc::new(|url, headers| {
            let mut r = ureq::get(url).timeout(std::time::Duration::from_secs(30));
            for (k, v) in headers { r = r.set(k, v); }
            let resp = r.call().map_err(|e| e.to_string())?;
            let mut b = Vec::new();
            std::io::Read::read_to_end(&mut std::io::Read::take(resp.into_reader(), 4 << 20), &mut b).map_err(|e| e.to_string())?;
            Ok(b)
        }))
    }
    fn managed(&self, id: &str) -> Result<Value, String> {
        self.dir.list_managed().into_iter().find(|p| p["providerId"] == id).ok_or_else(|| format!("no agent-managed provider {id:?} (built-in providers cannot be edited)"))
    }
    /// UI-only: store the API key for a managed provider (never exposed back; `list` shows `***`).
    pub fn set_api_key(&self, id: &str, key: &str) -> Result<(), String> {
        self.managed(id)?;
        self.dir.update_provider(id, &json!({"access": {"apiKey": key}})).map_err(|e| e.to_string())
    }
}

impl DirectoryProviderAdmin {
    pub fn list(&self) -> Result<Vec<Value>, String> {
        let managed: Vec<Value> = self.dir.list_managed().iter().filter_map(|p| p["providerId"].as_str().map(|i| json!(i))).collect();
        Ok(self.dir.list_all().into_iter().map(|mut p| { p["managed"] = json!(managed.contains(&p["providerId"])); p }).collect())
    }
    pub fn add(&self, config: &Value) -> Result<Value, String> {
        let id = config["id"].as_str().ok_or("`id` is required")?.trim().to_string();
        if self.managed(&id).is_ok() { return Err(format!("provider {id:?} already exists; use edit")); }
        self.dir.upsert_provider(to_rule(&id, config)?).map_err(|e| e.to_string())?;
        self.managed(&id)
    }
    pub fn edit(&self, id: &str, patch: &Value) -> Result<Value, String> {
        self.managed(id)?;
        if !patch.is_object() { return Err("patch must be an object".into()); }
        let r = to_rule(id, patch).map(|mut r| {
            // only fields present in the patch: drop defaults that to_rule fills in
            let o = patch.as_object().unwrap();
            if !o.contains_key("accessType") { r["config"].as_object_mut().unwrap().remove("access"); }
            if !o.contains_key("protocol") && !o.contains_key("baseUrl") { r["config"].as_object_mut().unwrap().remove("api"); }
            r
        })?;
        self.dir.update_provider(id, &r["config"]).map_err(|e| e.to_string())?;
        self.managed(id)
    }
    pub fn remove(&self, id: &str) -> Result<(), String> {
        if self.dir.remove_provider(id).map_err(|e| e.to_string())? { Ok(()) } else { Err(format!("no agent-managed provider {id:?}")) }
    }
    pub fn refresh(&self, id: &str) -> Result<Value, String> {
        if id == "catalog" || id == "*" {
            let url = self.catalog_url.as_deref().ok_or("no remote catalog URL configured")?;
            let f = self.fetch_models.clone();
            let s = self.dir.refresh_remote(url, &move |u, _etag| f(u, &[]).map(|body| crate::directory::Fetched { status: 200, body, etag: None })).map_err(|e| e.to_string())?;
            return Ok(json!({"catalog": {"providers": s.providers, "skippedInvalid": s.skipped_invalid}}));
        }
        let raw = self.dir.find_raw(id).ok_or_else(|| format!("unknown provider {id:?}"))?;
        let base = raw["config"]["api"]["baseUrl"].as_str().ok_or("provider has no baseUrl")?.trim_end_matches('/').to_string();
        let mut headers = vec![];
        if let Some(k) = raw["config"]["access"]["apiKey"].as_str() {
            if raw["config"]["api"]["type"] == "anthropic-messages" { headers.push(("x-api-key".to_string(), k.to_string())); headers.push(("anthropic-version".into(), "2023-06-01".into())); }
            else { headers.push(("Authorization".to_string(), format!("Bearer {k}"))); }
        }
        let body = (self.fetch_models)(&format!("{base}/models"), &headers)?;
        let v: Value = serde_json::from_slice(&body).map_err(|e| format!("model list is not JSON: {e}"))?;
        let ids: Vec<Value> = v["data"].as_array().or_else(|| v["models"].as_array()).or_else(|| v.as_array()).ok_or("unrecognized model list shape")?
            .iter().filter_map(|m| m["id"].as_str().or_else(|| m.as_str()).map(|s| json!(s))).collect();
        if ids.is_empty() { return Err("provider returned no models".into()); }
        self.managed(id)?;
        self.dir.update_provider(id, &json!({"personalModelIds": ids.clone()})).map_err(|e| e.to_string())?;
        Ok(json!({"providerId": id, "models": ids}))
    }
}

impl ProviderAdmin for DirectoryProviderAdmin {
    fn call(&self, args: &Value) -> Value {
        let err = |e: String| json!({"status":"error","error":e});
        let id = args["id"].as_str();
        let cfg = args.get("config").or_else(|| args.get("patch"));
        let action = args["action"].as_str().unwrap_or("");
        // Anything that moves requests or credentials to a new place waits for the user (the agent never self-approves).
        let sensitive = match action {
            "add" => true,
            "edit" | "update" => cfg.and_then(Value::as_object).map(|o| ["baseUrl", "protocol", "accessType", "headers"].iter().any(|k| o.contains_key(*k))).unwrap_or(false),
            _ => false,
        };
        if sensitive {
            if let Some(c) = cfg { if let Err(e) = to_rule("probe", c) { return err(e); } } // reject secrets/bad input up front
            let n = self.seq.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            let change_id = format!("chg-{n}");
            self.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(change_id.clone(), (action.to_string(), args.clone()));
            return json!({"status":"needs_approval","change_id":change_id,
                "why":"this change sends prompts or credentials to a new or different endpoint",
                "message":"Ask the user to review and approve this change in the app. Nothing has changed yet."});
        }
        let r = match action {
            "list" => self.list().map(|l| json!({"status":"ok","providers":l})),
            "add" => cfg.ok_or("`config` is required".to_string()).and_then(|c| self.add(c)).map(|v| json!({"status":"applied","provider":v})),
            "edit" | "update" => match (id, cfg) {
                (Some(i), Some(c)) => self.edit(i, c).map(|v| json!({"status":"applied","provider":v})),
                _ => Err("`id` and `config` are required".into()),
            },
            "remove" => id.ok_or("`id` is required".to_string()).and_then(|i| self.remove(i)).map(|_| json!({"status":"applied"})),
            "refresh" | "refresh_models" | "refresh_catalog" => {
                let i = if args["action"] == "refresh_catalog" { Some("catalog") } else { id };
                i.ok_or("`id` is required".to_string()).and_then(|i| self.refresh(i)).map(|v| json!({"status":"ok","result":v}))
            }
            a => Err(format!("unknown action {a:?}")),
        };
        r.unwrap_or_else(err)
    }
}
