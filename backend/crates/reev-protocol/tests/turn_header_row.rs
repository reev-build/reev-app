//! The turn's header row exists on the wire, and it learns how the turn ended.
//!
//! turnHeader is one of the nine row kinds in the reference (rows.ts, a closed union) and the app reads it
//! for a turn's end state (app/lib/screens/state_session_controller.dart:2060-2069 keys `endByTurn` by
//! turnId from it).
//! Nothing in Rust produced one, so a finished turn's header never populated. These tests pin the row, its
//! fields, and the fact that one turn cannot end up with two of them.
use reev_protocol::frame::{Delta, RowKind};
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};

fn ev(t: &str, seq: u64, ts: u64, p: Value) -> Value {
    json!({"sessionId": "s1", "event": {"seq": seq, "timestamp": ts, "type": t, "payload": p}})
}

fn run(b: &V4Bridge, v: Value) -> Vec<Delta> {
    b.map(&v, 1, None).map(|x| x.1.into_iter().flatten().collect()).unwrap_or_default()
}

fn headers(d: &[Delta]) -> Vec<(bool, Value)> {
    // (upserted?, row)
    d.iter()
        .filter_map(|x| match x {
            Delta::RowAppended { row } if row.kind == RowKind::TurnHeader => Some((false, Value::Object(row.rest.clone()))),
            Delta::RowUpserted { row } if row.kind == RowKind::TurnHeader => Some((true, Value::Object(row.rest.clone()))),
            _ => None,
        })
        .collect()
}

#[test]
fn a_turn_appends_one_header_and_closes_it_with_its_end_state() {
    let b = V4Bridge::new();
    let start = run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let h = headers(&start);
    assert_eq!(h.len(), 1, "one header at turn.started: {start:?}");
    assert!(!h[0].0, "appended, not upserted");
    assert_eq!(h[0].1["state"], "running", "{}", h[0].1);
    assert_eq!(h[0].1["startedAt"], 1_000, "{}", h[0].1);
    assert_eq!(h[0].1["turnIndex"], 1, "{}", h[0].1);
    let rid = h[0].1["rowId"].clone();

    let done = run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 7_500, "response": "ok"})));
    let h = headers(&done);
    assert_eq!(h.len(), 1, "one upsert on close: {done:?}");
    assert!(h[0].0, "upserted");
    assert_eq!(h[0].1["rowId"], rid, "the same row, not a second one: {}", h[0].1);
    assert_eq!(h[0].1["state"], "completedSuccess", "{}", h[0].1);
    assert_eq!(h[0].1["startedAt"], 1_000, "{}", h[0].1);
    assert_eq!(h[0].1["endedAt"], 9_000, "{}", h[0].1);
    assert_eq!(h[0].1["durationMs"], 7_500, "the engine's own measure wins: {}", h[0].1);
}

#[test]
fn a_failed_turn_header_reads_failed_and_still_carries_both_ends() {
    let b = V4Bridge::new();
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.error", 2, 4_000, json!({"error": "boom", "errorKind": "provider", "errorRetryable": true, "errorPermanent": false})));
    let h = headers(&d);
    assert_eq!(h.len(), 1, "{d:?}");
    assert_eq!(h[0].1["state"], "failed", "the value the controller maps to WorkedTurnEnd.failed: {}", h[0].1);
    assert_eq!(h[0].1["endedAt"], 4_000, "{}", h[0].1);
    assert_eq!(h[0].1["durationMs"], 3_000, "from the two ends when the wire sends none: {}", h[0].1);
}

#[test]
fn an_interrupted_turn_header_reads_completed_interrupted() {
    let b = V4Bridge::new();
    run(&b, ev("turn.started", 1, 2_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.interrupted", 2, 2_500, json!({})));
    let h = headers(&d);
    assert_eq!(h[0].1["state"], "completedInterrupted", "{:?}", h);
    assert_eq!(h[0].1["durationMs"], 500, "{:?}", h);
}

#[test]
fn a_second_close_for_the_same_turn_cannot_append_a_duplicate_header() {
    let b = V4Bridge::new();
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 8_000})));
    // a repeated close (a replayed event, a duplicate emit) must not produce a second row for one turn
    let again = run(&b, ev("turn.completed", 3, 9_100, json!({"duration": 8_100})));
    assert!(headers(&again).is_empty(), "no second header row for one turn: {again:?}");
}

#[test]
fn the_next_turn_gets_its_own_header() {
    let b = V4Bridge::new();
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "one"})));
    run(&b, ev("turn.completed", 2, 2_000, json!({"duration": 1_000})));
    let d = run(&b, ev("turn.started", 3, 3_000, json!({"turnId": "t2", "input": "two"})));
    let h = headers(&d);
    assert_eq!(h.len(), 1, "{d:?}");
    assert_eq!(h[0].1["turnId"], "t2", "the new turn's id: {}", h[0].1);
    assert_eq!(h[0].1["turnIndex"], 2, "and its index: {}", h[0].1);
    assert_eq!(h[0].1["state"], "running", "{}", h[0].1);
}
