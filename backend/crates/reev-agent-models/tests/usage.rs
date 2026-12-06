use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message, Usage};
use reev_agent_models::usage::*;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Fake { usage: Mutex<Vec<Option<Usage>>>, fail: bool }
impl ModelClient for Fake {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        if self.fail { return Err(ModelError { kind: "unavailable".into(), message: "x".into(), retryable: true }); }
        emit(ModelEvent::Text("مرحبا".into()));
        if let Some(Some(u)) = self.usage.lock().unwrap().pop() { emit(ModelEvent::Usage(u)); }
        Ok(StopReason::EndTurn)
    }
}
fn req(sid: &str) -> ModelRequest {
    let mut m = Message::user("hi", None); m.id = sid.into();
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p","modelId":"m"})), thought_level: None, system: Some("s".into()), messages: vec![m].into(), tools: vec![] }
}
fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }
fn u(i: u64, o: u64, cr: u64) -> Usage { Usage { input_tokens: i, output_tokens: o, cache_read_tokens: cr, ..Default::default() } }
fn price_table() -> PriceTable {
    PriceTable::from_catalog(&json!({"p":{"models":{"m":{"cost":{"input":3.0,"output":15.0,"cache_read":0.3,"cache_write":3.75}}}}}), "snap1")
}
fn ev(ts: i64, status: &str, ms: i64) -> UsageEvent {
    UsageEvent { ts, session_id: "s1".into(), provider_id: "p".into(), model_id: "m".into(), auth_kind: "api_key".into(), input_tokens: 100, output_tokens: 10, cache_read_tokens: 900,
        total_ms: ms, status: status.into(), turn: 4, ..Default::default() }
}

#[test]
fn records_prices_and_reports_session_card() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    store.set_prices(price_table()).unwrap();
    let fake = Arc::new(Fake { usage: Mutex::new(vec![Some(u(1000, 100, 9000)), Some(u(500, 50, 0))]), fail: false });
    let c = RecordingClient::new(fake, store.clone());
    c.stream(&req("s1"), &cancel(), &mut |_| {}).unwrap();
    c.stream(&req("s1"), &cancel(), &mut |_| {}).unwrap();
    store.record_tool("s1", "read", 12, 300, true, "auto").unwrap();
    store.record_conn("s1", 100, 2000, 1, 1, 0).unwrap();
    let v = store.call("usage.session", &json!({"sessionId":"s1"})).unwrap();
    assert_eq!(v["calls"], 2);
    assert_eq!(v["toolCalls"], 1);
    assert_eq!(v["toolTruncated"], 1);
    assert_eq!(v["connection"]["reconnects"], 1);
    // second call (popped first): 500 in, 50 out; first: 1000 in 100 out 9000 cached
    let cost = v["costUsd"].as_f64().unwrap();
    let want = (1500.0 * 3.0 + 150.0 * 15.0 + 9000.0 * 0.3) / 1e6;
    assert!((cost - want).abs() < 1e-9, "{cost} vs {want}");
    let hr = v["cacheHitRate"].as_f64().unwrap();
    assert!((hr - 9000.0 / 10500.0).abs() < 1e-9);
    assert!(v["bytesUp"].as_i64().unwrap() > 0 && v["bytesDown"].as_i64().unwrap() > 0);
    assert_eq!(store.events(Some("s1"), 0, i64::MAX).unwrap()[0].price_snapshot.as_deref(), Some("snap1"));
}

#[test]
fn plan_auth_has_no_dollars_and_missing_usage_is_estimated() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    store.set_prices(price_table()).unwrap();
    let c = RecordingClient::new(Arc::new(Fake { usage: Mutex::new(vec![None]), fail: false }), store.clone())
        .with_ctx(|r| CallCtx { auth_kind: "oauth_plan".into(), provider_id: "p".into(), model_id: "m".into(), session_id: r.messages[0].id.clone(), ..Default::default() });
    c.stream(&req("s2"), &cancel(), &mut |_| {}).unwrap();
    let e = &store.events(Some("s2"), 0, i64::MAX).unwrap()[0];
    assert!(e.cost_usd.is_none() && e.estimated && e.input_tokens > 0);
    let v = store.call("usage.session", &json!({"sessionId":"s2"})).unwrap();
    assert_eq!(v["planCalls"], 1);
    assert_eq!(v["costUsd"], 0.0);
}

#[test]
fn errors_are_recorded_and_never_break_the_call() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    let c = RecordingClient::new(Arc::new(Fake { usage: Mutex::new(vec![]), fail: true }), store.clone());
    let e = c.stream(&req("s3"), &cancel(), &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "unavailable");
    let r = &store.events(Some("s3"), 0, i64::MAX).unwrap()[0];
    assert_eq!((r.status.as_str(), r.error_class.as_str()), ("error", "unavailable"));
}

#[test]
fn budget_warns_at_80_stops_at_100_and_needs_approval() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    store.call("usage.budget.set", &json!({"session":{"tokens":1000}})).unwrap();
    let fake = Arc::new(Fake { usage: Mutex::new(vec![Some(u(100, 10, 0)), Some(u(300, 10, 0)), Some(u(500, 10, 0))]), fail: false });
    let c = RecordingClient::new(fake, store.clone());
    let warned = Arc::new(Mutex::new(vec![]));
    let w = warned.clone();
    c.on_budget(move |b| w.lock().unwrap().push(b.level));
    c.stream(&req("s4"), &cancel(), &mut |_| {}).unwrap(); // 510
    c.stream(&req("s4"), &cancel(), &mut |_| {}).unwrap(); // 510+310 = 820 (checked before: 510 ok)
    c.stream(&req("s4"), &cancel(), &mut |_| {}).unwrap(); // check sees 820 -> warn; adds 110 => 930... 
    assert!(warned.lock().unwrap().contains(&Level::Warn));
    // push usage over the limit
    store.record(ev(now_ms(), "ok", 10).clone()).unwrap_or(());
    let mut big = ev(now_ms(), "ok", 10); big.session_id = "s4".into(); big.input_tokens = 5000; store.record(big).unwrap();
    let e = c.stream(&req("s4"), &cancel(), &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "budget_exceeded");
    assert!(!e.retryable);
    assert_eq!(store.call("usage.budget.approve", &json!({"sessionId":"s4"})).unwrap()["approved"], 1);
    c.stream(&req("s4"), &cancel(), &mut |_| {}).unwrap_or(StopReason::EndTurn);
    // other sessions are unaffected
    c.stream(&req("other"), &cancel(), &mut |_| {}).unwrap();
}

#[test]
fn summary_groups_exports_csv_and_rolls_up_on_purge() {
    let store = UsageStore::in_memory().unwrap();
    let now = 100 * DAY_MS + 5_000;
    for i in 0..4 { store.record(ev(now - 1000 * (i + 1), "ok", 100 + i * 10)).unwrap(); }
    let mut err = ev(now - 500, "error", 5); err.session_id = "s2".into(); err.provider_id = "q".into(); store.record(err).unwrap();
    let mut old = ev(now - 95 * DAY_MS, "ok", 50); old.session_id = "old".into(); store.record(old).unwrap();
    let sm = store.call_at("usage.summary", &json!({"range":"week","groupBy":"provider"}), now).unwrap();
    assert_eq!(sm["total"]["calls"], 5);
    assert_eq!(sm["groups"].as_array().unwrap().len(), 2);
    assert!((sm["total"]["cacheHitRate"].as_f64().unwrap() - 0.9).abs() < 1e-9);
    let by_day = store.call_at("usage.summary", &json!({"range":"week","groupBy":"day"}), now).unwrap();
    assert_eq!(by_day["groups"][0]["key"], "1970-04-11");
    assert!(store.call_at("usage.summary", &json!({"groupBy":"nope"}), now).is_err());
    let csv = store.call_at("usage.export", &json!({"format":"csv","range":"all"}), now).unwrap();
    assert_eq!(csv["data"].as_str().unwrap().lines().count(), 7);
    // purge keeps a rollup for the old day
    assert_eq!(store.call_at("usage.purge", &json!({}), now).unwrap()["deleted"], 1);
    let all = store.call_at("usage.summary", &json!({"range":"all","groupBy":"model"}), now).unwrap();
    assert!(all["groups"].as_array().unwrap().iter().any(|g| g["rollup"] == true));
    store.call("usage.wipe", &json!({})).unwrap();
    assert_eq!(store.call_at("usage.export", &json!({"format":"json","range":"all"}), now).unwrap()["count"], 0);
}

#[test]
fn alerts_low_cache_and_slow_responses_and_hit_rate_edge_cases() {
    assert_eq!(hit_rate(0, 0, 0), 0.0);
    let store = UsageStore::in_memory().unwrap();
    let now = 50 * DAY_MS;
    for t in 1..=4 { let mut e = ev(now - 4000 + t * 100, "ok", 100); e.turn = t; e.cache_read_tokens = 0; e.input_tokens = 1000; store.record(e).unwrap(); }
    let v = store.call_at("usage.session", &json!({"sessionId":"s1"}), now).unwrap();
    assert_eq!(v["alerts"][0]["kind"], "low_cache_hit");
    for i in 0..12 { store.record(ev(now - 3 * DAY_MS + i * 10, "ok", 100)).unwrap(); }
    for i in 0..6 { store.record(ev(now - 1000 + i, "ok", 1000)).unwrap(); }
    let a = store.call_at("usage.alerts", &json!({}), now).unwrap();
    assert!(a["alerts"].as_array().unwrap().iter().any(|x| x["kind"] == "slow_responses"));
    // csv injection guard
    let mut e = ev(now, "ok", 1); e.session_id = "=cmd".into(); store.record(e).unwrap();
    let csv = store.call_at("usage.export", &json!({"format":"csv","range":"all"}), now + 1).unwrap();
    assert!(csv["data"].as_str().unwrap().contains("'=cmd"));
}

#[test]
fn quota_banner_set_on_plan_limit_error_and_cleared_on_success() {
    struct Lim(Mutex<bool>);
    impl ModelClient for Lim {
        fn stream_timeout_ms(&self) -> Option<u64> { None }
        fn stream(&self, _r: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
            if *self.0.lock().unwrap() { return Err(ModelError { kind: "rate_limited".into(), message: "Usage limit reached for 5 hour. Your limit will reset at 2999-01-01 00:00:00".into(), retryable: false }); }
            emit(ModelEvent::Text("ok".into()));
            Ok(StopReason::EndTurn)
        }
    }
    let store = Arc::new(UsageStore::in_memory().unwrap());
    let lim = Arc::new(Lim(Mutex::new(true)));
    let c = RecordingClient::new(lim.clone(), store.clone());
    assert!(c.stream(&req("q"), &cancel(), &mut |_| {}).is_err());
    let n = store.call("usage.quota", &json!({})).unwrap();
    assert_eq!(n["notices"][0]["kind"], "plan_limit");
    assert_eq!(n["notices"][0]["providerId"], "p");
    assert!(n["notices"][0]["resetsAtMs"].as_i64().unwrap() > 32_000_000_000_000);
    *lim.0.lock().unwrap() = false;
    c.stream(&req("q"), &cancel(), &mut |_| {}).unwrap();
    assert_eq!(store.call("usage.quota", &json!({})).unwrap()["notices"].as_array().unwrap().len(), 0);
}

#[test]
fn boot_retention_drops_old_rows_keeps_their_totals_and_is_safe_to_repeat() {
    let store = UsageStore::in_memory().unwrap();
    let now = 400 * DAY_MS + 5_000;
    // empty store: boot must not fail
    assert_eq!(store.enforce_retention(now), 0);
    for i in 0..3 { let mut o = ev(now - 120 * DAY_MS - i, "ok", 50); o.session_id = "old".into(); store.record(o).unwrap(); }
    store.record(ev(now - 1000, "ok", 100)).unwrap();
    store.record_tool("old", "read", 5, 10, false, "auto").unwrap();
    let before = store.call_at("usage.summary", &json!({"range":"all","groupBy":"provider"}), now).unwrap();
    assert_eq!(before["total"]["calls"], 4);
    assert_eq!(store.enforce_retention(now), 3, "the three rows older than 90 days are deleted");
    let raw = store.call_at("usage.export", &json!({"format":"json","range":"all"}), now).unwrap();
    assert_eq!(raw["count"], 1, "only the recent raw row is left");
    // their totals survive as a rollup: lifetime tokens are unchanged
    let after = store.call_at("usage.summary", &json!({"range":"all","groupBy":"provider"}), now).unwrap();
    let tok = |v: &serde_json::Value| -> i64 { v["groups"].as_array().unwrap().iter().map(|g| g["inputTokens"].as_i64().unwrap() + g["outputTokens"].as_i64().unwrap()).sum() };
    assert_eq!(tok(&after), tok(&before), "rolled-up days keep their tokens");
    assert!(after["groups"].as_array().unwrap().iter().any(|g| g["rollup"] == true));
    // a second boot finds nothing to do and must not double-count the rollup
    assert_eq!(store.enforce_retention(now), 0);
    let again = store.call_at("usage.summary", &json!({"range":"all","groupBy":"provider"}), now).unwrap();
    assert_eq!(tok(&again), tok(&before));
}

#[test]
fn boot_retention_on_a_missing_db_file_creates_it_and_does_not_fail() {
    let dir = std::env::temp_dir().join(format!("reev-usage-boot-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("usage.db");
    let store = UsageStore::open(&path.to_string_lossy()).unwrap();
    assert_eq!(store.enforce_retention(now_ms()), 0);
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------- session key + daily rollover

/// The session budget key must come from the request's own session, not from whichever message
/// happens to sit at the head of the view: compaction replaces that head, and a key derived from it
/// silently reset the session meter mid-session.
#[test]
fn session_key_survives_compaction() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    store.set_prices(price_table()).unwrap();
    let client = Arc::new(RecordingClient::new(Arc::new(Fake { usage: Mutex::new(vec![Some(u(10, 1, 0)), Some(u(10, 1, 0))]), fail: false }), store.clone()));

    let mut head = Message::user("first", None);
    head.id = "msg_first".into();
    let before = ModelRequest { session_id: Some("sess-A".into()), model: None, model_selection: Some(json!({"providerId":"p","modelId":"m"})),
        thought_level: None, system: None, messages: vec![head].into(), tools: vec![] };
    let mut summary = Message::user("[summary of earlier turns]", None);
    summary.id = "msg_summary".into();
    summary.kind = Some("compactionSummary".into());
    let after = ModelRequest { messages: vec![summary].into(), ..before.clone() };

    let _ = client.stream(&before, &cancel(), &mut |_| {});
    let _ = client.stream(&after, &cancel(), &mut |_| {});
    assert_eq!(store.events(Some("sess-A"), 0, i64::MAX).unwrap().len(), 2, "both calls counted under the session id");
    assert!(store.events(Some("msg_summary"), 0, i64::MAX).unwrap().is_empty(), "the summary id must never become a session key");
    assert_eq!(default_ctx(&before).session_id, default_ctx(&after).session_id, "the key is stable across compaction");
    assert_eq!(default_ctx(&before).session_id, "sess-A");
}

/// The daily budget must roll over at local midnight, not at 00:00 UTC. Two cases, and the first
/// one is the fix: a client that never sends an offset must still get the device offset, because
/// otherwise the default is UTC and the rollover lands at 02:00 for a +02:00 user.
#[test]
fn daily_rollover_uses_the_device_offset_by_default() {
    let store = UsageStore::in_memory().unwrap();
    store.set_tz_offset_provider(Arc::new(|| Ok(120)));
    store.set_budget(&json!({"daily":{"tokens":1000}})).unwrap(); // no tzOffsetMinutes at all
    let local_midnight_utc = 20_000 * DAY_MS - 120 * 60_000;
    let key = |now: i64| store.budget_status("s", now).unwrap().into_iter().find(|b| b.scope == "daily").map(|b| b.key).unwrap();
    assert_ne!(key(local_midnight_utc - 1), key(local_midnight_utc), "the day flips at local midnight, from the device offset");
    assert_eq!(key(local_midnight_utc - 1), key(local_midnight_utc - 60 * 60_000), "an hour before local midnight is the same local day");
    assert_ne!(key(local_midnight_utc - 1), key(local_midnight_utc + 60 * 60_000), "an hour later is the next local day");
    assert_eq!(key(local_midnight_utc + 1), key(20_000 * DAY_MS + 1), "the UTC midnight two hours later does not start a new budget day");
}

/// An explicit budget offset wins over the device default.
#[test]
fn an_explicit_budget_offset_wins() {
    let store = UsageStore::in_memory().unwrap();
    store.set_tz_offset_provider(Arc::new(|| Ok(0)));
    store.set_budget(&json!({"daily":{"tokens":1000},"tzOffsetMinutes":120})).unwrap();
    let local_midnight_utc = 20_000 * DAY_MS - 120 * 60_000;
    let key = |now: i64| store.budget_status("s", now).unwrap().into_iter().find(|b| b.scope == "daily").map(|b| b.key).unwrap();
    assert_ne!(key(local_midnight_utc - 1), key(local_midnight_utc));
}

/// No provider and no explicit offset: the old UTC behaviour, but it says so out loud.
#[test]
fn no_offset_falls_back_to_utc() {
    let store = UsageStore::in_memory().unwrap();
    store.set_budget(&json!({"daily":{"tokens":1000}})).unwrap();
    let key = |now: i64| store.budget_status("s", now).unwrap().into_iter().find(|b| b.scope == "daily").map(|b| b.key).unwrap();
    assert_ne!(key(20_000 * DAY_MS - 1), key(20_000 * DAY_MS), "UTC midnight");
    assert_eq!(key(20_000 * DAY_MS - 1), key(20_000 * DAY_MS - 120 * 60_000), "the +02:00 local midnight is still the same UTC day");
}

/// A cache write is billed and it is half the hit-rate denominator. The recorder used to copy input, output and
/// cache_read only, so `cacheCreationTokens` was 0 on every row: the page showed the tokens as free, the hit rate read
/// too high, and the budget never counted them.
#[test]
fn cache_write_tokens_reach_the_record() {
    let store = Arc::new(UsageStore::in_memory().unwrap());
    store.set_prices(price_table()).unwrap();
    let one = Usage { input_tokens: 100, output_tokens: 10, cache_read_tokens: 900, cache_creation: 512, ..Default::default() };
    let fake = Arc::new(Fake { usage: Mutex::new(vec![Some(one)]), fail: false });
    let c = RecordingClient::new(fake, store.clone());
    c.stream(&req("s1"), &cancel(), &mut |_| {}).unwrap();
    let v = store.call("usage.session", &json!({"sessionId":"s1"})).unwrap();
    assert_eq!(v["cacheCreationTokens"], json!(512), "the write tokens are on the row: {v}");
    // and they are priced: 100 input at 3.0 + 10 output at 15.0 + 900 read at 0.3 + 512 write at 3.75, per million
    let cost = (100.0 * 3.0 + 10.0 * 15.0 + 900.0 * 0.3 + 512.0 * 3.75) / 1e6;
    let shown = v["costUsd"].as_f64().unwrap_or(-1.0);
    assert!((shown - cost).abs() < 1e-9, "the write is billed at its own rate: shown {shown}, expected {cost}");
}
