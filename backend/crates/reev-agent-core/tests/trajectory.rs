//! The per-call trajectory: what a turn's model calls sent and received, and the ceilings on it.
//!
//! The sheet these records feed had never been rendered and never had data behind it, so the first
//! test here is the one that matters: a real turn, a real engine, and the calls it made come back
//! through `session/trajectory` in order.
use reev_agent_core::testing::*;
use reev_agent_core::trajectory::Caps;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn engine(caps: Caps, steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    c.trajectory_caps = caps;
    let e = Engine::new(c);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, id)
}

fn go(e: &Engine, id: &str, text: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}

fn tcall(id: &str, name: &str, input: serde_json::Value) -> Vec<ModelEvent> {
    vec![ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })]
}

/// The turn's records, oldest first, as the app's read command returns them.
fn records(e: &Engine, id: &str, turn: Option<&str>) -> (Vec<serde_json::Value>, bool) {
    let p = match turn {
        Some(t) => json!({"sessionId": id, "turnId": t}),
        None => json!({"sessionId": id}),
    };
    let v = e.handle("session/trajectory", p).unwrap();
    (v["records"].as_array().unwrap().clone(), v["truncated"].as_bool().unwrap_or(false))
}

#[test]
fn a_turn_records_every_call_in_order_with_its_request_response_and_usage() {
    let steps = vec![tcall("c1", "echo", json!({"q": "بحث"})), vec![ModelEvent::Text("done".into())]];
    let (e, _m, id) = engine(Caps::default(), steps);
    go(&e, &id, "first");
    let (recs, truncated) = records(&e, &id, None);
    assert_eq!(recs.len(), 2, "one record per model call: {recs:#?}");
    assert!(!truncated);
    assert_eq!(recs[0]["seq"], json!(0));
    assert_eq!(recs[1]["seq"], json!(1));
    assert_eq!(recs[0]["turnId"], recs[1]["turnId"], "both calls belong to the one turn");
    assert_eq!(recs[0]["callSourceKind"], json!("main"), "the sheet's own field name");
    assert!(recs[0]["requestId"].as_str().unwrap_or("").starts_with("req"));
    assert_ne!(recs[0]["requestId"], recs[1]["requestId"], "each call has its own id");
    assert!(recs[0]["startedAt"].as_str().unwrap_or("").ends_with('Z'), "ISO timestamp the sheet can parse");
    assert!(recs[0]["durationMs"].is_u64());

    // the request the model saw: the user's text is in it, and the parts are the sheet's tagged shape
    let req = recs[0]["requestMessages"].as_array().unwrap();
    assert!(req.iter().any(|m| m["role"] == "user" && serde_json::to_string(m).unwrap().contains("first")), "{req:#?}");
    let parts = req.iter().flat_map(|m| m["parts"].as_array().cloned().unwrap_or_default()).collect::<Vec<_>>();
    assert!(parts.iter().any(|p| p["type"] == "text"), "text parts are tagged: {parts:#?}");

    // the first call answered with a tool call, the second with text
    let first_resp = recs[0]["responseMessage"]["parts"].as_array().unwrap();
    assert!(first_resp.iter().any(|p| p["type"] == "toolCall" && p["toolName"] == "echo" && p["input"]["q"] == "بحث"), "{first_resp:#?}");
    let second_resp = recs[1]["responseMessage"]["parts"].as_array().unwrap();
    assert!(second_resp.iter().any(|p| p["type"] == "text" && p["text"] == "done"), "{second_resp:#?}");

    // and the provider's usage is carried, with the total defined rather than guessed
    assert_eq!(recs[0]["finishReason"], json!("toolCalls"));
    assert_eq!(recs[1]["finishReason"], json!("stop"));
    let u = &recs[1]["usage"];
    assert!(u["inputTokens"].is_u64() && u["outputTokens"].is_u64());
    assert_eq!(u["totalTokens"].as_u64().unwrap(), u["inputTokens"].as_u64().unwrap() + u["outputTokens"].as_u64().unwrap());
}

#[test]
fn the_turn_can_be_asked_for_by_id_and_a_limit_keeps_the_newest() {
    let steps = vec![tcall("c1", "echo", json!({})), tcall("c2", "echo", json!({})), vec![ModelEvent::Text("done".into())]];
    let (e, _m, id) = engine(Caps::default(), steps);
    go(&e, &id, "go");
    let (all, _) = records(&e, &id, None);
    assert_eq!(all.len(), 3);
    let turn = all[0]["turnId"].as_str().unwrap().to_string();
    let (mine, _) = records(&e, &id, Some(&turn));
    assert_eq!(mine.len(), 3, "the turn's own calls");
    let (other, _) = records(&e, &id, Some("turn_does_not_exist"));
    assert!(other.is_empty());
    let v = e.handle("session/trajectory", json!({"sessionId": id, "limit": 2})).unwrap();
    let limited = v["records"].as_array().unwrap();
    assert_eq!(limited.len(), 2);
    assert_eq!(limited[1]["seq"], json!(2), "a limit keeps the newest, in order");
    assert_eq!(v["truncated"], json!(true), "and says the answer is short");
}

#[test]
fn a_tool_result_past_its_cap_is_cut_and_marked() {
    let steps = vec![tcall("c1", "echo", json!({"text": "x"})), vec![ModelEvent::Text("done".into())]];
    let (e, _m, id) = engine(Caps { output_chars: 10, ..Caps::default() }, steps);
    go(&e, &id, "go");
    let (recs, _) = records(&e, &id, None);
    // the second call's request carries the first call's tool result, cut to the cap
    let req = recs[1]["requestMessages"].to_string();
    assert!(req.contains("truncated"), "a capped result says so: {req}");
    let result = recs[1]["requestMessages"].as_array().unwrap().iter()
        .flat_map(|m| m["parts"].as_array().cloned().unwrap_or_default())
        .find(|p| p["type"] == "toolResult").expect("the result is in the request").clone();
    let out = result["output"].as_str().unwrap_or("");
    assert!(out.chars().count() < 60, "and is short: {out:?}");
    assert_eq!(recs[1]["truncated"], json!(true), "the record carries the fact too");
}

#[test]
fn a_turn_past_its_record_ceiling_stops_recording_and_says_so() {
    // Three calls, a ceiling of two: the third is dropped and the read says truncated, for that
    // turn by id as well as for the session - an old turn must not read as complete.
    let steps = vec![tcall("c1", "echo", json!({})), tcall("c2", "echo", json!({})), vec![ModelEvent::Text("done".into())]];
    let (e, _m, id) = engine(Caps { records_per_turn: 2, ..Caps::default() }, steps);
    go(&e, &id, "go");
    let (recs, truncated) = records(&e, &id, None);
    assert_eq!(recs.len(), 2, "the ceiling holds: {recs:#?}");
    assert!(truncated, "and the reader is told the turn is short");
    let turn = recs[0]["turnId"].as_str().unwrap().to_string();
    let (mine, by_turn) = records(&e, &id, Some(&turn));
    assert_eq!(mine.len(), 2);
    assert!(by_turn, "asking for the turn by id still says it is short");
}

#[test]
fn a_record_past_its_byte_cap_drops_the_oldest_request_messages_and_marks_itself() {
    // A long user message and a four-step turn under a 3 KB record cap: the record must still fit,
    // keep its tail, and say it was cut.
    let mut steps = Vec::new();
    for i in 0..4 {
        steps.push(tcall(&format!("c{i}"), "echo", json!({"i": i})));
    }
    steps.push(vec![ModelEvent::Text("done".into())]);
    let (e, _m, id) = engine(Caps { record_bytes: 3_000, ..Caps::default() }, steps);
    let long = "ط".repeat(3_000);
    go(&e, &id, &long);
    let (recs, _) = records(&e, &id, None);
    let last = recs.last().unwrap();
    assert_eq!(last["truncated"], json!(true), "a cut record says so");
    assert!(serde_json::to_string(last).unwrap().len() <= 3_000, "and fits its cap: {}", serde_json::to_string(last).unwrap().len());
    let kept = last["requestMessages"].as_array().unwrap();
    assert!(kept.len() < 9, "the oldest messages went: {} of 9 kept", kept.len());
    assert_eq!(kept.last().unwrap()["role"], json!("tool"), "the newest message stayed");
}

/// The bound the app's 6 GB cache taught us to test: write past it and check the file, not a function.
#[test]
fn the_file_stays_under_its_bound_and_the_oldest_records_go() {
    let dir = tempfile::tempdir().unwrap();
    let store = FileStore::new(dir.path()).unwrap();
    let caps = Caps::default();
    let sid = "ses_trajectory_bound";
    let line = "z".repeat(60_000);
    let total_written = 9 * 1024 * 1024 / line.len();
    for i in 0..total_written {
        store.append_trajectory(sid, &format!("{i}:{line}"), caps.file_bytes).unwrap();
    }
    let path = dir.path().join(sid).join("trajectory.jsonl");
    let size = std::fs::metadata(&path).unwrap().len();
    assert!(size <= caps.file_bytes, "the file is {} bytes, over the {} bound", size, caps.file_bytes);
    let lines = store.read_trajectory(sid).unwrap();
    assert!(lines.len() > 1, "it kept a tail, not nothing");
    assert!(!lines[0].starts_with("0:"), "the oldest record went first: {}", &lines[0][..8]);
    assert!(lines.last().unwrap().starts_with(&format!("{}:", total_written - 1)), "and the newest is there");
}
