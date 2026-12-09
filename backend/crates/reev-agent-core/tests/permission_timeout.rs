//! Unanswered permission/elicitation prompts must not pin a turn forever.
//! EngineConfig::new defaults permission_timeout to 120s (matching hostside.rs);
//! on fire the engine denies with reason "no answer" and the turn ends. A respond()
//! arriving after the timeout is a silent no-op: a late "always allow" must never
//! grant retroactively.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct AskTool(Arc<Mutex<u32>>);
impl ToolRuntime for AskTool {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Risky".into(), description: "d".into(), input_schema: json!({"type": "object"}) }]
    }
    fn allow_for_session(&self, _s: &str, _t: &str, _g: Option<&str>) {}
    fn always_ask(&self, _t: &str) -> bool { false }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        if c.name == "Risky" { PermissionNeed::Ask { title: "t".into(), detail: "d".into(), edit: false, dangerous: false } } else { PermissionNeed::Allow }
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        *self.0.lock().unwrap() += 1;
        ToolOutput { content: format!("ran {}", c.name), is_error: false }
    }
}

struct AskInput;
impl ToolRuntime for AskInput {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Ask".into(), description: "d".into(), input_schema: json!({"type": "object"}) }]
    }
    fn allow_for_session(&self, _s: &str, _t: &str, _g: Option<&str>) {}
    fn always_ask(&self, _t: &str) -> bool { false }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn execute(&self, _c: &ToolCall, ctx: &ToolContext, _: &Cancel) -> ToolOutput {
        let b = ctx.input.as_ref().expect("input broker");
        let r = b.0(UserInputRequest { tool_call_id: None, tool_name: None, prompt: "p".into(), questions: None });
        ToolOutput { content: format!("action={} reason={:?}", r.action, r.reason), is_error: false }
    }
}

fn cfg(model: Vec<Vec<ModelEvent>>, tools: Arc<dyn ToolRuntime>, timeout_ms: u64) -> EngineConfig {
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(model)), tools);
    c.permission_timeout = Some(Duration::from_millis(timeout_ms));
    c
}

fn events_of(e: &Engine, id: &str, kind: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == kind).map(|x| x["data"].clone()).collect()
}

#[test]
fn default_config_times_out_unanswered_prompts() {
    let c = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![])), Arc::new(AskInput));
    assert_eq!(c.permission_timeout, Some(Duration::from_secs(120)), "production default: an unanswered prompt denies after 120s (hostside.rs already assumed 120); None pins the turn forever");
}

#[test]
fn unanswered_permission_denies_after_timeout_and_turn_ends() {
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let e = Engine::new(cfg(model, Arc::new(AskTool(ran.clone())), 200));
    // host that never answers
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the turn must end instead of pinning on the unanswered prompt");
    assert_eq!(*ran.lock().unwrap(), 0, "a timed-out prompt denies, the tool never runs");
    let resolved = events_of(&e, &id, "permission.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["decision"], "deny");
    assert_eq!(resolved[0]["reason"], "no answer");
    let texts = events_of(&e, &id, "message.added");
    assert!(!texts.iter().any(|m| m["text"] == "after"), "a denied call ends the turn: the user gets a dead turn they can retry, not a half-run one");
}


/// Wait for the host to hand over a request id, so a test never races the engine. One helper, one name: the
/// registry patch added it and the permission-timeout re-cut deleted its own duplicate.
fn request_id_from(slot: &Arc<Mutex<Option<Value>>>) -> Value {
    for _ in 0..250 {
        if let Some(v) = slot.lock().unwrap().clone() { return v; }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the prompt never reached the host");
}

/// The reference's clocks, shrunk so a test does not take five minutes.
fn fast_registry() -> Arc<reev_agent_core::auto_resolution::AutoResolution> {
    reev_agent_core::auto_resolution::AutoResolution::new(Duration::from_millis(80), Duration::from_millis(200))
}

// This test used to assert the old behaviour: an unanswered question CANCELLED with "no answer" after the
// permission timeout. That is not the reference's rule and it is not what the setting says. Under the switch an
// unanswered question is answered with an empty answer set at its own deadline and the turn continues; with the
// switch off it waits for the person, with no timeout at all. Both are asserted here, so the change cannot be
// mistaken for a test weakened to fit.
#[test]
fn an_unanswered_question_accepts_empty_answers_at_its_own_deadline() {
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Ask".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let mut c = cfg(model, Arc::new(AskInput), 3_600_000);
    c.auto_resolution = fast_registry();
    let e = Engine::new(c);
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the deadline answers the question, so the turn continues");
    let resolved = events_of(&e, &id, "userInput.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["action"], "accept", "the deadline accepts; it does not cancel and it does not pick an option");
    assert_eq!(resolved[0]["cancelled"], false);
    assert_eq!(resolved[0]["value"], json!({"answers": {}}), "an empty answer set, not an invented answer");
    assert_eq!(resolved[0]["reason"], "auto-resolution", "the app can tell this apart from an answer somebody gave");
    let rows = events_of(&e, &id, "tool.result");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0]["output"].as_str().unwrap_or("").starts_with("action=accept"), "the tool saw an accept: {rows:?}");
    let deltas = events_of(&e, &id, "text.delta");
    assert!(deltas.iter().any(|m| m["text"] == "after"), "the turn continued after the auto-resolution: {deltas:?}");
}

#[test]
fn a_question_with_the_switch_off_waits_for_the_person() {
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Ask".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let mut c = cfg(model, Arc::new(AskInput), 50);
    let ar = fast_registry();
    ar.set_enabled(false);
    c.auto_resolution = ar;
    let e = Engine::new(c);
    let slot = Arc::new(Mutex::new(None::<Value>));
    let s2 = slot.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| { *s2.lock().unwrap() = Some(id); }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let rid = request_id_from(&slot);
    std::thread::sleep(Duration::from_millis(400));
    assert!(events_of(&e, &id, "userInput.resolved").is_empty(), "switched off, the question has no deadline and no permission timeout");
    e.respond(&rid, json!({"action": "accept", "content": {"answers": {"q": "a"}}}));
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let resolved = events_of(&e, &id, "userInput.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["action"], "accept");
    assert!(resolved[0].get("reason").is_none(), "a real answer carries no auto-resolution reason: {resolved:?}");
}

#[test]
fn a_permission_wait_never_gets_a_countdown() {
    // The switch governs questions only. A permission prompt with the registry on and fast must still deny on the
    // permission timeout, and must never produce an auto-resolution state.
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let mut c = cfg(model, Arc::new(AskTool(ran.clone())), 200);
    let ar = fast_registry();
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    ar.set_on_update(Arc::new(move |id, st| s2.lock().unwrap().push(format!("{id}:{}", st.phase.as_str()))));
    c.auto_resolution = ar;
    let e = Engine::new(c);
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let resolved = events_of(&e, &id, "permission.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["reason"], "no answer", "a permission still denies on its own timeout");
    assert_eq!(*ran.lock().unwrap(), 0);
    assert!(seen.lock().unwrap().is_empty(), "a permission never carries an auto-resolution state: {:?}", seen.lock().unwrap());
    assert!(events_of(&e, &id, "userInput.resolved").is_empty());
}

#[test]
fn late_answer_after_timeout_is_a_silent_noop() {
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("done".into())],
    ];
    let e = Engine::new(cfg(model, Arc::new(AskTool(ran.clone())), 200));
    let rid_slot = Arc::new(Mutex::new(None::<Value>));
    let r2 = rid_slot.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| { *r2.lock().unwrap() = Some(id); }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(*ran.lock().unwrap(), 0, "timed out before any answer, denied");
    // the tap lands after the request is gone: silent no-op, never a retroactive grant
    let rid = rid_slot.lock().unwrap().clone().expect("request id captured");
    e.respond(&rid, json!({"decision": "allowAlways"}));
    e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(*ran.lock().unwrap(), 0, "the late allowAlways granted nothing: the second call still prompts and still times out");
    let resolved = events_of(&e, &id, "permission.resolved");
    assert_eq!(resolved.len(), 2, "the late answer did not resolve anything; the second prompt timed out on its own");
    assert!(resolved.iter().all(|r| r["decision"] == "deny" && r["reason"] == "no answer"));
}

#[test]
fn a_refused_or_unanswered_prompt_carries_its_own_code() {
    // The sentence is the model's and the app's, and it does not change. The code is what the app
    // matches on, so a reworded sentence cannot silently drop the "no answer" note again.
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let e = Engine::new(cfg(model, Arc::new(AskTool(ran.clone())), 200));
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let rows = events_of(&e, &id, "tool.result");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["output"], "Permission denied: no answer", "the sentence is unchanged: {rows:?}");
    assert_eq!(rows[0]["errorCode"], "permission.timeout", "a timed-out prompt carries its own code: {rows:?}");

    // the user's own refusal is a different code, so the two can never be confused by a string edit
    let ran2 = Arc::new(Mutex::new(0u32));
    let model2 = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let e2 = Engine::new(cfg(model2, Arc::new(AskTool(ran2.clone())), 10_000));
    let slot = Arc::new(Mutex::new(None::<Value>));
    let s2 = slot.clone();
    e2.set_request_handler(Arc::new(move |id, _m, _p: Value| { *s2.lock().unwrap() = Some(id); }));
    let id2 = e2.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e2.handle("session/send", json!({"sessionId": id2, "text": "go"})).unwrap();
    let mut waited = 0;
    while slot.lock().unwrap().is_none() && waited < 250 {
        std::thread::sleep(Duration::from_millis(20));
        waited += 1;
    }
    let rid = slot.lock().unwrap().clone().expect("the prompt reached the host");
    e2.respond(&rid, json!({"decision": "deny"}));
    assert!(e2.wait_idle(&id2, Duration::from_secs(10)));
    let rows2 = events_of(&e2, &id2, "tool.result");
    assert_eq!(rows2.len(), 1, "{rows2:?}");
    assert!(rows2[0]["output"].as_str().unwrap_or("").starts_with("Permission denied: denied by user"),
        "the sentence keeps its wording and may carry the engine's retry policy after it: {rows2:?}");
    assert_eq!(rows2[0]["errorCode"], "permission.denied", "a refusal is not a timeout: {rows2:?}");
}


#[test]
fn a_live_permission_timeout_wins_over_the_configured_one() {
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    // The static value says an hour; the live source says 200 ms. Only the live one is in force, or a person who
    // lowered the setting would still be waiting an hour for a prompt that should have denied in seconds.
    let mut c = cfg(model, Arc::new(AskTool(ran.clone())), 3_600_000);
    c.permission_timeout_fn = Some(Arc::new(|| Some(Duration::from_millis(200))));
    let e = Engine::new(c);
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the live value is the one in force: the configured hour would never return");
    assert_eq!(*ran.lock().unwrap(), 0, "a timed-out prompt denies, the tool never runs");
    let resolved = events_of(&e, &id, "permission.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["reason"], "no answer");
}

#[test]
fn a_live_permission_timeout_can_outlast_the_configured_one() {
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    // The other direction: configured 50 ms, live an hour. After 400 ms the prompt is still waiting and still
    // answerable, so raising the setting is not silently capped by the value the engine started with.
    let mut c = cfg(model, Arc::new(AskTool(ran.clone())), 50);
    c.permission_timeout_fn = Some(Arc::new(|| Some(Duration::from_secs(3600))));
    let e = Engine::new(c);
    let slot = Arc::new(Mutex::new(None::<Value>));
    let s2 = slot.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| { *s2.lock().unwrap() = Some(id); }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let rid = request_id_from(&slot);
    std::thread::sleep(Duration::from_millis(400));
    assert!(events_of(&e, &id, "permission.resolved").is_empty(), "the configured 50 ms is not in force once a live source is wired");
    e.respond(&rid, json!({"decision": "allow"}));
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(*ran.lock().unwrap(), 1, "the prompt was still live, so the answer ran the tool");
}

#[test]
fn a_change_to_the_live_timeout_reaches_the_next_prompt() {
    // The user's story: change the number in settings while the engine runs, and the next prompt uses it. The
    // value changes between turns, not mid-wait, which is exactly what the engine promises.
    let live = Arc::new(Mutex::new(Duration::from_secs(3600)));
    let l = live.clone();
    let ran = Arc::new(Mutex::new(0u32));
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("one".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "c2".into(), name: "Risky".into(), input: json!({}) })],
        vec![ModelEvent::Text("done".into())],
    ];
    let mut c = cfg(model, Arc::new(AskTool(ran.clone())), 3_600_000);
    c.permission_timeout_fn = Some(Arc::new(move || Some(*l.lock().unwrap())));
    let e = Engine::new(c);
    let slot = Arc::new(Mutex::new(None::<Value>));
    let s2 = slot.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| { *s2.lock().unwrap() = Some(id); }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let rid = request_id_from(&slot);
    e.respond(&rid, json!({"decision": "allow"}));
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the answered prompt ends its turn");
    assert_eq!(*ran.lock().unwrap(), 1);

    // No restart, no new engine: the same one, with a new value.
    *live.lock().unwrap() = Duration::from_millis(150);
    e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the second prompt must use the changed value, not the hour it started with");
    let resolved = events_of(&e, &id, "permission.resolved");
    assert_eq!(resolved.len(), 2, "{resolved:?}");
    assert_eq!(resolved[1]["reason"], "no answer", "the second prompt used the changed value");
    assert_eq!(*ran.lock().unwrap(), 1, "the answered one ran, the timed-out one did not");
}

// The registry's requestId -> sessionId map is what tells a client which session a countdown change
// belongs to, and it must not grow: a question that ends has to leave nothing behind. These three
// drive the real exits - answered, auto-resolved, cancelled - because the cleanup is one unregister
// call after the wait loop (engine.rs:3640) and a refactor that adds a second exit would leave the
// map growing with nothing failing.

fn ask_engine(ar: Arc<reev_agent_core::auto_resolution::AutoResolution>) -> (Engine, Arc<Mutex<Option<Value>>>) {
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Ask".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let mut c = cfg(model, Arc::new(AskInput), 3_600_000);
    c.auto_resolution = ar;
    let e = Engine::new(c);
    let slot = Arc::new(Mutex::new(None::<Value>));
    let s2 = slot.clone();
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| { *s2.lock().unwrap() = Some(id); }));
    (e, slot)
}

fn start_question(e: &Engine, slot: &Arc<Mutex<Option<Value>>>) -> String {
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    let _ = request_id_from(slot);
    id
}

#[test]
fn an_answered_question_leaves_nothing_in_the_registry() {
    let ar = fast_registry();
    ar.set_enabled(false); // the person answers: no deadline racing the test
    let (e, slot) = ask_engine(ar.clone());
    let id = start_question(&e, &slot);
    let rid = request_id_from(&slot);
    assert_eq!(ar.tracked(), 1, "a waiting question is tracked");
    e.respond(&rid, json!({"action": "accept", "content": {"answers": {"q": "a"}}}));
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(ar.tracked(), 0, "an answered question leaves no entry behind");
}

#[test]
fn an_auto_resolved_question_leaves_nothing_in_the_registry() {
    let ar = fast_registry();
    let (e, slot) = ask_engine(ar.clone());
    let id = start_question(&e, &slot);
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let resolved = events_of(&e, &id, "userInput.resolved");
    assert_eq!(resolved.len(), 1, "the deadline answered it");
    assert_eq!(resolved[0]["reason"], "auto-resolution", "this is the auto-resolved exit, not a person");
    assert_eq!(ar.tracked(), 0, "an auto-resolved question leaves no entry behind");
}

#[test]
fn a_cancelled_question_leaves_nothing_in_the_registry() {
    let ar = fast_registry();
    ar.set_enabled(false); // it waits, so the stop is what ends it
    let (e, slot) = ask_engine(ar.clone());
    let id = start_question(&e, &slot);
    assert_eq!(ar.tracked(), 1, "the question is waiting");
    e.handle("session/stop", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(ar.tracked(), 0, "a cancelled question leaves no entry behind");
}
