//! The instrument, run against the real store: a capped tool result is attributed to the writer that holds
//! it, to the byte, and to no other writer.
//!
//! This is the local half of the question the on-device build answers. `docs/disk-growth.md` measured what
//! the engine's writers do with a 10 MB Bash result off-device; what it could not do was say, on a phone,
//! which of the five paths grew. The ledger is that measurement. Here it runs over a real `FileStore`, so
//! what it attributes is the store's own bytes and not a synthetic shape that happens to look like them.

use reev_agent_core::store::{FileStore, SessionStore};
use reev_agent_core::types::{Event, Message};
use reev_hub::growth::{GrowthLedger, GrowthPaths};
use std::time::{Duration, Instant};

/// `MAX_CAPTURE_BYTES` (`reev-agent-tools/src/bash.rs:15`): the largest single Bash result the engine keeps.
const TOOL_RESULT_BYTES: usize = 10 * 1024 * 1024;

#[test]
fn a_capped_tool_result_lands_on_the_sessions_row_and_on_no_other() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let sessions = root.join("agent").join("sessions");
    std::fs::create_dir_all(sessions.join("s1")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let store = FileStore::new(&sessions).unwrap();

    let ledger = GrowthLedger::new(GrowthPaths::for_device(root, &root.join("cache")));
    let t0 = Instant::now();
    ledger.sample(t0);

    // One turn's worth of what the engine writes: the message log and the event log, each carrying the same
    // tool result. Two copies is the amplification the analysis measured, and it is the store that does it.
    let payload = "a".repeat(TOOL_RESULT_BYTES);
    store.append_message("s1", &Message::user(&payload, None)).unwrap();
    let ev = Event { seq: 1, ts: 0, kind: "tool_result".to_string(), data: serde_json::json!({ "output": payload }) };
    store.append_event("s1", &ev).unwrap();

    let snap = ledger.sample(t0 + Duration::from_secs(20));
    let on_disk = std::fs::metadata(sessions.join("s1").join("messages.jsonl")).unwrap().len()
        + std::fs::metadata(sessions.join("s1").join("events.jsonl")).unwrap().len();
    let row = snap.writers.iter().find(|w| w.name == "sessions").unwrap();

    assert_eq!(row.delta_bytes, on_disk as i64, "the row is the store's own bytes, not an estimate");
    assert_eq!(row.added_bytes, on_disk);
    assert_eq!(row.reclaimed_bytes, 0);
    assert_eq!(row.rate_bps, on_disk / 20, "the rate is the delta over the window");
    assert_eq!(snap.top.as_deref(), Some("sessions"));
    for other in snap.writers.iter().filter(|w| w.name != "sessions") {
        assert_eq!(other.delta_bytes, 0, "{} did not write a byte", other.name);
    }

    // The number a reader of the document gets, printed so a lane can quote it instead of re-deriving it.
    let ratio = on_disk as f64 / TOOL_RESULT_BYTES as f64;
    println!(
        "payload={TOOL_RESULT_BYTES} on_disk={on_disk} ratio={ratio:.2} rate_bps={} sample_ms={}",
        row.rate_bps, snap.sample_ms
    );
    assert!((1.9..2.4).contains(&ratio), "two JSON copies of the result, as docs/disk-growth.md measured: {ratio}");
}

#[test]
fn a_burst_that_stops_is_still_named_after_the_window_it_happened_in() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let spill = root.join("rows-spill");
    std::fs::create_dir_all(&spill).unwrap();
    let ledger = GrowthLedger::new(GrowthPaths::for_device(root, &root.join("cache")));
    let t0 = Instant::now();
    ledger.sample(t0);
    std::fs::write(spill.join("rows.jsonl"), vec![b'x'; 4 * 1024 * 1024]).unwrap();
    let burst = ledger.sample(t0 + Duration::from_secs(20));
    assert_eq!(burst.burst.as_deref(), Some("rows-spill"));
    assert_eq!(burst.burst_rate_bps, 4 * 1024 * 1024 / 20);

    // The next window is quiet, and the burst is still in the document: a single snapshot of "what is growing
    // now" would have lost it, and a burst that fills the disk is over long before anyone looks.
    let quiet = ledger.sample(t0 + Duration::from_secs(40));
    assert_eq!(quiet.burst, None, "nothing grew in this window");
    assert_eq!(quiet.top.as_deref(), Some("rows-spill"));
    assert_eq!(quiet.top_rate_bps, 4 * 1024 * 1024 / 20);
    let row = quiet.writers.iter().find(|w| w.name == "rows-spill").unwrap();
    assert_eq!(row.added_bytes, 4 * 1024 * 1024);
}
