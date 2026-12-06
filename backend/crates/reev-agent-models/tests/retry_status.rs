//! The retry announcement reaches the caller before the wait, not after it.
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// First answer: 429 with a three-minute hint. Later answers: an empty but valid SSE turn, so a retry that
/// fires would succeed and the test would notice it fired too early.
fn serve_status(status: u16, retry_after: &'static str) -> (String, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let n = Arc::new(AtomicUsize::new(0));
    let n2 = n.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut c) = s else { break };
            let mut buf = vec![0u8; 65536];
            let mut got = 0;
            loop {
                let k = c.read(&mut buf[got..]).unwrap_or(0);
                if k == 0 { break; }
                got += k;
                if buf[..got].windows(4).any(|w| w == b"\r\n\r\n") { break; }
            }
            let i = n2.fetch_add(1, Ordering::SeqCst);
            if i == 0 {
                let _ = c.write_all(format!("HTTP/1.1 {status} X\r\nConnection: close\r\nRetry-After: {retry_after}\r\nContent-Length: 2\r\n\r\n{{}}").as_bytes());
            } else {
                let body = "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":1,\"output_tokens\":0}}}\n\nevent: message_stop\ndata: {\"type\":\"message_stop\"}\n\n";
                let _ = c.write_all(format!("HTTP/1.1 200 X\r\nConnection: close\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n{body}", body.len()).as_bytes());
            }
        }
    });
    (url, n)
}

fn serve() -> (String, Arc<AtomicUsize>) { serve_status(429, "180") }

fn req() -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"local","modelId":"m"})), thought_level: Some("enabled".into()), system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}

fn core(url: &str) -> CoreModelClient {
    let rule = json!({"providerId":"local","providerName":"Local","config":{"access":{"type":"api-key","apiKey":"k"},"api":{"type":"anthropic-messages","baseUrl":url},"builtinModelIds":["GLM-5.3"]}});
    CoreModelClient::new(Arc::new(ProviderDirectory::fixed(vec![rule], None)), None, Arc::new(UreqTransport::new()))
}

#[derive(Debug, Clone)]
struct Seen { delay_ms: u64, next_attempt: u32, reason: String, status_code: Option<u16>, retry_after_ms: Option<u64>,
    max_attempts: u32, requests_when_delivered: usize, at: Duration }

#[test]
fn a_long_hint_announces_the_wait_before_the_retry_is_sent() {
    let (url, hits) = serve();
    let c = core(&url);
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let h2 = hits.clone();
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let c2 = cancel.clone();
    let t0 = Instant::now();
    // Backstop: if no announcement arrives, cancel after 5 s so the test fails instead of sitting in the
    // 180 s sleep it is measuring.
    { let c3 = cancel.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); c3.store(true, Ordering::SeqCst); }); }
    // Cancelled from inside the announcement: the turn ends in the sleep, so the retry is never sent and the
    // measurement is about the announcement's timing, not about the wait finishing.
    let r = c.stream(&req(), &cancel, &mut move |ev: ModelEvent| {
        if let ModelEvent::RetryScheduled { delay_ms, next_attempt, reason, status_code, retry_after_ms, max_attempts } = ev {
            s2.lock().unwrap().push(Seen { delay_ms, next_attempt, reason, status_code, retry_after_ms, max_attempts, requests_when_delivered: h2.load(Ordering::SeqCst), at: t0.elapsed() });
            c2.store(true, Ordering::SeqCst);
        }
    });
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "exactly one announcement for one retry, got {seen:?}");
    assert_eq!(seen[0].max_attempts, 11, "the policy's attempt budget reaches the core event, not a default: {seen:?}");
    let a = &seen[0];
    assert_eq!(a.delay_ms, 180_000, "the hint the provider gave, in ms: {a:?}");
    assert_eq!(a.next_attempt, 2, "the first retry is attempt 2: {a:?}");
    assert!(a.reason.contains("rate limited"), "the reason is the ModelError as the client renders it: {a:?}");
    assert_eq!(a.requests_when_delivered, 1, "delivered while the first attempt was still the only request made, i.e. before the retry: {a:?}");
    // A 429 keeps the hint but not the code: classify_http maps it to RateLimited, which has no status field
    // (types.rs:168-169), so None here is "not retained", and the hint is real data we must not drop.
    assert_eq!(a.retry_after_ms, Some(180_000), "the hint the provider gave survives the mapping: {a:?}");
    assert!(a.status_code.is_none(), "a 429's code is not retained by the error, so it is absent, not 429: {a:?}");
    assert!(a.at < Duration::from_secs(5), "delivered before the wait, not after it: {a:?}");
    assert!(matches!(r, Ok(StopReason::Cancelled)), "cancelled inside the sleep, got {r:?}");
    assert_eq!(hits.load(Ordering::SeqCst), 1, "the retry was never sent, so nothing but the announcement could have been observed");
}

/// A 503 keeps its code, so the same mapping must carry it: this is the other half of "absent, not zero".
#[test]
fn an_unavailable_provider_carries_its_status_and_its_hint() {
    let (url, _hits) = serve_status(503, "60");
    let c = core(&url);
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let c2 = cancel.clone();
    let t0 = Instant::now();
    { let c3 = cancel.clone(); std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(5)); c3.store(true, Ordering::SeqCst); }); }
    let _ = c.stream(&req(), &cancel, &mut move |ev: ModelEvent| {
        if let ModelEvent::RetryScheduled { delay_ms, next_attempt, reason, status_code, retry_after_ms, max_attempts } = ev {
            s2.lock().unwrap().push(Seen { delay_ms, next_attempt, reason, status_code, retry_after_ms, max_attempts, requests_when_delivered: 1, at: t0.elapsed() });
            c2.store(true, Ordering::SeqCst);
        }
    });
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 1, "one announcement: {seen:?}");
    let a = &seen[0];
    assert_eq!((a.delay_ms, a.next_attempt), (60_000, 2), "{a:?}");
    assert_eq!(a.status_code, Some(503), "a 503 keeps its code and it must reach the caller: {a:?}");
    assert_eq!(a.retry_after_ms, Some(60_000), "{a:?}");
}
