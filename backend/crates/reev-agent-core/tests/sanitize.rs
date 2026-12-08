use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

struct Web;
impl ToolRuntime for Web {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![ToolSpec { name: "WebFetch".into(), description: "w".into(), input_schema: json!({"type": "object"}) }] }
    fn permission(&self, _: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn is_mutating(&self, _: &ToolCall) -> bool { false }
    fn execute(&self, _: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: "ok\u{1b}[31m red\u{200B}\u{202E} مرحبا\u{200F}".into(), is_error: false } }
}

fn run(on: bool) -> String {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::ToolCall(ToolCall { id: "1".into(), name: "WebFetch".into(), input: json!({}) })], vec![ModelEvent::Text("done".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(Web));
    cfg.sanitize_untrusted_output = on;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string()
}

#[test]
fn web_output_sanitized_arabic_kept() {
    let o = run(true);
    assert!(o.starts_with("<untrusted source=\"WebFetch\">") && o.trim_end().ends_with("</untrusted>"));
    assert!(o.contains("ok red مرحبا\u{200F}") && !o.contains('\u{1b}'));
    assert!(run(false).contains('\u{1b}'));
}
