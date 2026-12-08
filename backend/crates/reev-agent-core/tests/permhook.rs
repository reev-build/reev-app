//! PermissionRequest hooks answer before the user is asked; allow never replaces mandatory approval.
#![cfg(unix)]
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Cron;
impl ToolRuntime for Cron {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "CronCreate".into(), description: "c".into(), input_schema: json!({"type": "object"}) }]
    }
    fn always_ask(&self, t: &str) -> bool { t == "CronCreate" }
    fn permission(&self, _: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Ask { title: "Create cron".into(), detail: "d".into(), edit: false, dangerous: false } }
    fn is_mutating(&self, _: &ToolCall) -> bool { false }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}

fn run(tools: Arc<dyn ToolRuntime>, tool: &str, hook_out: &str) -> (String, u32) {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::ToolCall(ToolCall { id: "1".into(), name: tool.into(), input: json!({"path": "a"}) })], vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, tools);
    let cmd = format!("cat >/dev/null; echo '{hook_out}'");
    cfg.hooks = Some(CommandHookRunner::new(vec![json!({"event": "PermissionRequest", "command": cmd})]));
    let e = Engine::new(cfg);
    let asked = Arc::new(Mutex::new(0u32));
    let (e2, a2) = (e.clone(), asked.clone());
    e.set_request_handler(Arc::new(move |id, _m, _p: Value| {
        *a2.lock().unwrap() += 1;
        let e3 = e2.clone();
        std::thread::spawn(move || e3.respond(&id, json!({"decision": "deny"})));
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": if tool == "CronCreate" { "yolo" } else { "build" }})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let out = m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string();
    let n = *asked.lock().unwrap();
    (out, n)
}

#[test]
fn deny_allow_and_modify() {
    let (o, n) = run(Arc::new(FakeTools), "write", r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"deny","message":"nope"}}}"#);
    assert!(o.contains("denied by PermissionRequest hook: nope"), "{o}");
    assert_eq!(n, 0, "the user was not asked");
    let (o, n) = run(Arc::new(FakeTools), "write", r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}"#);
    assert!(o.starts_with("write:") && n == 0, "{o} {n}");
    let (o, n) = run(Arc::new(FakeTools), "write", r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow","updatedInput":{"path":"safe"}}}}"#);
    assert!(o.contains("safe") && !o.contains("\"a\"") && n == 0, "{o} {n}");
    let (o, n) = run(Arc::new(FakeTools), "write", "");
    assert!(o.contains("denied by user") && n == 1, "no opinion: the user is asked: {o} {n}");
}

#[test]
fn exit_code_two_denies_and_allow_never_replaces_always_ask() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::ToolCall(ToolCall { id: "1".into(), name: "write".into(), input: json!({}) })], vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.hooks = Some(CommandHookRunner::new(vec![json!({"event": "PermissionRequest", "command": "cat >/dev/null; echo blocked-by-policy >&2; exit 2"})]));
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/setMode", json!({"sessionId": id, "mode": "build"})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(e.handle("session/messages", json!({"sessionId": id})).unwrap().to_string().contains("blocked-by-policy"));
    // alwaysAsk tool in yolo: the allow hook does not stand in for the user
    let (o, n) = run(Arc::new(Cron), "CronCreate", r#"{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}"#);
    assert_eq!(n, 1, "{o}");
    assert!(o.contains("denied by user"), "{o}");
}
