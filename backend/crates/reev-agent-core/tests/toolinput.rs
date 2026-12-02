//! Streaming tool-input preview: fragments reach the client before the assembled tool call.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn ti(id: &str, name: Option<&str>, f: &str) -> ModelEvent {
    ModelEvent::ToolInput { id: id.into(), name: name.map(Into::into), fragment: f.into() }
}

#[test]
fn partial_args_stream_then_one_closing_tool_call() {
    let steps = vec![
        vec![ti("c1", Some("echo"), ""), ti("c1", None, "{\"text\":\"مر"), ti("c1", None, "حبا\"}"), ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"text": "مرحبا"}) })],
        vec![ModelEvent::Text("done".into())],
    ];
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // raw engine events
    let raw = e.handle("session/events", json!({"sessionId": id})).unwrap();
    let types: Vec<String> = raw["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap().to_string()).collect();
    let (a, b) = (types.iter().position(|t| t == "tool.input.delta").unwrap(), types.iter().position(|t| t == "tool.call").unwrap());
    assert!(a < b);
    // wire view: start, ONE buffered delta (no line break, flushed at the call), end, call
    let w = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let kinds: Vec<String> = w["events"].as_array().unwrap().iter().filter(|x| x["type"] == "model.streaming").filter_map(|x| x["payload"]["kind"].as_str().map(String::from)).filter(|k| k.starts_with("tool_")).collect();
    assert_eq!(kinds, ["tool_input_start", "tool_input_delta", "tool_input_end", "tool_call"], "{kinds:?}");
    // history keeps the assembled call only
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert!(m.to_string().contains("مرحبا"));
}

#[test]
fn line_break_flushes_early_and_buffer_merges_rest() {
    let steps = vec![
        vec![ti("c1", Some("echo"), ""), ti("c1", None, "{\"text\":\"س"), ti("c1", None, "لام\\n"), ti("c1", None, "x"), ti("c1", None, "\"}"), ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"text": "سلام\nx"}) })],
        vec![ModelEvent::Text("done".into())],
    ];
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let w = e.handle_wire("session/events", json!({"sessionId": id})).unwrap();
    let d: Vec<String> = w["events"].as_array().unwrap().iter().filter(|x| x["payload"]["kind"] == "tool_input_delta").map(|x| x["payload"]["delta"].as_str().unwrap().to_string()).collect();
    assert_eq!(d, ["{\"text\":\"سلام\\n", "x\"}"], "{d:?}");
}
