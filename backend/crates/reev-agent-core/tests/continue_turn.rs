//! The "continue response" affordance, engine half.
//!
//! A turn the provider cut off at the output limit ends with a banner. That banner now carries an action
//! descriptor (`params.action`) naming the engine method that continues the answer, and the method runs a
//! turn from the history exactly as it stands: the partial assistant message stays, no user row is added,
//! and nothing is rewound. The four tests below pin the four things that make it safe to offer:
//! only a cut-off turn offers it, a continue that produces nothing changes nothing, a continue keeps the
//! text the user already read, and a continue that is cut off again offers the button without continuing
//! itself.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Step = (Vec<ModelEvent>, Result<StopReason, ModelError>);

/// Replays `(events, result)` steps in order and keeps every request it was handed, so a test can read
/// what the model was actually asked to continue from.
struct Scripted {
    steps: Mutex<VecDeque<Step>>,
    reqs: Mutex<Vec<ModelRequest>>,
}

impl Scripted {
    fn new(steps: Vec<Step>) -> Self {
        Self { steps: Mutex::new(steps.into()), reqs: Mutex::default() }
    }
    fn calls(&self) -> usize {
        self.reqs.lock().unwrap().len()
    }
    fn request(&self, i: usize) -> ModelRequest {
        self.reqs.lock().unwrap()[i].clone()
    }
}

impl ModelClient for Scripted {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.reqs.lock().unwrap().push(r.clone());
        let (events, result) = self.steps.lock().unwrap().pop_front().expect("script exhausted");
        for ev in events {
            e(ev);
        }
        result
    }
    /// What the model would accept, as the real client resolves it from the catalog.
    fn output_limit(&self, _m: Option<&str>, _s: Option<&Value>) -> Option<u64> {
        Some(4096)
    }
}

fn text(t: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::Text(t.into())]
}

/// A session on a scripted model. The temp dir is returned so the test can read the persisted log.
fn session(steps: Vec<Step>) -> (tempfile::TempDir, Engine, Arc<Scripted>, String) {
    let d = tempfile::tempdir().unwrap();
    let model = Arc::new(Scripted::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), model.clone(), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (d, e, model, id)
}

fn events(e: &Engine, id: &str) -> Vec<Value> {
    let v = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    v["events"].as_array().unwrap().clone()
}

fn notices(e: &Engine, id: &str) -> Vec<Value> {
    events(e, id).into_iter().filter(|x| x["payload"]["kind"] == "turn_notice").collect()
}

fn messages(e: &Engine, id: &str) -> Vec<Value> {
    let v = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    match v.get("messages").and_then(Value::as_array) {
        Some(a) => a.clone(),
        None => v.as_array().cloned().unwrap_or_default(),
    }
}

fn assistant_texts(e: &Engine, id: &str) -> Vec<String> {
    messages(e, id)
        .iter()
        .filter(|m| m["role"] == json!("assistant"))
        .map(|m| {
            m["parts"].as_array().map(|ps| ps.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("")).unwrap_or_default()
        })
        .collect()
}

/// The persisted message log, as bytes: "unchanged" has to mean unchanged, not "renders the same".
fn log_bytes(d: &tempfile::TempDir, id: &str) -> Vec<u8> {
    std::fs::read(d.path().join(id).join("messages.jsonl")).unwrap_or_default()
}

/// A cut-off turn's banner offers the action, and it names a method the engine really answers to.
#[test]
fn a_cut_off_turn_offers_continue_and_a_clean_turn_offers_nothing() {
    let (_d, e, _m, id) = session(vec![(text("partial"), Ok(StopReason::MaxTokens))]);
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    let n = notices(&e, &id);
    assert_eq!(n.len(), 1, "{n:?}");
    let banner = &n[0]["payload"]["detail"]["banner"];
    assert_eq!(banner["code"], json!("max_tokens"), "{banner}");
    let action = &banner["params"]["action"];
    assert_eq!(action["id"], json!("continue"), "{banner}");
    assert_eq!(action["method"], json!("session/continue"), "{banner}");
    assert_eq!(action["label"]["en"], json!("Continue"), "{banner}");
    assert_eq!(action["label"]["ar"], json!("كمّل الرد"), "{banner}");
    // the number that explains the cut-off is still there next to the way out of it
    assert_eq!(banner["params"]["limit"], json!(4096), "{banner}");

    // a turn that simply ended has no banner, so it has no button anywhere either
    let (_d2, e2, _m2, id2) = session(vec![(text("all done"), Ok(StopReason::EndTurn))]);
    e2.handle("session/send", json!({"sessionId": id2, "text": "hi"})).unwrap();
    assert!(e2.wait_idle(&id2, Duration::from_secs(10)));
    assert!(notices(&e2, &id2).is_empty(), "a clean turn must not raise a banner");
    let with_action: Vec<Value> = events(&e2, &id2)
        .into_iter()
        .filter(|x| x["payload"]["detail"]["banner"]["params"]["action"].is_object())
        .collect();
    assert!(with_action.is_empty(), "a clean turn must carry no continue action: {with_action:?}");
}

/// The continue the banner offers is not a resend: the model is handed the partial answer and asked to go on.
#[test]
fn a_continued_turn_keeps_the_earlier_text() {
    let (_d, e, m, id) = session(vec![
        (text("The answer was cut"), Ok(StopReason::MaxTokens)),
        (text(" and here is the rest"), Ok(StopReason::EndTurn)),
    ]);
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let before = messages(&e, &id);

    let r = e.handle("session/continue", json!({"sessionId": id})).unwrap();
    assert_eq!(r["continued"], json!(true), "{r}");
    assert!(r["turnId"].as_str().map_or(false, |t| !t.is_empty()), "{r}");
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    // the second request went out with the partial answer as the last thing the model said
    assert_eq!(m.calls(), 2);
    let second = m.request(1);
    let last = second.messages.last().expect("a continued request has history");
    assert_eq!(last.role, Role::Assistant, "the model continues from its own partial answer");
    assert_eq!(last.text(), "The answer was cut");
    assert_eq!(second.messages.len(), before.len(), "a continue adds no user row: {:?}", second.messages.iter().map(|x| (x.role, x.text())).collect::<Vec<_>>());

    // and the conversation the user sees holds both halves, in order, with nothing rewritten
    let after = messages(&e, &id);
    assert_eq!(after.len(), before.len() + 1, "exactly one new message: {after:?}");
    assert_eq!(assistant_texts(&e, &id), vec!["The answer was cut".to_string(), " and here is the rest".to_string()]);
}

/// A continue whose request fails before producing anything is a turn that produced nothing: the partial
/// answer the user already saw is still exactly where it was, byte for byte.
#[test]
fn a_failed_continue_leaves_the_partial_answer_byte_identical() {
    let (d, e, m, id) = session(vec![
        (text("the part the user already read"), Ok(StopReason::MaxTokens)),
        (vec![], Err(ModelError { kind: "network".into(), message: "connection reset".into(), retryable: false })),
    ]);
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let before_bytes = log_bytes(&d, &id);
    let before_msgs = messages(&e, &id);
    assert!(!before_bytes.is_empty(), "the partial answer is on disk before the continue");

    let r = e.handle("session/continue", json!({"sessionId": id})).unwrap();
    assert_eq!(r["continued"], json!(true), "{r}");
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(m.calls(), 2, "the continue did ask the model");

    assert_eq!(log_bytes(&d, &id), before_bytes, "a failed continue must not touch the history");
    assert_eq!(messages(&e, &id), before_msgs, "the partial answer is still the whole conversation");
    assert_eq!(assistant_texts(&e, &id), vec!["the part the user already read".to_string()]);
}

/// A continued turn that is cut off again shows the button again, and nothing continues it on its own.
#[test]
fn a_cut_off_continue_offers_the_button_again_but_does_not_continue_itself() {
    let (_d, e, m, id) = session(vec![
        (text("first half"), Ok(StopReason::MaxTokens)),
        (text("second half"), Ok(StopReason::MaxTokens)),
    ]);
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    e.handle("session/continue", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    // a third model call would have exhausted the script and failed the turn: two is the proof that the
    // second cut-off did not trigger anything
    assert_eq!(m.calls(), 2, "nothing may continue a turn the user did not ask to continue");
    let n = notices(&e, &id);
    assert_eq!(n.len(), 2, "each cut-off says so, including the continued one: {n:?}");
    for x in &n {
        assert_eq!(x["payload"]["detail"]["banner"]["params"]["action"]["id"], json!("continue"), "{x}");
    }
    // the projection gained no second user row: the continue turn has no user input of its own
    let w = events(&e, &id);
    let started = w.iter().filter(|x| x["type"] == "turn.started").count();
    assert_eq!(started, 1, "a continue adds no user row to the projection: {w:?}");
    // and both answers still reached the app as content, the continued one included
    let contents = w.iter().filter(|x| x["payload"].get("stopReason").is_some()).count();
    assert_eq!(contents, 2, "the continued answer must render too: {w:?}");
}

/// A continue with nothing to continue is refused rather than silently resending the question.
#[test]
fn a_continue_with_no_answer_to_continue_is_refused() {
    let (_d, e, m, id) = session(vec![(text("unused"), Ok(StopReason::EndTurn))]);
    let err = e.handle("session/continue", json!({"sessionId": id})).unwrap_err();
    assert_eq!(err.code, RpcError::INVALID_PARAMS, "{}", err.message);
    assert_eq!(m.calls(), 0, "a refused continue must not spend a model call");
}
