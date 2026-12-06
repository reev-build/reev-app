//! A session with a todo list publishes `snapshot.plan.items`: the list the pane's plan section
//! draws. The bridge unit test proves the shape; this one proves the engine actually emits the
//! event, the publisher actually folds it into state, and a real snapshot carries the rows.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::SubagentRequest;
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

// ---- the keys the one unfold in `V4Bridge::map` lights up ----
//
// Every test below is a real session through a real hub: a real engine event, and the assertion is on
// the conversation snapshot the app reads. They are the tests that would have caught the arms being
// keyed on the engine's event names: the live path folds those events into `session.updated`, so
// without the unfold each of these keys stays at its seed while the engine is emitting.

fn spawn(h: &Hub, engine: &Engine, id: &str, title: &str) -> String {
    let r = engine
        .spawn_subagent(
            id,
            SubagentRequest { description: title.into(), prompt: "p".into(), agent_type: "Explore".into(), parent_tool_call_id: String::new() },
            true,
        )
        .expect("the engine has to spawn a child");
    let _ = h;
    r.child_session_id
}

/// `subagents.running`: a child that started.
#[test]
fn a_spawned_child_reaches_the_subagent_strip() {
    let (h, engine, _t) = boot(vec![vec![ModelEvent::ToolCall(ToolCall { id: "s1".into(), name: "slow".into(), input: json!({}) })], vec![ModelEvent::Text("child done".into())]]);
    let id = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}))["projection"]["sessionId"].as_str().unwrap().to_string();
    let child = spawn(&h, &engine, &id, "Look at the parser");
    assert!(
        until(|| h.with_session(&id, |p| p.snapshot().state["subagents"]["running"].as_array().is_some_and(|a| a.len() == 1)).unwrap_or(false)),
        "a live child has to reach the strip"
    );
    let blk = h.with_session(&id, |p| p.snapshot().state["subagents"].clone()).unwrap();
    assert_eq!(blk["running"][0]["childSessionId"], json!(child), "{blk}");
    assert_eq!(blk["running"][0]["title"], json!("Look at the parser"), "{blk}");
    assert_eq!(blk["running"][0]["subagentType"], json!("Explore"), "{blk}");
}

/// `subagents.running[].lastTool`: the child moved to a tool.
///
/// Ignored, and the reason is a finding rather than a flake: `subagent.progress` is declared silent on
/// the wire (wire.rs:453, "progress on it is a product call"), so the live path never carries it and no
/// unfold can light this key. The bridge arm fires only from a restored session's event log.
#[ignore = "wire.rs:453 declares subagent.progress silent: the key has no live path until the wire routes it"]
#[test]
fn a_child_running_a_tool_reaches_the_strip() {
    let (h, engine, _t) = boot(vec![vec![ModelEvent::ToolCall(ToolCall { id: "s1".into(), name: "slow".into(), input: json!({}) })], vec![ModelEvent::Text("child done".into())]]);
    let id = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}))["projection"]["sessionId"].as_str().unwrap().to_string();
    spawn(&h, &engine, &id, "Look at the parser");
    assert!(
        until(|| h.with_session(&id, |p| p.snapshot().state["subagents"]["running"][0]["lastTool"]["name"] == json!("slow")).unwrap_or(false)),
        "the child's tool has to reach lastTool"
    );
}

/// `subagents.endedTotal` and the child leaving `running`: the child finished.
#[test]
fn a_finished_child_leaves_the_strip_and_counts_once() {
    let (h, engine, _t) = boot(vec![vec![ModelEvent::ToolCall(ToolCall { id: "s1".into(), name: "slow".into(), input: json!({}) })], vec![ModelEvent::Text("child done".into())]]);
    let id = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}))["projection"]["sessionId"].as_str().unwrap().to_string();
    let child = spawn(&h, &engine, &id, "Look at the parser");
    assert!(
        until(|| h.with_session(&id, |p| {
            let s = &p.snapshot().state;
            s["subagents"]["running"].as_array().is_some_and(|a| a.is_empty()) && s["subagents"]["endedTotal"] == json!(1)
        })
        .unwrap_or(false)),
        "a finished child leaves running and counts once"
    );
    let blk = h.with_session(&id, |p| p.snapshot().state["subagents"].clone()).unwrap();
    assert_eq!(blk["childSessionIds"], json!([child]), "an ended child stays reachable: {blk}");
}

/// `queue.items`: an input sent while a turn is running is queued, and the queue pane draws it.
#[test]
fn a_queued_input_reaches_the_snapshot_queue_items() {
    let (h, engine, _t) = boot(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "slow".into(), input: json!({}) })],
        vec![ModelEvent::Text("first done".into())],
        vec![ModelEvent::Text("second done".into())],
    ]);
    let id = call(&h, "createSession", json!({"workspacePath": "/w", "mode": "build"}))["projection"]["sessionId"].as_str().unwrap().to_string();
    call(&h, "sendMessage", json!({"sessionId": id, "text": "first"}));
    std::thread::sleep(Duration::from_millis(300));
    call(&h, "sendMessage", json!({"sessionId": id, "text": "second"}));
    assert!(
        until(|| h.with_session(&id, |p| p.snapshot().state["queue"]["items"].as_array().is_some_and(|a| !a.is_empty())).unwrap_or(false)),
        "a queued input has to reach queue.items"
    );
    let q = h.with_session(&id, |p| p.snapshot().state["queue"].clone()).unwrap();
    assert_eq!(q["items"][0]["text"], json!("second"), "{q}");
    assert!(engine.wait_idle(&id, Duration::from_secs(10)));
}
