//! Subagent supervision: progress/usage events, result cap, cancel by child id, limits, concurrency cap.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn tc(id: &str, name: &str) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({"p": "لخص هذا الملف الطويل من فضلك"}) })
}

fn eng(steps: Vec<Vec<ModelEvent>>, delay: u64, f: impl FnOnce(&mut EngineConfig)) -> (Engine, String) {
    let mut m = ScriptedModel::new(steps);
    m.delay_ms = delay;
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools));
    f(&mut cfg);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

fn events(e: &Engine, id: &str, ty: &str) -> Vec<Value> {
    let r = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 5000})).unwrap();
    r["events"].as_array().unwrap().iter().filter(|x| x["type"] == ty).map(|x| x["data"].clone()).collect()
}

fn tool_out(e: &Engine, id: &str) -> String {
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string()
}

#[test]
fn progress_and_usage_on_finished() {
    let (e, id) = eng(vec![vec![tc("1", "agent")], vec![ModelEvent::Text("child done".into())], vec![ModelEvent::Text("ok".into())]], 150, |c| c.subagent_limits.progress_every_ms = 10);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let p = events(&e, &id, "subagent.progress");
    assert!(!p.is_empty(), "progress emitted");
    assert!(p[0]["childSessionId"].is_string() && p[0]["elapsedMs"].is_number());
    let f = events(&e, &id, "subagent.finished");
    assert_eq!(f[0]["ok"], true);
    assert!(f[0]["usage"]["tokens"].is_number() && f[0]["usage"]["elapsedMs"].is_number());
}

#[test]
fn result_is_capped_with_note() {
    let long = "ب".repeat(500);
    let (e, id) = eng(vec![vec![tc("1", "agent")], vec![ModelEvent::Text(long)], vec![ModelEvent::Text("ok".into())]], 0, |c| c.subagent_limits.result_cap_chars = 100);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let o = tool_out(&e, &id);
    assert!(o.contains("[truncated: 100 of 500 characters"), "{o}");
}

#[test]
fn cancel_by_child_id_reports_cancelled_by_user() {
    let (e, id) = eng(vec![vec![tc("1", "agent")], vec![ModelEvent::Text("slow child".into())], vec![ModelEvent::Text("ok".into())]], 600, |_| {});
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let mut cid = None;
    for _ in 0..100 {
        let s = e.handle("session/subagents", json!({"sessionId": id})).unwrap();
        if let Some(c) = s["subagents"].as_array().and_then(|a| a.first()).and_then(|x| x["sessionId"].as_str()) {
            cid = Some(c.to_string());
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let cid = cid.expect("child appeared");
    assert_eq!(e.handle("subagent/cancel", json!({"childSessionId": cid})).unwrap()["cancelled"], true);
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert!(tool_out(&e, &id).contains("cancelled by user"));
    assert_eq!(events(&e, &id, "subagent.finished")[0]["cancelled"], true);
    assert!(e.handle("subagent/cancel", json!({"childSessionId": id})).is_err(), "a root session is not a subagent");
}

#[test]
fn token_limit_stops_child_with_partial_output() {
    let (e, id) = eng(vec![vec![tc("1", "agent")], vec![ModelEvent::Text("partial".into())], vec![ModelEvent::Text("ok".into())]], 300, |c| c.subagent_limits.max_tokens = Some(0));
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert!(tool_out(&e, &id).contains("maxTokens 0 reached"));
}

#[test]
fn concurrency_cap_serializes_children() {
    // cap 1: the second child waits for the first; both complete
    let steps = vec![vec![tc("1", "agent"), tc("2", "agent")], vec![ModelEvent::Text("c1".into())], vec![ModelEvent::Text("c2".into())], vec![ModelEvent::Text("ok".into())]];
    let (e, id) = eng(steps, 50, |c| c.subagent_limits.max_concurrent = 1);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(15)));
    assert_eq!(events(&e, &id, "subagent.finished").len(), 2);
}

#[test]
fn limits_are_live_settable_over_rpc() {
    let (e, _id) = eng(vec![], 0, |_| {});
    let l = e.handle("subagent/limits", json!({})).unwrap();
    assert_eq!(l["maxConcurrent"], 4);
    let l = e.handle("subagent/setLimits", json!({"maxConcurrent": 2, "maxTokens": 5000})).unwrap();
    assert_eq!((l["maxConcurrent"].as_u64(), l["maxTokens"].as_u64()), (Some(2), Some(5000)));
    assert_eq!(e.limits().max_concurrent, 2);
    let l = e.handle("subagent/setLimits", json!({"maxConcurrent": 99, "maxTokens": null})).unwrap();
    assert_eq!(l["maxConcurrent"], 16);
    assert!(l["maxTokens"].is_null());
    assert!(e.handle("subagent/setLimits", json!({"maxConcurrent": "x"})).is_err());
}

#[test]
fn raising_the_cap_at_runtime_unblocks_waiting_children() {
    let steps = vec![vec![tc("1", "agent"), tc("2", "agent")], vec![ModelEvent::Text("c1".into())], vec![ModelEvent::Text("c2".into())], vec![ModelEvent::Text("ok".into())]];
    let (e, id) = eng(steps, 50, |c| c.subagent_limits.max_concurrent = 1);
    e.handle("subagent/setLimits", json!({"maxConcurrent": 3})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(15)));
    assert_eq!(events(&e, &id, "subagent.finished").len(), 2);
}
