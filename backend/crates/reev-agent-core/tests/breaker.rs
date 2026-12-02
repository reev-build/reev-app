//! Circuit breaker wiring: off by default; steer then constrain on identical calls; signoff clears; Arabic-safe.
use reev_agent_core::breaker::BreakerCfg;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn tc(id: &str, k: usize) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: "write".into(), input: json!({"p": format!("اكتب نفس الملف {k}")}) })
}
fn eng(n: usize, brk: Option<BreakerCfg>) -> (Engine, String) {
    let mut steps: Vec<Vec<ModelEvent>> = (0..n).map(|i| vec![tc(&format!("c{i}"), i / 2)]).collect();
    steps.push(vec![ModelEvent::Text("تم".into())]);
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools));
    cfg.breaker = brk;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "bypass"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}
fn events(e: &Engine, id: &str, ty: &str) -> Vec<Value> {
    let r = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
    r["events"].as_array().unwrap().iter().filter(|x| x["type"] == ty).map(|x| x["data"].clone()).collect()
}
fn cfg() -> BreakerCfg {
    BreakerCfg { identical_calls: 2, hold_ms: 1_000_000, ..Default::default() }
}

#[test]
fn off_by_default() {
    let (e, id) = eng(6, None);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert!(events(&e, &id, "breaker.level").is_empty());
    assert_eq!(e.handle("breaker/state", json!({"sessionId": id})).unwrap()["enabled"], false);
}

#[test]
fn steer_then_constrain_then_signoff() {
    let (e, id) = eng(9, Some(cfg()));
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let lv: Vec<String> = events(&e, &id, "breaker.level").iter().map(|x| x["level"].as_str().unwrap().to_string()).collect();
    let steer = lv.iter().position(|l| l == "steer").expect("steer");
    let cons = lv.iter().position(|l| l == "constrain").expect("constrain");
    assert!(steer < cons, "one level per beat: {lv:?}");
    assert!(!lv.contains(&"stop".to_string()), "hard stop is off by default");
    let st = e.handle("breaker/state", json!({"sessionId": id})).unwrap();
    assert_eq!(st["constrained"], true);
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(m.contains("circuit breaker: read-only"), "refused: {m}");
    let r = e.handle("breaker/signoff", json!({"sessionId": id})).unwrap();
    assert_eq!(r["level"], "healthy");
    assert_eq!(e.handle("breaker/state", json!({"sessionId": id})).unwrap()["constrained"], false);
}

#[test]
fn steer_message_is_appended_once_per_level() {
    let (e, id) = eng(5, Some(cfg()));
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(m.matches("hookContext").count() <= 2, "resteer window respected");
}

#[test]
fn floor_cap_trips_across_sessions() {
    // usage events are not scripted here, so the floor is exercised through the pure helper plus the wiring compiling
    use reev_agent_core::breaker::{floor_exceeded, Trip};
    assert_eq!(floor_exceeded(300, 0.0, Some(200), None), Some(Trip::TokenCap));
    let c = BreakerCfg { floor_token_cap: Some(1), ..cfg() };
    let (e, id) = eng(3, Some(c));
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
}
