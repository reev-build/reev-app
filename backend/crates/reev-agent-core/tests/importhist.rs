use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn eng(script: Vec<Vec<ModelEvent>>) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(script)), Arc::new(FakeTools)))
}

#[test]
fn shared_context_is_one_hidden_model_visible_message_with_provenance() {
    let e = eng(vec![]);
    let r = e
        .handle("session/create", json!({"cwd": "/w", "sessionId": "sess_s1", "importedHistory": {"source": "sharedContext", "title": "من المشاركة", "markdown": "سياق مشترك: الخطة", "createdAt": 1000, "provenance": {"shareId": "sh1"}}}))
        .unwrap();
    assert_eq!(r["sessionId"], "sess_s1");
    assert_eq!(r["session"]["title"], "من المشاركة");
    let msgs = e.handle("session/messages", json!({"sessionId": "sess_s1"})).unwrap();
    let all = msgs.as_array().cloned().or_else(|| msgs["messages"].as_array().cloned()).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0]["role"], "user");
    let ev = e.handle("session/events", json!({"sessionId": "sess_s1"})).unwrap();
    let evs = ev.as_array().cloned().or_else(|| ev["events"].as_array().cloned()).unwrap();
    let imp = evs.iter().find(|x| x["type"] == "session.historyImported").expect("import event");
    assert_eq!(imp["data"]["provenance"]["contextId"], "legacy-shared-context-sess_s1");
    assert_eq!(imp["data"]["provenance"]["status"], "pending");
    assert!(evs.iter().all(|x| x["type"] != "message.added"), "hidden from the UI");
}

#[test]
fn model_sees_the_shared_context_on_the_next_turn() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools)));
    e.handle("session/create", json!({"cwd": "/w", "sessionId": "sess_s2", "importedHistory": {"source": "sharedContext", "markdown": "SHARED-CTX-MARK", "provenance": {"shareId": "x", "contextId": "c9", "status": "ready"}}})).unwrap();
    e.handle("session/send", json!({"sessionId": "sess_s2", "text": "hi"})).unwrap();
    assert!(e.wait_idle("sess_s2", std::time::Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap().clone();
    assert!(reqs.iter().any(|r| r.messages.iter().any(|x| x.text().contains("SHARED-CTX-MARK"))));
}

#[test]
fn claude_import_orders_messages_and_bad_input_makes_no_session() {
    let e = eng(vec![]);
    e.handle("session/create", json!({"cwd": "/w", "sessionId": "s3", "importedHistory": {"source": "claudeCode", "messages": [
        {"role": "user", "content": "سؤال", "timestamp": 500}, {"role": "assistant", "content": "جواب", "timestamp": 400}]}})).unwrap();
    let msgs = e.handle("session/messages", json!({"sessionId": "s3"})).unwrap();
    let all = msgs.as_array().cloned().or_else(|| msgs["messages"].as_array().cloned()).unwrap();
    assert_eq!(all.len(), 2);
    assert!(all[0]["ts"].as_u64().unwrap() < all[1]["ts"].as_u64().unwrap());
    assert!(e.handle("session/create", json!({"cwd": "/w", "sessionId": "s4", "importedHistory": {"source": "sharedContext", "markdown": "x"}})).is_err());
    assert!(e.handle("session/create", json!({"cwd": "/w", "sessionId": "s5", "importedHistory": {"source": "claudeCode", "messages": [{"role": "system", "content": "x"}]}})).is_err());
    assert!(e.handle("session/read", json!({"sessionId": "s4"})).is_err());
    assert!(e.handle("session/read", json!({"sessionId": "s5"})).is_err());
    let _: Value = json!(null);
}
