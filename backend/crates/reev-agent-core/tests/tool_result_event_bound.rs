//! A tool result is written to disk in full once, not twice.
//!
//! The same output used to be persisted on the turn's message row and again, whole, in the `tool.result`
//! event. Now the event log keeps the size and drops the text: the row is the single durable copy. What
//! the pane sees during the turn is untouched, because the rewrite applies only to the bytes handed to
//! the store - the session's ring and the live wire event keep every byte, and a live session still
//! serves the whole output from memory.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const FILL: usize = 1_000_000;

fn big_output() -> String {
    let mut s = String::from("<<HEAD-MARKER>>");
    s.push_str(&"a".repeat(FILL));
    s.push_str("<<TAIL-MARKER>>");
    s
}

/// Bash answers with a result at the size a real command can reach; Echo answers with a short one, so the
/// same turn covers both and shows that the rule does not depend on size.
struct SizedTools {
    big: String,
}
impl ToolRuntime for SizedTools {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["Bash", "Echo"]
            .iter()
            .map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) })
            .collect()
    }
    fn permission(&self, _c: &ToolCall, _ctx: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool {
        false
    }
    fn execute(&self, c: &ToolCall, _ctx: &ToolContext, _cancel: &Cancel) -> ToolOutput {
        let content = if c.name == "Bash" { self.big.clone() } else { "short and whole\n".to_string() };
        ToolOutput { content, is_error: false }
    }
}

struct Run {
    dir: tempfile::TempDir,
    events: Vec<Event>,
    wire: Vec<Value>,
    session_id: String,
    engine: Engine,
}

fn session_dir(dir: &std::path::Path) -> std::path::PathBuf {
    std::fs::read_dir(dir).unwrap().flatten().map(|x| x.path()).find(|p| p.is_dir()).expect("session dir")
}

fn run_one_turn() -> Run {
    let d = tempfile::tempdir().unwrap();
    let steps = vec![
        vec![
            ModelEvent::ToolCall(ToolCall { id: "big".into(), name: "Bash".into(), input: json!({"command": "cat big"}) }),
            ModelEvent::ToolCall(ToolCall { id: "small".into(), name: "Echo".into(), input: json!({"text": "hi"}) }),
        ],
        vec![ModelEvent::Text("done".into())],
    ];
    let e = Engine::new(EngineConfig::new(
        Arc::new(FileStore::new(d.path()).unwrap()),
        Arc::new(ScriptedModel::new(steps)),
        Arc::new(SizedTools { big: big_output() }),
    ));
    let wire: Arc<Mutex<Vec<Value>>> = Default::default();
    let w = wire.clone();
    e.add_notification_handler(Arc::new(move |_m: &str, p: Value| {
        if let Some(ev) = p.get("event") {
            w.lock().unwrap_or_else(|e| e.into_inner()).push(ev.clone());
        }
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "run it"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(60)), "turn did not finish");

    let events: Vec<Event> = std::fs::read_to_string(session_dir(d.path()).join("events.jsonl"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let wire = wire.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Run { dir: d, events, wire, session_id: id, engine: e }
}

fn event<'a>(r: &'a Run, id: &str) -> &'a Event {
    r.events.iter().find(|e| e.kind == "tool.result" && e.data["id"] == id).unwrap_or_else(|| panic!("no tool.result for {id}"))
}

fn size(r: &Run, name: &str) -> u64 {
    std::fs::metadata(session_dir(r.dir.path()).join(name)).map(|m| m.len()).unwrap_or(0)
}

#[test]
fn the_event_log_keeps_the_size_of_a_tool_result_and_not_the_text() {
    let r = run_one_turn();
    let big = big_output();
    let ev = event(&r, "big");
    let seen = format!("keys={:?} outputBytes={:?}", ev.data.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()), ev.data.get("outputBytes"));
    assert!(ev.data.get("output").is_none(), "the event log must not carry the text: {seen}");
    assert_eq!(ev.data["outputBytes"].as_u64(), Some(big.len() as u64), "it must carry the true size: {seen}");
    assert_eq!(ev.data["id"], "big", "and the call it belongs to: {seen}");
    assert_eq!(ev.data["isError"], false);

    let bytes = size(&r, "events.jsonl");
    assert!(bytes < 8_000, "events.jsonl is {bytes} bytes for a {FILL}-byte result");
}

#[test]
fn a_short_result_is_handled_the_same_way() {
    let r = run_one_turn();
    let ev = event(&r, "small");
    assert!(ev.data.get("output").is_none(), "the rule does not depend on size: {:?}", ev.data);
    assert_eq!(ev.data["outputBytes"].as_u64(), Some("short and whole\n".len() as u64));
}

#[test]
fn the_message_row_still_holds_the_whole_result() {
    let r = run_one_turn();
    let big = big_output();
    let messages = std::fs::read_to_string(session_dir(r.dir.path()).join("messages.jsonl")).unwrap();
    assert!(messages.contains(&big), "the whole result must still be on the message row, byte for byte");
    let bytes = size(&r, "messages.jsonl");
    assert!(bytes > big.len() as u64, "messages.jsonl is {bytes} bytes");
}

#[test]
fn the_live_pane_sees_the_whole_result_during_the_turn() {
    let r = run_one_turn();
    let big = big_output();
    let live = r
        .wire
        .iter()
        .find(|w| w["type"] == "tool.updated" && w["payload"]["kind"] == "result" && w["payload"]["toolCallId"] == "big")
        .expect("a live tool.updated for the big call");
    let content = live["payload"]["result"]["content"].as_str().unwrap();
    assert_eq!(content.len(), big.len(), "the live card must carry every byte");
    assert_eq!(live["payload"]["result"]["truncated"], false, "and must not claim to be cut");
}

#[test]
fn a_live_session_still_serves_the_whole_output_from_memory() {
    let r = run_one_turn();
    let big = big_output();
    let served = r.engine.events_after(&r.session_id, 0, 500).unwrap();
    let ev = served["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["type"] == "tool.result" && e["data"]["id"] == "big")
        .expect("the tool.result in the session's ring");
    let out = ev["data"]["output"].as_str().expect("the in-memory event keeps the text");
    assert_eq!(out.len(), big.len(), "the ring is untouched by what the store writes");
}
