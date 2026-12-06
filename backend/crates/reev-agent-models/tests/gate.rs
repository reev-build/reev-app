//! Gate responses (provider refuses the client): classified, never retried, never answered by changing identity.
use reev_agent_core::traits::{ModelClient, ModelError as CoreErr, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message};
use reev_agent_models::auth::StaticKey;
use reev_agent_models::breaker::{BreakerClient, HealthState};
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::gate::{self, Gate};
use reev_agent_models::rules::ModelRules;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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


fn client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::OpenAiChat, base_url: url.into(), model_id: "deepseek-v4-flash".into(), headers: vec![] };
    HttpModelClient::new(ep, Arc::new(StaticKey("k".into())), Arc::new(UreqTransport::new()), &ModelRules::builtin()).unwrap()
}
fn run(c: &HttpModelClient) -> (Result<TurnResult, ModelError>, usize) {
    let mut retries = 0;
    let mut tr = TurnRequest::new("sys", vec![json!({"role":"user","content":"hi"})]);
    tr.reasoning_level = "high".into();
    let r = c.stream_turn(&tr, &CancelToken::new(), &mut |e| if let StreamEvent::Retrying { .. } = e { retries += 1 });
    (r, retries)
}
fn gate_err(r: Result<TurnResult, ModelError>) -> (String, String) {
    match r { Err(ModelError::Gate { code, message }) => (code, message), other => panic!("expected a gate error, got {other:?}") }
}

#[test]
fn free_tier_refusal_is_one_request_with_a_clear_message_and_no_identity_change() {
    let (url, seen) = serve(vec![err(403, r#"{"type":"error","error":{"type":"FreeTierError","message":"Free tier is only available in OpenCode"}}"#, vec![]), ok("data: [DONE]\n\n".into())]);
    let (r, retries) = run(&client(&url));
    let (code, msg) = gate_err(r);
    assert_eq!((code.as_str(), retries), ("free-tier", 0));
    assert!(msg.starts_with("[gate:free-tier]") && msg.contains("own API key") && msg.contains("403"), "{msg}");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 1, "no retry burst");
    let head = seen[0].0.to_lowercase();
    assert!(!head.contains("opencode") && !head.contains("x-session") && head.contains("authorization: bearer k"), "the client never borrows another client identity: {head}");
}

#[test]
fn edge_challenge_page_is_a_gate_not_a_retryable_503() {
    let (url, seen) = serve(vec![err(503, "<!DOCTYPE html><html><head><title>Just a moment...</title></head><body>Cloudflare</body></html>", vec![]), ok("x".into())]);
    let (r, retries) = run(&client(&url));
    assert_eq!(gate_err(r).0, "edge-challenge");
    assert_eq!((retries, seen.lock().unwrap().len()), (0, 1));
}

#[test]
fn free_usage_cap_and_official_app_refusals_stop_immediately() {
    let (url, seen) = serve(vec![err(429, r#"{"error":{"type":"FreeUsageLimitError","message":"limit"}}"#, vec![("Retry-After", "1")])]);
    assert_eq!(gate_err(run(&client(&url)).0).0, "free-usage-limit");
    assert_eq!(seen.lock().unwrap().len(), 1);
    let (url, _) = serve(vec![err(403, r#"{"error":{"message":"We noticed unusual activity. Please use the official app."}}"#, vec![])]);
    assert_eq!(gate_err(run(&client(&url)).0).0, "official-client-only");
}

#[test]
fn ordinary_errors_keep_their_old_handling() {
    let (url, _) = serve(vec![err(401, r#"{"error":{"message":"Invalid API key"}}"#, vec![]), err(401, r#"{"error":{"message":"Invalid API key"}}"#, vec![])]);
    assert!(matches!(run(&client(&url)).0, Err(ModelError::Auth { status: 401, .. })));
    let (url, _) = serve(vec![err(400, r#"{"error":{"message":"bad param"}}"#, vec![])]);
    assert!(matches!(run(&client(&url)).0, Err(ModelError::BadRequest { status: 400, .. })));
}

// ---- health layer: a gate takes the provider out of rotation at once so the next provider is used ----
struct Fake { calls: AtomicUsize, script: Mutex<Vec<Result<StopReason, CoreErr>>> }
impl ModelClient for Fake {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, CoreErr> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut s = self.script.lock().unwrap();
        if s.is_empty() { Ok(StopReason::EndTurn) } else { s.remove(0) }
    }
}
fn req(p: &str) -> ModelRequest {
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":p,"modelId":"m"})), thought_level: None, system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] }
}

#[test]
fn a_gate_opens_the_circuit_at_once_and_the_cooldown_matches_the_gate() {
    let msg = gate::tag(Gate::FreeTier, "403 FreeTierError");
    let fake = Arc::new(Fake { calls: AtomicUsize::new(0), script: Mutex::new(vec![Err(CoreErr { kind: "gate".into(), message: msg, retryable: false })]) });
    let now = Arc::new(AtomicI64::new(1_000_000));
    let n2 = now.clone();
    let b = BreakerClient::new(fake.clone()).with_clock(move || n2.load(Ordering::SeqCst));
    let cancel: Cancel = Arc::new(AtomicBool::new(false));
    let e = b.stream(&req("opencode-free"), &cancel, &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "gate");
    assert_eq!(b.health("opencode-free").unwrap().state, HealthState::Open, "one gate is enough");
    // other providers are untouched
    assert!(b.stream(&req("zai"), &cancel, &mut |_| {}).is_ok());
    // the open provider is not called again
    let e = b.stream(&req("opencode-free"), &cancel, &mut |_| {}).unwrap_err();
    assert_eq!(e.kind, "circuit_open");
    assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
    // free-tier gate: an hour; just before that it is still out, after it a probe is allowed
    now.fetch_add(3_500_000, Ordering::SeqCst);
    assert_eq!(b.stream(&req("opencode-free"), &cancel, &mut |_| {}).unwrap_err().kind, "circuit_open");
    now.fetch_add(200_000, Ordering::SeqCst);
    assert!(b.stream(&req("opencode-free"), &cancel, &mut |_| {}).is_ok());
    assert_eq!(b.health("opencode-free").unwrap().state, HealthState::Closed);
}

#[test]
fn the_gate_error_survives_the_core_error_mapping_with_its_tag() {
    let e = ModelError::Gate { code: "edge-challenge".into(), message: gate::tag(Gate::EdgeChallenge, "503") };
    assert_eq!((e.code(), e.is_retryable()), ("gate", false));
    assert_eq!(gate::tag_code(&e.to_string()), Some("edge-challenge"));
}
