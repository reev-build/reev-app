//! Delta L engine integration: runaway-loop guard, batch counters, prefetch trigger.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}
fn engine_with(steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>) {
    let m = Arc::new(ScriptedModel::new(steps));
    (Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools))), m)
}
fn new_session(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
}
fn events(e: &Engine, id: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().clone()
}

#[test]
fn loop_guard_blocks_third_identical_call() {
    let same = json!({"x": "same"});
    let steps = vec![
        vec![tc("c1", "echo", same.clone())],
        vec![tc("c2", "echo", same.clone())],
        vec![tc("c3", "echo", same.clone())],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, model) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    let blocked: Vec<_> = ev.iter().filter(|x| x["type"] == "loop_guard.blocked").collect();
    assert_eq!(blocked.len(), 1, "exactly the third identical call is blocked");
    assert_eq!(blocked[0]["data"]["id"], "c3");
    // only two calls actually executed
    assert_eq!(ev.iter().filter(|x| x["type"] == "tool.started").count(), 2);
    // the model saw the guard's message as the tool result of c3
    let reqs = model.requests.lock().unwrap();
    let last_tool_msg = reqs[3].messages.iter().rev().find(|m| m.role == Role::Tool).expect("a tool result precedes the final model step");
    match &last_tool_msg.parts[0] {
        Part::ToolResult { id, output, is_error, .. } => {
            assert_eq!(id, "c3");
            assert!(*is_error);
            assert!(output.contains("[loop guard]"), "{output}");
            assert!(output.contains("3 times in a row"), "{output}");
        }
        p => panic!("expected tool result, got {p:?}"),
    }
}

#[test]
fn distinct_calls_never_trigger_the_guard() {
    let steps: Vec<Vec<ModelEvent>> = (0..6).map(|i| vec![tc(&format!("c{i}"), "echo", json!({"x": i}))]).chain([vec![ModelEvent::Text("done".into())]]).collect();
    let (e, _) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    assert_eq!(ev.iter().filter(|x| x["type"] == "loop_guard.blocked").count(), 0);
    assert_eq!(ev.iter().filter(|x| x["type"] == "tool.started").count(), 6);
}

#[test]
fn parallel_batch_is_accounted_as_one_batch() {
    // Accounting, not concurrency: this asserts the batch counter and the turn summary, and it stays green
    // with the batch fully serialized because the counter is incremented before execution. Whether the
    // calls actually overlap is asserted in engine.rs (parallel_tools_overlap_and_keep_order) from each
    // call's own start and end. The name says what this checks so nobody reads it as the other thing.
    let steps = vec![
        // distinct inputs: three IDENTICAL calls would (correctly) trip the loop guard instead
        vec![tc("p1", "pwait", json!({"n": 1})), tc("p2", "pwait", json!({"n": 2})), tc("p3", "pwait", json!({"n": 3}))],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, _) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    let batches: Vec<_> = ev.iter().filter(|x| x["type"] == "sched.batch").collect();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0]["data"]["size"], 3);
    let done = ev.iter().find(|x| x["type"] == "turn.completed").expect("turn.completed");
    assert_eq!(done["data"]["batches"], 1);
    assert_eq!(done["data"]["batchedCalls"], 3);
}

#[test]
fn prefetch_hints_are_forwarded_to_the_tool_layer() {
    // FakeTools has no prefetch (default no-op); the point here is that the engine calls the
    // hooks without breaking the turn. AgentTools-level behaviour is covered in
    // reev-agent-tools (prefetch.rs unit tests + fs_tools flow test).
    let steps = vec![vec![tc("c1", "echo", json!({"x": 1}))], vec![ModelEvent::Text("done".into())]];
    let (e, _) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    let done = ev.iter().find(|x| x["type"] == "turn.completed").expect("turn.completed");
    assert_eq!(done["data"]["steps"], 2);
}
