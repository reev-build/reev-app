//! A session with a todo list publishes `snapshot.plan.items`: the list the pane's plan section
//! draws. The bridge unit test proves the shape; this one proves the engine actually emits the
//! event, the publisher actually folds it into state, and a real snapshot carries the rows.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::ServerConfig;
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn boot(steps: Vec<Vec<ModelEvent>>) -> (Hub, Engine, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let reg = build_registry_with_agent(
        Bootstrap { home: t.path().join("home"), data_dir: t.path().join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        Arc::new(InProcessClient::new(engine.clone())),
    );
    let server = ServerConfig {
        token: Arc::new("t".into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![],
        host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.services = reg;
    let cfg = cfg.with_engine_executor();
    (Hub::new(cfg), engine, t)
}
fn call(h: &Hub, m: &str, p: Value) -> Value {
    h.config().services.dispatch(&format!("host/zcode-session/{m}"), p).unwrap().unwrap()
}
fn until(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

/// The test that would have caught the missing producer: a real session, a real todo tool call, and
/// a snapshot that has to carry the list. Remove the `todos.updated` arm from `V4Bridge::map` and
/// `plan.items` stays the seed's empty array, so this fails.
#[test]
fn a_session_with_a_todo_list_publishes_plan_items() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall {
            id: "c1".into(),
            name: "todo".into(),
            input: json!({"todos": [
                {"content": "wire the plan producer", "status": "in_progress", "priority": "high"},
                {"content": "guard the state keys", "status": "pending", "priority": "medium"}
            ]}),
        })],
        vec![ModelEvent::Text("done".into())],
    ]);
    let c = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}));
    let id = c["projection"]["sessionId"].as_str().or_else(|| c["session"]["sessionId"].as_str()).unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "plan it"}));
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    assert!(
        until(|| h.with_session(&id, |p| p.snapshot().state["plan"]["items"].as_array().is_some_and(|a| a.len() == 2)).unwrap_or(false)),
        "the todo tool ran, so the snapshot has to carry two plan items"
    );
    let plan = h.with_session(&id, |p| p.snapshot().state["plan"].clone()).unwrap();
    assert_eq!(
        plan,
        json!({"items": [
            {"id": "todo-0", "content": "wire the plan producer", "status": "inProgress"},
            {"id": "todo-1", "content": "guard the state keys", "status": "pending"}
        ]}),
        "{plan}"
    );
}
