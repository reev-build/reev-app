//! Model capability table: context window, max output, tools / vision / cache / reasoning, with safe defaults for
//! models nothing knows (128k window, 8192 output, no cache claim) and a persisted user override path.
//!
//! The table itself is the built-in rule set (`rules.rs`); this module reads it, labels where each answer came
//! from (`builtin` | `default` | `override`), and translates user overrides into last-applied site rules so the
//! request clamp (`max_output_tokens`), the model catalog and the UI all see the same numbers.
use crate::directory::ProviderDirectory;
use crate::rules::ModelRules;
use crate::types::{ApiType, ModelError};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const MIN_WINDOW: u64 = 1_000;
pub const MAX_WINDOW: u64 = 10_000_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    pub model_id: String,
    pub context_window: u64,
    pub max_output_tokens: u64,
    pub supports_tools: bool,
    pub supports_vision: bool,
    /// `Some(true)`: the provider caches prompts (explicit or automatic). `None`: unknown gateway, do not count on it.
    pub supports_cache: Option<bool>,
    pub supports_reasoning: bool,
    /// `builtin` (a rule names this model), `default` (unknown model, safe defaults) or `override` (user value in play).
    pub source: &'static str,
}

impl Capabilities {
    pub fn to_json(&self) -> Value {
        json!({"modelId":self.model_id,"contextWindow":self.context_window,"maxOutputTokens":self.max_output_tokens,
            "supportsTools":self.supports_tools,"supportsVision":self.supports_vision,"supportsCache":self.supports_cache,
            "supportsReasoning":self.supports_reasoning,"known":self.source != "default","source":self.source})
    }
}

/// Prompt-cache support by API / host, from the provider docs (PROMPT_CACHING_TABLE): Anthropic explicit; OpenAI, Gemini,
/// DeepSeek, Kimi and Z.AI GLM automatic. Anything else is unknown, not false.
pub fn cache_support(api: ApiType, base_url: &str) -> Option<bool> {
    if api == ApiType::AnthropicMessages { return Some(true); }
    let host = base_url.split("://").nth(1).unwrap_or(base_url).split('/').next().unwrap_or("").to_lowercase();
    const KNOWN: [&str; 8] = ["openai.com", "chatgpt.com", "z.ai", "bigmodel.cn", "deepseek.com", "moonshot.", "kimi.", "googleapis.com"];
    KNOWN.iter().any(|k| host.contains(k)).then_some(true)
}

/// Capabilities of `model_id` over `rules` (pass `directory.rules()` to include user overrides).
pub fn lookup(rules: &ModelRules, model_id: &str, api: ApiType, base_url: &str) -> Result<Capabilities, ModelError> {
    let r = rules.resolve(model_id, api, base_url)?;
    let source = match r.config["_capabilitySource"].as_str() { Some("default") => "default", _ => "builtin" };
    let overridden = r.config["properties"]["_userOverride"] == true;
    Ok(Capabilities {
        model_id: model_id.into(),
        context_window: r.info.context_window,
        max_output_tokens: r.info.max_output_tokens.unwrap_or(crate::rules::SAFE_MAX_OUTPUT).min(r.info.context_window),
        supports_tools: r.info.supports_tool_call,
        supports_vision: r.info.supports_image,
        supports_cache: cache_support(api, base_url),
        // the catch-all declares generic levels for every model; only a model something names counts as reasoning-capable
        supports_reasoning: !r.info.reasoning_levels.is_empty() && source != "default",
        source: if overridden { "override" } else { source },
    })
}

fn escape(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c.to_string() } else { format!("\\{c}") }).collect()
}

/// One user override: which model (optionally narrowed to an API type / base URL) and the fields to replace.
pub fn override_to_rule(o: &Value) -> Result<Value, ModelError> {
    let bad = |m: String| Err(ModelError::Config(format!("capability override: {m}")));
    let id = o["modelId"].as_str().unwrap_or("").trim();
    if id.is_empty() || id.len() > 200 { return bad("modelId is required".into()); }
    let mut props = json!({"_userOverride": true});
    let mut specs = json!({});
    let window = match o.get("contextWindow") { None | Some(Value::Null) => None, Some(v) => match v.as_u64() {
        Some(w) if (MIN_WINDOW..=MAX_WINDOW).contains(&w) => Some(w),
        _ => return bad(format!("contextWindow must be a whole number between {MIN_WINDOW} and {MAX_WINDOW}")) } };
    if let Some(w) = window { props["contextWindow"] = json!(w); }
    match o.get("maxOutputTokens") { None | Some(Value::Null) => {}, Some(v) => match v.as_u64() {
        Some(m) if m >= 1 && window.map_or(m <= MAX_WINDOW, |w| m <= w) => { specs["maxOutputTokens"] = json!({"max": m}); }
        _ => return bad("maxOutputTokens must be at least 1 and no larger than the context window".into()) } }
    for (key, f) in [("supportsTools", 0), ("supportsVision", 1)] {
        match o.get(key) { None | Some(Value::Null) => {}, Some(Value::Bool(b)) => {
            if f == 0 { props["supportsToolCall"] = json!(b); } else { props["inputFormat"] = json!({"supportsImage": b}); } }
            _ => return bad(format!("{key} must be true or false")) }
    }
    if props.as_object().map_or(0, |m| m.len()) == 1 && specs.as_object().map_or(true, |m| m.is_empty()) { return bad("nothing to override".into()); }
    let mut rule = json!({"modelMatch": escape(id), "config": {"properties": props, "optionSpecs": specs}});
    if let Some(a) = o["apiType"].as_str().filter(|a| !a.is_empty()) {
        let t = ApiType::parse(a).ok_or_else(|| ModelError::Config(format!("capability override: unknown apiType {a:?}")))?;
        rule["apiTypeMatch"] = json!(escape(t.as_str()));
    }
    if let Some(u) = o["baseUrl"].as_str().filter(|u| !u.is_empty()) { rule["baseUrlMatch"] = json!(format!("{}/?", escape(u.trim_end_matches('/')))); }
    Ok(rule)
}

/// Persisted user overrides. Plain JSON file next to the provider config, private (0600), applied to a directory.
pub struct CapabilityOverrides {
    file: Option<PathBuf>,
    items: Mutex<Vec<Value>>,
    dir: Arc<ProviderDirectory>,
}

impl CapabilityOverrides {
    pub fn new(dir: Arc<ProviderDirectory>, file: Option<PathBuf>) -> Self {
        let items = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok()).unwrap_or_default();
        let s = Self { file, items: Mutex::new(vec![]), dir };
        // a corrupt or hand-edited entry is dropped, never fatal
        let ok: Vec<Value> = items.into_iter().filter(|o| override_to_rule(o).is_ok()).collect();
        *s.items.lock().unwrap_or_else(|e| e.into_inner()) = ok;
        s.apply();
        s
    }
    fn key(o: &Value) -> (String, String, String) {
        let g = |k: &str| o[k].as_str().unwrap_or("").to_string();
        (g("modelId").to_lowercase(), g("apiType"), g("baseUrl").trim_end_matches('/').to_string())
    }
    fn apply(&self) {
        let rules: Vec<Value> = self.items.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(|o| override_to_rule(o).ok()).collect();
        self.dir.set_capability_overrides(rules);
    }
    fn persist(&self, items: &[Value]) -> Result<(), ModelError> {
        let Some(path) = &self.file else { return Ok(()) };
        let io = |e: std::io::Error| ModelError::Config(format!("write {}: {e}", path.display()));
        if let Some(d) = path.parent() { std::fs::create_dir_all(d).map_err(io)?; }
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec_pretty(items).unwrap_or_default()).map_err(io)?;
        #[cfg(unix)]
        { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600)); }
        std::fs::rename(&tmp, path).map_err(io)
    }
    pub fn list(&self) -> Vec<Value> { self.items.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Add or replace (same model + apiType + baseUrl) after validating; persists, then applies live.
    pub fn set(&self, o: &Value) -> Result<(), ModelError> {
        override_to_rule(o)?;
        let mut clean = json!({"modelId": o["modelId"].as_str().unwrap_or("").trim()});
        for k in ["apiType", "baseUrl", "contextWindow", "maxOutputTokens", "supportsTools", "supportsVision"] {
            if !o[k].is_null() { clean[k] = o[k].clone(); }
        }
        {
            let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
            let mut next = items.clone();
            match next.iter_mut().find(|x| Self::key(x) == Self::key(&clean)) { Some(x) => *x = clean, None => next.push(clean) }
            self.persist(&next)?;
            *items = next;
        }
        self.apply();
        Ok(())
    }
    pub fn clear(&self, model_id: &str, api_type: Option<&str>, base_url: Option<&str>) -> Result<bool, ModelError> {
        let probe = json!({"modelId": model_id, "apiType": api_type, "baseUrl": base_url});
        let removed = {
            let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
            let next: Vec<Value> = items.iter().filter(|x| Self::key(x) != Self::key(&probe)).cloned().collect();
            let removed = next.len() != items.len();
            if removed { self.persist(&next)?; *items = next; }
            removed
        };
        if removed { self.apply(); }
        Ok(removed)
    }
    /// Capabilities of a configured provider's model (overrides included).
    pub fn get(&self, provider_id: &str, model_id: &str) -> Result<Capabilities, ModelError> {
        let p = self.dir.find_raw(provider_id).ok_or_else(|| ModelError::Config(format!("unknown provider {provider_id:?}")))?;
        let api = p["config"]["api"]["type"].as_str().and_then(ApiType::parse).ok_or_else(|| ModelError::Config("provider has no api type".into()))?;
        lookup(&self.dir.rules(), model_id, api, p["config"]["api"]["baseUrl"].as_str().unwrap_or(""))
    }
    /// RPC: `capabilities.get {providerId, modelId}`, `.list`, `.set {modelId, contextWindow?, ...}`, `.clear {modelId, apiType?, baseUrl?}`.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        let s = |k: &str| args[k].as_str().filter(|v| !v.is_empty());
        match method {
            "capabilities.get" => {
                let (Some(p), Some(m)) = (s("providerId"), s("modelId")) else { return Err("providerId and modelId are required".into()) };
                self.get(p, m).map(|c| c.to_json()).map_err(|e| e.to_string())
            }
            "capabilities.list" => Ok(json!({"overrides": self.list(), "defaults": {"contextWindow": crate::rules::SAFE_CONTEXT_WINDOW, "maxOutputTokens": crate::rules::SAFE_MAX_OUTPUT}})),
            "capabilities.set" => self.set(args).map(|_| json!({"ok": true, "overrides": self.list()})).map_err(|e| e.to_string()),
            "capabilities.clear" => {
                let Some(m) = s("modelId") else { return Err("modelId is required".into()) };
                self.clear(m, s("apiType"), s("baseUrl")).map(|r| json!({"removed": r})).map_err(|e| e.to_string())
            }
            _ => Err(format!("unknown method {method}")),
        }
    }
}
