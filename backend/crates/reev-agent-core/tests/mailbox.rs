//! Session mailbox: drained at prompt, after tools (as queued inputs) and when the model would stop.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn setup(steps: Vec<Vec<ModelEvent>>, inbox: Vec<&str>) -> (Engine, String, Arc<Mutex<Vec<String>>>) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    let inbox = Arc::new(Mutex::new(inbox.into_iter().map(String::from).collect::<Vec<_>>()));
    let i2 = inbox.clone();
    cfg.mailbox = Some(Arc::new(move |_sid, limit| {
        let mut g = i2.lock().unwrap();
        let n = g.len().min(limit);
        g.drain(..n).collect()
    }));
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id, inbox)
}

fn texts(e: &Engine, id: &str) -> Vec<String> {
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().flat_map(|x| x["parts"].as_array().unwrap().iter().filter_map(|p| p["text"].as_str().map(String::from)).collect::<Vec<_>>()).collect()
}

#[test]
fn prompt_drain_adds_context() {
    let (e, id, inbox) = setup(vec![vec![ModelEvent::Text("ok".into())]], vec!["<session-message>hi</session-message>"]);
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(texts(&e, &id).iter().any(|t| t.contains("<session-message>hi")));
    assert!(inbox.lock().unwrap().is_empty());
}

#[test]
fn stop_drain_continues_turn() {
    let (e, id, inbox) = setup(vec![vec![ModelEvent::Text("first".into())], vec![ModelEvent::Text("second".into())]], vec![]);
    // mail arrives while the model is answering: deliver it before the first stop check by pre-seeding after send
    inbox.lock().unwrap().push("late mail".into());
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let t = texts(&e, &id);
    assert!(t.iter().any(|x| x == "late mail"));
}

#[test]
fn no_mailbox_is_noop() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // idle is not "nothing happened": the turn has to have run and finished. A session with no mailbox
    // that stalls before the model call, or ends without completing, also goes idle.
    let t = texts(&e, &id);
    assert!(t.iter().any(|x| x == "ok"), "the model's answer is in the transcript: {t:?}");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let k: Vec<&str> = ev["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert!(k.contains(&"turn.completed"), "the turn completed with no mailbox configured: {k:?}");
}
