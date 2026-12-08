//! GoalRead is read-only; GoalCreate/GoalUpdate do not exist (reference design).
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn goal_read_returns_the_goal_and_no_mutating_goal_tools_exist() {
    let store: Arc<dyn SessionStore> = Arc::new(MemStore::new());
    let tools = Arc::new(GoalReadTools::new(Arc::new(FakeTools), store.clone()));
    let names: Vec<String> = tools.specs(Mode::Build).into_iter().map(|t| t.name).collect();
    assert!(names.contains(&"GoalRead".to_string()) && !names.iter().any(|n| n == "GoalCreate" || n == "GoalUpdate"));
    let steps = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "1".into(), name: "GoalRead".into(), input: json!({}) })],
        vec![ModelEvent::Text("ok".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "2".into(), name: "GoalRead".into(), input: json!({}) })],
        vec![ModelEvent::Text("ok".into())],
    ];
    let e = Engine::new(EngineConfig::new(store, Arc::new(ScriptedModel::new(steps)), tools));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let run = |e: &Engine| {
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    };
    run(&e);
    e.set_goal(&id, "ship the port").unwrap();
    run(&e);
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let outs: Vec<String> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["output"].as_str().unwrap().to_string()).collect();
    assert_eq!(outs[0], "{\"goal\":null}");
    assert!(outs[1].contains("ship the port") && outs[1].contains("\"status\":\"active\""), "{}", outs[1]);
}
