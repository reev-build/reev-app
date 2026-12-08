//! Tool-owned approval preview: display reaches the host + wire event, no-always-allow drops the session option,
//! proceed skips the ask only where approval is not mandatory.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct T;
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["Edit1", "Quiet", "Cron"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn always_ask(&self, t: &str) -> bool { t == "Cron" }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Ask { title: "ask".into(), detail: "d".into(), edit: false, dangerous: false } }
    fn approval_preview(&self, c: &ToolCall) -> Option<ApprovalPreview> {
        match c.name.as_str() {
            "Edit1" => Some(ApprovalPreview { proceed: false, display: Some(json!({"kind": "file_diff", "path": "مجلد/ملف.md"})), no_always_allow: true }),
            _ => Some(ApprovalPreview { proceed: true, display: None, no_always_allow: false }),
        }
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}
fn tc(id: &str, name: &str) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) }) }

#[test]
fn preview_enriches_narrows_and_never_beats_mandatory_asks() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "Edit1")], vec![tc("2", "Quiet")], vec![tc("3", "Cron")], vec![ModelEvent::Text("ok".into())]])), Arc::new(T)));
    let seen: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
    let (e2, s2) = (e.clone(), seen.clone());
    e.set_request_handler(Arc::new(move |id, _m, p: Value| {
        s2.lock().unwrap().push(p);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let s = seen.lock().unwrap();
    let names: Vec<&str> = s.iter().map(|p| p["toolName"].as_str().unwrap()).collect();
    assert_eq!(names, ["Edit1", "Cron"], "Quiet proceeds without a prompt; alwaysAsk Cron still asks");
    assert_eq!(s[0]["display"]["path"], "مجلد/ملف.md");
    let kinds: Vec<&str> = s[0]["options"].as_array().unwrap().iter().map(|o| o["optionId"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["allow_once", "deny"]);
    assert_eq!(s[1]["options"].as_array().unwrap().len(), 3);
    let w = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let pr: Vec<&Value> = w["events"].as_array().unwrap().iter().filter(|x| x["type"] == "permission.requested").collect();
    assert_eq!(pr[0]["payload"]["display"]["kind"], "file_diff");
    assert_eq!(pr[0]["payload"]["optionsPolicy"], "no-always-allow");
    assert_eq!(pr[0]["payload"]["options"].as_array().unwrap().len(), 2);
    assert!(pr[1]["payload"].get("display").is_none());
}

struct Ctxful;
impl ToolRuntime for Ctxful {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![ToolSpec { name: "Wf".into(), description: "w".into(), input_schema: json!({"type": "object"}) }] }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Ask { title: "ask".into(), detail: "d".into(), edit: false, dangerous: false } }
    fn approval_preview_ctx(&self, _c: &ToolCall, ctx: &ToolContext) -> Option<ApprovalPreview> {
        Some(ApprovalPreview { proceed: false, display: Some(json!({"cwd": ctx.cwd})), no_always_allow: false })
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}

#[test]
fn the_engine_hands_the_live_cwd_to_the_preview_hook() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "Wf")], vec![ModelEvent::Text("ok".into())]])), Arc::new(Ctxful)));
    let seen: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
    let (e2, s2) = (e.clone(), seen.clone());
    e.set_request_handler(Arc::new(move |id, _m, p: Value| {
        s2.lock().unwrap().push(p);
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
    }));
    let id = e.handle("session/create", json!({"cwd": "/work/space"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(seen.lock().unwrap()[0]["display"]["cwd"], "/work/space");
}
