use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn chunk(d: &str) -> Value {
    json!({"type": "model.streaming", "sessionId": "s", "turnId": "t", "payload": {"assistantMessageId": "m", "delta": d, "done": false, "kind": "text_delta"}})
}
fn collect(cfg: CoalesceCfg) -> (Arc<StreamCoalescer>, Arc<Mutex<Vec<Value>>>) {
    let out = Arc::new(Mutex::new(vec![]));
    let o = out.clone();
    (StreamCoalescer::new(cfg, Arc::new(move |v| o.lock().unwrap().push(v))), out)
}
fn slow() -> CoalesceCfg {
    CoalesceCfg { flush_delay: Duration::from_secs(60), ..Default::default() }
}
fn deltas(out: &Arc<Mutex<Vec<Value>>>) -> Vec<String> {
    out.lock().unwrap().iter().map(|v| v["payload"]["delta"].as_str().map(String::from).unwrap_or_else(|| v["type"].as_str().unwrap().into())).collect()
}

#[test]
fn merges_same_key_chunks_and_flushes_before_structured_events() {
    let (c, out) = collect(slow());
    for d in ["ال", "سلام", " عليكم"] {
        c.accept(chunk(d));
    }
    assert!(out.lock().unwrap().is_empty(), "held until the frame");
    c.accept(json!({"type": "tool.updated", "sessionId": "s", "payload": {}}));
    assert_eq!(deltas(&out), ["السلام عليكم", "tool.updated"], "pending text first, then the structured event, in order");
}

#[test]
fn different_message_or_kind_does_not_merge() {
    let (c, out) = collect(slow());
    c.accept(chunk("a"));
    let mut r = chunk("b");
    r["payload"]["kind"] = json!("reasoning_delta");
    c.accept(r);
    let mut m2 = chunk("c");
    m2["payload"]["assistantMessageId"] = json!("m2");
    c.accept(m2);
    c.flush();
    assert_eq!(deltas(&out), ["a", "b", "c"]);
}

#[test]
fn done_chunks_and_non_chunks_pass_through_immediately() {
    let (c, out) = collect(slow());
    c.accept(chunk("x"));
    let mut done = chunk("");
    done["payload"]["done"] = json!(true);
    c.accept(done);
    assert_eq!(out.lock().unwrap().len(), 2);
}

#[test]
fn usage_state_keeps_latest_at_first_position() {
    let (c, out) = collect(slow());
    let st = |n: u64| json!({"type": "session.updated", "sessionId": "s", "turnId": "t", "payload": {"kind": "usage_update", "n": n}});
    c.accept(st(1));
    c.accept(chunk("a"));
    c.accept(st(2));
    c.accept(st(3));
    c.flush();
    let o = out.lock().unwrap();
    assert_eq!(o.len(), 2);
    assert_eq!(o[0]["payload"]["n"], 3, "latest wins, first position");
    assert_eq!(o[1]["payload"]["delta"], "a");
    // title patches are not state-merged
    drop(o);
    let t = json!({"type": "session.updated", "sessionId": "s", "payload": {"kind": "title"}});
    c.accept(t);
    assert_eq!(out.lock().unwrap().len(), 3);
}

#[test]
fn flushes_at_char_and_event_limits() {
    let (c, out) = collect(CoalesceCfg { flush_delay: Duration::from_secs(60), max_chars: 10, max_events: 4 });
    c.accept(chunk("12345"));
    c.accept(chunk("67890")); // 10 chars: flush
    assert_eq!(deltas(&out), ["1234567890"]);
    for _ in 0..4 {
        c.accept(chunk("a"));
    }
    assert_eq!(deltas(&out), ["1234567890", "aaaa"], "4 events: flush");
    // Arabic counts characters, not bytes
    c.accept(chunk("مرحبا")); // 5 chars (10 bytes) < 10: held
    assert_eq!(out.lock().unwrap().len(), 2);
}

#[test]
fn timer_flushes_the_frame_and_zero_delay_disables_batching() {
    let (c, out) = collect(CoalesceCfg { flush_delay: Duration::from_millis(20), ..Default::default() });
    c.accept(chunk("a"));
    c.accept(chunk("b"));
    assert!(out.lock().unwrap().is_empty());
    std::thread::sleep(Duration::from_millis(120));
    assert_eq!(deltas(&out), ["ab"]);
    let (c0, out0) = collect(CoalesceCfg { flush_delay: Duration::ZERO, ..Default::default() });
    c0.accept(chunk("x"));
    c0.accept(chunk("y"));
    assert_eq!(deltas(&out0), ["x", "y"]);
}

#[test]
fn dispose_drops_pending_and_ignores_later_events() {
    let (c, out) = collect(CoalesceCfg { flush_delay: Duration::from_millis(20), ..Default::default() });
    c.accept(chunk("a"));
    c.dispose();
    c.accept(chunk("b"));
    std::thread::sleep(Duration::from_millis(80));
    assert!(out.lock().unwrap().is_empty());
}

#[test]
fn engine_pushes_fewer_stream_events_with_the_same_text_and_keeps_the_full_log() {
    let steps = vec![(0..300).map(|i| ModelEvent::Text(format!("ك{i} "))).collect::<Vec<_>>()];
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools));
    cfg.stream_coalesce = Some(CoalesceCfg { flush_delay: Duration::from_millis(20), ..Default::default() });
    let e = Engine::new(cfg);
    let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
    let s2 = seen.clone();
    e.set_notification_handler(Arc::new(move |m: &str, p: Value| {
        if m == "session/event" {
            s2.lock().unwrap().push(p["event"].clone());
        }
    }));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    std::thread::sleep(Duration::from_millis(80));
    let live: Vec<String> = seen.lock().unwrap().iter().filter(|v| v["type"] == "model.streaming" && v["payload"]["done"] == false).map(|v| v["payload"]["delta"].as_str().unwrap_or("").to_string()).collect();
    let log: Vec<String> = e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|v| v["type"] == "text.delta").map(|v| v["data"]["text"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(live.concat(), log.concat(), "same text");
    assert!(live.len() < log.len() / 3, "live {} vs log {}", live.len(), log.len());
    assert!(log.len() >= 300, "the replay log is not coalesced");
}

#[test]
fn tool_input_chunks_are_not_merged() {
    let (c, out) = collect(slow());
    for k in ["tool_input_start", "tool_input_delta"] {
        let mut v = chunk("{}");
        v["payload"]["kind"] = json!(k);
        c.accept(v);
    }
    assert_eq!(out.lock().unwrap().len(), 2);
}
