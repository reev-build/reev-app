//! The agent-facing provider-management tool. JSON in, JSON out, so the tools agent can wrap it as one tool
//! (`provider_manage`) in the agent's tool registry. The agent can inspect, add, edit, enable, disable, remove
//! providers and refresh their model lists at runtime; credentials never pass through it:
//!  * API keys are referenced by `secret_ref`; the user stores the key in the vault from the UI.
//!  * OAuth sign-in is started by the user in the UI; the tool only reports status.
//!  * Changes that move requests/credentials to a new place are queued for the user's approval.
use crate::catalog::fetch_live_models;
use crate::providers::Protocol;
use crate::registry::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;

pub struct ProviderTool {
    pub registry: Arc<ProviderRegistry>,
}

pub fn tool_schema() -> Value {
    json!({
      "name": "provider_manage",
      "description": "Inspect and configure model providers at runtime. Actions: list, get, add, add_from_catalog, search_catalog, update, remove, enable, disable, refresh_models, refresh_catalog, test. You never see API keys: reference them by secret_ref and ask the user to save the key. Changes that send prompts/credentials to a new or different endpoint are queued for the user's approval (status needs_approval).",
      "input_schema": {
        "type": "object",
        "required": ["action"],
        "properties": {
          "action": {"enum": ["list","get","add","add_from_catalog","search_catalog","update","remove","enable","disable","refresh_models","refresh_catalog","test"]},
          "id": {"type": "string", "description": "provider id (a-z 0-9 - _)"},
          "config": {"type": "object", "description": "for add: {id,name,protocol:openai_chat|openai_responses|anthropic_messages,base_url,auth:{type:none|api_key|o_auth,...},headers?,models?:{static_models?,live_url?,catalog_id?},default_model?,notes?}"},
          "patch": {"type": "object", "description": "for update: JSON merge-patch of config fields (null removes)"},
          "catalog_id": {"type": "string"},
          "query": {"type": "string"}
        }
      }
    })
}

impl ProviderTool {
    pub fn new(registry: Arc<ProviderRegistry>) -> Self {
        ProviderTool { registry }
    }

    pub fn call(&self, args: &Value) -> Value {
        match self.dispatch(args) {
            Ok(v) => v,
            Err(e) => json!({"status": "error", "error": e}),
        }
    }

    fn dispatch(&self, a: &Value) -> Result<Value, String> {
        let action = a.get("action").and_then(|x| x.as_str()).ok_or("missing action")?;
        let id = a.get("id").and_then(|x| x.as_str());
        let need_id = || id.ok_or_else(|| "missing id".to_string());
        let r = &self.registry;
        match action {
            "list" => Ok(json!({"status":"ok","revision": r.snapshot().revision, "pending_approvals": r.pending().len(),
                "providers": r.snapshot().providers.values().map(|s| self.summary(s)).collect::<Vec<_>>()})),
            "get" => {
                let snap = r.snapshot();
                let s = snap.providers.get(need_id()?).ok_or("unknown provider")?;
                let mut v = self.summary(s);
                v["config"] = serde_json::to_value(&s.config).unwrap_or(Value::Null);
                v["models"] = serde_json::to_value(&s.models).unwrap_or(Value::Null);
                Ok(json!({"status":"ok","provider": v}))
            }
            "search_catalog" => {
                let q = a.get("query").and_then(|x| x.as_str()).unwrap_or("").to_lowercase();
                let cat = r.catalog.get();
                let hits: Vec<Value> = cat.providers.values()
                    .filter(|p| q.is_empty() || p.id.to_lowercase().contains(&q) || p.name.to_lowercase().contains(&q))
                    .take(25)
                    .map(|p| json!({"catalog_id": p.id, "name": p.name, "api": p.api, "models": p.models.len()}))
                    .collect();
                Ok(json!({"status":"ok","catalog_providers": cat.providers.len(), "results": hits}))
            }
            "add" => {
                let cfg: ProviderConfig = serde_json::from_value(with_origin(a.get("config").cloned().ok_or("missing config")?)).map_err(|e| format!("bad config: {e}"))?;
                self.outcome(r.apply(Change::Add { config: cfg }, Actor::Agent), None)
            }
            "add_from_catalog" => {
                let cid = a.get("catalog_id").and_then(|x| x.as_str()).ok_or("missing catalog_id")?;
                let cat = r.catalog.get();
                let p = cat.provider(cid).ok_or("catalog_id not found; try search_catalog (catalog may not be loaded: run refresh_catalog)")?;
                let api = p.api.clone().ok_or("this catalog provider has no fixed API URL; use add with an explicit base_url")?;
                let protocol = match p.npm.as_deref() {
                    Some(n) if n.contains("anthropic") => Protocol::AnthropicMessages,
                    Some("@ai-sdk/openai") => Protocol::OpenAiResponses,
                    _ => Protocol::OpenAiChat,
                };
                let pid = id.map(String::from).unwrap_or_else(|| cid.to_string());
                let cfg = ProviderConfig {
                    id: pid.clone(), name: p.name.clone(), protocol, base_url: api,
                    auth: AuthSpec::ApiKey { secret_ref: pid.clone(), header: "Authorization".into(), scheme: if protocol == Protocol::AnthropicMessages { "".into() } else { "Bearer".into() } },
                    headers: BTreeMap::new(),
                    models: ModelSource { static_models: vec![], live_url: None, catalog_id: Some(cid.into()) },
                    enabled: true, default_model: None, origin: Origin::Agent, notes: format!("from catalog; env hint: {}", p.env.join(",")),
                };
                let mut out = self.outcome(r.apply(Change::Add { config: cfg }, Actor::Agent), None)?;
                out["secret_needed"] = json!({"secret_ref": pid, "message": "Ask the user to save the API key for this provider in the vault under this name."});
                Ok(out)
            }
            "update" => {
                let patch = a.get("patch").cloned().ok_or("missing patch")?;
                self.outcome(r.apply(Change::Update { id: need_id()?.into(), patch }, Actor::Agent), None)
            }
            "remove" => self.outcome(r.apply(Change::Remove { id: need_id()?.into() }, Actor::Agent), None),
            "enable" | "disable" => self.outcome(r.apply(Change::SetEnabled { id: need_id()?.into(), enabled: action == "enable" }, Actor::Agent), None),
            "refresh_catalog" => {
                let o = r.catalog.refresh(&r.http, true);
                Ok(json!({"status":"ok","catalog": format!("{o:?}"), "providers": r.catalog.get().providers.len()}))
            }
            "refresh_models" => match id {
                Some(id) => match r.refresh_models(id) {
                    Ok(n) => Ok(json!({"status":"ok","models": n})),
                    Err(e) => Ok(json!({"status":"error","error": e.to_string(), "kept_previous_list": true})),
                },
                None => Ok(json!({"status":"ok","results": r.refresh_all(false).into_iter().map(|(i, x)| match x {
                    Ok(n) => json!({"id": i, "models": n}), Err(e) => json!({"id": i, "error": e.to_string()}) }).collect::<Vec<_>>()})),
            },
            "test" => {
                let snap = r.snapshot();
                let s = snap.providers.get(need_id()?).ok_or("unknown provider")?;
                if !r.has_secret(&s.config) {
                    return Ok(json!({"status":"needs_user_action","action": match &s.config.auth { AuthSpec::OAuth{..} => "sign_in", _ => "save_api_key" }, "detail": "no credential stored for this provider"}));
                }
                let url = s.config.models.live_url.clone().unwrap_or_else(|| format!("{}/models", s.config.base_url.trim_end_matches('/')));
                let h = match &s.config.auth {
                    AuthSpec::None => None,
                    _ => r.resolve(&s.config.id, s.models.first().map(|m| m.id.as_str()).unwrap_or("")).ok().and_then(|rt| rt.headers.into_iter().find(|(k, _)| k.eq_ignore_ascii_case("authorization") || !s.config.headers.contains_key(k))),
                };
                match fetch_live_models(&r.http, &url, h.as_ref().map(|(a, b)| (a.as_str(), b.as_str()))) {
                    Ok(m) => Ok(json!({"status":"ok","reachable":true,"models_seen": m.len()})),
                    Err(e) => Ok(json!({"status":"error","reachable":false,"error": e.to_string()})),
                }
            }
            _ => Err(format!("unknown action '{action}'")),
        }
    }

    fn summary(&self, s: &ProviderState) -> Value {
        json!({
            "id": s.config.id, "name": s.config.name, "enabled": s.config.enabled, "origin": s.config.origin,
            "protocol": s.config.protocol, "base_url": s.config.base_url,
            "auth": match &s.config.auth { AuthSpec::None => "none", AuthSpec::ApiKey{..} => "api_key", AuthSpec::OAuth{..} => "oauth" },
            "credential_present": self.registry.has_secret(&s.config),
            "models": s.models.len(), "models_refreshed_at": s.models_refreshed_at, "last_error": s.last_error,
        })
    }

    fn outcome(&self, r: crate::Result<Applied>, _: Option<()>) -> Result<Value, String> {
        match r.map_err(|e| e.to_string())? {
            Applied::Done { revision } => Ok(json!({"status":"applied","revision": revision})),
            Applied::NeedsApproval(p) => Ok(json!({"status":"needs_approval","change_id": p.change_id, "why": p.reason,
                "message": "Ask the user to review and approve this change in the app. Nothing has changed yet."})),
        }
    }
}

fn with_origin(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("origin".into(), json!("agent")); // never trust a caller-supplied origin
        o.entry("enabled").or_insert(json!(true));
    }
    v
}
