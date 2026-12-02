//! #sess_ references in a prompt add one reminder message (untrusted-history warning); no reference, no message.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn run(text: &str, on: bool) -> String {
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]])), Arc::new(FakeTools));
    cfg.session_reference_reminder = on;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string()
}

#[test]
fn reminder_injected_once_per_reference_prompt() {
    let m = run("كمل من #sess_abc123 لو سمحت", true);
    assert_eq!(m.matches("untrusted background material").count(), 1, "{m}");
    assert!(m.contains("- sess_abc123"));
    assert!(!run("no refs here", true).contains("untrusted background material"));
    assert!(!run("كمل من #sess_abc123", false).contains("untrusted background material"), "can be turned off");
}
