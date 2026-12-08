//! Turn-scoped deny semantics and host-shared approvals (device 29d3c22: a deny did not stop
//! curl -> wget -> python -> node fallback retries; every fallback raised a new card).
//! - a deny blocks identical-or-equivalent retries (same host across WebFetch/Browser/Bash)
//!   without a new card for the rest of the turn
//! - a second user deny aborts the turn
//! - one approved host covers later calls to it from other network tools - but never from Bash:
//!   hosts say nothing about the rest of a shell command line, so Bash always asks (P1)
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Rec {
    asked: u32,
    ran: Vec<String>,
}
struct Net(Arc<Mutex<Rec>>);
impl ToolRuntime for Net {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["WebFetch", "Browser", "Bash"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn allow_for_session(&self, _s: &str, _t: &str, _g: Option<&str>) {}
    fn always_ask(&self, _t: &str) -> bool { false }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Ask { title: format!("Allow {}?", c.name), detail: c.input.to_string(), edit: false, dangerous: false }
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        self.0.lock().unwrap().ran.push(c.name.clone());
        ToolOutput { content: format!("ran {}", c.name), is_error: false }
    }
}

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}
fn fetch(id: &str, url: &str) -> ModelEvent { tc(id, "WebFetch", json!({"url": url})) }
fn nav(id: &str, url: &str) -> ModelEvent { tc(id, "Browser", json!({"command": {"method": "navigate", "url": url}})) }
fn bash(id: &str, cmd: &str) -> ModelEvent { tc(id, "Bash", json!({"command": cmd})) }

fn engine(steps: Vec<Vec<ModelEvent>>, decision: &'static str) -> (Engine, Arc<Mutex<Rec>>) {
    let rec = Arc::new(Mutex::new(Rec::default()));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(Net(rec.clone()))));
    let (e2, r2) = (e.clone(), rec.clone());
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| {
        r2.lock().unwrap().asked += 1;
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": decision})));
    }));
    (e, rec)
}

fn run(e: &Engine) -> String {
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    id
}

#[test]
fn deny_blocks_same_host_retries_without_new_cards() {
    let steps = vec![
        vec![bash("1", "curl -s https://api.example.com/x")],
        vec![fetch("2", "https://api.example.com/y")],
        vec![nav("3", "https://api.example.com/z")],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, rec) = engine(steps, "deny");
    run(&e);
    let r = rec.lock().unwrap();
    assert_eq!(r.asked, 1, "only the first call may raise a card; same-host retries are refused silently");
    assert!(r.ran.is_empty(), "nothing executed: {:?}", r.ran);
}

#[test]
fn deny_of_newtab_blocks_browser_retries_this_turn() {
    // Device 3a0d21b: newTab carries no URL, so a host-scoped deny could not cover the follow-up
    // navigate; one more card appeared before the run stopped. A Browser deny now covers the tool.
    let steps = vec![
        vec![tc("1", "Browser", json!({"command": {"method": "newTab"}}))],
        vec![nav("2", "https://example.com/")],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, rec) = engine(steps, "deny");
    run(&e);
    let r = rec.lock().unwrap();
    assert_eq!(r.asked, 1, "the navigate retry after a denied newTab must not raise a second card");
    assert!(r.ran.is_empty());
}

#[test]
fn second_deny_aborts_the_turn() {
    let steps = vec![
        vec![bash("1", "curl -s https://a.example.com/")],
        vec![bash("2", "curl -s https://b.example.com/")],
        vec![bash("3", "curl -s https://c.example.com/")],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, rec) = engine(steps, "deny");
    run(&e);
    let r = rec.lock().unwrap();
    assert_eq!(r.asked, 2, "the 2nd deny aborts the turn; the 3rd call is never asked");
    assert!(r.ran.is_empty());
}

#[test]
fn allow_grants_the_host_across_tools_but_never_to_bash() {
    let steps = vec![
        vec![fetch("1", "https://ok.example.com/page")],
        vec![fetch("2", "https://ok.example.com/api")],
        vec![bash("3", "curl -s https://ok.example.com/a")],
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, rec) = engine(steps, "allow");
    run(&e);
    let r = rec.lock().unwrap();
    assert_eq!(r.asked, 2, "WebFetch asked once; the same-host WebFetch was covered by the net grant; the same-host curl asked - a host grant never covers a Bash command line");
    assert_eq!(r.ran, ["WebFetch", "WebFetch", "Bash"]);
}
