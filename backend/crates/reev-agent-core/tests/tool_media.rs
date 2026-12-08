//! Tool images (`output_media`): validated + sniffed into a ToolMedia part next to the result; rejects leave a note;
//! errors never carry media; microcompact-free path keeps text intact.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

struct T;
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["shot", "bad"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn execute(&self, c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: c.name == "bad" } }
    fn output_media(&self, _c: &ToolCall) -> Vec<Value> {
        vec![json!({"base64": PNG, "mimeType": "image/jpeg"}), json!({"base64": "aGVsbG8gd29ybGQh", "mimeType": "image/png"})]
    }
}
fn tc(id: &str, name: &str) -> ModelEvent { ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) }) }

#[test]
fn images_ride_next_to_the_result_and_errors_get_none() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "shot")], vec![tc("2", "bad")], vec![ModelEvent::Text("ok".into())]])), Arc::new(T)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let parts: Vec<Value> = m["messages"].as_array().unwrap().iter().flat_map(|x| x["parts"].as_array().cloned().unwrap_or_default()).collect();
    let media: Vec<&Value> = parts.iter().filter(|p| p["type"] == "toolMedia").collect();
    assert_eq!(media.len(), 1, "only the successful call carries media: {parts:?}");
    assert_eq!(media[0]["id"], "1");
    assert_eq!(media[0]["images"].as_array().unwrap().len(), 1, "the non-image item is dropped");
    assert_eq!(media[0]["images"][0]["mediaType"], "image/png", "sniffed type wins over the claimed jpeg");
    let res = parts.iter().find(|p| p["type"] == "toolResult" && p["id"] == "1").unwrap();
    assert!(res["output"].as_str().unwrap().contains("[image 2 omitted: not a PNG"), "{res}");
    let bad = parts.iter().find(|p| p["type"] == "toolResult" && p["id"] == "2").unwrap();
    assert!(!bad["output"].as_str().unwrap().contains("omitted"));
}

#[test]
fn ui_projection_lists_media_descriptors_and_fetch_by_id_returns_the_bytes() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(vec![vec![tc("1", "shot")], vec![tc("2", "bad")], vec![ModelEvent::Text("ok".into())]])), Arc::new(T)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let w = e.handle_wire("session/messages", json!({"sessionId": id})).unwrap();
    assert!(!w.to_string().contains(PNG), "no inline base64 on the UI wire");
    let tools: Vec<Value> = w["messages"].as_array().unwrap().iter().flat_map(|m| m["parts"].as_array().cloned().unwrap_or_default()).filter(|p| p["type"] == "tool").collect();
    let shot = tools.iter().find(|t| t["callId"] == "1").unwrap();
    assert_eq!(shot["state"]["media"], json!([{"id": "1:0", "mediaType": "image/png", "byteLength": 70}]));
    assert!(tools.iter().find(|t| t["callId"] == "2").unwrap()["state"].get("media").is_none());
    let got = e.handle_wire("session/toolMedia", json!({"sessionId": id, "mediaId": "1:0"})).unwrap();
    assert_eq!((got["mediaType"].as_str(), got["base64"].as_str()), (Some("image/png"), Some(PNG)));
    assert!(e.handle_wire("session/toolMedia", json!({"sessionId": id, "mediaId": "1:5"})).is_err());
    assert!(e.handle_wire("session/toolMedia", json!({"sessionId": id, "mediaId": "nope"})).is_err());
}
