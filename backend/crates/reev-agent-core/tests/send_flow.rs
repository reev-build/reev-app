use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

struct Panics;
impl ModelClient for Panics {
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        panic!("model blew up");
    }
}
struct Ok1;
impl ModelClient for Ok1 {
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        e(ModelEvent::Text("ok".into()));
        Ok(StopReason::EndTurn)
    }
}
fn eng(m: Arc<dyn ModelClient>) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(MemStore::default()), m, Arc::new(FakeTools)))
}

#[test]
fn panic_in_turn_resets_session_and_next_send_works() {
    let e = eng(Arc::new(Panics));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "session must return to idle after a panic");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap().to_string();
    assert!(ev.contains("turn.error") && ev.contains("model blew up"), "{ev}");
    // not stuck: a second send starts a new turn instead of queueing behind a ghost
    let r = e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert_eq!(r["queued"], false);
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
}

#[test]
fn attachments_reach_the_user_message() {
    let e = eng(Arc::new(Ok1));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "see file", "attachments": [{"ref": "/data/files/ab12/notes.pdf", "fileName": "notes.pdf", "mime": "application/pdf", "bytes": 10}]})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let m = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(m.contains("[Attachment (pdf): /data/files/ab12/notes.pdf]") || m.contains("notes.pdf"), "{m}");
    // attachment-only send (empty text) is accepted
    let id2 = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    assert!(e.handle("session/send", json!({"sessionId": id2, "text": " ", "attachments": [{"ref": "/x/a.txt", "fileName": "a.txt", "mime": "text/plain", "bytes": 1}]})).is_ok());
}

// v4 requestedDelivery rides session/send. A value the engine does not know fails loudly instead of being
// ignored; "guide" is accepted here and honored by the queue (delivery slice).
#[test]
fn requested_delivery_is_validated_and_guide_is_accepted() {
    let e = eng(Arc::new(Ok1));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    assert!(e.handle("session/send", json!({"sessionId": id, "text": "hint", "requestedDelivery": "guide"})).is_ok());
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let err = e.handle("session/send", json!({"sessionId": id, "text": "x", "requestedDelivery": "whenever"})).unwrap_err();
    assert!(format!("{err:?}").contains("unknown requestedDelivery"), "{err:?}");
}
