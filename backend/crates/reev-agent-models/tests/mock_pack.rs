//! Emulator scenario pack: every scripted mock model behaves as `scenario_pack()` says.
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::mock::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }
fn req(model: &str) -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"mock","modelId":model})), thought_level: None, system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}
fn run(c: &MockModelClient, r: &ModelRequest) -> (Vec<ModelEvent>, Result<StopReason, ModelError>) {
    let mut evs = vec![];
    let res = c.stream(r, &cancel(), &mut |e| evs.push(e));
    (evs, res)
}
fn text(evs: &[ModelEvent]) -> String { evs.iter().filter_map(|e| if let ModelEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect() }

#[test]
fn pack_lists_every_script_exactly_once() {
    let pack = scenario_pack();
    let mut models: Vec<&str> = pack["scenarios"].as_array().unwrap().iter().map(|s| s["model"].as_str().unwrap()).collect();
    models.sort();
    let mut all: Vec<&str> = SCRIPTS.to_vec();
    all.sort();
    assert_eq!(models, all);
}

#[test]
fn long_stream_is_long_bilingual_and_cancellable() {
    let c = MockModelClient::fast("/demo");
    let (evs, r) = run(&c, &req("long-stream"));
    assert!(matches!(r, Ok(StopReason::EndTurn)));
    let t = text(&evs);
    assert!(t.chars().count() >= 2500, "{}", t.chars().count());
    assert!(t.contains("للشمال") && t.contains("streaming"));
    assert!(evs.iter().filter(|e| matches!(e, ModelEvent::Text(_))).count() > 300, "many small chunks");
    // cancel after the first chunk
    let tok = cancel();
    let mut n = 0;
    let r = c.stream(&req("long-stream"), &tok, &mut |_| { n += 1; if n == 3 { tok.store(true, Ordering::SeqCst); } });
    assert!(matches!(r, Ok(StopReason::Cancelled)));
    assert!(n < 10);
}

#[test]
fn quota_error_is_a_plan_limit_the_banner_understands() {
    let c = MockModelClient::fast("/demo");
    let (evs, r) = run(&c, &req("quota-error"));
    let e = r.unwrap_err();
    assert!(evs.is_empty());
    assert_eq!((e.kind.as_str(), e.retryable), ("rate_limited", false));
    let n = reev_agent_models::quota::classify("mock", &e.kind, &e.message, 0).unwrap();
    assert_eq!(n.kind, "plan_limit");
    assert!(n.resets_at_ms.unwrap() > 32_000_000_000_000);
}

#[test]
fn network_drop_keeps_partial_text_then_the_retry_completes() {
    let c = MockModelClient::fast("/demo");
    let r = req("network-drop");
    let (evs, res) = run(&c, &r);
    let e = res.unwrap_err();
    assert_eq!((e.kind.as_str(), e.retryable), ("network", true));
    assert!(text(&evs).contains("الاتصال هيقطع"));
    let (evs2, res2) = run(&c, &r);
    assert!(matches!(res2, Ok(StopReason::EndTurn)));
    assert!(text(&evs2).contains("complete"));
    // a different turn drops again
    let mut r2 = req("network-drop");
    std::sync::Arc::make_mut(&mut r2.messages).push(Message::user("again", None));
    assert!(run(&c, &r2).1.is_err());
}

#[test]
fn pack_json_is_serialisable_and_ordered_for_the_emulator() {
    let v: Value = serde_json::from_str(&scenario_pack().to_string()).unwrap();
    assert_eq!(v["provider"], "mock");
    assert!(v["scenarios"].as_array().unwrap().len() >= 10);
}
