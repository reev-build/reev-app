use reev_agent_models::auth::{AuthSource, StaticKey};
use reev_agent_models::client::HttpModelClient;


use reev_agent_models::retry::{RetryPolicy, Sleeper};
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Resp { status: u16, headers: Vec<(&'static str, &'static str)>, body: String, piece: usize }
fn ok(body: String) -> Resp { Resp { status: 200, headers: vec![("Content-Type", "text/event-stream")], body, piece: 7 } }
fn err(status: u16, body: &str, headers: Vec<(&'static str, &'static str)>) -> Resp { Resp { status, headers, body: body.into(), piece: 1000 } }

/// Scripted local server: one response per accepted connection; records (headers, body) of each request.
fn serve(resps: Vec<Resp>) -> (String, Arc<Mutex<Vec<(String, Value)>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for r in resps {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = vec![];
            let mut tmp = [0u8; 4096];
            let (head_end, clen) = loop {
                let n = c.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..n]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                    break (p + 4, cl);
                }
            };
            while buf.len() < head_end + clen { let n = c.read(&mut tmp).unwrap(); buf.extend_from_slice(&tmp[..n]); }
            let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push((head, body));
            let mut out = format!("HTTP/1.1 {} X\r\nConnection: close\r\n", r.status);
            for (k, v) in &r.headers { out += &format!("{k}: {v}\r\n"); }
            out += "\r\n";
            c.write_all(out.as_bytes()).unwrap();
            for ch in r.body.as_bytes().chunks(r.piece) { c.write_all(ch).unwrap(); c.flush().unwrap(); }
        }
    });
    (url, seen)
}

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(e, d)| if e.is_empty() { format!("data: {d}\n\n") } else { format!("event: {e}\ndata: {d}\n\n") }).collect()
}
fn anthropic_stream() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":120,"cache_read_input_tokens":80,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"مرحبا "}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"يا أحمد"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":1})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}
fn client(url: &str, auth: Arc<dyn AuthSource>) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::AnthropicMessages, base_url: url.into(), model_id: "GLM-5.3".into(), headers: vec![] };
    HttpModelClient::new(ep, auth, Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
struct NoSleep(Mutex<Vec<Duration>>);
impl Sleeper for NoSleep { fn sleep(&self, d: Duration, _: &CancelToken) -> bool { self.0.lock().unwrap().push(d); true } }
fn req() -> TurnRequest {
    let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"اقرأ الملف"})]);
    r.reasoning_level = "high".into();
    r.max_output_tokens = 2048;
    r
}
fn setup(resps: Vec<Resp>, policy: RetryPolicy) -> (HttpModelClient, Arc<NoSleep>, Arc<Mutex<Vec<(String, Value)>>>) {
    let (url, seen) = serve(resps);
    let sl = Arc::new(NoSleep(Mutex::new(vec![])));
    let c = client(&url, Arc::new(StaticKey("k".into()))).with_retry(RetryPolicy { jitter: 0.0, ..policy }).with_sleeper(sl.clone());
    (c, sl, seen)
}
fn run(c: &HttpModelClient) -> (Result<TurnResult, ModelError>, String, usize) {
    let (mut text, mut retries) = (String::new(), 0);
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| match e { StreamEvent::TextDelta(t) => text += &t, StreamEvent::Retrying { .. } => retries += 1, _ => {} });
    (r, text, retries)
}
fn overloaded() -> Resp { err(529, r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, vec![]) }

#[test]
fn retry_after_seconds_is_honoured_and_ms_header_wins() {
    let (c, sl, seen) = setup(vec![err(429, r#"{"error":{"message":"slow down"}}"#, vec![("Retry-After", "4")]), ok(anthropic_stream())], Default::default());
    let (r, text, retries) = run(&c);
    assert_eq!(r.unwrap().text(), "مرحبا يا أحمد");
    assert_eq!((text.as_str(), retries, seen.lock().unwrap().len()), ("مرحبا يا أحمد", 1, 2));
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::from_secs(4)]);
    let (c, sl, _) = setup(vec![err(429, "{}", vec![("Retry-After", "30"), ("Retry-After-Ms", "250")]), ok(anthropic_stream())], Default::default());
    run(&c).0.unwrap();
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::from_millis(250)]);
}

#[test]
fn retry_after_http_date_in_the_past_means_retry_now_and_huge_values_are_capped() {
    let (c, sl, _) = setup(vec![err(429, "{}", vec![("Retry-After", "Wed, 21 Oct 2015 07:28:00 GMT")]), ok(anthropic_stream())], Default::default());
    run(&c).0.unwrap();
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::ZERO]);
    let (c, sl, _) = setup(vec![err(429, "{}", vec![("Retry-After", "86400")]), ok(anthropic_stream())], RetryPolicy { max_total_delay: Duration::from_secs(600), ..Default::default() });
    run(&c).0.unwrap();
    // A day-long hint is the provider stalling us: over the 5-minute reasonable bound AND over the
    // backoff we would have waited anyway, so the hint is ignored and our own backoff stands
    // (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:223-233). It used to be shortened to 120 s instead.
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::from_millis(2000)], "an unreasonable hint falls back to our own backoff");
}

#[test]
fn a_long_hint_inside_the_reasonable_bound_is_obeyed_in_full() {
    let (c, sl, _) = setup(vec![err(429, "{}", vec![("Retry-After", "180")]), ok(anthropic_stream())], RetryPolicy { max_total_delay: Duration::from_secs(600), ..Default::default() });
    run(&c).0.unwrap();
    // Three minutes is under MAX_REASONABLE_RETRY_AFTER
    // (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:15) and under the backoff we
    // would have waited anyway, so the provider's own pacing is obeyed. The port used to cut every
    // hint to 120 s, which retried a minute early into a provider that had asked for three.
    assert_eq!(*sl.0.lock().unwrap(), vec![Duration::from_secs(180)]);
}

#[test]
fn overloaded_5xx_family_retries_with_the_same_backoff_as_any_other_5xx() {
    let (c, sl, seen) = setup(vec![overloaded(), err(503, "unavailable", vec![]), err(502, "bad gateway", vec![]), err(500, "oops", vec![]), ok(anthropic_stream())], Default::default());
    let (r, _, retries) = run(&c);
    r.unwrap();
    assert_eq!((retries, seen.lock().unwrap().len()), (4, 5));
    let d = sl.0.lock().unwrap().clone();
    // No overload term: the reference's calculateRetryDelay has none (apps/zcode-cli/packages/adapters/src/model/runner-retry.ts:38-56), so 529
    // and 503 back off exactly like 502 and 500. Base 2000 ms (apps/zcode-cli/packages/adapters/src/model/retry-policy.ts:15), factor 2, so the
    // four waits are 2000, 4000, 8000, 16000.
    assert_eq!(d, vec![Duration::from_millis(2000), Duration::from_millis(4000), Duration::from_millis(8000), Duration::from_millis(16000)]);
}

#[test]
fn attempts_are_bounded_and_the_last_error_is_reported() {
    let (c, _, seen) = setup(vec![overloaded(), overloaded(), overloaded(), ok(anthropic_stream())], RetryPolicy { max_attempts: 3, ..Default::default() });
    let (r, _, retries) = run(&c);
    assert!(matches!(r.unwrap_err(), ModelError::Unavailable { status: 529, .. }));
    assert_eq!((retries, seen.lock().unwrap().len()), (2, 3));
}

#[test]
fn total_wait_budget_stops_retrying_when_the_provider_is_not_coming_back() {
    let (c, sl, seen) = setup(vec![err(429, "{}", vec![("Retry-After", "100")]), err(429, "{}", vec![("Retry-After", "100")]), ok(anthropic_stream())],
        RetryPolicy { max_total_delay: Duration::from_secs(150), ..Default::default() });
    let (r, _, _) = run(&c);
    assert!(matches!(r.unwrap_err(), ModelError::RateLimited { .. }));
    assert_eq!(seen.lock().unwrap().len(), 2, "second wait would pass the 150 s budget");
    assert_eq!(sl.0.lock().unwrap().len(), 1);
}

#[test]
fn plan_limit_429_is_not_retried() {
    let (c, sl, seen) = setup(vec![err(429, r#"{"error":{"message":"Usage limit reached for 5 hour. Your limit will reset at 2999-01-01 00:00:00"}}"#, vec![]), ok(anthropic_stream())], Default::default());
    let (r, _, retries) = run(&c);
    assert!(matches!(r.unwrap_err(), ModelError::RateLimited { .. }));
    assert_eq!((retries, seen.lock().unwrap().len(), sl.0.lock().unwrap().len()), (0, 1, 0));
    let (c, _, seen) = setup(vec![err(429, r#"{"error":{"message":"You exceeded your current quota, check your plan and billing details"}}"#, vec![]), ok(anthropic_stream())], Default::default());
    assert!(run(&c).0.is_err());
    assert_eq!(seen.lock().unwrap().len(), 1);
}

#[test]
fn status_classes_that_retry_and_those_that_do_not() {
    for (status, retried) in [(408, true), (409, true), (500, true), (502, true), (504, true), (400, false), (404, false), (422, false), (403, false)] {
        let (c, _, seen) = setup(vec![err(status, r#"{"error":{"message":"x"}}"#, vec![]), ok(anthropic_stream())], Default::default());
        let (r, _, _) = run(&c);
        assert_eq!(r.is_ok(), retried, "status {status}");
        assert_eq!(seen.lock().unwrap().len(), if retried { 2 } else { 1 }, "status {status}");
    }
}

#[test]
fn drop_before_any_content_is_retried_transparently() {
    let full = anthropic_stream();
    let head = full[..full.find("event: content_block_start").unwrap()].to_string();
    let (c, _, seen) = setup(vec![ok(head), ok(full)], Default::default());
    let (r, text, retries) = run(&c);
    assert_eq!(r.unwrap().text(), "مرحبا يا أحمد");
    assert_eq!(text, "مرحبا يا أحمد", "no duplicated text");
    assert_eq!((retries, seen.lock().unwrap().len()), (1, 2));
}

#[test]
fn drop_after_content_continues_the_answer_instead_of_replaying_it() {
    // A drop after the first token is retried (the budget allows it) and the answer is continued:
    // the text the user already saw is matched against the retry, not shown a second time.
    let full = anthropic_stream();
    let cut = full[..full.find("event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"يا").unwrap()].to_string();
    let (c, _, seen) = setup(vec![ok(cut), ok(full)], Default::default());
    let (r, text, retries) = run(&c);
    assert_eq!(r.unwrap().text(), "مرحبا يا أحمد", "the cut answer is continued to the end");
    assert_eq!(text, "مرحبا يا أحمد", "and shown once, not twice");
    assert_eq!((retries, seen.lock().unwrap().len()), (1, 2));
}

#[test]
fn cancel_during_backoff_stops_without_another_request() {
    struct CancelSleep;
    impl Sleeper for CancelSleep { fn sleep(&self, _: Duration, c: &CancelToken) -> bool { c.cancel(); false } }
    let (url, seen) = serve(vec![overloaded(), ok(anthropic_stream())]);
    let c = client(&url, Arc::new(StaticKey("k".into()))).with_sleeper(Arc::new(CancelSleep));
    let tok = CancelToken::new();
    let e = c.stream_turn(&req(), &tok, &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::Cancelled));
    assert_eq!(seen.lock().unwrap().len(), 1);
}
