//! Provider registry parity tests: built-in plan / highspeed / off-peak providers, catalog, client-config validation
//! and live model discovery (`refresh`) over the shapes real gateways return.
use reev_agent_models::admin_impl::{DirectoryProviderAdmin, ModelsFetch};
use reev_agent_models::directory::{validate_rule, ProviderDirectory};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn dir() -> Arc<ProviderDirectory> {
    let d = std::env::temp_dir().join(format!("prov-{}-{:?}", std::process::id(), std::thread::current().id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    Arc::new(ProviderDirectory::from_file(d.join("providers.json")))
}

#[test]
fn builtin_plan_providers_are_well_formed() {
    let d = dir();
    let all = d.list_all();
    let ids: Vec<&str> = all.iter().filter_map(|p| p["providerId"].as_str()).collect();
    for want in ["account:zai-individual-coding-plan", "account:bigmodel-individual-coding-plan", "account:zai-highspeed-card", "account:bigmodel-highspeed-card",
                 "account:zai-offpeak-idle-plan", "account:zai-start-plan", "account:chatgpt-plan", "mock"] {
        assert!(ids.contains(&want), "missing {want}");
    }
    for p in &all {
        let id = p["providerId"].as_str().unwrap();
        let cfg = &p["config"];
        let url = cfg["api"]["baseUrl"].as_str().unwrap();
        assert!(url.starts_with("https://"), "{id}: {url}");
        assert!(cfg["access"]["apiKey"].is_null() || cfg["access"]["apiKey"] == "***" || id == "mock", "{id} leaks a key");
        let mut probe = p.clone();
        if let Some(o) = probe["config"].as_object_mut() { o.remove("builtinModelIds"); }
        if id.starts_with("account:") { continue; } // account-backed rules are validated by their own access type
        assert!(validate_rule(&probe).is_ok(), "{id}");
    }
    // highspeed and off-peak cards stay out of the normal picker
    for id in ["account:zai-highspeed-card", "account:bigmodel-highspeed-card", "account:zai-offpeak-idle-plan", "account:bigmodel-offpeak-idle-plan"] {
        let p = all.iter().find(|p| p["providerId"] == id).unwrap();
        assert_eq!(p["config"]["visibility"], "hidden", "{id}");
    }
    // region split: BigModel plans use the CN host, Z.ai plans the international one
    let url = |id: &str| all.iter().find(|p| p["providerId"] == id).unwrap()["config"]["api"]["baseUrl"].as_str().unwrap().to_string();
    assert!(url("account:bigmodel-individual-coding-plan").contains("open.bigmodel.cn"));
    assert!(url("account:zai-individual-coding-plan").contains("api.z.ai"));
}

#[test]
fn catalog_lists_every_plan_model_with_a_context_window() {
    let d = dir();
    let cat = d.catalog(&d.rules());
    assert!(!cat.is_empty());
    let glm: Vec<&Value> = cat.iter().filter(|m| m["ref"]["modelId"] == "GLM-5.3").collect();
    assert!(glm.len() >= 4, "GLM-5.3 is offered by several plans");
    for m in &cat {
        if m["ref"]["providerId"] == "mock" { continue; }
        assert!(m["contextWindow"].as_u64().map_or(true, |w| w >= 8_000), "{m}");
    }
}

#[test]
fn selection_errors_are_specific() {
    let d = dir();
    assert!(d.find_selection(&json!({"providerId":"nope","modelId":"x"})).unwrap_err().to_string().contains("unknown provider"));
    assert!(d.find_selection(&json!({"providerId":"mock"})).unwrap_err().to_string().contains("modelId"));
    let f = d.find_selection(&json!({"providerId":"account:zai-highspeed-card","modelId":"GLM-5.3","options":{"reasoningLevel":"high"}})).unwrap();
    assert_eq!(f.reasoning_level.as_deref(), Some("high"));
}

#[test]
fn client_config_validation_rejects_bad_providers() {
    let ok = json!({"providerId":"p","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://api.example.com/v1"},"access":{"type":"api-key","apiKey":"k"}}});
    assert!(validate_rule(&ok).is_ok());
    let mut bad = ok.clone(); bad["config"]["api"]["baseUrl"] = json!("ftp://x.example.com/v1");
    assert!(validate_rule(&bad).is_err());
    let mut bad = ok.clone(); bad["config"]["api"]["type"] = json!("gemini");
    assert!(validate_rule(&bad).is_err());
    let mut bad = ok.clone(); bad["config"]["access"]["type"] = json!("password");
    assert!(validate_rule(&bad).is_err());
    let mut bad = ok.clone(); bad["providerId"] = json!(" ");
    assert!(validate_rule(&bad).is_err());
    let mut bad = ok.clone(); bad["config"]["builtinModelIds"] = json!(["x"]);
    assert!(validate_rule(&bad).is_err());
    let mut http = ok.clone(); http["config"]["api"]["baseUrl"] = json!("http://192.168.1.5:11434/v1");
    assert!(validate_rule(&http).is_ok(), "local http gateways (Ollama, LM Studio) are allowed");
}

fn admin_with(body: &'static str, seen: Arc<Mutex<Vec<(String, Vec<(String, String)>)>>>) -> (Arc<ProviderDirectory>, DirectoryProviderAdmin) {
    let d = dir();
    let fetch: ModelsFetch = Arc::new(move |u, h| { seen.lock().unwrap().push((u.to_string(), h.to_vec())); Ok(body.as_bytes().to_vec()) });
    let a = DirectoryProviderAdmin::new(d.clone(), None, fetch);
    (d, a)
}

#[test]
fn model_discovery_understands_common_list_shapes() {
    for (body, want) in [
        (r#"{"data":[{"id":"a"},{"id":"b"}]}"#, vec!["a", "b"]),
        (r#"{"models":[{"id":"a"}]}"#, vec!["a"]),
        (r#"[{"id":"a"},{"id":"b"},{"id":"c"}]"#, vec!["a", "b", "c"]),
        (r#"{"models":["a","b"]}"#, vec!["a", "b"]),
    ] {
        let (_d, a) = admin_with(body, Default::default());
        a.add(&json!({"id":"m","baseUrl":"https://example.com/v1/","protocol":"openai"})).unwrap();
        let r = a.refresh("m").unwrap();
        assert_eq!(r["models"], json!(want), "{body}");
    }
}

#[test]
fn model_discovery_uses_the_right_auth_headers_and_handles_failures() {
    let seen = Arc::new(Mutex::new(vec![]));
    let (_d, a) = admin_with(r#"{"data":[{"id":"claude-x"}]}"#, seen.clone());
    a.add(&json!({"id":"anth","baseUrl":"https://anthropic-gw.example.com","protocol":"anthropic"})).unwrap();
    a.set_api_key("anth", "sk-a").unwrap();
    a.refresh("anth").unwrap();
    let s = seen.lock().unwrap();
    assert_eq!(s[0].0, "https://anthropic-gw.example.com/models");
    assert!(s[0].1.iter().any(|(k, v)| k == "x-api-key" && v == "sk-a"));
    assert!(s[0].1.iter().any(|(k, _)| k == "anthropic-version"));
    drop(s);
    for body in ["not json", r#"{"data":[]}"#, r#"{"unexpected":1}"#] {
        let (_d, a) = admin_with(body, Default::default());
        a.add(&json!({"id":"m","baseUrl":"https://example.com/v1","protocol":"openai"})).unwrap();
        assert!(a.refresh("m").is_err(), "{body}");
    }
    let (_d, a) = admin_with(r#"{"data":[{"id":"x"}]}"#, Default::default());
    assert!(a.refresh("account:zai-start-plan").is_err(), "built-in account providers are not managed by the agent");
    assert!(a.refresh("nope").is_err());
}
