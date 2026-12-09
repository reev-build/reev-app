//! Stream recovery: when the engine drops a partial answer before re-issuing the step, the row the app
//! was drawing has to leave the transcript with it. A row left behind shows a broken sentence and then
//! the recovered answer after it, with nothing saying which is real.
use reev_protocol::publisher::{ConversationPublisher, PublisherOptions, SessionSeed};
use reev_protocol::v4_bridge::V4Bridge;
use serde_json::{json, Value};
use std::time::Instant;

fn is_text(r: &reev_protocol::frame::Row) -> bool {
    serde_json::to_value(&r.kind).map(|k| k == json!("assistantText")).unwrap_or(false)
}

fn publisher(sid: &str) -> ConversationPublisher {
    ConversationPublisher::new(SessionSeed::empty(sid), "test".into(), PublisherOptions::default())
}

fn apply(b: &V4Bridge, p: &mut ConversationPublisher, e: &Value) {
    if let Some((sid, batches)) = b.map(e, p.next_row_id(), None) {
        assert_eq!(sid, "s1");
        for batch in batches {
            let _ = p.ingest(batch, false, Instant::now());
        }
    }
}

#[test]
fn a_discarded_stream_removes_the_partial_row() {
    let b = V4Bridge::new();
    let mut p = publisher("s1");
    let delta = json!({"sessionId": "s1", "event": {"type": "model.streaming", "seq": 1, "timestamp": 1_000,
        "payload": {"assistantMessageId": "m1", "kind": "text_delta", "delta": "half an ans", "done": false}}});
    apply(&b, &mut p, &delta);
    let rows = p.rows();
    assert!(
        rows.iter().any(|r| is_text(r) && r.rest.get("text") == Some(&json!("half an ans"))),
        "the partial answer has a row to remove: {rows:?}"
    );

    let discarded = json!({"sessionId": "s1", "event": {"type": "session.updated", "seq": 2, "timestamp": 2_000,
        "payload": {"kind": "message_discarded", "detail": {"turnId": "t1", "messageId": "m1", "discardedChars": 11, "discardedReasoningChars": 0}}}});
    apply(&b, &mut p, &discarded);

    let rows = p.rows();
    assert!(
        !rows.iter().any(is_text),
        "the discarded partial must not stay on screen: {rows:?}"
    );
}
