//! session/retryStronger: one-turn re-run at the next tier; session model untouched; climbs; alreadyTopTier error.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn ladder() -> TierLadder {
    Arc::new(|cur: &Value| match cur["modelId"].as_str() {
        Some("small") => Some(json!({"providerId": "p", "modelId": "mid"})),
        Some("mid") => Some(json!({"providerId": "p", "modelId": "big"})),
        _ => None,
    })
}
fn txt(s: &str) -> Vec<ModelEvent> { vec![ModelEvent::Text(s.into())] }

fn setup(with_ladder: bool) -> (Engine, String) {
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![txt("a"), txt("b"), txt("c"), txt("d")])), Arc::new(FakeTools));
    if with_ladder {
        cfg.tier_ladder = Some(ladder());
    }
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "modelSelection": {"providerId": "p", "modelId": "small"}})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "اشرح لي الفكرة بالتفصيل"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    (e, id)
}

#[test]
fn climbs_one_tier_per_call_then_already_top() {
    let (e, id) = setup(true);
    let n = e.handle("session/nextTier", json!({"sessionId": id})).unwrap();
    assert_eq!((n["alreadyTopTier"].as_bool(), n["tier"]["modelId"].as_str()), (Some(false), Some("mid")));
    assert_eq!(e.handle("session/nextTier", json!({"sessionId": id})).unwrap()["tier"]["modelId"], "mid", "read-only: asking twice changes nothing");
    let r = e.handle("session/retryStronger", json!({"sessionId": id})).unwrap();
    assert_eq!(r["tier"]["modelId"], "mid");
    assert!(r["turnId"].is_string(), "{r}");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let r = e.handle("session/retryStronger", json!({"sessionId": id})).unwrap();
    assert_eq!(r["tier"]["modelId"], "big", "repeat climbs from the tier the last re-run used");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let n = e.handle("session/nextTier", json!({"sessionId": id})).unwrap();
    assert_eq!((n["alreadyTopTier"].as_bool(), n["tier"].is_null()), (Some(true), true));
    let err = e.handle("session/retryStronger", json!({"sessionId": id})).unwrap_err();
    assert_eq!(err.message, "alreadyTopTier");
    assert_eq!(err.data.unwrap()["code"], "alreadyTopTier");
    let st = e.handle("session/modelState", json!({"sessionId": id})).unwrap().to_string();
    assert!(st.contains("small") && !st.contains("\"big\""), "session model unchanged: {st}");
}

#[test]
fn needs_a_ladder() {
    let (e, id) = setup(false);
    assert!(e.handle("session/retryStronger", json!({"sessionId": id})).is_err());
}
