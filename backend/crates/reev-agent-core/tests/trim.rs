use reev_agent_core::testing::*;
use reev_agent_core::trim::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn big() -> String {
    format!("HEAD-{}-MID-{}-TAIL", "ا".repeat(9000), "b".repeat(9000))
}
fn run(cap: Option<usize>, steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    c.tool_output_trim_tokens = cap;
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, id)
}
fn tcall(id: &str, name: &str, input: serde_json::Value) -> Vec<ModelEvent> {
    vec![ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })]
}
fn go(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}
fn tool_out(r: &ModelRequest, id: &str) -> String {
    r.messages.iter().flat_map(|m| m.parts.iter()).find_map(|p| match p {
        Part::ToolResult { id: i, output, .. } if i == id => Some(output.clone()),
        _ => None,
    }).unwrap()
}

#[test]
fn trim_text_keeps_head_and_tail_with_marker_and_char_boundaries() {
    let t = big();
    let r = trim_text(&t, 1000, "c1").unwrap();
    assert!(r.starts_with("HEAD-") && r.ends_with("-TAIL"));
    assert!(r.contains("full text: tool_output_get c1]"));
    assert!(r.len() < t.len() / 3);
    assert!(trim_text("small", 1000, "c").is_none());
    assert!(trim_text(&t, 0, "c").is_none());
}

#[test]
fn errors_edits_and_non_tool_messages_are_never_trimmed() {
    let mk = |name: &str, err: bool| Message { id: "m".into(), role: Role::Tool, parts: vec![Part::ToolResult { id: "i".into(), name: name.into(), output: big(), is_error: err }], ts: 0, turn_id: None, kind: None, keep_from: None };
    assert!(trim_message(&mk("read", false), 1000).is_some());
    assert!(trim_message(&mk("read", true), 1000).is_none());
    for n in ["Edit", "MultiEdit", "write", "Write", "apply_patch", GET_TOOL] {
        assert!(trim_message(&mk(n, false), 1000).is_none(), "{n}");
    }
    assert!(trim_message(&Message::user(&big(), None), 1000).is_none());
}

#[test]
fn the_model_sees_the_trim_but_the_store_and_ui_keep_the_full_text_and_the_prefix_is_stable() {
    let steps = vec![tcall("c1", "echo", json!({"x": big()})), tcall("c2", "echo", json!({"y": 1})), vec![ModelEvent::Text("done".into())]];
    let (e, m, id) = run(Some(1000), steps);
    go(&e, &id);
    let reqs = m.requests.lock().unwrap();
    let a = tool_out(&reqs[1], "c1");
    assert!(a.contains("[trimmed") && a.contains("tool_output_get c1"));
    assert_eq!(a, tool_out(&reqs[2], "c1"), "same bytes on every later request");
    // the tool block carries the retrieval tool only when the flag is on
    assert!(reqs[0].tools.iter().any(|t| t.name == GET_TOOL));
    drop(reqs);
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let full = msgs["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["output"].as_str().unwrap().to_string()).next().unwrap();
    assert!(full.contains("-MID-") && !full.contains("[trimmed"));
}

#[test]
fn tool_output_get_returns_windows_capped_at_the_trim_cap() {
    let steps = vec![
        tcall("c1", "echo", json!({"x": big()})),
        tcall("g1", GET_TOOL, json!({"id": "c1", "offset": 2000, "limit": 50000})),
        tcall("g2", GET_TOOL, json!({"id": "nope"})),
        vec![ModelEvent::Text("done".into())],
    ];
    let (e, m, id) = run(Some(1000), steps);
    go(&e, &id);
    let reqs = m.requests.lock().unwrap();
    let g = tool_out(&reqs[3], "g1");
    assert!(g.starts_with("[tokens 2000.."), "{}", &g[..60]);
    assert!(g.len() <= 1000 * 4 + 80, "capped at C tokens: {}", g.len());
    assert!(g.contains("next offset"));
    assert!(tool_out(&reqs[3], "g2").contains("no tool result"));
}

#[test]
fn off_by_default_nothing_changes() {
    let steps = vec![tcall("c1", "echo", json!({"x": big()})), vec![ModelEvent::Text("done".into())]];
    let (e, m, id) = run(None, steps);
    go(&e, &id);
    let reqs = m.requests.lock().unwrap();
    assert!(!tool_out(&reqs[1], "c1").contains("[trimmed"));
    assert!(!reqs[0].tools.iter().any(|t| t.name == GET_TOOL));
}

#[test]
fn trim_stats_measure_saved_tokens_and_the_readback_cost() {
    let steps = vec![tcall("c1", "echo", json!({"x": big()})), tcall("c2", "tool_output_get", json!({"id": "c1", "offset": 0, "limit": 200})), vec![ModelEvent::Text("done".into())]];
    let (e, _m, id) = run(Some(1000), steps);
    go(&e, &id);
    let r = e.handle("session/trimStats", json!({"sessionId": id})).unwrap();
    assert_eq!(r["enabled"], true);
    assert_eq!(r["trimmedResults"], 1, "{r}");
    assert!(r["tokensSaved"].as_u64().unwrap() > 5000, "{r}");
    assert_eq!(r["getCalls"], 1);
    assert!(r["getTokens"].as_u64().unwrap() > 0 && r["getTokens"].as_u64().unwrap() <= 250, "{r}");
    assert_eq!(r["byTool"]["echo"]["results"], 1);
    assert_eq!(e.handle("session/trimStats", json!({"sessionId": id})).unwrap(), r, "idempotent");
    let (e2, _m2, id2) = run(None, vec![tcall("c1", "echo", json!({"x": big()})), vec![ModelEvent::Text("done".into())]]);
    go(&e2, &id2);
    assert_eq!(e2.handle("session/trimStats", json!({"sessionId": id2})).unwrap()["enabled"], false);
}
