//! Circuit breaker and rate-limit gate: state machine, per-provider isolation, UI state, and real HTTP behaviour.
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::breaker::*;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

type Step = Result<StopReason, ModelError>;
struct Fake { script: Mutex<VecDeque<Step>>, calls: AtomicUsize, hook: Mutex<Option<Box<dyn Fn() + Send + Sync>>> }
impl Fake {
    fn new(steps: Vec<Step>) -> Arc<Self> { Arc::new(Self { script: Mutex::new(steps.into()), calls: AtomicUsize::new(0), hook: Mutex::new(None) }) }
    #[allow(dead_code)]
    fn push(&self, s: Step) { self.script.lock().unwrap().push_back(s); }
    fn calls(&self) -> usize { self.calls.load(Ordering::SeqCst) }
}
impl ModelClient for Fake {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Step {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Some(h) = self.hook.lock().unwrap().as_ref() { h(); }
        self.script.lock().unwrap().pop_front().unwrap_or(Ok(StopReason::EndTurn))
    }
}
fn e(kind: &str, msg: &str) -> Step { Err(ModelError { kind: kind.into(), message: msg.into(), retryable: true }) }
fn down() -> Step { e("unavailable", "provider overloaded/unavailable (529): busy") }
fn ok() -> Step { Ok(StopReason::EndTurn) }
fn req(provider: &str) -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":provider,"modelId":"m"})), thought_level: None, system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}
fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }
fn call(b: &BreakerClient, p: &str) -> Step { b.stream(&req(p), &cancel(), &mut |_| {}) }

struct Rig { b: Arc<BreakerClient>, fake: Arc<Fake>, now: Arc<AtomicI64>, events: Arc<Mutex<Vec<(String, String)>>> }
fn rig(steps: Vec<Step>) -> Rig {
    let fake = Fake::new(steps);
    let now = Arc::new(AtomicI64::new(1_000_000));
    let n2 = now.clone();
    let b = Arc::new(BreakerClient::new(fake.clone()).with_clock(move || n2.load(Ordering::SeqCst)));
    let events = Arc::new(Mutex::new(vec![]));
    let ev = events.clone();
    b.on_change(move |h| ev.lock().unwrap().push((h.provider.clone(), h.state.as_str().to_string())));
    Rig { b, fake, now, events }
}
impl Rig { fn advance(&self, ms: i64) { self.now.fetch_add(ms, Ordering::SeqCst); } }

#[test]
fn opens_after_three_failed_calls_then_fails_fast_without_touching_the_provider() {
    let r = rig(vec![down(), down(), down(), ok()]);
    for _ in 0..3 { assert_eq!(call(&r.b, "zai").unwrap_err().kind, "unavailable"); }
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Open);
    let err = call(&r.b, "zai").unwrap_err();
    assert_eq!((err.kind.as_str(), err.retryable), ("circuit_open", false));
    assert!(err.message.contains("30s") && err.message.contains("circuit open"), "{}", err.message);
    assert_eq!(r.fake.calls(), 3, "the open circuit did not call the provider");
    // the UI state
    let j = r.b.call("provider.health", &json!({})).unwrap();
    let p = &j["providers"][0];
    assert_eq!((p["state"].as_str(), p["level"].as_str(), p["code"].as_str()), (Some("open"), Some("error"), Some("circuit_open")));
    assert_eq!(p["retryInMs"], 30_000);
    assert_eq!(p["lastErrorKind"], "unavailable");
}

#[test]
fn a_success_resets_the_failure_count() {
    let r = rig(vec![down(), down(), ok(), down(), down(), ok()]);
    for _ in 0..6 { let _ = call(&r.b, "zai"); }
    let h = r.b.health("zai").unwrap();
    assert_eq!((h.state, h.consecutive_failures), (HealthState::Closed, 0));
    assert_eq!(r.fake.calls(), 6);
}

#[test]
fn half_open_lets_exactly_one_probe_through_and_a_success_closes_the_circuit() {
    let r = rig(vec![down(), down(), down(), ok()]);
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    r.advance(29_000);
    assert_eq!(call(&r.b, "zai").unwrap_err().kind, "circuit_open");
    r.advance(1_000);
    // while the probe runs, a second caller is turned away
    let b2 = r.b.clone();
    let second = Arc::new(Mutex::new(None));
    let s2 = second.clone();
    *r.fake.hook.lock().unwrap() = Some(Box::new(move || { *s2.lock().unwrap() = Some(call(&b2, "zai").unwrap_err().kind); }));
    assert!(call(&r.b, "zai").is_ok());
    assert_eq!(second.lock().unwrap().as_deref(), Some("circuit_half_open"));
    let h = r.b.health("zai").unwrap();
    assert_eq!((h.state, h.trips, h.last_ok_ms.is_some()), (HealthState::Closed, 0, true));
    let states: Vec<String> = r.events.lock().unwrap().iter().map(|x| x.1.clone()).collect();
    assert_eq!(states, vec!["open", "half_open", "closed"]);
}

#[test]
fn a_failed_probe_reopens_with_a_doubled_cooldown_capped_at_five_minutes() {
    let r = rig((0..20).map(|_| down()).collect());
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    let mut waits = vec![r.b.health("zai").unwrap().retry_in_ms.unwrap()];
    for _ in 0..6 {
        r.advance(waits.last().unwrap() + 1);
        assert_eq!(call(&r.b, "zai").unwrap_err().kind, "unavailable", "the probe reached the provider and failed");
        waits.push(r.b.health("zai").unwrap().retry_in_ms.unwrap());
    }
    assert_eq!(waits, vec![30_000, 60_000, 120_000, 240_000, 300_000, 300_000, 300_000]);
    assert!(r.b.health("zai").unwrap().trips >= 4);
}

#[test]
fn rate_limit_with_a_wait_blocks_until_the_time_passes_and_is_not_a_failure() {
    let r = rig(vec![e("rate_limited", "rate limited: slow down (retry after 20s)"), ok()]);
    assert_eq!(call(&r.b, "openai").unwrap_err().kind, "rate_limited");
    let h = r.b.health("openai").unwrap();
    assert_eq!((h.state, h.consecutive_failures, h.retry_in_ms), (HealthState::RateLimited, 0, Some(20_000)));
    assert_eq!(r.b.call("provider.health", &json!({})).unwrap()["providers"][0]["code"], "rate_limited");
    r.advance(5_000);
    let err = call(&r.b, "openai").unwrap_err();
    assert_eq!((err.kind.as_str(), err.retryable), ("rate_limited", false));
    assert!(err.message.contains("15s"), "{}", err.message);
    assert_eq!(r.fake.calls(), 1);
    r.advance(15_000);
    assert!(call(&r.b, "openai").is_ok());
    assert_eq!(r.b.health("openai").unwrap().state, HealthState::Closed);
}

#[test]
fn a_rate_limit_without_a_wait_does_not_block_or_count() {
    let r = rig(vec![e("rate_limited", "rate limited: busy"); 5].into_iter().chain([ok()]).collect());
    for _ in 0..5 { assert_eq!(call(&r.b, "openai").unwrap_err().kind, "rate_limited"); }
    assert_eq!(r.b.health("openai").unwrap().state, HealthState::Closed);
    assert!(call(&r.b, "openai").is_ok());
    assert_eq!(r.fake.calls(), 6);
}

#[test]
fn a_huge_retry_after_is_clamped() {
    let r = rig(vec![e("rate_limited", "x (retry after 86400s)")]);
    let _ = call(&r.b, "p");
    assert_eq!(r.b.health("p").unwrap().retry_in_ms, Some(600_000));
}

#[test]
fn request_errors_do_not_trip_the_breaker() {
    let r = rig((0..6).map(|i| e(["auth", "bad_request", "context_overflow", "config", "auth", "bad_request"][i], "x")).collect());
    for _ in 0..6 { let _ = call(&r.b, "zai"); }
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Closed);
    assert_eq!(r.fake.calls(), 6);
}

#[test]
fn an_answering_provider_closes_a_half_open_circuit_even_if_it_rejects_the_request() {
    let r = rig(vec![down(), down(), down(), e("auth", "401")]);
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    r.advance(31_000);
    assert_eq!(call(&r.b, "zai").unwrap_err().kind, "auth");
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Closed);
}

#[test]
fn providers_are_isolated_and_the_mock_provider_is_never_gated() {
    let r = rig((0..3).map(|_| down()).chain([ok(), ok(), ok()]).collect());
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    assert_eq!(call(&r.b, "zai").unwrap_err().kind, "circuit_open");
    assert!(call(&r.b, "openai").is_ok(), "another provider is unaffected");
    assert!(call(&r.b, "mock").is_ok());
    assert!(r.b.health("mock").is_none());
    let ids: Vec<String> = r.b.snapshot().into_iter().map(|h| h.provider).collect();
    assert_eq!(ids, vec!["openai", "zai"]);
}

#[test]
fn cancellation_is_not_a_failure_and_manual_reset_closes_the_circuit() {
    let r = rig(vec![down(), down(), down(), down()]);
    let c = cancel();
    c.store(true, Ordering::SeqCst);
    let _ = r.b.stream(&req("zai"), &c, &mut |_| {});
    assert_eq!(r.b.health("zai").unwrap().consecutive_failures, 0, "a call the user cancelled is not counted");
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Open);
    r.b.call("provider.health.reset", &json!({"providerId":"zai"})).unwrap();
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Closed);
    assert!(r.b.call("provider.health.reset", &json!({})).is_err());
    assert!(r.b.call("nope", &json!({})).is_err());
}

#[test]
fn network_timeouts_and_broken_streams_count_like_5xx() {
    let r = rig(vec![e("network", "timed out"), e("stream", "eof"), e("timeout", "t")]);
    for _ in 0..3 { let _ = call(&r.b, "zai"); }
    assert_eq!(r.b.health("zai").unwrap().state, HealthState::Open);
}

#[test]
fn provider_key_and_wait_parsing() {
    assert_eq!(provider_key(&req("zai")), "zai");
    let mut m = req("x"); m.model_selection = None; m.model = Some("openai:gpt-5.4".into());
    assert_eq!(provider_key(&m), "openai");
    m.model = Some("plain".into());
    assert_eq!(provider_key(&m), "default");
    assert_eq!(retry_after_ms("rate limited: x (retry after 12s)"), Some(12_000));
    assert_eq!(retry_after_ms("no hint"), None);
}

mod real_http {
    use super::*;
    use reev_agent_models::core_adapter::CoreModelClient;
    use reev_agent_models::directory::ProviderDirectory;
    use reev_agent_models::retry::RetryPolicy;
    use reev_agent_models::transport::UreqTransport;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// Server that answers every request with the same status/headers; counts requests.
    fn serve_always(status: u16, headers: &'static str) -> (String, Arc<AtomicUsize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        std::thread::spawn(move || for s in l.incoming() {
            let Ok(mut c) = s else { break };
            let mut buf = vec![0u8; 65536];
            let mut got = 0;
            loop {
                let k = c.read(&mut buf[got..]).unwrap_or(0);
                if k == 0 { break; }
                got += k;
                if let Some(p) = buf[..got].windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl: usize = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                    if got >= p + 4 + cl { break; }
                }
            }
            n2.fetch_add(1, Ordering::SeqCst);
            let _ = c.write_all(format!("HTTP/1.1 {status} X\r\nConnection: close\r\n{headers}\r\n{{\"error\":{{\"message\":\"nope\"}}}}").as_bytes());
        });
        (url, n)
    }
    fn core(url: &str) -> CoreModelClient {
        let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":"k"},"api":{"type":"anthropic-messages","baseUrl":url},"builtinModelIds":["GLM-5.3"]}});
        let mut c = CoreModelClient::new(Arc::new(ProviderDirectory::fixed(vec![rule], None)), None, Arc::new(UreqTransport::new()));
        c.retry = RetryPolicy { max_attempts: 1, ..Default::default() };
        c
    }
    fn r() -> ModelRequest { ModelRequest { session_id: None, thought_level: Some("enabled".into()), ..req("local") } }

    #[test]
    fn a_529_outage_opens_the_circuit_after_three_calls_and_stops_hitting_the_server() {
        let (url, hits) = serve_always(529, "");
        let b = BreakerClient::new(Arc::new(core(&url)));
        for _ in 0..3 { assert_eq!(b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err().kind, "unavailable"); }
        let err = b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err();
        assert_eq!(err.kind, "circuit_open");
        assert_eq!(hits.load(Ordering::SeqCst), 3);
        assert_eq!(b.health("local").unwrap().state, HealthState::Open);
    }

    #[test]
    fn retry_after_on_a_429_reaches_the_breaker_through_the_error_text() {
        let (url, hits) = serve_always(429, "Retry-After: 45\r\n");
        let b = BreakerClient::new(Arc::new(core(&url)));
        let e1 = b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err();
        assert!(e1.message.contains("(retry after 45s)"), "{}", e1.message);
        assert_eq!(b.health("local").unwrap().state, HealthState::RateLimited);
        let e2 = b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err();
        assert_eq!(e2.kind, "rate_limited");
        assert_eq!(hits.load(Ordering::SeqCst), 1, "the second call never left the device");
    }

    #[test]
    fn openai_and_anthropic_style_rate_limit_headers_set_the_wait_when_there_is_no_retry_after() {
        for (headers, want) in [("x-ratelimit-remaining-requests: 0\r\nx-ratelimit-reset-requests: 1m30s\r\n", 90), ("x-ratelimit-remaining-tokens: 0\r\nx-ratelimit-reset-tokens: 6s\r\n", 6)] {
            let (url, _) = serve_always(429, headers);
            let b = BreakerClient::new(Arc::new(core(&url)));
            let e = b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err();
            assert!(e.message.contains(&format!("(retry after {want}s)")), "{}", e.message);
        }
        // Anthropic: RFC 3339 reset a bit in the future
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64 + 30;
        let (y, mo, d, h, mi, s) = civil(t);
        let hdr: &'static str = Box::leak(format!("anthropic-ratelimit-requests-remaining: 0\r\nanthropic-ratelimit-requests-reset: {y:04}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z\r\n").into_boxed_str());
        let (url, _) = serve_always(429, hdr);
        let b = BreakerClient::new(Arc::new(core(&url)));
        let e = b.stream(&r(), &cancel(), &mut |_| {}).unwrap_err();
        let w = reev_agent_models::breaker::retry_after_ms(&e.message).unwrap();
        assert!((28_000..=31_000).contains(&w), "{}", e.message);
    }
    fn civil(t: i64) -> (i64, i64, i64, i64, i64, i64) {
        let days = t.div_euclid(86400); let rem = t.rem_euclid(86400);
        let z = days + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
        (if m <= 2 { y + 1 } else { y }, m, d, rem / 3600, rem % 3600 / 60, rem % 60)
    }
}
