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
