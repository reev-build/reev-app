//! `settings.thoughtLevel.current` must name a level the model actually offers. It used to default to the
//! literal "enabled", so a model whose saved levels are `["low"]` reported a current level that was not in
//! `available` and the composer had no row to mark.
use reev_agent_core::testing::FakeTools;
use reev_agent_core::{AgentClient, Engine, EngineConfig, InProcessClient, MemStore};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use reev_services::provider_config::ProviderConfigService;
use serde_json::{json, Value};
use std::sync::Arc;

fn personal_doc(tag: &str) -> (std::path::PathBuf, String) {
    let d = std::env::temp_dir().join(format!("reev-wlv-cur-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("provider_config.json");
    let svc = ProviderConfigService::new(file.clone());
    svc.create_personal_provider(&json!({
        "providerName": "Stub",
        "initialConfig": {
            "api": {"type": "openai-chat-completions", "baseUrl": "http://127.0.0.1:9/v1"},
            "access": {"type": "api-key", "apiKey": "k"}
        }
    }))
    .unwrap();
    let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
    svc.add_personal_model(&pid, "stub-levels-multi", &json!({})).unwrap();
    svc.set_personal_model_config(&pid, "stub-levels-multi", &json!({"reasoningLevels": ["low"]})).unwrap();
    (file, pid)
}

fn engine(file: &std::path::Path) -> (Engine, InProcessClient) {
    let dir = Arc::new(ProviderDirectory::from_file(file.to_path_buf()));
    let model = Arc::new(CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new())));
    let catalog_dir = dir.clone();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools));
    cfg.catalog_fn = Some(Arc::new(move || catalog_dir.catalog(&catalog_dir.rules())));
    let e = Engine::new(cfg);
    let c = InProcessClient::new(e.clone());
    (e, c)
}

fn thought(snap: &Value) -> Value { snap["settings"]["thoughtLevel"].clone() }

#[test]
fn the_reported_current_level_is_one_the_model_offers() {
    let (file, pid) = personal_doc("cur");
    let (e, c) = engine(&file);
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo"}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    e.set_config_ex(&id, None, Some(json!({"providerId": pid, "modelId": "stub-levels-multi"})), None, None).unwrap();
    // No level stored on the session: the snapshot must report the model's default, not a value the
    // model does not offer.
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    let t = thought(&snap);
    let available: Vec<String> = t["available"].as_array().unwrap().iter().filter_map(|l| l["value"].as_str().map(String::from)).collect();
    assert_eq!(available, ["low"], "{t}");
    assert_eq!(t["current"], json!("low"), "current must be one of the offered levels: {t}");
    // A level the user does pick is reported unchanged.
    c.request("session/setThoughtLevel", json!({"sessionId": id, "thoughtLevel": "low"})).unwrap();
    let snap2 = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(thought(&snap2)["current"], json!("low"), "{snap2}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
