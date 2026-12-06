use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

struct Panics;
impl ModelClient for Panics {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        panic!("model blew up");
    }
}
struct Ok1;
impl ModelClient for Ok1 {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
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
/// `entered` counts calls that have reached the model, so a test waits for the call to be in flight instead of
/// racing the turn's own pre-step queue drain.
struct Gated {
    gate: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>,
    entered: std::sync::atomic::AtomicUsize,
}
impl Gated {
    fn new(gate: Arc<(std::sync::Mutex<bool>, std::sync::Condvar)>) -> Self {
        Self { gate, entered: std::sync::atomic::AtomicUsize::new(0) }
    }
}
/// Waits until the model has been entered `n` times; panics rather than letting a test race the drain.
fn wait_entered(g: &Gated, n: usize) {
    for _ in 0..500 {
        if g.entered.load(std::sync::atomic::Ordering::SeqCst) >= n {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the model call never started");
}
impl ModelClient for Gated {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.entered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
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
    let g = Arc::new(Gated::new(gate.clone()));
    let e = eng(g.clone());
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    wait_entered(&g, 1);
    let r = e.handle("session/send", json!({"sessionId": id, "text": "hint", "requestedDelivery": "guide"})).unwrap();
    assert_eq!(r["queued"], true, "{r}");
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    assert_eq!(q["items"][0]["delivery"], json!({"requested": "guide", "admitted": "guide"}), "{q}");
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

// Reference rule: a guide that carries attachments is never a guide - it is admitted as a plain queued follow-up.
#[test]
fn a_guide_with_an_attachment_is_admitted_as_queue() {
    let gate = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let g = Arc::new(Gated::new(gate.clone()));
    let e = eng(g.clone());
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    wait_entered(&g, 1);
    e.handle("session/send", json!({"sessionId": id, "text": "look",
        "requestedDelivery": "guide",
        "attachments": [{"ref": "/x/a.txt", "fileName": "a.txt", "mime": "text/plain", "bytes": 1}]})).unwrap();
    let q = e.handle("session/queue", json!({"sessionId": id})).unwrap();
    assert_eq!(q["items"][0]["delivery"], json!({"requested": "guide", "admitted": "queue"}), "a guide with an attachment must not stay a guide: {q}");
    {
        let (l, cv) = &*gate;
        *l.lock().unwrap() = true;
        cv.notify_all();
    }
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
}

// A guide steers into the running turn even when the session's follow-up mode is "queue": it is delivered before
// the next model step of the SAME turn instead of waiting for the turn to end.
#[test]
fn a_guide_steers_before_the_next_model_step_with_followup_mode_queue() {
    use reev_agent_core::{ModelEvent, ToolCall};
    let mut sm = ScriptedModel::new(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "probe".into(), input: json!({}) })],
        vec![ModelEvent::Text("done".into())],
    ]);
    sm.delay_ms = 150;
    let m = Arc::new(sm);
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.mailbox = None;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setFollowupMode", json!({"sessionId": id, "mode": "queue"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "first"})).unwrap();
    let mut running = false;
    for _ in 0..200 {
        running = e.handle("session/queue", json!({"sessionId": id})).unwrap()["running"] == true;
        if running { break; }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(running, "the first turn never started");
    e.handle("session/send", json!({"sessionId": id, "text": "hint", "requestedDelivery": "guide"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let reqs = m.requests.lock().unwrap().clone();
    assert!(reqs.len() >= 2, "the turn must take a second model step: {}", reqs.len());
    let second: Vec<String> = reqs[1].messages.iter().filter(|x| x.role == Role::User).map(|x| x.text()).collect();
    assert!(second.iter().any(|t| t.contains("hint")), "the guide must be delivered before the next model step: {second:?}");
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap().to_string();
    assert_eq!(ev.matches("turn.started").count(), 1, "a steered guide must not start a second turn: {ev}");
}

// Item 5: the subagent projection names every child, ended ones included, so a client never has to hide a
// nameless row; a stored child with no live session reports completed, not idle.
#[test]
fn subagents_carry_a_title_for_every_child_including_ended_ones() {
    let e = eng(Arc::new(Ok1));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    // a child with its own title keeps it
    let named_id = e.create_session_ex("/w", None, None, None, None, None, Some("Reviewer".to_string()), None, Some(id.clone())).unwrap();
    let named_id = named_id["sessionId"].as_str().unwrap_or(&named_id.to_string()).to_string();
    // a child with no title at all still carries one
    e.create_session_ex("/w", None, None, None, None, None, None, None, Some(id.clone())).unwrap();
    // closing a child ends it: it drops out of the live set but stays in the projection
    e.handle("session/close", json!({"sessionId": named_id})).unwrap();
    let r = e.handle("session/subagents", json!({"sessionId": id})).unwrap();
    let subs = r["subagents"].as_array().unwrap();
    assert_eq!(subs.len(), 2, "{r}");
    assert!(subs.iter().all(|s| !s["title"].as_str().unwrap_or("").is_empty()), "every child must carry a title: {r}");
    assert!(subs.iter().all(|s| s["titleSource"].as_str().is_some()), "{r}");
    let named: Vec<&str> = subs.iter().map(|s| s["title"].as_str().unwrap()).collect();
    assert!(named.contains(&"Reviewer"), "{r}");
    assert!(named.contains(&"Subagent"), "{r}");
    // the ended child reports completed; the live one keeps its real status
    let ended = subs.iter().find(|s| s["title"] == json!("Reviewer")).unwrap();
    assert_eq!(ended["status"], json!("completed"), "an ended child must not report idle: {r}");
    let live = subs.iter().find(|s| s["title"] == json!("Subagent")).unwrap();
    assert_eq!(live["status"], json!("idle"), "{r}");
}

// Device report: send A, stop it, send a new task B, and the engine ran the OLD queued input first. A follow-up
// typed while A ran sat in the queue through the stop and ran ahead of B.
#[test]
fn send_a_stop_send_b_runs_only_b() {
    let m = Arc::new({
        let mut m = ScriptedModel::new(vec![vec![ModelEvent::Text("reply-a".into())], vec![ModelEvent::Text("reply-b".into())]]);
        m.delay_ms = 400;
        m
    });
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "task-a", "commandId": "cmd-a"})).unwrap();
    std::thread::sleep(Duration::from_millis(60));
    let q = e.handle("session/send", json!({"sessionId": id, "text": "late-follow-up", "commandId": "cmd-a2"})).unwrap();
    assert_eq!(q["queued"], true);
    e.handle("session/stop", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "a stopped turn must leave the session idle, not chain the queue");
    assert_eq!(e.handle("session/queue", json!({"sessionId": id})).unwrap()["items"], json!([]));
    e.handle("session/send", json!({"sessionId": id, "text": "task-b", "commandId": "cmd-b"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(msgs.contains("task-b"), "{msgs}");
    assert!(!msgs.contains("late-follow-up"), "the stopped task's queued follow-up must not run: {msgs}");
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2, "one request for A (stopped), one for B");
    assert!(reqs[1].messages.iter().all(|x| !x.text().contains("late-follow-up")));
}
