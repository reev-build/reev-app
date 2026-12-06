//! The resident-set ceiling: one target, one test.
//!
//! This test was split out of the old shared soak binary on purpose. Its ceiling
//! is a whole-process measurement, so the process it used to share with sibling
//! tests carried their allocations too, and a ceiling that holds when the test
//! runs alone could fail beside them. Run alone it peaks at ~32.3 MB on this box.
//! THE CEILING IS A WHOLE-PROCESS MEASUREMENT, THEREFORE THIS TARGET HOLDS
//! EXACTLY ONE TEST AND NOTHING ELSE MAY BE ADDED TO IT - a second test here
//! re-creates the false red this split removed. Put new soak cases in their own
//! target.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

mod soak_common;

use soak_common::{run, Echo};

#[test]
fn ten_thousand_turns_stay_bounded_and_reload_identically() {
    let n = 10_000;
    let d = std::env::temp_dir().join(format!("soak10k-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (e, id, m, marks) = run(n, Arc::new(FileStore::new(&d).unwrap()));
    eprintln!("10k: rss_kb={marks:?} max_req_msgs={}", m.max_msgs.lock().unwrap());
    // 1. compaction keeps the model-facing view small however long the session is
    let max_msgs = *m.max_msgs.lock().unwrap();
    assert!(max_msgs < 150, "request history stays bounded: max request history {max_msgs} messages, bound < 150");
    // 2. wire rows: the replay is the spill's bounded tail plus the resident window, served without gaps.
    // The spill is bounded on purpose (WIRE_SPILL_MAX_BYTES): a long session cannot replay from seq 1, so
    // the response says where its window starts (firstSeq) instead of letting the client guess. What must
    // hold is that every frame the engine still has is served, in order, with no holes and no corrupt line.
    let resp = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 1_000_000})).unwrap();
    let all = resp["events"].as_array().unwrap().clone();
    let first_seq = resp["firstSeq"].as_u64().expect("the replay states its floor");
    let event_seq = resp["eventSeq"].as_u64().expect("the replay states the newest seq");
    assert_eq!(resp["unparsed"].as_u64().unwrap_or(0), 0, "no line of the spill is corrupt: unparsed={}", resp["unparsed"]);
    assert!(!all.is_empty(), "the replay is not empty: {} events served from firstSeq={first_seq} to eventSeq={event_seq}, bound >= 1", all.len());
    assert_eq!(all.first().unwrap()["seq"].as_u64().unwrap(), first_seq, "the window starts at firstSeq");
    assert_eq!(all.last().unwrap()["seq"].as_u64().unwrap(), event_seq, "the window ends at eventSeq");
    assert!(first_seq > 1, "at 10k turns the spill has rolled, so the floor is above 1: firstSeq={first_seq}, bound > 1");
    for (i, w) in all.iter().enumerate() {
        assert_eq!(w["seq"].as_u64().unwrap(), first_seq + i as u64, "contiguous wire seq at {i}");
    }
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["runtime"]["eventSeq"].as_u64().unwrap(), event_seq);
    // the transcript is the record, and it is complete: every turn is still there, first one included
    let hist = e.handle("session/messages", json!({"sessionId": id, "limit": 1_000_000})).unwrap();
    let total = hist["total"].as_u64().unwrap_or(0);
    assert!(total >= 2 * n as u64, "the transcript keeps at least two rows per turn: total={total}, bound >= {}", 2 * n as u64);
    // Every turn by index, not by count. A count floor with slack is a coincidence detector: the real
    // total is about 20_833 against a 20_000 floor, so removing a whole turn (two rows) leaves it green.
    // A missing index cannot be absorbed by slack, so this is what rejects a run that dropped a turn.
    let turns: Vec<u64> = hist["messages"].as_array().unwrap().iter()
        .filter(|m| m["role"] == "user")
        .filter_map(|m| m["parts"][0]["text"].as_str())
        .filter_map(|t| t.strip_prefix("رسالة رقم "))
        .filter_map(|rest| rest.split(' ').next())
        .filter_map(|d| d.parse::<u64>().ok())
        .collect();
    if turns != (0..n as u64).collect::<Vec<_>>() {
        let first_bad = turns.iter().enumerate().find(|(i, t)| **t != *i as u64);
        panic!("every turn is in the transcript, in order: {} of {n} turns present, total rows {total}, first mismatch {first_bad:?}", turns.len());
    }
    let first_text = hist["messages"].as_array().unwrap().iter()
        .filter(|m| m["role"] == "user")
        .filter_map(|m| m["parts"][0]["text"].as_str())
        .any(|t| t.starts_with("رسالة رقم 0 "));
    assert!(first_text, "the first turn is still in the transcript");
    // 3. resident memory: the set stops growing, and the end of the run is flat.
    //
    // The per-turn rate is printed but not asserted: RSS moves in allocator-arena steps, so a
    // two-point rate measures where the steps landed inside its window, not growth. The same code
    // read 1.67 KB/turn at 94f791ab (failing), 0.83 at 258f3adf (passing) and 1.67 at f4c856af
    // (printed only). The number never changed; only its window did.
    let per_turn_kb = marks[19].saturating_sub(marks[9]) as f64 / (n as f64 * 0.5);
    let resident = e.resident_rows(&id);
    assert!(resident < 1000, "resident rows capped: {resident} rows resident, bound < 1000");
    // A ceiling on the last sample, not on a delta. The final RSS is the quantity that is stable
    // across runs (44_812, 44_540 and 43_088 kB in the three traces) where a delta from any sample
    // index is not: the same code measured 10_160 kB from marks[4] on one run and 22_016 kB on the
    // next, because the arena steps landed before or after that sample. An envelope anchored to a
    // sample index bounds the allocator's step timing, not the app.
    //
    // The bound is derived, not chosen. The largest single allocator step in these traces is
    // 9_252 kB (27_224 -> 36_476 at f4c856af) and the largest final sample is 44_812 kB, so 60_000
    // tolerates one more step of that size (54_064) and fails on two (63_316).
    const RSS_CEILING_KB: u64 = 60_000;
    let final_kb = marks[19];
    let spread_kb = marks[19].saturating_sub(marks[4]);
    assert!(
        final_kb < RSS_CEILING_KB,
        "resident set {final_kb} kB is at or above the {} kB ceiling (marks[4]={} kB, marks[19]={final_kb} kB, spread marks[19]-marks[4]={spread_kb} kB, per-turn {per_turn_kb:.2} KB/turn): {marks:?}",
        RSS_CEILING_KB,
        marks[4]
    );
    // Burst detector, not a leak detector. Each assertion in this block measures a different thing:
    // RSS_CEILING_KB bounds absolute size, and this one bounds a late burst - a step that arrives
    // after 7500 warm turns. Neither substitutes for the other. The per-turn rate above is printed
    // and deliberately not asserted (see the note above it: a two-point rate measures where the
    // allocator's steps landed inside the window, not growth).
    //
    // The bound is derived from measurement, not chosen. Across twelve runs on this box - six before
    // the soak split, six after - the largest tail spread was 4_388 kB, and that was one ~4 MB
    // allocator step landing inside the last five samples, not a climb: the ten samples before it
    // sat flat. 6_000 kB is 1.4x that worst observed spread - enough that allocator granularity
    // alone cannot fail the run, tight enough that a second step of the same size in the same tail
    // still does.
    //
    // What this bound does NOT catch: a slow climb. A steady 1.5 KB/turn over 10_000 turns is 15 MB,
    // which lands under the 60_000 kB ceiling and reads as a flat tail here. That is why the ceiling
    // is the leak detector and this is not; catching a slow climb needs a rate measured over a wider
    // window than any single sample pair, which is a different test, not a tighter bound here.
    //
    // The measured spread is printed on every run, pass or fail, so the bound can be re-derived from
    // data rather than raised the first time it fires.
    const RSS_TAIL_SPREAD_KB: u64 = 6_000;
    let tail = &marks[marks.len() * 3 / 4..];
    let tail_spread_kb = tail.iter().max().unwrap().saturating_sub(*tail.iter().min().unwrap());
    // Printed on every run, not only on failure: the three numbers a reader needs to re-derive both
    // bounds. libtest captures it on a passing run unless the target is invoked with --nocapture.
    eprintln!(
        "rss: final={final_kb} kB ceiling={RSS_CEILING_KB} kB | tail_spread={tail_spread_kb} kB bound=6_000 kB | spread_marks4_19={spread_kb} kB per_turn={per_turn_kb:.2} KB/turn"
    );
    assert!(
        tail_spread_kb < RSS_TAIL_SPREAD_KB,
        "resident set still moving at the end: {tail_spread_kb} kB across the last {} samples, bound {RSS_TAIL_SPREAD_KB} kB (marks[4]={} kB, marks[19]={} kB, spread marks[19]-marks[4]={spread_kb} kB, per-turn {per_turn_kb:.2} KB/turn): {marks:?}",
        tail.len(),
        marks[4],
        marks[19]
    );
    // 4. persistence round trip: a fresh engine on the same files sees the same history, compaction summary included
    let before = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    let e2 = Engine::new(EngineConfig::new(Arc::new(FileStore::new(&d).unwrap()), Arc::new(Echo { max_msgs: Mutex::new(0) }), Arc::new(FakeTools)));
    let after = e2.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert_eq!(before["total"], after["total"]);
    assert_eq!(before["messages"].as_array().unwrap().last(), after["messages"].as_array().unwrap().last());
    assert!(before.to_string().contains("compactSummary") || e.handle_wire("session/messages", json!({"sessionId": id})).unwrap().to_string().contains("ملخص"), "a compaction summary exists");
    let _ = std::fs::remove_dir_all(&d);
}
