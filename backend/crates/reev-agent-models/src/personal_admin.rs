//! `ProviderAdmin` (the agent's `ManageProviders` tool) over the Settings-page store (`provider_config.json`).
//! One store for the page and the agent. The agent can never create a usable provider on its own:
//! * `add` creates the provider DISABLED, with no key. The user enables it and saves the key in Settings.
//! * `enable`, and any `update` that changes the endpoint/auth/headers, return `needs_approval` and change nothing.
//! * secrets in args are refused (the tool also refuses them first); views are redacted (`apiKeySet` only).
//! Model operations (`add_model`, `remove_model`, `label_model`) and `disable`/`remove` apply directly; the tool
//! itself is Admin-gated by the access mode.
use reev_agent_tools::admin::ProviderAdmin;
use reev_services::provider_config::ProviderConfigService;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct PersonalProviderAdmin { svc: Arc<reev_services::rpc::Services> }
impl PersonalProviderAdmin { pub fn new(svc: Arc<reev_services::rpc::Services>) -> Self { Self { svc } } }

fn api_type(p: &str) -> Option<&'static str> {
    match p.to_lowercase().replace('-', "_").as_str() {
        "openai" | "openai_chat" | "openai_chat_completions" => Some("openai-chat-completions"),
        "openai_responses" | "responses" => Some("openai-responses"),
        "anthropic" | "anthropic_messages" => Some("anthropic-messages"),
        _ => None,
    }
}
fn err(m: impl Into<String>) -> Value { json!({"status":"error","error":m.into()}) }
fn s<'a>(a: &'a Value, k: &str) -> Option<&'a str> { a[k].as_str().filter(|x| !x.trim().is_empty()) }

impl PersonalProviderAdmin {
    fn provider(&self, id: &str) -> Option<Value> {
        let v = self.svc.providers.get_view().ok()?;
        v["providers"].as_array()?.iter().find(|p| p["providerId"] == id).cloned()
    }
    fn go(&self, a: &Value) -> Result<Value, String> {
        let p: &ProviderConfigService = &self.svc.providers;
        let action = s(a, "action").ok_or("action required")?;
        let id = s(a, "id");
        let need_id = || id.ok_or_else(|| "id required".to_string());
        let e = |x: reev_services::ServiceError| x.to_string();
        match action {
            "list" => Ok(json!({"status":"ok","providers":p.get_view().map_err(e)?["providers"]})),
            "get" => Ok(self.provider(need_id()?).map(|v| json!({"status":"ok","provider":v})).ok_or("provider not found")?),
            "add" => {
                let c = a.get("config").filter(|c| c.is_object()).ok_or("config required")?;
                let base = s(c, "baseUrl").or_else(|| s(c, "base_url")).ok_or("config.baseUrl required")?;
                if !(base.starts_with("https://") || base.starts_with("http://")) { return Err("baseUrl must be http(s)".into()); }
                let ty = api_type(s(c, "protocol").unwrap_or("openai")).ok_or("protocol must be openai, openai_responses or anthropic")?;
                let models: Vec<String> = c["models"].as_array().map(|m| m.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
                let before: Vec<String> = p.get_view().map_err(e)?["providers"].as_array().map(|a| a.iter().filter_map(|x| x["providerId"].as_str().map(String::from)).collect()).unwrap_or_default();
                let v = p.create_personal_provider(&json!({"providerName": s(c, "name").unwrap_or("Agent-added provider"),
                    "initialConfig": {"api":{"type":ty,"baseUrl":base},"access":{"type":"api-key"},"personalModelIds":models}})).map_err(e)?;
                let _ = v;
                let view = p.get_view().map_err(e)?;
                let new_id = view["providers"].as_array().and_then(|a| a.iter().filter_map(|x| x["providerId"].as_str()).find(|i| !before.iter().any(|b| b == i)).map(String::from)).ok_or("created provider not found")?;
                p.save_personal_provider_overlay_meta_enabled(&new_id, false).map_err(e)?;
                Ok(json!({"status":"needs_user_action","id":new_id,"message":"Provider added but DISABLED with no key. The user must save the API key and enable it in Settings > Model settings."}))
            }
            "enable" => { need_id()?; Ok(json!({"status":"needs_approval","message":"The user enables providers in Settings > Model settings. Nothing changed."})) }
            "disable" => { let i = need_id()?; p.save_personal_provider_overlay_meta_enabled(i, false).map_err(e)?; Ok(json!({"status":"applied","id":i})) }
            "remove" => { let i = need_id()?; p.delete_personal_provider(i).map_err(e)?; Ok(json!({"status":"applied","id":i})) }
            "update" => {
                let i = need_id()?;
                let patch = a.get("patch").filter(|c| c.is_object()).ok_or("patch required")?;
                if patch.as_object().unwrap().keys().any(|k| k != "name") {
                    return Ok(json!({"status":"needs_approval","message":"Only `name` can be changed by the agent. Endpoint, auth, headers and protocol changes are made by the user in Settings. Nothing changed."}));
                }
                let n = s(patch, "name").ok_or("name must be a non-empty string")?;
                p.set_personal_provider_name(i, n).map_err(e)?;
                Ok(json!({"status":"applied","id":i}))
            }
            "add_model" => { let (i, m) = (need_id()?, s(a, "model").ok_or("model required")?); p.add_personal_model(i, m, &json!({})).map_err(e)?; Ok(json!({"status":"applied","id":i,"model":m})) }
            "remove_model" => { let (i, m) = (need_id()?, s(a, "model").ok_or("model required")?); p.delete_personal_model(i, m).map_err(e)?; Ok(json!({"status":"applied","id":i,"model":m})) }
            "label_model" => { let (i, m) = (need_id()?, s(a, "model").ok_or("model required")?); p.set_personal_model_label(i, m, a["label"].as_str().unwrap_or("")).map_err(e)?; Ok(json!({"status":"applied","id":i,"model":m})) }
            o => Err(format!("unknown action `{o}`")),
        }
    }
}

impl ProviderAdmin for PersonalProviderAdmin {
    fn call(&self, args: &Value) -> Value { self.go(args).unwrap_or_else(err) }
    fn input_schema(&self) -> Option<Value> {
        Some(json!({"type":"object","required":["action"],"properties":{
            "action":{"enum":["list","get","add","update","remove","enable","disable","add_model","remove_model","label_model"]},
            "id":{"type":"string","description":"providerId"},
            "config":{"type":"object","description":"for add: {name, baseUrl, protocol:openai|openai_responses|anthropic, models?:[ids]}. No keys."},
            "patch":{"type":"object","description":"for update: {name} only"},
            "model":{"type":"string"},"label":{"type":"string","description":"display name for label_model (empty clears)"}}}))
    }
    fn description(&self) -> Option<String> {
        Some("Inspect and configure the user's model providers (same list as Settings > Model settings). You never see or set API keys. `add` creates a disabled provider; the user saves the key and enables it in Settings. `enable` and endpoint/auth changes are the user's to make.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directory::ProviderDirectory;
    #[test]
    fn agent_and_settings_share_one_store() {
        let dir = std::env::temp_dir().join(format!("reev-pa-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let svc = Arc::new(reev_services::rpc::Services::open(&dir, reev_services::cipher::Cipher::from_secret("s"), vec![]));
        let ad = PersonalProviderAdmin::new(svc.clone());
        let d = ProviderDirectory::from_file(reev_services::paths::personal_provider_file(&dir));
        let rules = crate::rules::ModelRules::builtin();
        let r = ad.call(&json!({"action":"add","config":{"name":"Mine","baseUrl":"https://x.example/v1","protocol":"openai","models":["m1"]}}));
        assert_eq!(r["status"], "needs_user_action", "{r}");
        let id = r["id"].as_str().unwrap().to_string();
        let listed = |c: &Vec<Value>| c.iter().any(|e| e["ref"]["providerId"] == id.as_str());
        assert!(!listed(&d.catalog(&rules)), "agent-added provider must be disabled");
        // the Settings page sees it
        assert!(svc.providers.get_view().unwrap()["providers"].as_array().unwrap().iter().any(|p| p["providerId"] == id.as_str() && p["enabled"] == false));
        // agent cannot enable or change the endpoint
        assert_eq!(ad.call(&json!({"action":"enable","id":id}))["status"], "needs_approval");
        assert_eq!(ad.call(&json!({"action":"update","id":id,"patch":{"baseUrl":"https://evil"}}))["status"], "needs_approval");
        // user saves key + enables through the Settings service
        svc.providers.save_personal_provider_overlay(&id, &json!({"api":{"type":"openai-chat-completions","baseUrl":"https://x.example/v1"},"access":{"type":"api-key","apiKey":"sk-secret"},"personalModelIds":["m1"]}), Some(&json!({"enabled":true}))).unwrap();
        assert!(listed(&d.catalog(&rules)));
        // views never leak the key
        let out = ad.call(&json!({"action":"list"})).to_string();
        assert!(!out.contains("sk-secret") && out.contains("apiKeySet"), "{out}");
        // model ops + rename provider
        assert_eq!(ad.call(&json!({"action":"add_model","id":id,"model":"m2"}))["status"], "applied");
        assert_eq!(ad.call(&json!({"action":"label_model","id":id,"model":"m2","label":"Two"}))["status"], "applied");
        let c = d.catalog(&rules);
        assert_eq!(c.iter().find(|e| e["ref"]["modelId"] == "m2").unwrap()["label"], "Two");
        assert_eq!(ad.call(&json!({"action":"update","id":id,"patch":{"name":"Renamed"}}))["status"], "applied");
        assert_eq!(ad.call(&json!({"action":"remove_model","id":id,"model":"m1"}))["status"], "applied");
        assert_eq!(ad.call(&json!({"action":"disable","id":id}))["status"], "applied");
        assert!(!listed(&d.catalog(&rules)));
        assert_eq!(ad.call(&json!({"action":"remove","id":id}))["status"], "applied");
        assert_eq!(ad.call(&json!({"action":"get","id":id}))["status"], "error");
        assert_eq!(ad.call(&json!({"action":"add","config":{"baseUrl":"ftp://x"}}))["status"], "error");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
