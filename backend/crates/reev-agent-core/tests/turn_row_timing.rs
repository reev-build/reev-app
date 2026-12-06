//! The turn's own timing reaches the wire, for a completed turn and for a failed one.
//!
//! The pane could only time a turn it watched live: the wire carried a duration on success and nothing at
//! all on failure, and no end timestamp either way, so a reloaded transcript had no way to say how long a
//! turn took. The engine knows both ends, so both go on the wire.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Seen = Arc<Mutex<Vec<Value>>>;

fn capture(e: &Engine) -> Seen {
    let seen: Seen = Default::default();
    let s = seen.clone();
    e.add_notification_handler(Arc::new(move |_m: &str, p: Value| {
        if let Some(ev) = p.get("event") {
            s.lock().unwrap_or_else(|e| e.into_inner()).push(ev.clone());
        }
    }));
    seen
}

fn find(seen: &Seen, ty: &str) -> Value {
    let v = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    v.iter()
        .find(|w| w["type"] == ty)
        .cloned()
        .unwrap_or_else(|| panic!("no {ty} on the wire; saw {:?}", v.iter().map(|w| w["type"].clone()).collect::<Vec<_>>()))
}

struct FailModel;
impl ModelClient for FailModel {
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        Err(ModelError { kind: "provider".into(), message: "boom".into(), retryable: true })
    }
}

#[test]
fn a_completed_turn_carries_both_ends_and_its_duration() {
    let d = tempfile::tempdir().unwrap();
    let e = Engine::new(EngineConfig::new(
        Arc::new(FileStore::new(d.path()).unwrap()),
        Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("done".into())]])),
        Arc::new(FakeTools),
    ));
    let seen = capture(&e);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(30)), "turn did not finish");

    let done = find(&seen, "turn.completed");
    let p = &done["payload"];
    let started = p["executionStartedAt"].as_u64().unwrap_or_else(|| panic!("no start: {p}"));
    let ended = p["executionEndedAt"].as_u64().unwrap_or_else(|| panic!("no end: {p}"));
    assert!(started > 0, "start is a real timestamp: {p}");
    assert!(ended >= started, "the end cannot precede the start: {p}");
    assert_eq!(p["duration"].as_u64(), Some(ended - started), "the duration is the two ends: {p}");
}

#[test]
fn a_failed_turn_carries_both_ends_and_its_duration() {
    let d = tempfile::tempdir().unwrap();
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), Arc::new(FailModel), Arc::new(FakeTools)));
    let seen = capture(&e);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(30)), "turn did not finish");

    let failed = find(&seen, "turn.failed");
    let p = &failed["payload"];
    let started = p["executionStartedAt"].as_u64().unwrap_or_else(|| panic!("no start: {p}"));
    let ended = p["executionEndedAt"].as_u64().unwrap_or_else(|| panic!("no end: {p}"));
    assert!(started > 0, "start is a real timestamp: {p}");
    assert!(ended >= started, "the end cannot precede the start: {p}");
    assert_eq!(p["duration"].as_u64(), Some(ended - started), "the duration is the two ends: {p}");
    assert_eq!(p["errorKind"], "provider", "the code is still there: {p}");
}
