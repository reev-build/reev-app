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
fn loop_guard_blocks_the_fourth_identical_call() {
    // The guard compares outcomes, so it acts on the call AFTER the identical results it saw:
    // three identical results are the evidence, and the fourth attempt is what it refuses.
    let same = json!({"x": "same"});
    let steps = vec![
        vec![tc("c1", "echo", same.clone())],
        vec![tc("c2", "echo", same.clone())],
        vec![tc("c3", "echo", same.clone())],
        vec![tc("c4", "echo", same.clone())],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, model) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    let blocked: Vec<_> = ev.iter().filter(|x| x["type"] == "loop_guard.blocked").collect();
    assert_eq!(blocked.len(), 1, "exactly the fourth identical call is blocked");
    assert_eq!(blocked[0]["data"]["id"], "c4");
    assert_eq!(blocked[0]["data"]["observedCount"], 3);
    assert_eq!(blocked[0]["data"]["threshold"], 3);
    assert_eq!(blocked[0]["data"]["action"], "refused");
    // only three calls actually executed
    assert_eq!(ev.iter().filter(|x| x["type"] == "tool.started").count(), 3);
    // the model saw the guard's message as the tool result of c4
    let reqs = model.requests.lock().unwrap();
    let last = reqs.last().expect("the final model step");
    let c4 = last.messages.iter().rev().find_map(|m| match &m.parts[0] {
        Part::ToolResult { id, output, is_error, .. } if id == "c4" => Some((output.clone(), *is_error)),
        _ => None,
    });
    let (output, is_error) = c4.expect("the refusal is a tool result");
    assert!(is_error);
    assert!(output.contains("[loop guard]"), "{output}");
    assert!(output.contains("3 times in a row"), "{output}");
}

#[test]
fn a_call_whose_result_changes_is_not_a_loop() {
    // The same call, eight times, with a different answer each time: a build log that moved, a
    // status that flipped. The streak resets on every result, so nothing is refused and nothing is
    // even warned about - this is the case a call-keyed counter breaks.
    struct TickingTools(std::sync::atomic::AtomicUsize);
    impl ToolRuntime for TickingTools {
        fn specs(&self, m: Mode) -> Vec<ToolSpec> { FakeTools.specs(m) }
        fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed { FakeTools.permission(c, x) }
        fn is_mutating(&self, c: &ToolCall) -> bool { FakeTools.is_mutating(c) }
        fn is_parallel_safe(&self, c: &ToolCall) -> bool { FakeTools.is_parallel_safe(c) }
        fn execute(&self, _c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput {
            let n = self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            ToolOutput { content: format!("tick {n}"), is_error: false }
        }
    }
    let same = json!({"x": "same"});
    let steps: Vec<Vec<ModelEvent>> = (0..8)
        .map(|i| vec![tc(&format!("c{i}"), "echo", same.clone())])
        .chain([vec![ModelEvent::Text("done".into())]])
        .collect();
    let m = Arc::new(ScriptedModel::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(TickingTools(Default::default()))));
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    assert_eq!(ev.iter().filter(|x| x["type"] == "loop_guard.blocked").count(), 0, "a changing result is not a loop");
    assert_eq!(ev.iter().filter(|x| x["type"] == "loop_guard.warned").count(), 0);
    assert_eq!(ev.iter().filter(|x| x["type"] == "tool.started").count(), 8, "every call ran");
}

#[test]
fn a_poller_is_warned_at_three_and_refused_at_six() {
    // TaskOutput is the one poller in the builtin set: the same call is how a caller waits. It is
    // warned at the first threshold and still runs, and refused only when the window cap says it is
    // not waiting for anything that is coming.
    let same = json!({"task_id": "bg1"});
    let steps: Vec<Vec<ModelEvent>> = (0..7)
        .map(|i| vec![tc(&format!("p{i}"), "TaskOutput", same.clone())])
        .chain([vec![ModelEvent::Text("done".into())]])
        .collect();
    let (e, model) = engine_with(steps);
    let id = new_session(&e);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let ev = events(&e, &id);
    let warned: Vec<_> = ev.iter().filter(|x| x["type"] == "loop_guard.warned").collect();
    let blocked: Vec<_> = ev.iter().filter(|x| x["type"] == "loop_guard.blocked").collect();
    assert_eq!(warned.len(), 1, "warned once, at three");
    assert_eq!(warned[0]["data"]["observedCount"], 3);
    assert_eq!(warned[0]["data"]["action"], "warned");
    assert_eq!(blocked.len(), 1, "refused once, at the window cap");
    assert_eq!(blocked[0]["data"]["id"], "p6");
    assert_eq!(blocked[0]["data"]["observedCount"], 6);
    assert_eq!(ev.iter().filter(|x| x["type"] == "tool.started").count(), 6, "the warned call ran; the refused one did not");
    // the warning rides the result of the call it is about
    let reqs = model.requests.lock().unwrap();
    let warned_output = reqs[4].messages.iter().rev().find_map(|m| match &m.parts[0] {
        Part::ToolResult { id, output, .. } if id == "p3" => Some(output.clone()),
        _ => None,
    });
    let w = warned_output.expect("the warned call's result is in the next request");
    assert!(w.contains("[loop guard]") && w.contains("3 times in a row"), "{w}");
    assert!(w.contains("[completed] sleep"), "the tool's own result is kept: {w}");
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
