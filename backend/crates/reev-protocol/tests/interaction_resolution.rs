//! A question's outcome has to reach the client, not just the prompt's disappearance.
//!
//! The engine answers an unanswered question itself at its own deadline and marks the resolution
//! (`reason: "auto-resolution"`, engine.rs:3664). A client that only sees the entry leave
//! `pendingInteractions` shows an empty answer it cannot tell from one the person gave, which is an
//! answer nobody gave reading as one somebody did.
use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};
use std::time::Instant;

fn publisher(sid: &str) -> ConversationPublisher {
    ConversationPublisher::new(SessionSeed::empty(sid), "test".into(), PublisherOptions::default())
}

fn apply(b: &V4Bridge, p: &mut ConversationPublisher, e: &Value) {
    if let Some((_, batches)) = b.map(e, p.next_row_id(), None) {
        for batch in batches {
            let _ = p.ingest(batch, false, Instant::now());
        }
    }
}

fn ev(ty: &str, seq: u64, payload: Value) -> Value {
    json!({"sessionId": "s1", "event": {"type": ty, "seq": seq, "timestamp": 1_000 + seq, "payload": payload}})
}

fn asked(b: &V4Bridge, p: &mut ConversationPublisher) {
    apply(b, p, &ev("userInput.requested", 1, json!({"requestId": "r1", "prompt": "Which branch?"})));
    assert_eq!(p.snapshot().state["pendingInteractions"].as_array().map(|a| a.len()), Some(1), "the question is pending");
}

#[test]
fn the_countdown_reaches_the_pending_item_where_the_client_reads_it() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    // The engine's event carries the clock beside the prompt (engine.rs request_user_input).
    apply(&b, &mut p, &ev("userInput.requested", 1, json!({"requestId": "r1", "prompt": "Which branch?",
        "autoResolution": {"state": "hiddenGrace", "startedAt": 1000, "visibleAt": 61000, "deadlineAt": 301000}})));
    let st = Value::Object(p.snapshot().state.clone());
    let item = &st["pendingInteractions"][0];
    // A sibling of payload, which is where the client reads it (interactions.dart:46-50), and the
    // deadline is the field the badge has nothing to ring against without.
    assert_eq!(item["autoResolution"]["state"], json!("hiddenGrace"), "{item}");
    assert_eq!(item["autoResolution"]["visibleAt"], json!(61000), "{item}");
    assert_eq!(item["autoResolution"]["deadlineAt"], json!(301000), "{item}");
    assert!(item["payload"]["autoResolution"].is_null(), "it is not inside payload: {item}");
}

#[test]
fn a_question_without_a_clock_projects_a_null_one_rather_than_no_key() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    asked(&b, &mut p);
    let st = Value::Object(p.snapshot().state.clone());
    assert!(st["pendingInteractions"][0]["autoResolution"].is_null(), "no clock is a null, not a missing key: {st}");
}

#[test]
fn a_phase_change_moves_the_clock_on_the_pending_item() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    apply(&b, &mut p, &ev("userInput.requested", 1, json!({"requestId": "r1", "prompt": "Which branch?",
        "autoResolution": {"state": "hiddenGrace", "startedAt": 1000, "visibleAt": 61000, "deadlineAt": 301000}})));
    // The grace ends: the ring has to start moving, and the item is where the client reads the clock.
    apply(&b, &mut p, &ev("userInput.autoResolution", 2, json!({"requestId": "r1",
        "autoResolution": {"state": "visibleCountdown", "startedAt": 1000, "visibleAt": 61000, "deadlineAt": 301000}})));
    let st = Value::Object(p.snapshot().state.clone());
    assert_eq!(st["pendingInteractions"][0]["autoResolution"]["state"], json!("visibleCountdown"), "{st}");
    // A snooze takes the same path, and isSnoozed reads this exact field.
    apply(&b, &mut p, &ev("userInput.autoResolution", 3, json!({"requestId": "r1",
        "autoResolution": {"state": "snoozed", "startedAt": 1000, "snoozedAt": 5000}})));
    let st = Value::Object(p.snapshot().state.clone());
    let item = &st["pendingInteractions"][0];
    assert_eq!(item["autoResolution"]["state"], json!("snoozed"), "{st}");
    assert_eq!(item["autoResolution"]["snoozedAt"], json!(5000), "{st}");
    // The item is refreshed, not duplicated, and a change for an unknown id changes nothing.
    assert_eq!(st["pendingInteractions"].as_array().map(|a| a.len()), Some(1), "{st}");
    apply(&b, &mut p, &ev("userInput.autoResolution", 4, json!({"requestId": "other",
        "autoResolution": {"state": "snoozed", "startedAt": 1, "snoozedAt": 2}})));
    let st = Value::Object(p.snapshot().state.clone());
    assert_eq!(st["pendingInteractions"][0]["autoResolution"]["state"], json!("snoozed"), "{st}");
    assert_eq!(st["pendingInteractions"][0]["autoResolution"]["snoozedAt"], json!(5000), "unchanged: {st}");
}

#[test]
fn an_auto_resolved_question_carries_its_reason_into_the_projection() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    asked(&b, &mut p);
    apply(&b, &mut p, &ev("userInput.resolved", 2, json!({"requestId": "r1", "value": {"answers": {}}, "cancelled": false, "reason": "auto-resolution"})));
    let st = Value::Object(p.snapshot().state.clone());
    assert_eq!(st["pendingInteractions"].as_array().map(|a| a.len()), Some(0), "the prompt is gone: {st}");
    assert_eq!(st["resolvedInteraction"]["reason"], json!("auto-resolution"), "the client is told why: {st}");
    assert_eq!(st["resolvedInteraction"]["interactionId"], json!("r1"), "{st}");
}

#[test]
fn a_real_answer_leaves_no_reason_behind() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    asked(&b, &mut p);
    // First an auto-resolution, then a question the person answered: the second must not inherit the
    // first one's reason.
    apply(&b, &mut p, &ev("userInput.resolved", 2, json!({"requestId": "r1", "value": {"answers": {}}, "cancelled": false, "reason": "auto-resolution"})));
    apply(&b, &mut p, &ev("userInput.requested", 3, json!({"requestId": "r2", "prompt": "And now?"})));
    apply(&b, &mut p, &ev("userInput.resolved", 4, json!({"requestId": "r2", "value": {"answers": {"q": "a"}}, "cancelled": false})));
    let st = Value::Object(p.snapshot().state.clone());
    assert!(st["resolvedInteraction"].is_null(), "an answer somebody gave carries no reason: {st}");
}
