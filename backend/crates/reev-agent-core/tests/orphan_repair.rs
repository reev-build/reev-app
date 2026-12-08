//! P2: a crash between the assistant tool_use row and its tool_result must not brick the session.
//! Repair at load (app kill) and in the turn panic branch closes the orphan with
//! "interrupted: app error", so the next send pairs every tool_use with a tool_result.
//!
//! The pairing is proven on the Anthropic-shaped wire body (core_adapter::to_wire_messages),
//! NOT a chat-shaped builder: chat may silently accept an unpaired call, while Anthropic 400s
//! on a tool_use id with no tool_result and Gemini 400s on the empty-name functionResponse an
//! orphan maps to (providers lane, 00:33). A chat-only test would pass and hide the bug.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Every tool_use block in the Anthropic wire body has a tool_result with the same id in a
/// later user message. This is the exact condition Anthropic 400s on when violated.
fn assert_wire_pairs(msgs: &[Message]) -> Vec<Value> {
    let wire = reev_agent_models::core_adapter::to_wire_messages(msgs);
    let mut open: Vec<String> = vec![];
    for m in &wire {
        for b in m["content"].as_array().cloned().unwrap_or_default() {
            match b["type"].as_str().unwrap_or("") {
                "tool_use" => open.push(b["id"].as_str().unwrap().to_string()),
                "tool_result" => {
                    let id = b["tool_use_id"].as_str().unwrap();
                    assert!(open.iter().any(|o| o == id), "tool_result for unknown tool_use {id}: {wire:?}");
                    open.retain(|o| o != id);
                }
                _ => {}
            }
        }
    }
    assert!(open.is_empty(), "unpaired tool_use on the wire (Anthropic 400s on this): {open:?} in {wire:?}");
    wire
}

fn messages(e: &Engine, id: &str) -> Vec<Message> {
    let r = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    r["messages"].as_array().unwrap().iter().map(|m| serde_json::from_value(m.clone()).unwrap()).collect()
}

#[test]
fn app_kill_between_call_and_result_is_repaired_at_load() {
    let root = std::env::temp_dir().join(format!("reev-orphan-{}-{}", std::process::id(), now_ms()));
    let sid;
    {
        let store = FileStore::new(&root).unwrap();
        let e = Engine::new(EngineConfig::new(
            Arc::new(store),
            Arc::new(ScriptedModel::new(vec![
                vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({"q": 1}) })],
                vec![ModelEvent::Text("first".into())],
            ])),
            Arc::new(FakeTools),
        ));
        sid = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        e.handle("session/send", json!({"sessionId": sid, "text": "hi"})).unwrap();
        assert!(e.wait_idle(&sid, Duration::from_secs(5)));
    } // engine dropped: the app is gone

    // the kill: the tool_result line for c1 never made it to disk
    let dir: PathBuf = root.join(&sid);
    let file = dir.join("messages.jsonl");
    let lines: Vec<Message> = std::fs::read_to_string(&file)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let kept: Vec<&Message> = lines
        .iter()
        .filter(|m| !m.parts.iter().any(|p| matches!(p, Part::ToolResult { id, .. } if id == "c1")))
        .collect();
    assert_eq!(kept.len(), lines.len() - 1, "exactly the result row is lost");
    let mut out = String::new();
    for m in &kept {
        out.push_str(&serde_json::to_string(m).unwrap());
        out.push('\n');
    }
    std::fs::write(&file, out).unwrap();

    // reopen on a new engine and send: the load must repair the orphan before any request is built
    let store = FileStore::new(&root).unwrap();
    let e = Engine::new(EngineConfig::new(
        Arc::new(store),
        Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("alive".into())]])),
        Arc::new(FakeTools),
    ));
    e.handle("session/send", json!({"sessionId": sid, "text": "again"})).unwrap();
    assert!(e.wait_idle(&sid, Duration::from_secs(5)));
    let msgs = messages(&e, &sid);
    let repairs: Vec<_> = msgs
        .iter()
        .flat_map(|m| m.parts.iter())
        .filter(|p| matches!(p, Part::ToolResult { id, output, is_error, .. } if id == "c1" && *is_error && output == "interrupted: app error"))
        .collect();
    assert_eq!(repairs.len(), 1, "the orphan was closed once with the repair text: {msgs:?}");
    assert!(msgs.iter().any(|m| m.parts.iter().any(|p| matches!(p, Part::Text { text } if text == "alive"))), "the session answered after the repair");
    let wire = assert_wire_pairs(&msgs);
    assert!(format!("{wire:?}").contains("interrupted: app error"), "the repair rides the wire as the tool result");
}

struct PanicOnCall;
impl ToolRuntime for PanicOnCall {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "Boom".into(), description: "d".into(), input_schema: json!({"type": "object"}) }]
    }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool {
        false
    }
    fn execute(&self, _c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput {
        panic!("app error mid-call");
    }
}

#[test]
fn turn_panic_branch_repairs_the_orphan() {
    let e = Engine::new(EngineConfig::new(
        Arc::new(MemStore::new()),
        Arc::new(ScriptedModel::new(vec![
            vec![ModelEvent::ToolCall(ToolCall { id: "c9".into(), name: "Boom".into(), input: json!({}) })],
            vec![ModelEvent::Text("after".into())],
        ])),
        Arc::new(PanicOnCall),
    ));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)), "the panic branch leaves the session idle, not stuck");
    let msgs = messages(&e, &id);
    assert!(
        msgs.iter().flat_map(|m| m.parts.iter()).any(|p| matches!(p, Part::ToolResult { id, output, .. } if id == "c9" && output == "interrupted: app error")),
        "the panic branch closed the orphan: {msgs:?}"
    );
    assert_wire_pairs(&msgs);
    // and the session still answers afterwards
    e.handle("session/send", json!({"sessionId": id, "text": "again"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert!(messages(&e, &id).iter().any(|m| m.parts.iter().any(|p| matches!(p, Part::Text { text } if text == "after"))));
}
