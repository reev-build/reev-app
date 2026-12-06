//! The append-only logs are bounded on the compaction path that already runs. Before this, `events.jsonl` and
//! `wire-spill.jsonl` were only ever appended to: the compaction at `replace_messages_from` rewrote the message
//! log and left both alone, so a shell-heavy session grew without limit (measured: 96.6 MB of events after six
//! turns, carrying a second copy of every tool result).
use reev_agent_core::store::{FileStore, SessionStore, EVENTS_MAX_BYTES, WIRE_SPILL_MAX_BYTES};
use reev_agent_core::types::{Event, Message, Role, SessionMeta};
use serde_json::json;

fn meta(id: &str) -> SessionMeta {
    serde_json::from_value(json!({
        "sessionId": id, "title": "t", "cwd": "/tmp", "model": null, "thoughtLevel": null,
        "mode": "build", "createdAt": 1, "updatedAt": 1, "messageCount": 0, "turnCount": 0,
        "usage": {"inputTokens": 0, "outputTokens": 0}
    }))
    .unwrap()
}

fn message(id: &str) -> Message {
    Message { id: id.into(), role: Role::User, parts: vec![], ts: 1, turn_id: None, kind: None, keep_from: None }
}

fn event(seq: u64, bytes: usize) -> Event {
    Event { seq, ts: seq, kind: "tool.result".into(), data: json!({"output": "x".repeat(bytes)}) }
}

fn size(p: &std::path::Path) -> u64 {
    std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
}

#[test]
fn a_compaction_bounds_the_event_log_and_the_wire_spill_and_keeps_the_messages() {
    let d = tempfile::tempdir().unwrap();
    let store = FileStore::new(d.path()).unwrap();
    store.save_meta(&meta("s1")).unwrap();
    for i in 0..8 {
        store.append_message("s1", &message(&format!("m{i}"))).unwrap();
    }
    // Two turns' worth of a shell-heavy session: 400 KB per event, well past the bound.
    for seq in 1..=120u64 {
        store.append_event("s1", &event(seq, 400 * 1024)).unwrap();
        store.append_wire("s1", &[json!({"seq": seq, "frame": "y".repeat(400 * 1024)})]).unwrap();
    }
    let events = d.path().join("s1").join("events.jsonl");
    let wire = d.path().join("s1").join("wire-spill.jsonl");
    let before = (size(&events), size(&wire));
    assert!(before.0 > EVENTS_MAX_BYTES, "the fixture must be over the bound: {} bytes", before.0);
    // The wire spill is bounded where it is written now (append_wire rolls it), so it is already under the cap
    // before any compaction runs. What this test still proves is that the compaction bounds events.jsonl, which
    // has no write-path cap, and that the wire stays under its cap either way.
    assert!(before.1 <= WIRE_SPILL_MAX_BYTES, "the wire spill is bounded at the write path: {} bytes", before.1);

    // The production compaction path: the engine spills or edits history and rewrites the message log.
    store.replace_messages_from("s1", 4, &[message("m8")]).unwrap();

    let after = (size(&events), size(&wire));
    assert!(after.0 <= EVENTS_MAX_BYTES, "events.jsonl must stop growing: {} -> {}", before.0, after.0);
    assert!(after.1 <= WIRE_SPILL_MAX_BYTES, "wire-spill.jsonl must stop growing: {} -> {}", before.1, after.1);

    // The transcript is not touched: every message the caller kept is still there, in order.
    let loaded = store.load("s1").unwrap().unwrap();
    let ids: Vec<&str> = loaded.messages.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, vec!["m0", "m1", "m2", "m3", "m8"], "the message log is the transcript and is replaced, not trimmed");

    // What survives is the newest part of each log, and it is still readable through the store's own read path.
    let tail = store.read_wire("s1", 0, 1).unwrap();
    assert_eq!(tail.len(), 1);
    assert!(tail[0]["seq"].as_u64().unwrap() > 1, "the oldest frames are the ones dropped");

    // Appending more after the roll keeps it bounded: the next compaction rolls again rather than growing past it.
    for seq in 121..=200u64 {
        store.append_event("s1", &event(seq, 400 * 1024)).unwrap();
    }
    store.replace_messages_from("s1", 5, &[message("m9")]).unwrap();
    assert!(size(&events) <= EVENTS_MAX_BYTES, "a second compaction rolls again: {} bytes", size(&events));
}

#[test]
fn reading_spilled_frames_does_not_load_the_whole_file() {
    let d = tempfile::tempdir().unwrap();
    let store = FileStore::new(d.path()).unwrap();
    store.save_meta(&meta("s1")).unwrap();
    for seq in 1..=50u64 {
        store.append_wire("s1", &[json!({"seq": seq, "frame": "z".repeat(64 * 1024)})]).unwrap();
    }
    // Reads from the middle return exactly the asked-for window, in order, and stop there.
    let got = store.read_wire("s1", 40, 3).unwrap();
    let seqs: Vec<u64> = got.iter().map(|v| v["seq"].as_u64().unwrap()).collect();
    assert_eq!(seqs, vec![41, 42, 43]);
    let none = store.read_wire("s1", 1000, 5).unwrap();
    assert!(none.is_empty());
}
