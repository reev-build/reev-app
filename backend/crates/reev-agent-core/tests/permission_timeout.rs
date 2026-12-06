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
    fn specs(&self) -> Vec<ToolSpec> {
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
    fn specs(&self) -> Vec<ToolSpec> {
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

#[test]
fn unanswered_elicitation_cancels_after_timeout() {
    let model = vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "Ask".into(), input: json!({}) })],
        vec![ModelEvent::Text("after".into())],
    ];
    let e = Engine::new(cfg(model, Arc::new(AskInput), 200));
    e.set_request_handler(Arc::new(|_id, _m, _p: Value| {}));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "the turn must end instead of pinning on the unanswered elicitation");
    let resolved = events_of(&e, &id, "userInput.resolved");
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0]["action"], "cancel");
    assert_eq!(resolved[0]["cancelled"], true);
    assert_eq!(resolved[0]["reason"], "no answer");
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
