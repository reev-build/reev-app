//! Bridge to `reev-agent-auth` (feature `auth`):
//! * `AuthTokenSource`: `AuthManager` (+ vault secrets) as the model layer's `TokenSource`.
//! * `sync_registry`: mirrors the registry's providers into `ProviderDirectory` rules and keeps them in sync on every
//!   registry change (hot reload). The registry is the single source of truth for those providers.
//! * `RegistryProviderAdmin`: `reev_agent_tools::admin::ProviderAdmin` on top of the registry, so the agent's
//!   changes go through the registry's approval rules (new endpoints / auth / headers are queued for the user).
use crate::auth::{Renewal, TokenSource};
use crate::directory::ProviderDirectory;
use reev_agent_auth::manage::ProviderTool;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::providers::Protocol;
use reev_agent_auth::registry::{AuthSpec, ProviderRegistry, SecretResolver, Snapshot};
use reev_agent_auth::AuthError;
use reev_agent_tools::admin::ProviderAdmin;
use serde_json::{json, Value};
use std::sync::Arc;

/// `provider` argument: an OAuth token key (`chatgpt`, `github-copilot`, ...) or `secret:<vault name>`.
pub struct AuthTokenSource { pub auth: Arc<AuthManager>, pub secrets: Arc<dyn SecretResolver> }
impl TokenSource for AuthTokenSource {
    fn access_token(&self, provider: &str) -> Result<Option<String>, String> {
        if let Some(name) = provider.strip_prefix("secret:") { return Ok(self.secrets.secret(name)); }
        match self.auth.access_token(provider) {
            Ok(t) => Ok(Some(t)),
            Err(AuthError::NotSignedIn(_)) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    /// Forces the manager to refresh when the stored token is (nearly) expired. After a 401 with a token that is still
    /// "valid" locally, it re-reads the store; true only if the token changed.
    fn refresh(&self, provider: &str) -> bool {
        if provider.starts_with("secret:") { return false; }
        let before = self.auth.token_set(provider).ok().flatten().map(|t| t.access_token);
        match self.auth.load_token_set(provider) { Ok(t) => Some(t.access_token) != before, Err(_) => false }
    }
    /// A 401/403 on a token that still looks valid locally is exactly the case `load_token_set` will not fix (it
    /// only refreshes near expiry), so this forces the refresh. Unreachable means the attempt said nothing about the
    /// account: the endpoint was never reached, it answered 5xx, it throttled us (429), or the store could not be
    /// written. A refusal is the provider rejecting the sign-in itself.
    fn renew(&self, provider: &str) -> Renewal {
        if provider.starts_with("secret:") { return Renewal::None; }
        match self.auth.refresh_now(provider) {
            Ok(_) => Renewal::Renewed,
            Err(AuthError::Network(_)) | Err(AuthError::Storage(_)) => Renewal::Unreachable,
            // `classify_refresh_failure` keeps a 5xx and a 429 as `Http{status}` on purpose (it must not erase
            // credentials), so they arrive here and used to be read as a refusal - which signed the account out
            // because the token endpoint had a bad minute.
            Err(AuthError::Http { status, .. }) if status == 429 || (500..=599).contains(&status) => Renewal::Unreachable,
            // A 200 that carries no access token is the same class one layer further in: the endpoint answered, we
            // could not read it. Nothing there says the account lost its entitlement.
            Err(AuthError::Protocol(_)) => Renewal::Unreachable,
            // Everything else is the provider saying no: a dead refresh token (`SignInExpired`) or a rejected
            // client (`invalid_client`), which no retry can fix.
            Err(_) => Renewal::Refused,
        }
    }
    fn extra_headers(&self, provider: &str) -> Vec<(String, String)> {
        match self.auth.token_set(provider) {
            Ok(Some(t)) => t.account.account_id.map(|id| vec![("chatgpt-account-id".to_string(), id)]).unwrap_or_default(),
            _ => vec![],
        }
    }
}

fn api_type(p: Protocol) -> &'static str {
    match p { Protocol::OpenAiChat => "openai-chat-completions", Protocol::OpenAiResponses => "openai-responses", Protocol::AnthropicMessages => "anthropic-messages" }
}

/// Directory rules for the registry snapshot. Credentials are never copied: auth is a `token-source` reference.
/// A provider whose models use different wire protocols (OpenCode Zen) becomes one rule per protocol: the main one keeps
/// the provider id, the others are `<id>~<protocol>` with the same label, so selection by (providerId, modelId) still routes right.
pub fn rules_from_snapshot(s: &Snapshot) -> Vec<Value> {
    let mut out = vec![];
    for p in s.providers.values().filter(|p| p.config.enabled) {
        let c = &p.config;
        let access = match &c.auth {
            AuthSpec::None => json!({"type":"token-source","accountType":"none","bearer":true}),
            AuthSpec::OAuth { token_key } => json!({"type":"token-source","accountType":token_key,
                "codex": c.base_url.contains("chatgpt.com/backend-api/codex")}),
            AuthSpec::ApiKey { secret_ref, header, scheme } => json!({"type":"token-source","accountType":format!("secret:{secret_ref}"),
                "bearer": c.protocol != Protocol::AnthropicMessages || (!scheme.is_empty() && !header.eq_ignore_ascii_case("x-api-key"))}),
        };
        let mut groups: Vec<(Protocol, Vec<&str>)> = vec![(c.protocol, vec![])];
        for m in &p.models {
            let pr = m.protocol.unwrap_or(c.protocol);
            match groups.iter_mut().find(|g| g.0 == pr) { Some(g) => g.1.push(m.id.as_str()), None => groups.push((pr, vec![m.id.as_str()])) }
        }
        for (i, (pr, ids)) in groups.iter().enumerate() {
            if i > 0 && ids.is_empty() { continue; }
            let id = if i == 0 { c.id.clone() } else { format!("{}~{}", c.id, api_type(*pr)) };
            let mut acc = access.clone();
            if *pr == Protocol::AnthropicMessages && acc["bearer"] == true && matches!(c.auth, AuthSpec::ApiKey { .. }) && i > 0 { acc["bearer"] = json!(false); }
            out.push(json!({"providerId": id, "providerName": c.name, "source": "registry", "registryId": c.id,
                "config": {"api": {"type": api_type(*pr), "baseUrl": c.base_url, "headers": c.headers},
                           "access": acc, "personalModelIds": ids}}));
        }
    }
    out
}

/// Initial mirror + hot-reload hook. Returns the number of providers mirrored.
pub fn sync_registry(dir: &Arc<ProviderDirectory>, reg: &Arc<ProviderRegistry>) -> usize {
    let n = dir.set_external(rules_from_snapshot(&reg.snapshot()));
    let d = dir.clone();
    reg.on_change(move |snap| { d.set_external(rules_from_snapshot(snap)); });
    n
}

/// `ProviderAdmin` over the registry. Agent edits go through `ProviderTool` (Actor::Agent): sensitive changes return
/// `{"status":"needs_approval",...}` instead of applying; the user approves in the app (`registry.approve`).
pub struct RegistryProviderAdmin { tool: ProviderTool }
impl RegistryProviderAdmin { pub fn new(reg: Arc<ProviderRegistry>) -> Self { Self { tool: ProviderTool::new(reg) } } }

fn proto(p: &str) -> Option<&'static str> {
    match p.to_lowercase().replace('-', "_").as_str() {
        "openai" | "openai_chat" | "open_ai_chat" | "openai_chat_completions" => Some("open_ai_chat"),
        "openai_responses" | "open_ai_responses" | "responses" => Some("open_ai_responses"),
        "anthropic" | "anthropic_messages" => Some("anthropic_messages"),
        _ => None,
    }
}
/// camelCase / flat agent fields -> registry config fields (snake_case). Unknown fields pass through to be validated by the registry.
fn normalize(c: &Value) -> Result<Value, String> {
    let o = c.as_object().ok_or("config must be an object")?;
    let mut out = serde_json::Map::new();
    for (k, v) in o {
        match k.as_str() {
            "baseUrl" => { out.insert("base_url".into(), v.clone()); }
            "defaultModel" => { out.insert("default_model".into(), v.clone()); }
            "protocol" => match v.as_str() {
                Some(p) => { out.insert("protocol".into(), json!(proto(p).ok_or_else(|| format!("unknown protocol {p:?}"))?)); }
                None => { out.insert("protocol".into(), Value::Null); }
            },
            "models" if v.is_array() => {
                let list: Vec<Value> = v.as_array().unwrap().iter().map(|m| match m.as_str() {
                    Some(id) => json!({"id": id, "name": id, "reasoning": false, "tool_call": true, "vision": false, "free": false, "deprecated": false}),
                    None => {
                        let mut m = m.clone();
                        if m["name"].is_null() { m["name"] = m["id"].clone(); }
                        if m["tool_call"].is_null() { m["tool_call"] = json!(true); }
                        m
                    } }).collect();
                out.insert("models".into(), json!({"static_models": list}));
            }
            "apiKey" | "api_key" | "key" | "token" | "secret" => return Err(format!("`{k}` is a secret; the user saves API keys in the app")),
            _ => { out.insert(k.clone(), v.clone()); }
        }
    }
    Ok(Value::Object(out))
}
#[allow(dead_code)]
fn ok_or_err(v: Value) -> Result<Value, String> {
    match v["status"].as_str() {
        Some("error") => Err(v["error"].as_str().unwrap_or("error").to_string()),
        _ => Ok(v),
    }
}

impl ProviderAdmin for RegistryProviderAdmin {
    /// Native `provider_manage` args. Flat/camelCase configs (`baseUrl`, `protocol:"openai"`, `models:[ids]`) are normalized
    /// first; keys that look like credentials are refused. Sensitive changes return `needs_approval`.
    fn call(&self, args: &Value) -> Value {
        let mut a = args.clone();
        for k in ["config", "patch"] {
            if let Some(c) = args.get(k) {
                match normalize(c) {
                    Ok(n) => { a[k] = n; }
                    Err(e) => return json!({"status":"error","error":e}),
                }
            }
        }
        if a["action"] == "add" && a["config"].is_object() && a["config"].get("auth").is_none() {
            if let Some(id) = a["config"]["id"].as_str().map(String::from) { a["config"]["auth"] = json!({"type":"api_key","secret_ref": id}); }
        }
        self.tool.call(&a)
    }
    fn input_schema(&self) -> Option<Value> { reev_agent_auth::manage::tool_schema().get("input_schema").cloned() }
    fn description(&self) -> Option<String> { reev_agent_auth::manage::tool_schema().get("description").and_then(Value::as_str).map(String::from) }
}
