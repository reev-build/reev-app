//! o127: the userInput row must round-trip an edited message's attachments and conversationQuotes.
//! The engine stores them in the send intent (meta.intents); this pins the chain
//! message.added -> wire turn.started -> (bridge) userInput row, keys omitted entirely on a
//! plain send so existing payloads stay byte-identical.
use reev_agent_core::testing::*;
use reev_agent_core::wire::WireConv;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn ev(kind: &str, data: Value) -> Event {
    Event { seq: 1, ts: 5, kind: kind.into(), data }
}

#[test]
fn wire_turn_started_passes_attachments_and_quotes_through() {
    let mut w = WireConv::new("s1");
    w.feed_auto(&ev("turn.started", json!({"turnId": "t1"})), false);
    let atts = json!([{"ref": "art-1", "fileName": "a.png", "mime": "image/png", "bytes": 10}]);
    let quotes = json!([{"kind": "message", "text": "quoted"}]);
    let out = w.feed_auto(
        &ev("message.added", json!({"messageId": "m1", "role": "user", "text": "look", "attachments": atts, "conversationQuotes": quotes})),
        false,
    );
    let ts = out.iter().find(|x| x["type"] == "turn.started").expect("turn.started");
    assert_eq!(ts["payload"]["attachments"], atts);
    assert_eq!(ts["payload"]["conversationQuotes"], quotes);
}

#[test]
fn wire_turn_started_omits_refs_keys_for_a_plain_send() {
    let mut w = WireConv::new("s1");
    w.feed_auto(&ev("turn.started", json!({"turnId": "t1"})), false);
    let out = w.feed_auto(&ev("message.added", json!({"messageId": "m1", "role": "user", "text": "plain"})), false);
    let ts = out.iter().find(|x| x["type"] == "turn.started").expect("turn.started");
    assert!(ts["payload"].get("attachments").is_none());
    assert!(ts["payload"].get("conversationQuotes").is_none());
}

fn mk() -> Engine {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())], vec![ModelEvent::Text("ok".into())]]));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    c.default_model = Some("m".into());
    Engine::new(c)
}
fn events_of(e: &Engine, id: &str, kind: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == kind).map(|x| x["data"].clone()).collect()
}

#[test]
fn send_with_attachments_puts_them_on_message_added() {
    let e = mk();
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let atts = json!([{"ref": "art-1", "fileName": "a.png", "mime": "image/png", "bytes": 10}]);
    e.handle("session/send", json!({"sessionId": id, "text": "look", "attachments": atts})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let added = events_of(&e, &id, "message.added");
    assert_eq!(added[0]["attachments"], atts, "the send intent's refs ride message.added");
}

#[test]
fn plain_send_message_added_has_no_refs_keys() {
    let e = mk();
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "plain"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let added = events_of(&e, &id, "message.added");
    assert!(!added.is_empty());
    assert!(added[0].get("attachments").is_none() && added[0].get("conversationQuotes").is_none());
}
