//! `snapshot.subagents`: the child strip the app draws.
//!
//! The app reads `subagents.running` out of the conversation snapshot
//! (packages/reev_state/lib/src/conversation/models.dart:82, rendered at
//! app/lib/screens/state_session_controller.dart:1090-1093) and nothing on the server wrote the key, so on
//! a real session the strip was empty and only the app's fixtures kept it looking alive. These tests start
//! from a real spawn, not from a fixture: a fixture would pass whatever the server does.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::{Engine, EngineConfig, MemStore, ModelEvent, SubagentRequest};
use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn engine(steps: Vec<Vec<ModelEvent>>, delay_ms: u64) -> (Engine, String) {
    let mut m = ScriptedModel::new(steps);
    m.delay_ms = delay_ms;
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(m), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

fn publisher(sid: &str) -> ConversationPublisher {
    ConversationPublisher::new(SessionSeed::empty(sid), "test".into(), PublisherOptions::default())
}

/// The child transcript through the surface a host already has: `session/events` (`Engine::events_after`,
/// engine.rs) returns the same `{seq, ts, type, data}` rows, public, with no access to engine internals.
/// Returns the rows and the seq to resume after.
fn log(e: &Engine, sid: &str, after: u64) -> (Vec<Value>, u64) {
    let page = e.events_after(sid, after, 1000).unwrap_or_else(|err| panic!("session/events failed: {err}"));
    let evs = page["events"].as_array().cloned().unwrap_or_default();
    let last = evs.iter().filter_map(|x| x["seq"].as_u64()).max().unwrap_or(after);
    (evs, last)
}

/// The row `session/events` returns is the engine's `Event` (`seq`, `ts`, `type`, `data`); the envelope
/// `V4Bridge::map` reads is `{type, seq, timestamp, payload}` (v4_bridge.rs:306-309), and the hub builds
/// exactly that from its own rows (reev-hub/src/seed.rs:47). Two names differ, so this maps them the way
/// the hub does and nothing else.
fn feed(e: &Engine, b: &V4Bridge, p: &mut ConversationPublisher, sid: &str, after: u64) -> u64 {
    let (evs, last) = log(e, sid, after);
    for ev in &evs {
        apply(b, p, &json!({"sessionId": sid, "event": {
            "type": ev["type"], "seq": ev["seq"], "timestamp": ev["ts"], "payload": ev["data"]}}));
    }
    last
}

fn apply(b: &V4Bridge, p: &mut ConversationPublisher, params: &Value) {
    if let Some((_, batches)) = b.map(params, p.next_row_id(), None) {
        for batch in batches {
            let _ = p.ingest(batch, false, Instant::now());
        }
    }
}

fn block(p: &ConversationPublisher) -> Value {
    p.snapshot().state.get("subagents").cloned().unwrap_or(Value::Null)
}

/// The bug: a live child never reached the strip. Everything else here is secondary to this assertion -
/// delete the three `subagent.*` arms in `V4Bridge::map` and this test fails on the first `len()`.
#[test]
fn a_real_spawn_shows_up_in_the_parents_subagent_projection() {
    let (e, sid) = engine(vec![vec![ModelEvent::Text("تم".into())]], 800);
    let b = V4Bridge::new();
    let mut p = publisher(&sid);
    // Seeded empty, so "no children" is an answer and not a missing key.
    assert_eq!(block(&p)["running"], json!([]), "the seed carries the block");

    let spawned = e.spawn_subagent(&sid, SubagentRequest { description: "Look at the parser".into(), prompt: "p".into(), agent_type: "Explore".into(), parent_tool_call_id: String::new() }, true).unwrap();
    feed(&e, &b, &mut p, &sid, 0);

    let blk = block(&p);
    let running = blk["running"].as_array().unwrap_or_else(|| panic!("a live child must be in the strip: {blk}"));
    assert_eq!(running.len(), 1, "one live child, one row: {blk}");
    assert_eq!(running[0]["childSessionId"], json!(spawned.child_session_id));
    assert_eq!(running[0]["title"], json!("Look at the parser"));
    assert_eq!(running[0]["subagentType"], json!("Explore"));
    assert!(running[0]["startedAt"].is_number(), "a row with no start cannot be ordered: {blk}");
    // No work id means no Stop target, so the control must not be offered: the consumer reads an
    // absent `cancellable` as true, and a Stop that goes nowhere is a dead button.
    assert!(running[0].get("controlWorkId").is_none(), "no work id exists for a subagent: {blk}");
    assert_eq!(running[0]["cancellable"], json!(false), "a child with no stop target is not cancellable: {blk}");
    assert_eq!(blk["childSessionIds"], json!([spawned.child_session_id]));
}

/// A child that ends leaves the live set and is counted once, and its id stays mounted: the strip must
/// not keep a dead row, and the child must stay reachable after it goes.
#[test]
fn a_finished_child_leaves_running_and_counts_in_ended_total() {
    let (e, sid) = engine(vec![vec![ModelEvent::Text("تم".into())]], 800);
    let b = V4Bridge::new();
    let mut p = publisher(&sid);
    let spawned = e.spawn_subagent(&sid, SubagentRequest { description: "Look at the parser".into(), prompt: "p".into(), agent_type: "Explore".into(), parent_tool_call_id: String::new() }, true).unwrap();
    let mut seen = feed(&e, &b, &mut p, &sid, 0);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        seen = feed(&e, &b, &mut p, &sid, seen);
        if block(&p)["running"].as_array().map_or(false, |a| a.is_empty()) {
            break;
        }
        assert!(Instant::now() < deadline, "the child never left the strip: {}", block(&p));
        std::thread::sleep(Duration::from_millis(20));
    }
    let blk = block(&p);
    assert_eq!(blk["running"], json!([]), "a finished child is not running: {blk}");
    assert_eq!(blk["endedTotal"], json!(1), "the ended count moves once: {blk}");
    assert_eq!(blk["childSessionIds"], json!([spawned.child_session_id]), "the ended child stays reachable: {blk}");
}

/// Revision is a movement signal: it moves when the block moves, so a client can tell it changed.
#[test]
fn revision_moves_when_the_block_moves() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    let rev0 = block(&p)["revision"].as_u64().unwrap_or(0);
    apply(&b, &mut p, &json!({"sessionId": "s1", "event": {"type": "subagent.started", "seq": 1, "timestamp": 1_000,
        "payload": {"childSessionId": "ses_c", "agentType": "Explore", "description": "d"}}}));
    let rev1 = block(&p)["revision"].as_u64().unwrap_or(0);
    assert!(rev1 > rev0, "a child appearing is a move: {}", block(&p));
    apply(&b, &mut p, &json!({"sessionId": "s1", "event": {"type": "subagent.finished", "seq": 2, "timestamp": 2_000,
        "payload": {"childSessionId": "ses_c"}}}));
    let blk = block(&p);
    assert!(blk["revision"].as_u64().unwrap_or(0) > rev1, "a child ending is a move: {blk}");
    assert_eq!(blk["endedTotal"], json!(1), "{blk}");
}

/// The entry follows the child's latest tool, so a stale name cannot pass for the current one.
/// `subagent.progress` carries `{childSessionId, step, tool, ...}` (engine/subwatch.rs:144), and `tool`
/// is the last tool call in the child's transcript.
#[test]
fn the_running_entry_follows_the_childs_latest_tool() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    let started = json!({"sessionId": "s1", "event": {"type": "subagent.started", "seq": 1, "timestamp": 1_000,
        "payload": {"childSessionId": "ses_c", "agentType": "Explore", "description": "d"}}});
    apply(&b, &mut p, &started);
    let progress = |seq: u64, tool: &str| json!({"sessionId": "s1", "event": {"type": "subagent.progress", "seq": seq, "timestamp": 2_000,
        "payload": {"childSessionId": "ses_c", "step": 2, "tool": tool, "tokens": 10, "costUsd": 0.0, "elapsedMs": 5}}});

    apply(&b, &mut p, &progress(2, "Bash"));
    assert_eq!(block(&p)["running"][0]["lastTool"], json!({"name": "Bash"}), "{}", block(&p));
    apply(&b, &mut p, &progress(3, "Edit"));
    assert_eq!(block(&p)["running"][0]["lastTool"], json!({"name": "Edit"}), "a stale tool must not survive: {}", block(&p));
}

/// Revision is a movement signal, so it must not move when nothing did: a repeated progress poll for
/// the tool the child is already on is not news.
#[test]
fn a_repeated_progress_event_moves_nothing() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    let started = json!({"sessionId": "s1", "event": {"type": "subagent.started", "seq": 1, "timestamp": 1_000,
        "payload": {"childSessionId": "ses_c", "agentType": "Explore", "description": "d"}}});
    apply(&b, &mut p, &started);
    let rev = block(&p)["revision"].as_u64().unwrap();
    let same = json!({"sessionId": "s1", "event": {"type": "subagent.progress", "seq": 2, "timestamp": 2_000,
        "payload": {"childSessionId": "ses_c", "step": 2, "tool": "Bash", "tokens": 10, "costUsd": 0.0, "elapsedMs": 5}}});
    apply(&b, &mut p, &same);
    assert!(block(&p)["revision"].as_u64().unwrap() > rev, "the first tool is a move");
    let after = block(&p)["revision"].as_u64().unwrap();
    apply(&b, &mut p, &json!({"sessionId": "s1", "event": {"type": "subagent.progress", "seq": 3, "timestamp": 3_000,
        "payload": {"childSessionId": "ses_c", "step": 3, "tool": "Bash", "tokens": 20, "costUsd": 0.0, "elapsedMs": 9}}}));
    assert_eq!(block(&p)["revision"].as_u64().unwrap(), after, "the same tool is not a move: {}", block(&p));
}

/// The pairing key the client needs: a child launched by an Agent tool call carries that call's id all
/// the way to `subagents.running[]`, and a child launched with no parent call carries an empty id that
/// pairs with nothing. Both cases are asserted because the client's rule is "no id, no pairing": an
/// absent key and an empty one look the same to a strict reader and must not look the same on the wire.
#[test]
fn a_child_carries_the_parent_tool_call_it_was_launched_from() {
    // Two children, so two steps. The script is a queue, not a map (ScriptedModel::stream pops one and
    // answers "script exhausted" when it is empty), so a one-step script made this test measure which
    // child reached the model first: the loser failed its turn, left `running`, and the lookup below
    // failed on the projection rather than on the scheduler. It passed four gates and failed the fifth
    // on a loaded runner, which is what a scheduler race looks like from the outside. Both steps carry
    // the same text on purpose: what is asserted is the parent call id each child was launched with,
    // which comes from the spawn request and not from the step, so the step's identity cannot matter.
    let (e, sid) = engine(vec![vec![ModelEvent::Text("تم".into())], vec![ModelEvent::Text("تم".into())]], 800);
    let b = V4Bridge::new();
    let mut p = publisher(&sid);
    let with_parent = e
        .spawn_subagent(
            &sid,
            SubagentRequest {
                description: "Look at the parser".into(),
                prompt: "p".into(),
                agent_type: "Explore".into(),
                parent_tool_call_id: "call_abc123".into(),
            },
            true,
        )
        .unwrap();
    feed(&e, &b, &mut p, &sid, 0);
    let blk = block(&p);
    let row = blk["running"]
        .as_array()
        .and_then(|a| a.iter().find(|r| r["childSessionId"] == json!(with_parent.child_session_id)))
        .unwrap_or_else(|| panic!("the child must be in the strip: {blk}"))
        .clone();
    assert_eq!(row["parentToolCallId"], json!("call_abc123"), "the row carries the parent call id: {blk}");

    // No parent call: the key is present and empty, never absent and never fabricated.
    let no_parent = e
        .spawn_subagent(&sid, SubagentRequest { description: "Top level".into(), prompt: "p".into(), agent_type: "Explore".into(), parent_tool_call_id: String::new() }, true)
        .unwrap();
    feed(&e, &b, &mut p, &sid, 0);
    let blk = block(&p);
    let row = blk["running"]
        .as_array()
        .and_then(|a| a.iter().find(|r| r["childSessionId"] == json!(no_parent.child_session_id)))
        .unwrap_or_else(|| panic!("the child must be in the strip: {blk}"))
        .clone();
    assert_eq!(row["parentToolCallId"], json!(""), "an empty parent id is a value, not a missing key: {blk}");
}
