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

/// Blocks inside the model call until released, so a turn is genuinely running when the next input arrives.
struct Gated {
    gate: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
}
impl ModelClient for Gated {
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let (l, cv) = &*self.gate;
        let mut open = l.lock().unwrap();
        while !*open {
            open = cv.wait(open).unwrap();
        }
        e(ModelEvent::Text("ok".into()));
        Ok(StopReason::EndTurn)
    }
}

// A guide queued behind a running turn must serialize with the delivery the client was admitted with, so the
// client can tell it apart from a queued follow-up instead of guessing.
#[test]
fn a_guide_queued_during_a_running_turn_carries_its_admitted_delivery() {
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let e = eng(Arc::new(Gated { gate: gate.clone() }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    let mut running = false;
    for _ in 0..200 {
        running = e.handle("session/queue", json!({"sessionId": id})).unwrap()["running"] == true;
        if running { break; }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(running, "the first turn never started");
    let r = e.handle("session/send", json!({"sessionId": id, "text": "hint", "requestedDelivery": "guide"})).unwrap();
    assert_eq!(r["queued"], true, "{r}");
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    assert_eq!(q["items"][0]["delivery"], json!("guide"), "{q}");
    assert_eq!(q["items"][0]["text"], json!("hint"));
    // a plain follow-up keeps the key absent: nothing was admitted, so nothing is invented
    e.handle("session/send", json!({"sessionId": id, "text": "later"})).unwrap();
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    assert!(q["items"][1].get("delivery").is_none(), "{q}");
    {
        let (l, cv) = &*gate;
        *l.lock().unwrap() = true;
        cv.notify_all();
    }
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
}
