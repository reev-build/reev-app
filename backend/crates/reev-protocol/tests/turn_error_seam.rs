//! o126 seam gate, end to end: a turn that errors in the ENGINE must produce a
//! control.lastError the app's banner reads (chat_error_banner.dart -> PaneUiError), through the
//! real production hops - engine emit -> wire converter (turn.error -> turn.failed) -> V4Bridge.
//! A mapping tested only on the protocol side proves nothing about what the app receives.
use reev_agent_core::testing::FakeTools;
use reev_agent_core::{Cancel, Engine, EngineConfig, MemStore, ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_protocol::frame::Delta;
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct FailModel(&'static str);
impl ModelClient for FailModel {
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        Err(ModelError { kind: self.0.into(), message: "Provider returned status 429\n{\"error\":{\"code\":429,\"message\":\"quota\"}}".into(), retryable: false })
    }
}

fn ev(t: &str, seq: u64, p: Value) -> Value {
    json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": 5, "type": t, "payload": p}})
}
fn run1(b: &V4Bridge, v: Value) -> Vec<Delta> {
    b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default()
}
fn last_error(d: &[Delta]) -> Value {
    d.iter()
        .find_map(|x| match x {
            Delta::StateUpdated { patch } if patch.get("control").is_some() => Some(patch["control"].clone()),
            _ => None,
        })
        .expect("control patch")
}

// o126: a failed turn is a banner (control.lastError), never a fake assistant row. Field names are
// the ones the engine emits today (errorKind/errorRetryable/errorPermanent, carried through the
// wire's turn.failed hop); the message/detail split keeps the banner to one line with the raw
// provider body behind Details.
#[test]
fn turn_error_goes_to_control_last_error_never_the_transcript() {
    let b = V4Bridge::new();
    let body = "Provider returned status 429\n{\"error\":{\"code\":429,\"message\":\"quota\"}}\nline three";
    let d = run1(&b, ev("turn.error", 1, json!({"turnId": "t1", "error": body, "errorKind": "quota", "errorRetryable": false, "errorPermanent": true})));
    assert!(!d.iter().any(|x| matches!(x, Delta::RowAppended { .. })), "no fake assistant row: {d:?}");
    let ctl = last_error(&d);
    assert_eq!(ctl["phase"], "error");
    assert_eq!(ctl["lastError"]["kind"], "quota");
    assert_eq!(ctl["lastError"]["message"], "Provider returned status 429", "one truncated line for the banner");
    assert_eq!(ctl["lastError"]["detail"], body, "full body behind Details");
    assert_eq!(ctl["lastError"]["turnId"], "t1", "the pane marks the failed turn's row and trace id from this");
    assert_eq!(ctl["lastError"]["permanent"], true);
    assert_eq!(ctl["lastError"]["retryable"], false);
}

#[test]
fn turn_error_one_liner_has_message_and_no_detail() {
    let b = V4Bridge::new();
    let d = run1(&b, ev("turn.error", 1, json!({"turnId": "t1", "error": "no model configured", "errorKind": "config", "errorRetryable": false, "errorPermanent": true})));
    assert!(!d.iter().any(|x| matches!(x, Delta::RowAppended { .. })));
    let ctl = last_error(&d);
    assert_eq!(ctl["lastError"]["message"], "no model configured");
    assert_eq!(ctl["lastError"]["kind"], "config");
    assert!(ctl["lastError"].get("detail").is_none(), "Details stays hidden for one-liners");
}

#[test]
fn wire_turn_failed_carries_the_engine_error_code() {
    // the production hop: engine turn.error -> wire turn.failed (payload carries the code
    // siblings) -> bridge normalizes it back to turn.error and words the banner from them.
    let b = V4Bridge::new();
    let d = run1(&b, ev("turn.failed", 1, json!({"error": {"type": "execution_error", "message": "Provider returned status 401\nbody", "retryable": false}, "errorKind": "auth", "errorRetryable": false, "errorPermanent": true, "turnPhase": "awaiting_model_response"})));
    let ctl = last_error(&d);
    assert_eq!(ctl["phase"], "error");
    assert_eq!(ctl["lastError"]["kind"], "auth", "the code survives the wire hop");
    assert_eq!(ctl["lastError"]["message"], "Provider returned status 401");
    assert_eq!(ctl["lastError"]["detail"], "Provider returned status 401\nbody");
}

#[test]
fn engine_turn_error_reaches_the_app_banner_as_control_last_error() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(FailModel("quota")), Arc::new(FakeTools)));
    // capture what the host actually pushes (the same wire events the hub feeds the bridge)
    let pushes: Arc<Mutex<Vec<Value>>> = Arc::default();
    let p2 = pushes.clone();
    e.set_notification_handler(Arc::new(move |m, p| {
        if m == "session/event" {
            p2.lock().unwrap().push(p.clone());
        }
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    // feed every push through the bridge exactly as hub.rs does
    let b = V4Bridge::new();
    let mut last_err: Option<Value> = None;
    let mut rows = 0usize;
    let mut kinds: Vec<String> = vec![];
    for p in pushes.lock().unwrap().iter() {
        let Some(mapped) = b.map(p, 1, None) else { continue };
        for d in mapped.1.into_iter().flatten() {
            match d {
                Delta::RowAppended { row } => {
                    rows += 1;
                    kinds.push(format!("{:?}", row.kind));
                }
                Delta::StateUpdated { patch } => {
                    if let Some(err) = patch.get("control").and_then(|c| c.get("lastError")).filter(|v| !v.is_null()) {
                        last_err = Some(err.clone());
                    }
                }
                _ => {}
            }
        }
    }
    let err = last_err.expect("a turn that errored must land in control.lastError");
    assert_eq!(err["kind"], "quota", "the engine's error code reaches the banner: {err}");
    assert_eq!(err["message"], "model error (quota): Provider returned status 429", "one banner line: {err}");
    assert_eq!(err["detail"], "model error (quota): Provider returned status 429\n{\"error\":{\"code\":429,\"message\":\"quota\"}}", "full body behind Details: {err}");
    assert_eq!(err["permanent"], true);
    assert_eq!(err["retryable"], false);
    assert!(err["turnId"].as_str().is_some_and(|t| !t.is_empty()), "the pane marks the failed turn's row from turnId: {err}");
    // Two rows since turnHeader exists: the userInput and the turn's own header. The assertion this
    // replaces said one row, which encoded "no extra rows" before there was a header row to add.
    assert_eq!(rows, 2, "the userInput row and the turn header");
    // The count above is satisfied by any two rows; this is the fact that says the failed turn did not
    // impersonate message text.
    let fake: Vec<&String> = kinds.iter().filter(|k| k.contains("AssistantText")).collect();
    assert!(fake.is_empty(), "a failed turn is a banner, never an assistant row; found row kind(s) {kinds:?}");
}

// A failed turn must not leave its partial answer looking finished. The banner says why the turn
// died; the assistant row it left open says "failed", so the transcript and the banner agree.
#[test]
fn a_failed_turn_closes_its_open_text_as_failed() {
    let b = V4Bridge::new();
    run1(&b, ev("turn.started", 1, json!({"turnId": "t1"})));
    run1(&b, ev("text.delta", 2, json!({"turnId": "t1", "text": "partial answer"})));
    let d = run1(&b, ev("turn.error", 3, json!({"turnId": "t1", "error": "Provider returned status 503", "errorKind": "provider", "errorRetryable": true, "errorPermanent": false})));
    let state = d
        .iter()
        .find_map(|x| match x {
            Delta::RowUpserted { row } if row.kind == reev_protocol::frame::RowKind::AssistantText => {
                row.rest.get("state").and_then(Value::as_str).map(str::to_string)
            }
            _ => None,
        })
        .expect("the open assistant row is closed by the turn end");
    assert_eq!(state, "failed", "a dead turn's partial answer is not complete");
}

#[test]
fn a_completed_turn_still_closes_its_open_text_as_complete() {
    let b = V4Bridge::new();
    run1(&b, ev("turn.started", 1, json!({"turnId": "t1"})));
    run1(&b, ev("text.delta", 2, json!({"turnId": "t1", "text": "the answer"})));
    let d = run1(&b, ev("turn.completed", 3, json!({"turnId": "t1"})));
    let state = d
        .iter()
        .find_map(|x| match x {
            Delta::RowUpserted { row } if row.kind == reev_protocol::frame::RowKind::AssistantText => {
                row.rest.get("state").and_then(Value::as_str).map(str::to_string)
            }
            _ => None,
        })
        .expect("the open assistant row is closed by the turn end");
    assert_eq!(state, "complete");
}
