//! alwaysAsk tools prompt in every mode (yolo/twop included) and ignore "always allow" memory.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct T(Arc<Mutex<Vec<String>>>);
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["CronCreate", "Plain"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn allow_for_session(&self, _s: &str, t: &str, _g: Option<&str>) { self.0.lock().unwrap().push(t.into()); }
    fn always_ask(&self, t: &str) -> bool { t == "CronCreate" }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        if c.name == "CronCreate" { PermissionNeed::Ask { title: "Create cron".into(), detail: "d".into(), edit: false, dangerous: false } } else { PermissionNeed::Allow }
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}
fn tc(id: &str, name: &str) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) }) }

#[test]
fn always_ask_prompts_in_yolo_twop_and_ignores_allow_always() {
    for mode in ["yolo", "twop", "auto"] {
        let rec = Arc::new(Mutex::new(Vec::new()));
        let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "CronCreate")], vec![tc("2", "CronCreate"), tc("3", "Plain")], vec![ModelEvent::Text("ok".into())]])), Arc::new(T(rec.clone()))));
        let asked = Arc::new(Mutex::new(0u32));
        let (e2, a2) = (e.clone(), asked.clone());
        e.set_request_handler(Arc::new(move |id, _m, _p: Value| {
            *a2.lock().unwrap() += 1;
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allowAlways"})));
        }));
        let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/setMode", json!({"sessionId": id, "mode": mode})).unwrap();
        e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
        assert_eq!(*rec.lock().unwrap(), ["CronCreate", "CronCreate"], "{mode}: receipt registered per approval, never for Plain");
        assert_eq!(*asked.lock().unwrap(), 2, "{mode}: asked on both calls, allowAlways not remembered; Plain never asked");
    }
}
