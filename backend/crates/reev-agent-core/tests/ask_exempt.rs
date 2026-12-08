//! Reference owner rule: an alwaysAsk tool whose resolved input proves it safe skips the prompt (any mode, receipt registered
//! by the engine); a non-exempt call, a critical rule or a deny is untouched.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct T(Arc<Mutex<Vec<String>>>);
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Amend".into(), description: "a".into(), input_schema: json!({"type": "object"}) }]
    }
    fn always_ask(&self, t: &str) -> bool { t == "Amend" }
    fn critical_ask(&self, c: &ToolCall) -> Option<String> { if c.input["danger"] == true { Some("danger".into()) } else { None } }
    fn ask_exempt(&self, c: &ToolCall, _: &ToolContext) -> bool { c.input["owned"] == true }
    fn allow_for_session(&self, _s: &str, t: &str, _g: Option<&str>) { self.0.lock().unwrap().push(t.into()); }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Ask { title: "Amend?".into(), detail: "d".into(), edit: false, dangerous: false } }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}
fn tc(id: &str, input: Value) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: "Amend".into(), input }) }

#[test]
fn owner_rule_skips_only_the_tool_flag() {
    for mode in ["build", "yolo"] {
        let rec = Arc::new(Mutex::new(Vec::new()));
        let steps = vec![vec![tc("1", json!({"owned": true}))], vec![tc("2", json!({"owned": false}))], vec![tc("3", json!({"owned": true, "danger": true}))], vec![ModelEvent::Text("ok".into())]];
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(T(rec.clone()))));
        let asked: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let (e2, a2) = (e.clone(), asked.clone());
        e.set_request_handler(Arc::new(move |id, _m, p: Value| {
            a2.lock().unwrap().push(p["toolCallId"].as_str().unwrap().to_string());
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/setMode", json!({"sessionId": id, "mode": mode})).unwrap();
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        assert_eq!(*asked.lock().unwrap(), ["2", "3"], "{mode}: owned call 1 runs unprompted; non-owned and critical still ask");
        assert_eq!(rec.lock().unwrap().len(), 3, "{mode}: a receipt for every executed call (1 by the engine, 2 and 3 by approval)");
    }
}
