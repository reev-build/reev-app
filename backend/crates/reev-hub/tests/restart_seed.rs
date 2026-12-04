//! A saved session reopens with its rows after the hub and engine are rebuilt on the same directory.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn boot(dir: &std::path::Path, steps: Vec<Vec<ModelEvent>>) -> (Hub, Engine) {
    let model = Arc::new(ScriptedModel::new(steps));
    let store = Arc::new(FileStore::new(dir.join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap { home: dir.join("home"), data_dir: dir.join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let server = ServerConfig { token: Arc::new("t".into()), allowed_origins: vec![], allow_missing_origin: true, allowed_hosts: vec![], host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(), auth_rate: None };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    cfg.provider = reev_hub::seed::engine_seed_provider(cfg.services.clone());
    (Hub::new(cfg.with_engine_executor()), engine)
}
fn call(h: &Hub, m: &str, p: Value) -> Value {
    h.config().services.dispatch(&format!("host/zcode-session/{m}"), p).unwrap().unwrap()
}

#[test]
fn saved_session_reopens_with_rows_after_restart() {
    let t = tempfile::tempdir().unwrap();
    let id;
    {
        let (h, engine) = boot(t.path(), vec![vec![ModelEvent::Text("أهلا بيك".into())]]);
        let c = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}));
        id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
        call(&h, "sendMessage", json!({"sessionId": id, "text": "مرحبا"}));
        assert!(engine.wait_idle(&id, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(300));
    }
    // fresh engine + hub on the same directory = a relaunch
    let (h2, _e2) = boot(t.path(), vec![]);
    let r = h2.rows_range_of(&id, None, 50).unwrap();
    eprintln!("RESTART ROWS: {r}");
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    assert!(!rows.is_empty(), "rows empty after restart: {r}");
    let kinds: Vec<&str> = rows.iter().map(|x| x["kind"].as_str().unwrap_or("")).collect();
    assert_eq!(kinds, ["userInput", "assistantText"], "{r}");
    assert_eq!(rows[0]["text"], "مرحبا");
    assert_eq!(rows[1]["text"], "أهلا بيك");
}

#[test]
fn tool_turn_and_two_turns_survive_restart() {
    let t = tempfile::tempdir().unwrap();
    let id;
    {
        let (h, engine) = boot(t.path(), vec![
            vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"a": 1}) })],
            vec![ModelEvent::Text("done".into())],
            vec![ModelEvent::Text("تمام".into())],
        ]);
        let c = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}));
        id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
        call(&h, "sendMessage", json!({"sessionId": id, "text": "one"}));
        assert!(engine.wait_idle(&id, Duration::from_secs(5)));
        call(&h, "sendMessage", json!({"sessionId": id, "text": "two"}));
        assert!(engine.wait_idle(&id, Duration::from_secs(5)));
        std::thread::sleep(Duration::from_millis(300));
    }
    let (h2, _e2) = boot(t.path(), vec![]);
    let r = h2.rows_range_of(&id, None, 50).unwrap();
    let rows = r["rows"].as_array().cloned().unwrap_or_default();
    let kinds: Vec<&str> = rows.iter().map(|x| x["kind"].as_str().unwrap_or("")).collect();
    assert_eq!(kinds, ["userInput", "toolCall", "assistantText", "userInput", "assistantText"], "{r}");
    assert_eq!(rows[1]["status"], "success");
    assert_eq!(rows[4]["text"], "تمام");
}
