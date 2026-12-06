//! Long-session soak: resident memory must stay bounded while the history grows, compaction keeps the
//! model-facing view small, and the persisted session reloads to the same view.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok())).unwrap_or(0)
}

// RSS is process-wide: the tests of this binary must not overlap
static SERIAL: Mutex<()> = Mutex::new(());

struct Echo {
    max_msgs: Mutex<usize>,
}
impl ModelClient for Echo {
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        if last.starts_with("Summarize the conversation") {
            emit(ModelEvent::Text("ملخص قصير للمحادثة".into()));
        } else {
            let mut g = self.max_msgs.lock().unwrap();
            *g = (*g).max(req.messages.len());
            emit(ModelEvent::Text("تمام، اتعمل. ".repeat(10)));
        }
        Ok(StopReason::EndTurn)
    }
}

fn run(n: usize, store: Arc<dyn SessionStore>) -> (Engine, String, Arc<Echo>, Vec<u64>) {
    let m = Arc::new(Echo { max_msgs: Mutex::new(0) });
    let mut cfg = EngineConfig::new(store, m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(4000);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let mut marks = vec![];
    for i in 0..n {
        e.handle("session/send", json!({"sessionId": id, "text": format!("رسالة رقم {i} {}", "كلام ".repeat(20))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
        if (i + 1) % (n / 20) == 0 {
            marks.push(rss_kb());
        }
    }
    (e, id, m, marks)
}

#[test]
fn ten_thousand_turns_stay_bounded_and_reload_identically() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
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
    // Flat at the end: over the last quarter of the run the set moved 420 kB at f4c856af and 0 kB
    // at 258f3adf. A genuine climb of the size this test exists to catch - 1.5 KB/turn - is 3.75 MB
    // over that quarter, so 2 MB fails it with headroom. A single allocator step landing that late
    // would also fail, on purpose: after 7500 warm turns a new arena is worth a look, and the series
    // is in the message so a reader can tell a step from a climb. A flat tail is evidence against a
    // steady per-turn leak, not proof that nothing is retained anywhere.
    let tail = &marks[marks.len() * 3 / 4..];
    let tail_spread_kb = tail.iter().max().unwrap().saturating_sub(*tail.iter().min().unwrap());
    assert!(
        tail_spread_kb < 2_000,
        "resident set still moving at the end: {tail_spread_kb} kB across the last {} samples, bound 2_000 kB (marks[4]={} kB, marks[19]={} kB, spread marks[19]-marks[4]={spread_kb} kB, per-turn {per_turn_kb:.2} KB/turn): {marks:?}",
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

fn texts(e: &Engine, id: &str) -> Vec<(String, String)> {
    e.handle("session/messages", json!({"sessionId": id, "limit": 1_000_000})).unwrap()["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "user" && !m["parts"][0]["text"].as_str().unwrap_or("").starts_with("[Conversation summary]")).map(|m| (m["id"].as_str().unwrap().to_string(), m["parts"][0]["text"].as_str().unwrap_or("").to_string())).collect()
}

fn fresh(d: &std::path::Path) -> Engine {
    Engine::new(EngineConfig::new(Arc::new(FileStore::new(d).unwrap()), Arc::new(Echo { max_msgs: Mutex::new(0) }), Arc::new(FakeTools)))
}

#[test]
fn edit_rewind_and_compaction_work_across_the_spill_boundary() {
    let _g = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("spill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (e, id, _m, _) = run(1200, Arc::new(FileStore::new(&d).unwrap()));
    assert!(e.resident_rows(&id) < 1000, "rows spilled: {}", e.resident_rows(&id));
    let total = e.handle("session/messages", json!({"sessionId": id, "limit": 1})).unwrap()["total"].as_u64().unwrap();
    assert!(total > 2400, "history is complete: {total}");
    let users = texts(&e, &id);
    assert_eq!(users.len(), 1200);
    assert!(users[0].1.starts_with("رسالة رقم 0 "), "the first (spilled) message reads back");
    // the snapshot and the fresh-engine view agree with the live one
    let snap = e.handle_wire("session/read", json!({"sessionId": id})).unwrap();
    assert!(snap["messages"].as_array().unwrap().len() as u64 >= 1200);
    assert_eq!(texts(&fresh(&d), &id), users);

    // 1. edit a RECENT message: the spilled prefix is untouched, the tail is rewound
    let (rid, _) = users[1150].clone();
    e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": rid}, "newText": "recent edit"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let u = texts(&e, &id);
    assert_eq!(u.len(), 1151);
    assert_eq!(u[1150].1, "recent edit");
    assert_eq!(u[..1150], users[..1150], "prefix intact");
    assert_eq!(texts(&fresh(&d), &id), u, "persisted history matches");

    // 2. compaction after the edit still works across the boundary: more turns, summary kept, view bounded
    for i in 0..300 {
        e.handle("session/send", json!({"sessionId": id, "text": format!("بعد التعديل {i} {}", "كلام ".repeat(20))})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
    }
    assert_eq!(texts(&fresh(&d), &id), texts(&e, &id));

    // 3. edit a SPILLED message: history rewinds to it, everything is consistent on disk
    let (oid, _) = users[10].clone();
    e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": oid}, "newText": "old edit"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let u = texts(&e, &id);
    assert_eq!(u.len(), 11);
    assert_eq!(u[10].1, "old edit");
    assert_eq!(u[..10], users[..10]);
    assert_eq!(texts(&fresh(&d), &id), u);

    // 4. retry (rewind of the last turn) on the shortened session, then keep going
    e.handle("session/retryTurn", json!({"sessionId": id})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    assert_eq!(texts(&e, &id).len(), 11);
    let _ = std::fs::remove_dir_all(&d);
}
