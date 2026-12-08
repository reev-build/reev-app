use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Ui(Mutex<Vec<String>>);
impl ToolRuntime for Ui {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["mcp__s__chart", "mcp__s__plain", "mcp__s__fails"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn permission(&self, _: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _: &ToolCall) -> bool {
        false
    }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        self.0.lock().unwrap().push(c.id.clone());
        ToolOutput { content: "x".into(), is_error: c.name.ends_with("fails") }
    }
    fn take_result_ui(&self, c: &ToolCall) -> Option<Value> {
        // the tool layer stashed a descriptor for chart and for the failing call; plain has none
        if c.name.ends_with("plain") { None } else { Some(json!({"serverName": "s", "ui": {"resourceUri": format!("ui://{}", c.id)}})) }
    }
}

#[test]
fn ui_descriptor_is_emitted_once_for_ok_results_only() {
    let call = |id: &str, n: &str| ModelEvent::ToolCall(ToolCall { id: id.into(), name: n.into(), input: json!({"q": 1}) });
    let m = Arc::new(ScriptedModel::new(vec![vec![call("a", "mcp__s__chart"), call("b", "mcp__s__plain"), call("c", "mcp__s__fails")], vec![ModelEvent::Text("ok".into())]]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(Ui(Default::default()))));
    let notes = Arc::new(Mutex::new(vec![]));
    let n2 = notes.clone();
    e.set_notification_handler(Arc::new(move |method, p| {
        if method == "mcp-apps/toolResult" {
            n2.lock().unwrap().push(p);
        }
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let n = notes.lock().unwrap();
    assert_eq!(n.len(), 1, "no event for the plain result or the error");
    assert_eq!(n[0]["toolCallId"], "a");
    assert_eq!(n[0]["serverName"], "s");
    assert_eq!(n[0]["sessionId"], id.as_str());
    assert_eq!(n[0]["ui"]["resourceUri"], "ui://a");
    assert_eq!(n[0]["input"], json!({"q": 1}));
    let ev = e.handle("session/events", json!({"sessionId": id})).unwrap();
    assert_eq!(ev["events"].as_array().unwrap().iter().filter(|x| x["type"] == "mcp-apps.toolResult").count(), 1);
}
