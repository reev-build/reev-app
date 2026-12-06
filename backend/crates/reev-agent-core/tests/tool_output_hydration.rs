//! A resumed session's `tool.result` events still carry their output after the event log stops storing a second
//! copy of it. The transcript is the durable copy; `load` puts it back by tool call id, because `events_after`
//! serves those events straight to a reconnecting client and the wire rebuild reads `output` from them.
use reev_agent_core::store::{FileStore, SessionStore};
use reev_agent_core::types::{Event, Message, Part, Role, SessionMeta};
use serde_json::json;

fn meta(id: &str) -> SessionMeta {
    serde_json::from_value(json!({
        "sessionId": id, "title": "t", "cwd": "/tmp", "model": null, "thoughtLevel": null,
        "mode": "build", "createdAt": 1, "updatedAt": 1, "messageCount": 0, "turnCount": 0,
        "usage": {"inputTokens": 0, "outputTokens": 0}
    }))
    .unwrap()
}

fn tool_message(id: &str, call_id: &str, output: &str) -> Message {
    Message {
        id: id.into(),
        role: Role::Tool,
        parts: vec![Part::ToolResult { id: call_id.into(), name: "Bash".into(), output: output.into(), is_error: false }],
        ts: 1,
        turn_id: None,
        kind: None,
        keep_from: None,
    }
}

/// The event as the engine writes it once the output stops being duplicated: identity and outcome, no bytes.
fn lean_event(seq: u64, call_id: &str) -> Event {
    Event { seq, ts: seq, kind: "tool.result".into(), data: json!({"id": call_id, "name": "Bash", "isError": false}) }
}

#[test]
fn a_resumed_session_gets_the_tool_output_back_from_the_transcript() {
    let d = tempfile::tempdir().unwrap();
    let store = FileStore::new(d.path()).unwrap();
    store.save_meta(&meta("s1")).unwrap();

    // Over the tool's own cap: 10 MiB, the Bash capture limit. A unique tail proves the bytes came back whole
    // and that they came from the transcript rather than from a second copy in the event log.
    let mut output = "x".repeat(10 * 1024 * 1024);
    output.push_str("TAIL-9f3c");
    let m = tool_message("m1", "call_1", &output);
    store.append_message("s1", &m).unwrap();
    store.append_event("s1", &lean_event(1, "call_1")).unwrap();

    let raw_events = std::fs::read_to_string(d.path().join("s1/events.jsonl")).unwrap();
    assert!(!raw_events.contains("TAIL-9f3c"), "the event log must not hold a second copy of the output");

    let loaded = store.load("s1").unwrap().expect("session loads");
    let ev = loaded.events.iter().find(|e| e.kind == "tool.result").expect("the tool.result event survives the load");
    let got = ev.data.get("output").and_then(|v| v.as_str()).expect("output is hydrated onto the event");
    assert_eq!(got.len(), output.len(), "same byte count as the transcript's copy");
    assert!(got.ends_with("TAIL-9f3c"), "same bytes, not a prefix");
    assert_eq!(got, output, "identical to the transcript's copy by tool call id");
}

#[test]
fn an_event_that_already_carries_output_is_left_alone() {
    let d = tempfile::tempdir().unwrap();
    let store = FileStore::new(d.path()).unwrap();
    store.save_meta(&meta("s1")).unwrap();
    store.append_message("s1", &tool_message("m1", "call_1", "from the transcript")).unwrap();
    let mut ev = lean_event(1, "call_1");
    ev.data["output"] = json!("live copy");
    store.append_event("s1", &ev).unwrap();

    let loaded = store.load("s1").unwrap().unwrap();
    assert_eq!(loaded.events[0].data["output"], json!("live copy"), "an event's own copy wins over the transcript");
}

#[test]
fn a_microcompacted_result_is_not_invented() {
    // Microcompaction empties the result in the message log on purpose. Hydration must leave that empty rather
    // than resurrect bytes from somewhere else: there is no other copy, and pretending there is would be a
    // result the session never actually had.
    let d = tempfile::tempdir().unwrap();
    let store = FileStore::new(d.path()).unwrap();
    store.save_meta(&meta("s1")).unwrap();
    store.append_message("s1", &tool_message("m1", "call_1", "")).unwrap();
    store.append_event("s1", &lean_event(1, "call_1")).unwrap();

    let loaded = store.load("s1").unwrap().unwrap();
    assert!(loaded.events[0].data.get("output").is_none(), "nothing is invented for a cleared result");
}
