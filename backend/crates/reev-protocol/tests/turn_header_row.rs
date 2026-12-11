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

// ---- the turn's own changes, measured through the real recorder -------------------------------

fn bridge_over(rec: std::sync::Arc<reev_agent_tools::change_log::ChangeRecorder>) -> V4Bridge {
    let r = rec.clone();
    let hook: reev_protocol::hub::TurnChangesFn = std::sync::Arc::new(move |sid: &str, t: Option<&str>| {
        r.turn_changes_payload(sid, t).map_err(|e| ("fault.turnChanges.encode".to_string(), e))
    });
    V4Bridge::new().with_turn_changes(Some(hook))
}

/// A real file edit through the recorder, and the header row carries what the edit actually did.
#[test]
fn a_turn_that_edited_a_file_carries_its_measured_changes() {
    use reev_agent_tools::ports::FileHistoryPort;
    let dir = tempfile::tempdir().unwrap();
    let ws = dir.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let f = ws.join("a.txt");
    std::fs::write(&f, "one\n").unwrap();
    let rec = std::sync::Arc::new(reev_agent_tools::change_log::ChangeRecorder::new(dir.path().join("sessions")));

    // Exactly what the write tools do around an edit.
    FileHistoryPort::before_edit(&*rec, "s1", "t1", &ws, std::slice::from_ref(&f)).unwrap();
    std::fs::write(&f, "one\ntwo\n").unwrap();
    FileHistoryPort::after_edit(&*rec, "s1", "t1", &ws, std::slice::from_ref(&f)).unwrap();

    let b = bridge_over(rec);
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 7_500, "response": "ok"})));
    let h = headers(&d);
    assert_eq!(h.len(), 1, "{d:?}");
    let fc = &h[0].1["fileChanges"];
    assert_eq!(fc["files"], 1, "one file changed: {fc}");
    assert_eq!(fc["additions"], 1, "the edit added one line: {fc}");
    assert_eq!(fc["deletions"], 0, "{fc}");
    assert_eq!(fc["state"], "applied", "{fc}");
    assert_eq!(fc["items"][0]["path"], "a.txt", "{fc}");
    assert_eq!(fc["items"][0]["additions"], 1, "{fc}");
}

/// A turn with no edits carries no field at all. Zeros are what a client renders as "0 files
/// changed", which is a claim; an absent field draws nothing, which is the truth here.
#[test]
fn a_turn_with_no_edits_carries_no_field_rather_than_zeros() {
    let dir = tempfile::tempdir().unwrap();
    let rec = std::sync::Arc::new(reev_agent_tools::change_log::ChangeRecorder::new(dir.path().join("sessions")));
    let b = bridge_over(rec);
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 7_500, "response": "ok"})));
    let h = headers(&d);
    assert_eq!(h.len(), 1, "{d:?}");
    assert!(h[0].1.get("fileChanges").is_none(), "absent, not zeros: {}", h[0].1);
}

// ---- canRewindFiles: whether the header says a rewind is possible -------------------------------

fn bridge_with_rewind(
    rec: std::sync::Arc<reev_agent_tools::change_log::ChangeRecorder>,
    can: bool,
) -> V4Bridge {
    let r = rec.clone();
    let hook: reev_protocol::hub::TurnChangesFn = std::sync::Arc::new(move |sid: &str, t: Option<&str>| {
        r.turn_changes_payload(sid, t).map_err(|e| ("fault.turnChanges.encode".to_string(), e))
    });
    let answer: reev_protocol::hub::CanRewindFilesFn = std::sync::Arc::new(move || can);
    V4Bridge::new().with_turn_changes(Some(hook)).with_can_rewind_files(Some(answer))
}

/// A turn that edited one file, closed, with the store answer given by `can`.
fn closed_header_with_edit(can: bool) -> Value {
    use reev_agent_tools::ports::FileHistoryPort;
    let dir = tempfile::tempdir().unwrap();
    let ws = dir.path().join("ws");
    std::fs::create_dir_all(&ws).unwrap();
    let f = ws.join("a.txt");
    std::fs::write(&f, "one\n").unwrap();
    let rec = std::sync::Arc::new(reev_agent_tools::change_log::ChangeRecorder::new(dir.path().join("sessions")));
    FileHistoryPort::before_edit(&*rec, "s1", "t1", &ws, std::slice::from_ref(&f)).unwrap();
    std::fs::write(&f, "one\ntwo\n").unwrap();
    FileHistoryPort::after_edit(&*rec, "s1", "t1", &ws, std::slice::from_ref(&f)).unwrap();
    let b = bridge_with_rewind(rec, can);
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 7_500, "response": "ok"})));
    headers(&d)[0].1.clone()
}

#[test]
fn a_finished_turn_that_changed_files_can_be_rewound_when_the_store_opened() {
    let h = closed_header_with_edit(true);
    assert_eq!(h["actions"]["canRewindFiles"], true, "the header claims the capability: {h}");
    assert_eq!(h["fileChanges"]["state"], "applied", "the state the claim is computed from: {h}");
}

#[test]
fn the_same_turn_is_not_rewindable_when_the_store_could_not_open() {
    let h = closed_header_with_edit(false);
    assert!(h.get("actions").is_none(), "no capability claimed when the store never opened: {h}");
    assert!(h.get("fileChanges").is_some(), "and the turn's changes are still reported: {h}");
}

#[test]
fn a_turn_that_changed_nothing_is_not_rewindable_even_with_the_store_open() {
    let dir = tempfile::tempdir().unwrap();
    let rec = std::sync::Arc::new(reev_agent_tools::change_log::ChangeRecorder::new(dir.path().join("sessions")));
    let b = bridge_with_rewind(rec, true);
    run(&b, ev("turn.started", 1, 1_000, json!({"turnId": "t1", "input": "hi"})));
    let d = run(&b, ev("turn.completed", 2, 9_000, json!({"duration": 7_500})));
    let h = headers(&d)[0].1.clone();
    assert!(h.get("actions").is_none(), "nothing to rewind is not a rewindable turn: {h}");
}
