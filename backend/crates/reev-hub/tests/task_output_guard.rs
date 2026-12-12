//! The loop guard on the tool a model actually calls.
//!
//! The guard's own tests drive it through `FakeTools`, where the tool named TaskOutput is a fake
//! that returns a constant string. What that cannot prove is the wiring: that the engine's guard is
//! fed the real tool's results and that the sentence reaches the caller. This drives the real
//! registry through the engine, over a real background job, so the results are the real ones.
//!
//! TaskOutput is the one poller on the guard's list: it is warned at three identical results and
//! still runs, and refused at six, because a poll that has returned the same thing six times is not
//! waiting for anything that is coming.
use reev_agent_core::testing::ScriptedModel;
use reev_agent_core::*;
use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
use reev_agent_tools::{ctx_for_tests, Registry};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn tc(id: &str, name: &str, input: serde_json::Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[test]
fn the_real_task_output_is_warned_at_three_and_refused_at_six() {
    let d = tempfile::tempdir().unwrap();
    let tools = AgentTools::new(Registry::with_builtin(), ToolsConfig::default());

    // One real background job, seeded through the same registry the engine will use. Its output is
    // read once and then drained, so the reads that follow are identical to each other - which is
    // the shape the guard exists for: a poll that keeps returning the same thing.
    // The registry the engine will use, borrowed for the seed call: the job lives in the same
    // Jobs map, so the engine's TaskOutput reads the job this line started.
    let seeded = tools.registry().execute(
        &ctx_for_tests(d.path()),
        "Bash",
        json!({"command": "seq 1 20", "run_in_background": true}),
    );
    assert!(!seeded.is_error, "{}", seeded.text);
    let task_id = seeded.meta["backgroundTaskId"].as_str().unwrap_or_default().to_string();
    assert!(!task_id.is_empty(), "the background task has an id: {}", seeded.text);

    let same = json!({"task_id": task_id, "block": false, "timeout": 0});
    let steps: Vec<Vec<ModelEvent>> = (0..8)
        .map(|i| vec![tc(&format!("t{i}"), "TaskOutput", same.clone())])
        .chain([vec![ModelEvent::Text("done".into())]])
        .collect();
    let model = Arc::new(ScriptedModel::new(steps));
    let engine = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), model.clone(), Arc::new(tools)));
    let id = engine.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    engine.handle("session/send", json!({"sessionId": id, "text": "poll it"})).unwrap();
    assert!(engine.wait_idle(&id, Duration::from_secs(20)));

    let events = engine.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().cloned().unwrap_or_default();
    let warned: Vec<_> = events.iter().filter(|e| e["type"] == "loop_guard.warned").collect();
    let blocked: Vec<_> = events.iter().filter(|e| e["type"] == "loop_guard.blocked").collect();
    assert_eq!(warned.len(), 1, "the poller is warned once, at three identical results: {events:?}");
    assert_eq!(warned[0]["data"]["observedCount"], 3, "{:?}", warned[0]);
    assert_eq!(blocked.len(), 1, "and refused once, at the window cap: {events:?}");
    assert_eq!(blocked[0]["data"]["observedCount"], 6, "{:?}", blocked[0]);
    assert_eq!(blocked[0]["data"]["name"], "TaskOutput", "{:?}", blocked[0]);

    // the warning is in the result the caller receives, beside the tool's own output
    let reqs = model.requests.lock().unwrap();
    let warned_result = reqs
        .iter()
        .flat_map(|r| r.messages.iter())
        .filter_map(|m| match &m.parts[0] {
            Part::ToolResult { output, .. } => Some(output.clone()),
            _ => None,
        })
        .find(|o| o.contains("[loop guard]"));
    let w = warned_result.expect("the warning reaches the model as a tool result");
    assert!(w.contains("same result 3 times in a row"), "{w}");
    assert!(w.contains("TaskOutput"), "{w}");
}
