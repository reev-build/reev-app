use reev_agent_core::holdpolicy::*;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// FakeTools plus an extra tool that appears when `late` is set.
struct Late(Arc<AtomicBool>);
impl ToolRuntime for Late {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        let mut v = FakeTools.specs(_mode);
        if self.0.load(Ordering::SeqCst) {
            v.push(ToolSpec { name: "late".into(), description: "late".into(), input_schema: json!({"type": "object"}) });
        }
        v
    }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed {
        if c.name == "late" { PermissionNeed::Allow } else { FakeTools.permission(c, x) }
    }
    fn is_mutating(&self, c: &ToolCall) -> bool {
        FakeTools.is_mutating(c)
    }
    fn execute(&self, c: &ToolCall, x: &ToolContext, k: &Cancel) -> ToolOutput {
        FakeTools.execute(c, x, k)
    }
}
fn txt(t: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::Text(t.into())]
}
fn call(name: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::ToolCall(ToolCall { id: format!("c-{name}"), name: name.into(), input: json!({}) })]
}
fn mk(policy: Option<HoldPolicy>, steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, Arc<AtomicBool>, String) {
    let late = Arc::new(AtomicBool::new(false));
    let m = Arc::new(ScriptedModel::new(steps));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(Late(late.clone())));
    c.hold_policy = policy;
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, late, id)
}
fn turn(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}
fn names(m: &ScriptedModel, i: usize) -> Vec<String> {
    m.requests.lock().unwrap()[i].tools.iter().map(|t| t.name.clone()).collect()
}
fn events(e: &Engine, id: &str, kind: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == kind).map(|x| x["data"].clone()).collect()
}

#[test]
fn break_even_math_matches_the_sim() {
    assert_eq!(wants_to_apply(1_000), 1);
    // the sim: at 100k tokens applying costs 115k units, one wasted request ~ 13.9k => 9 wants
    assert_eq!(wants_to_apply(100_000), 9);
    assert!(wants_to_apply(150_000) >= wants_to_apply(100_000));
}

#[test]
fn without_a_policy_a_late_tool_is_held_as_before() {
    let (e, m, late, id) = mk(None, vec![txt("a"), txt("b")]);
    turn(&e, &id);
    late.store(true, Ordering::SeqCst);
    turn(&e, &id);
    assert!(!names(&m, 1).contains(&"late".to_string()));
    assert!(events(&e, &id, "tools.held").is_empty());
}

#[test]
fn small_context_applies_at_once() {
    let (e, m, late, id) = mk(Some(HoldPolicy::default()), vec![txt("a"), txt("b")]);
    turn(&e, &id);
    late.store(true, Ordering::SeqCst);
    turn(&e, &id);
    assert!(names(&m, 1).contains(&"late".to_string()));
    let ev = events(&e, &id, "tools.held");
    assert_eq!(ev[0]["state"], "applied");
    assert_eq!(ev[0]["reason"], "smallContext");
    assert_eq!(e.handle("session/holdStats", json!({"sessionId": id})).unwrap()["appliedSmallCtx"], 1);
}

#[test]
fn large_context_holds_surfaces_state_then_applies_when_wanted_enough() {
    let pol = HoldPolicy { apply_below_tokens: 0 };
    // turn 1 normal; turn 2: the model asks for the held tool (wasted), then the retry request carries it
    let (e, m, late, id) = mk(Some(pol), vec![txt("a"), call("late"), txt("ok"), txt("c")]);
    turn(&e, &id);
    late.store(true, Ordering::SeqCst);
    turn(&e, &id);
    let ev = events(&e, &id, "tools.held");
    assert_eq!(ev[0]["state"], "held");
    assert_eq!(ev[0]["tools"][0], "late");
    assert!(ev[0]["appliesWhen"]["wantsToApply"].as_u64().unwrap() >= 1);
    assert!(!names(&m, 1).contains(&"late".to_string()), "held on the first request");
    let st = e.handle("session/holdStats", json!({"sessionId": id})).unwrap();
    assert_eq!(st["wastedRequests"], 1);
    assert_eq!(st["held"], 1);
    // the request after the wasted one carries the tool
    assert!(names(&m, 2).contains(&"late".to_string()));
    assert_eq!(events(&e, &id, "tools.held").last().unwrap()["reason"], "wanted");
    assert_eq!(e.handle("session/holdStats", json!({"sessionId": id})).unwrap()["appliedWanted"], 1);
}
