//! A compaction must name its own boundary, so the two logs can be reconciled.
//!
//! `events.jsonl` is the append-only history and is never rewritten; `messages.jsonl` is the current
//! transcript and compaction replaces it. They disagree by design after a compaction, and the only thing
//! that made reconciling them impossible was that `compact.completed` did not say which message is the
//! summary or which message became the surviving head. It says both now.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn session(steps: Vec<Vec<ModelEvent>>) -> (tempfile::TempDir, Engine, String) {
    let d = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), model, Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (d, e, id)
}

#[test]
fn compact_completed_names_the_summary_and_the_surviving_head() {
    let mut steps: Vec<Vec<ModelEvent>> = (0..8).map(|i| vec![ModelEvent::Text(format!("answer {i}"))]).collect();
    steps.push(vec![ModelEvent::Text("the summary".into())]); // the compaction call itself
    let (d, e, id) = session(steps);
    for i in 0..8 {
        e.handle("session/send", json!({"sessionId": id, "text": format!("turn {i}")})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)), "turn {i} did not finish");
    }
    let v = e.handle("session/compact", json!({"sessionId": id})).expect("compaction runs");
    assert_eq!(v["compacted"], json!(true), "{v}");
    let summary_id = v["summaryId"].as_str().expect("summaryId on compact.completed").to_string();
    let keep_from = v["keepFrom"].as_str().expect("keepFrom on compact.completed").to_string();

    // The summary id must name a real row in the transcript, and that row must carry the same keepFrom.
    let msgs = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let arr = msgs
        .as_array()
        .cloned()
        .or_else(|| msgs.get("messages").and_then(|m| m.as_array()).cloned())
        .unwrap_or_default();
    let summary = arr
        .iter()
        .find(|m| m["id"] == json!(summary_id))
        .unwrap_or_else(|| panic!("no message with id {summary_id} in the transcript"));
    assert_eq!(summary["kind"], json!("compactSummary"), "{summary}");
    assert_eq!(summary["keepFrom"], json!(keep_from), "the event and the row must name the same head: {summary}");
    assert!(arr.iter().any(|m| m["id"] == json!(keep_from)), "keepFrom must be a message that survived the rewrite");

    // And the event log carries it: a reader of events.jsonl alone can name the boundary.
    let ev = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    let done = ev["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| {
            let k = x["payload"]["kind"].as_str().or_else(|| x["kind"].as_str()).unwrap_or("");
            k == "compact_completed" || k == "compact.completed"
        })
        .cloned()
        .unwrap_or_else(|| panic!("no compact.completed event: {ev}"));
    let detail = if done["payload"]["detail"].is_object() { &done["payload"]["detail"] } else { &done["payload"] };
    assert_eq!(detail["summaryId"], json!(summary_id), "{done}");
    assert_eq!(detail["keepFrom"], json!(keep_from), "{done}");
    let _ = d;
}

/// The badge reads `usage.contextWindow`. A compaction rewrites the view, so the fill the provider last
/// billed describes a context that no longer exists; the engine must say so on the wire, tagged as an
/// estimate, or the ring keeps asserting a full context that was just emptied. What this breaks to
/// fail: the behaviour before the fix, where `compact.completed` was the last word and the badge kept
/// the pre-compaction number until the next provider request.
#[test]
fn a_compaction_republishes_the_fill_it_rewrote() {
    let mut steps: Vec<Vec<ModelEvent>> = (0..8).map(|i| vec![ModelEvent::Text(format!("answer {i}"))]).collect();
    steps.push(vec![ModelEvent::Text("the summary".into())]);
    let (d, e, id) = session(steps);
    for i in 0..8 {
        e.handle("session/send", json!({"sessionId": id, "text": format!("turn {i}")})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)), "turn {i} did not finish");
    }
    let v = e.handle("session/compact", json!({"sessionId": id})).expect("compaction runs");
    let after = v["estimatedTokensAfter"].as_u64().expect("estimatedTokensAfter on compact.completed");

    let ev = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    let est = ev["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| {
            let k = x["payload"]["kind"].as_str().or_else(|| x["kind"].as_str()).unwrap_or("");
            k == "context_estimate" || k == "context.estimate"
        })
        .cloned()
        .unwrap_or_else(|| panic!("no context.estimate event after the compaction: {ev}"));
    let p = if est["payload"]["detail"].is_object() { &est["payload"]["detail"] } else { &est["payload"] };
    assert_eq!(p["usedTokens"], json!(after), "the fill the engine published is the one it just measured: {est}");
    assert_eq!(p["source"], json!("estimate"), "and it is tagged so it cannot pass as a provider count: {est}");
    let _ = d;
}
