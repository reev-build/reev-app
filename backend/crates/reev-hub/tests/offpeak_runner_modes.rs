//! The task's mode reaches the engine through the one conversion that exists, and a mode the engine cannot
//! mean refuses the start instead of running the task under something else.
//!
//! This runs against the real engine (`InProcessClient` over a scripted model), not a fake: the point is
//! that the runner has no mode logic of its own - `Mode::parse` decides, and the engine applies it.

use reev_agent_core::store::MemStore;
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::{Engine, EngineConfig, InProcessClient};
use reev_hub::offpeak_host::Runner;
use reev_hub::offpeak_runner::AgentClientRunner;
use reev_services::off_peak::OffPeakTask;
use serde_json::{json, Value};
use std::sync::Arc;

fn engine() -> Engine {
    Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(FakeTools)))
}

fn task(mode: &str) -> OffPeakTask {
    serde_json::from_value(json!({
        "offPeakTaskId": "offpeak-1",
        "title": "t",
        "prompt": "do it",
        "permissionMode": mode,
        "workspaceKey": "/ws",
        "workspacePath": "/ws",
        "status": "queued",
        "queuedAt": 1,
        "schedulable": true,
        "createdAt": 1,
        "updatedAt": 1
    }))
    .expect("task fixture")
}

fn session_count(eng: &Engine) -> usize {
    let v: Value = eng.handle("session/list", json!({})).expect("session/list");
    v.get("sessions").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0)
}

#[test]
fn the_tasks_mode_is_the_sessions_mode() {
    let eng = engine();
    let runner = AgentClientRunner::new(Arc::new(InProcessClient::new(eng.clone())));
    let started = runner.start(&task("yolo")).expect("a mode the engine knows must start");
    let id = started.session_id.expect("a started task reports its session");
    let snap = eng.handle_wire("session/read", json!({ "sessionId": id })).expect("session/read");
    assert_eq!(snap["session"]["mode"], "yolo", "the task ran in the mode it was created with, not a default: {snap}");
}

#[test]
fn a_mode_the_engine_cannot_mean_refuses_the_start_and_creates_no_session() {
    let eng = engine();
    let runner = AgentClientRunner::new(Arc::new(InProcessClient::new(eng.clone())));
    let err = runner.start(&task("dontAsk")).expect_err("an unknown mode must not start a run");
    assert!(err.contains("dontAsk"), "the refusal must name the value it could not use: {err}");
    assert_eq!(session_count(&eng), 0, "a refused mode must not leave a session behind");
}
