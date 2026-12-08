//! Default critical list: an input-aware critical call prompts in every mode, ordinary calls of the same tool do not.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct T;
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Bash".into(), description: "b".into(), input_schema: json!({"type": "object"}) }]
    }
    fn critical_ask(&self, c: &ToolCall) -> Option<String> {
        c.input["command"].as_str().filter(|s| s.contains("rm -rf")).map(|_| "deletes files".to_string())
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.input["command"]), is_error: false } }
}
fn tc(id: &str, cmd: &str) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: "Bash".into(), input: json!({"command": cmd}) }) }

#[test]
fn critical_call_asks_in_yolo_and_denial_blocks_it() {
    for mode in ["yolo", "twop", "auto"] {
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "ls /w/ملفات"), tc("2", "rm -rf /w/build")], vec![ModelEvent::Text("ok".into())]])), Arc::new(T)));
        let details = Arc::new(Mutex::new(Vec::<String>::new()));
        let (e2, d2) = (e.clone(), details.clone());
        e.set_request_handler(Arc::new(move |id, _m, p: Value| {
            d2.lock().unwrap().push(p.to_string());
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "deny"})));
        }));
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/setMode", json!({"sessionId": id, "mode": mode})).unwrap();
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        let d = details.lock().unwrap();
        assert_eq!(d.len(), 1, "{mode}: only the rm -rf call is asked");
        assert!(d[0].contains("deletes files"), "{mode}: the reason is shown: {}", d[0]);
        let m = e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string();
        assert!(m.contains("ran \\\"ls /w/ملفات\\\""), "{mode}: ordinary call ran");
        assert!(!m.contains("ran \\\"rm -rf"), "{mode}: denied call did not run");
    }
}
