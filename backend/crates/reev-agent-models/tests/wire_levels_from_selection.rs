//! The composer's level rows come from the session snapshot's `settings.thoughtLevel.available`, which
//! `wire::levels` builds by matching the catalog entry for the session's current model. The session can
//! carry the model two ways: a bare `model` string (`session/create {model}`) or a protocol
//! `modelSelection` (`session/setModel {model:{providerId,modelId}}`, `session/create {modelSelection}`,
//! a queued send's `modelSelection`). `modelSelection` alone used to match nothing, so the snapshot fell
//! back to the catch-all `disabled`/`enabled` pair and a level the user saved in the model editor never
//! reached the composer, even though the catalog published it and the send path validated against it.
use reev_agent_core::testing::FakeTools;
use reev_agent_core::{AgentClient, Engine, EngineConfig, InProcessClient, MemStore};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use reev_services::provider_config::ProviderConfigService;
use serde_json::{json, Value};
use std::sync::Arc;

/// A personal provider with one model whose saved levels are `["low"]` (what the Settings model editor
/// writes through `provider-settings.setPersonalModelConfig`).
fn personal_doc(tag: &str) -> (std::path::PathBuf, String) {
    let d = std::env::temp_dir().join(format!("reev-wlv-{}-{tag}", std::process::id()));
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

fn levels_of(snap: &Value) -> Vec<String> {
    snap["settings"]["thoughtLevel"]["available"]
        .as_array()
        .map(|a| a.iter().filter_map(|l| l["value"].as_str().map(String::from)).collect())
        .unwrap_or_default()
}

#[test]
fn a_selection_only_session_still_publishes_the_saved_levels() {
    let (file, pid) = personal_doc("selonly");
    let (e, c) = engine(&file);
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo"}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    // The selection is the only thing that names the model: no bare `model` string anywhere.
    e.set_config_ex(&id, None, Some(json!({"providerId": pid, "modelId": "stub-levels-multi"})), None, None).unwrap();
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["model"]["current"]["modelId"], json!("stub-levels-multi"), "{snap}");
    assert_eq!(levels_of(&snap), ["low"], "saved level must reach the composer snapshot: {snap}");
    // and the same id resolves through the bare-model form, so both shapes agree
    e.set_config(&id, Some("stub-levels-multi".into()), None, None).unwrap();
    let snap2 = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(levels_of(&snap2), ["low"], "{snap2}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
