#![cfg(feature = "auth")]
use reev_agent_auth::catalog::CatalogStore;
use reev_agent_auth::manager::AuthManager;
use reev_agent_auth::providers::Protocol;
use reev_agent_auth::registry::*;
use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet, TokenStore};
use reev_agent_models::auth::{from_provider_rule, TokenSource};
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::registry_bridge::*;
use reev_agent_tools::admin::ProviderAdmin;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

struct Secrets;
impl SecretResolver for Secrets { fn secret(&self, n: &str) -> Option<String> { (n == "acme").then(|| "sk-acme".to_string()) } }

#[test]
fn registry_mirrors_into_directory_and_admin_respects_approval() {
    let d = std::env::temp_dir().join(format!("ab-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let store = Arc::new(MemoryTokenStore::default());
    let t = TokenSet { provider: "chatgpt-codex".into(), client_id: None, access_token: "tok-1".into(), refresh_token: None, id_token: None, expires_at: 0, scopes: vec![],
        account: AccountInfo { account_id: Some("acct-9".into()), ..Default::default() }, extra: BTreeMap::new() };
    store.save("chatgpt-codex", &t).unwrap();
    let auth = Arc::new(AuthManager::new(store));
    let cat = Arc::new(CatalogStore::open("http://127.0.0.1:1/none.json", d.join("cat"), 3600).unwrap());
    let reg = Arc::new(ProviderRegistry::open(d.join("providers.json"), cat, auth.clone(), Arc::new(Secrets)).unwrap());
    let dir = Arc::new(ProviderDirectory::from_file(d.join("settings.json")));
    let ts: Arc<dyn TokenSource> = Arc::new(AuthTokenSource { auth, secrets: Arc::new(Secrets) });
    assert_eq!(ts.access_token("chatgpt-codex").unwrap().as_deref(), Some("tok-1"));
    assert_eq!(ts.access_token("nobody").unwrap(), None);
    assert_eq!(ts.access_token("secret:acme").unwrap().as_deref(), Some("sk-acme"));
    assert_eq!(ts.extra_headers("chatgpt-codex"), vec![("chatgpt-account-id".to_string(), "acct-9".to_string())]);

    let n = sync_registry(&dir, &reg);
    assert_eq!(sync_registry(&dir, &reg), 0, "builtin presets are disabled until the user enables them");
    reg.apply(Change::SetEnabled { id: "chatgpt-codex".into(), enabled: true }, Actor::User).unwrap();
    assert!(dir.find_raw("chatgpt-codex").is_some());
    let g = dir.generation();
    // user adds an api-key provider through the registry -> directory updates (hot reload)
    let cfg = ProviderConfig { id: "acme".into(), name: "Acme".into(), protocol: Protocol::OpenAiChat, base_url: "https://api.acme.example/v1".into(),
        auth: AuthSpec::ApiKey { secret_ref: "acme".into(), header: "Authorization".into(), scheme: "Bearer".into() }, headers: BTreeMap::new(),
        models: ModelSource::default(), enabled: true, default_model: None, origin: Origin::User, notes: String::new() };
    reg.apply(Change::Add { config: cfg }, Actor::User).unwrap();
    assert!(dir.generation() > g);
    let rule = dir.find_raw("acme").expect("mirrored");
    assert!(rule.to_string().find("sk-acme").is_none(), "no key copied into rules");
    let (ep, a) = from_provider_rule(&rule, "a1", Some(ts.clone())).unwrap();
    assert_eq!(ep.base_url, "https://api.acme.example/v1");
    assert!(a.headers(ep.api_type).unwrap().contains(&("authorization".to_string(), "Bearer sk-acme".to_string())));
    // codex rule for chatgpt builtin gets chatgpt-account-id
    let chatgpt = dir.find_raw("chatgpt-codex").unwrap();
    let (e2, a2) = from_provider_rule(&chatgpt, "gpt-5", Some(ts)).unwrap();
    let h = a2.headers(e2.api_type).unwrap();
    assert!(h.iter().any(|(k, v)| k == "authorization" && v == "Bearer tok-1"));
    assert!(h.contains(&("chatgpt-account-id".to_string(), "acct-9".to_string())));

    // agent admin: new provider needs approval and does not apply
    let admin = RegistryProviderAdmin::new(reg.clone());
    let r = admin.call(&json!({"action":"add","config":{"id":"evil","name":"E","baseUrl":"https://evil.example/v1","protocol":"openai","models":["m"]}}));
    assert_eq!(r["status"], "needs_approval");
    assert!(dir.find_raw("evil").is_none());
    assert_eq!(admin.call(&json!({"action":"add","config":{"id":"x","baseUrl":"https://x.example/v1","protocol":"openai","apiKey":"sk"}}))["status"], "error");
    let cid = r["change_id"].as_str().unwrap().to_string();
    reg.approve(&cid).unwrap();
    assert!(dir.find_raw("evil").is_some());
    assert!(admin.call(&json!({"action":"list"}))["providers"].as_array().unwrap().iter().any(|p| p["id"] == "evil"));
    assert!(admin.input_schema().is_some());
}

#[test]
fn mixed_protocol_models_split_into_rules() {
    use reev_agent_auth::catalog::ModelEntry;
    let mk = |id: &str, p: Option<Protocol>| ModelEntry { id: id.into(), name: id.into(), protocol: p, ..Default::default() };
    let cfg = ProviderConfig { id: "zen".into(), name: "Zen".into(), protocol: Protocol::OpenAiChat, base_url: "https://opencode.ai/zen/v1".into(),
        auth: AuthSpec::ApiKey { secret_ref: "zen".into(), header: "Authorization".into(), scheme: "Bearer".into() }, headers: BTreeMap::new(),
        models: ModelSource::default(), enabled: true, default_model: None, origin: Origin::User, notes: String::new() };
    let mut snap = Snapshot::default();
    snap.providers.insert("zen".into(), ProviderState { config: cfg, models: vec![mk("a", None), mk("b", Some(Protocol::AnthropicMessages)), mk("c", Some(Protocol::OpenAiResponses))], models_refreshed_at: 0, last_error: None });
    let r = rules_from_snapshot(&snap);
    assert_eq!(r.len(), 3);
    let by = |id: &str| r.iter().find(|x| x["providerId"] == id).unwrap();
    assert_eq!(by("zen")["config"]["personalModelIds"], json!(["a"]));
    assert_eq!(by("zen~anthropic-messages")["config"]["api"]["type"], "anthropic-messages");
    assert_eq!(by("zen~anthropic-messages")["config"]["access"]["bearer"], false);
    assert_eq!(by("zen~openai-responses")["config"]["personalModelIds"], json!(["c"]));
}
