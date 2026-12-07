//! Engine::spawn_subagent: foreground and background, with and without a policy port.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Port {
    finished: Mutex<Vec<(String, String)>>,
}
impl SubagentRunsPort for Port {
    fn report(&self, _: &Value) -> Result<Value, String> { Ok(json!({"directive": "none", "reason": "t", "contextPct": 1.0})) }
    fn handoff(&self, r: &str, _: &str) -> Result<Value, String> { Ok(json!({"newRunId": format!("{r}-h"), "brief": "b"})) }
    fn run_finished(&self, r: &str, s: &str) { self.finished.lock().unwrap().push((r.into(), s.into())); }
    fn max_depth(&self) -> u64 { 2 }
}

fn req() -> SubagentRequest {
    SubagentRequest { description: "d".into(), prompt: "لخص".into(), agent_type: "general".into(), parent_tool_call_id: String::new() }
}

fn eng(steps: Vec<Vec<ModelEvent>>, delay: u64, port: Option<Arc<Port>>) -> (Engine, String) {
    let mut m = ScriptedModel::new(steps);
    m.delay_ms = delay;
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools));
    if let Some(p) = port {
        cfg.subagent_runs = Some(p);
    }
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

#[test]
fn foreground_with_port_returns_text_child_and_run() {
    let port = Arc::new(Port::default());
    let (e, id) = eng(vec![vec![ModelEvent::Text("نتيجة".into())]], 0, Some(port.clone()));
    let r = e.spawn_subagent(&id, req(), false).unwrap();
    assert_eq!(r.text, "نتيجة");
    assert!(r.child_session_id.starts_with("ses"));
    assert_eq!(r.run_id.as_deref(), Some(format!("run-{}", r.child_session_id).as_str()));
    assert_eq!(port.finished.lock().unwrap()[0].1, "done");
    let subs = e.handle("session/subagents", json!({"sessionId": id})).unwrap();
    assert_eq!(subs["subagents"][0]["parentSessionId"], id.as_str());
}

#[test]
fn foreground_without_port_has_no_run_id() {
    let (e, id) = eng(vec![vec![ModelEvent::Text("ok".into())]], 0, None);
    let r = e.spawn_subagent(&id, req(), false).unwrap();
    assert_eq!(r.text, "ok");
    assert!(r.run_id.is_none());
}

#[test]
fn background_returns_early_then_emits_result_and_cancel_works() {
    let (e, id) = eng(vec![vec![ModelEvent::Text("late".into())]], 500, None);
    let t = Instant::now();
    let r = e.spawn_subagent(&id, req(), true).unwrap();
    assert!(t.elapsed() < Duration::from_millis(400), "returned before the child finished");
    assert!(r.text.is_empty() && !r.child_session_id.is_empty());
    let mut got = None;
    for _ in 0..200 {
        let ev = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
        got = ev["events"].as_array().unwrap().iter().find(|x| x["type"] == "subagent.result").map(|x| x["data"].clone());
        if got.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let d = got.expect("result event");
    assert_eq!(d["childSessionId"], r.child_session_id.as_str());
    assert_eq!(d["ok"], true);
    assert_eq!(d["text"], "late");
}

#[test]
fn background_cancel_by_child_id() {
    let (e, id) = eng(vec![vec![ModelEvent::Text("slow".into())]], 800, None);
    let r = e.spawn_subagent(&id, req(), true).unwrap();
    e.handle("subagent/cancel", json!({"childSessionId": r.child_session_id})).unwrap();
    let mut txt = String::new();
    for _ in 0..200 {
        let ev = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
        if let Some(x) = ev["events"].as_array().unwrap().iter().find(|x| x["type"] == "subagent.result") {
            txt = x["data"]["text"].as_str().unwrap().to_string();
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(txt, "cancelled by user");
}

/// A child that reads live can sit on a socket with no step and no token movement, so the step and token
/// limits never fire and the parent's turn waits behind it with nothing to show the user. The deadline is
/// the only limit that can see that child, and its expiry is a named fault rather than a silent wait.
#[test]
fn a_subagent_that_outlives_its_deadline_is_stopped_with_a_named_fault() {
    let port = Arc::new(Port::default());
    let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("late".into())]]);
    m.delay_ms = 1500;
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools));
    cfg.subagent_runs = Some(port.clone());
    cfg.subagent_limits.deadline_ms = Some(200);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let t0 = Instant::now();
    let err = e.spawn_subagent(&id, req(), false).unwrap_err();
    assert!(err.contains("fault.agent.subagentDeadline"), "{err}");
    assert!(t0.elapsed() < Duration::from_millis(1200), "the parent stopped waiting at the deadline, not when the child finished: {:?}", t0.elapsed());
    assert_eq!(port.finished.lock().unwrap()[0].1, "stopped");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap().to_string();
    assert!(ev.contains("\"timedOut\":true"), "the expiry is visible on the stream: {ev}");
}

/// The same deadline on the plain runner (no policy port), which is the path a device without the
/// subagent-runs port takes.
#[test]
fn the_plain_runner_stops_a_child_at_its_deadline_too() {
    let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("late".into())]]);
    m.delay_ms = 1500;
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools));
    cfg.subagent_limits.deadline_ms = Some(200);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let t0 = Instant::now();
    let err = e.spawn_subagent(&id, req(), false).unwrap_err();
    assert!(err.contains("fault.agent.subagentDeadline"), "{err}");
    assert!(t0.elapsed() < Duration::from_millis(1200), "the parent stopped waiting at the deadline: {:?}", t0.elapsed());
}
