//! A failed tool call runs PostToolUseFailure (with recovery context) instead of PostToolUse.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn call(id: &str, name: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) })]
}

#[test]
fn error_results_fire_post_tool_use_failure_not_post_tool_use() {
    let m = Arc::new(ScriptedModel::new(vec![call("1", "ask"), call("2", "echo"), vec![ModelEvent::Text("ok".into())]]));
    let hooks = Arc::new(FakeHooks { seen: Mutex::new(vec![]), block_tool: None });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.hooks = Some(hooks.clone());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let seen: Vec<String> = hooks.seen.lock().unwrap().iter().map(|(n, _)| n.clone()).filter(|n| n.starts_with("post")).collect();
    assert_eq!(seen, ["postfail", "post"], "{seen:?}");
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(msgs.contains("[hook] recover") && msgs.contains("[hook] checked"));
}
