//! A provider retry that carries a long hint must not be a silent turn: the client says what it is
//! about to wait for, before it waits, and the engine turns that into a session event.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn mem_engine(steps: Vec<Vec<ModelEvent>>) -> Engine {
    let store = MemStore::new();
    let mut m = ScriptedModel::new(steps);
    m.delay_ms = 0;
    Engine::new(EngineConfig::new(Arc::new(store), Arc::new(m), Arc::new(FakeTools)))
}

#[test]
fn a_retry_is_announced_before_the_wait() {
    let e = mem_engine(vec![vec![
        ModelEvent::RetryScheduled { delay_ms: 180_000, next_attempt: 2, reason: "429 rate limited".into(), status_code: Some(429), retry_after_ms: Some(180_000), max_attempts: 11 },
        ModelEvent::Text("ok".into()),
    ]]);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
    let retry: Vec<&serde_json::Value> = evs["events"].as_array().unwrap().iter().filter(|v| v["type"] == "model.retry").collect();
    assert_eq!(retry.len(), 1, "one retry, one announcement: {evs}");
    let d = &retry[0]["data"];
    assert_eq!(d["delayMs"], json!(180_000));
    assert_eq!(d["nextAttempt"], json!(2));
    assert_eq!(d["reason"], json!("429 rate limited"));
    assert_eq!(d["statusCode"], json!(429));
    assert_eq!(d["retryAfterMs"], json!(180_000));
    assert_eq!(d["maxAttempts"], json!(11), "the budget the line divides by rides the event: {d}");
    let order: Vec<&str> = evs["events"].as_array().unwrap().iter().filter_map(|v| v["type"].as_str()).collect();
    let r = order.iter().position(|t| *t == "model.retry").unwrap();
    let t = order.iter().position(|t| *t == "text.delta").unwrap();
    assert!(r < t, "the retry notice must precede the text it precedes: {order:?}");
}

#[test]
fn an_unknown_status_and_hint_are_absent_not_zero() {
    let e = mem_engine(vec![vec![
        ModelEvent::RetryScheduled { delay_ms: 500, next_attempt: 2, reason: "connection reset".into(), status_code: None, retry_after_ms: None, max_attempts: 11 },
        ModelEvent::Text("ok".into()),
    ]]);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let evs = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
    let d = evs["events"].as_array().unwrap().iter().find(|v| v["type"] == "model.retry").expect("retry event")["data"].clone();
    assert_eq!(d["statusCode"], serde_json::Value::Null, "a status the client did not have is null, never 0");
    assert_eq!(d["retryAfterMs"], serde_json::Value::Null, "no hint is null, never a zero wait");
    assert_eq!(d["delayMs"], json!(500));
}
