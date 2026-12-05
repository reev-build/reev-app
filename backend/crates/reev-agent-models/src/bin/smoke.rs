//! Live smoke harness for provider request bodies, with recorded-fixture replay.
//!
//! One command for a real-key run:
//!   REEV_SMOKE_BASE_URL=https://api.z.ai/api/anthropic REEV_SMOKE_API_KEY=... REEV_SMOKE_MODEL=GLM-5.3 \
//!     cargo run -p reev-agent-models --bin smoke -- smoke
//!
//! Modes:
//!   smoke    record (only when REEV_SMOKE_API_KEY + REEV_SMOKE_BASE_URL are set), then replay
//!   record   capture the exact request body the client sends, then do one live call and save the raw SSE response
//!   baseline write the offline baseline fixtures (no key, no network)
//!   replay   serve the recorded fixture from a local server and run the full client against it; checks decode,
//!            usage and that the request body still matches the recorded one
//!
//! Env: REEV_SMOKE_API (anthropic-messages | openai-chat-completions | openai-responses, default anthropic-messages),
//! REEV_SMOKE_MODEL (default GLM-5.3), REEV_SMOKE_DIR (fixture dir, default tests/fixtures/smoke).
//! The recorded SSE is a provider response to a throwaway prompt; never commit a fixture whose body contains secrets.
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::Message;
use reev_agent_models::auth::{AuthSource, StaticKey};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use reev_agent_models::types::ApiType;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

const PROMPT: &str = "Reply with exactly: ok";

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(e, d)| if e.is_empty() { format!("data: {d}\n\n") } else { format!("event: {e}\ndata: {d}\n\n") }).collect()
}
/// Minimal valid stream per API, used for the request-capture step and the offline baseline fixtures.
fn sample_stream(api: ApiType) -> String {
    match api {
        ApiType::GoogleLive => String::new(), // WebSocket API: covered by tests/live_ws.rs, not by this HTTP smoke tool
        ApiType::AnthropicMessages => sse(&[
            ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":5,"output_tokens":1}}})),
            ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
            ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"ok"}})),
            ("content_block_stop", json!({"type":"content_block_stop","index":0})),
            ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":2}})),
            ("message_stop", json!({"type":"message_stop"})),
        ]),
        ApiType::OpenAiChat => {
            let s = sse(&[("", json!({"choices":[{"delta":{"content":"ok"},"finish_reason":null}]})), ("", json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}))]);
            format!("{s}data: [DONE]\n\n")
        }
        ApiType::OpenAiResponses => sse(&[
            ("response.output_text.delta", json!({"type":"response.output_text.delta","delta":"ok"})),
            ("response.completed", json!({"type":"response.completed","response":{"usage":{"input_tokens":5,"output_tokens":2,"input_tokens_details":{"cached_tokens":0}}}})),
        ]),
    }
}

/// Serve one SSE response (7-byte chunks, like a mobile network), capture the request head + body.
fn serve_once(body: &str) -> (String, Arc<Mutex<(String, String)>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new((String::new(), String::new())));
    let s2 = seen.clone();
    let body = body.to_string();
    std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut buf = vec![];
        let mut tmp = [0u8; 4096];
        let (head_end, clen) = loop {
            let n = c.read(&mut tmp).unwrap();
            if n == 0 { return; }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                let cl = h.lines().find_map(|l| l.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                break (p + 4, cl);
            }
        };
        while buf.len() < head_end + clen {
            let n = c.read(&mut tmp).unwrap();
            if n == 0 { break; }
            buf.extend_from_slice(&tmp[..n]);
        }
        *s2.lock().unwrap() = (String::from_utf8_lossy(&buf[..head_end]).to_string(), String::from_utf8_lossy(&buf[head_end..]).to_string());
        c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n").unwrap();
        for ch in body.as_bytes().chunks(7) { if c.write_all(ch).is_err() { break; } let _ = c.flush(); }
    });
    (url, seen)
}

fn client_for(base_url: &str, api: ApiType, model: &str) -> CoreModelClient {
    let rule = json!({"providerId":"smoke","providerName":"Smoke","config":{"access":{"type":"api-key","apiKey":"smoke-key"},"api":{"type":api.as_str(),"baseUrl":base_url},"personalModelIds":[model]}});
    CoreModelClient::new(Arc::new(ProviderDirectory::fixed(vec![rule], None)), None, Arc::new(UreqTransport::new()))
}
fn fixed_request(model: &str) -> ModelRequest {
    let mut m = Message::user(PROMPT, None);
    m.id = "smoke-m1".into(); // fixed id: the request body must be byte-stable between record and replay
    // explicit level (required for models that declare levels): "high" is what the old silent fallback picked for
    // GLM-5.3, so the recorded fixture bodies stay byte-identical. REEV_SMOKE_LEVEL overrides it for providers whose
    // fallback levels differ (personal providers: disabled/enabled).
    let level = std::env::var("REEV_SMOKE_LEVEL").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "high".into());
    ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"smoke","modelId":model,"options":{"reasoningLevel":level}})), thought_level: None, system: None, messages: vec![m].into(), tools: vec![] }
}
struct Turn { text: String, usage_in: u64, stop: String }
fn run(c: &CoreModelClient, r: &ModelRequest) -> Result<Turn, String> {
    let cancel: reev_agent_core::types::Cancel = Arc::new(AtomicBool::new(false));
    let (mut text, mut usage_in, mut events) = (String::new(), 0u64, 0usize);
    let stop = c.stream(r, &cancel, &mut |ev| {
        events += 1;
        match ev {
            ModelEvent::Text(t) => text.push_str(&t),
            ModelEvent::Usage(u) => usage_in = u.input_tokens + u.cache_read_tokens,
            _ => {}
        }
    }).map_err(|e| format!("{}: {}", e.kind, e.message))?;
    if events == 0 { return Err("no events decoded".into()); }
    Ok(Turn { text, usage_in, stop: format!("{stop:?}") })
}

struct Cfg { api: ApiType, model: String, dir: String, base: Option<String>, key: Option<String> }
fn cfg() -> Cfg {
    let e = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let api = e("REEV_SMOKE_API").as_deref().and_then(ApiType::parse).unwrap_or(ApiType::AnthropicMessages);
    Cfg { api, model: e("REEV_SMOKE_MODEL").unwrap_or_else(|| "GLM-5.3".into()), dir: e("REEV_SMOKE_DIR").unwrap_or_else(|| "tests/fixtures/smoke".into()), base: e("REEV_SMOKE_BASE_URL"), key: e("REEV_SMOKE_API_KEY") }
}

/// Capture the exact request body the full client stack sends (against a local server), save it as the fixture.
fn capture_request(c: &Cfg) -> Value {
    let (url, seen) = serve_once(&sample_stream(c.api));
    let t = run(&client_for(&url, c.api, &c.model), &fixed_request(&c.model)).expect("capture turn");
    assert_eq!(t.text, "ok");
    let (_, body) = seen.lock().unwrap().clone();
    serde_json::from_str(&body).expect("request body is JSON")
}

fn record(c: &Cfg) -> Result<(), String> {
    std::fs::create_dir_all(&c.dir).map_err(|e| e.to_string())?;
    let req = capture_request(c);
    std::fs::write(format!("{}/{}-request.json", c.dir, c.api.as_str()), serde_json::to_string_pretty(&req).unwrap()).map_err(|e| e.to_string())?;
    println!("captured request body ({} bytes) -> {}/{}-request.json", req.to_string().len(), c.dir, c.api.as_str());
    let (base, key) = match (&c.base, &c.key) { (Some(b), Some(k)) => (b.clone(), k.clone()), _ => return Err("REEV_SMOKE_BASE_URL and REEV_SMOKE_API_KEY are required for a live record".into()) };
    let url = match c.api {
        ApiType::AnthropicMessages => reev_agent_models::anthropic::messages_url(&base),
        ApiType::OpenAiChat => reev_agent_models::openai::chat_url(&base),
        ApiType::OpenAiResponses => reev_agent_models::openai::responses_url(&base),
        ApiType::GoogleLive => return Err("google-liveapi is a WebSocket API; this smoke tool is HTTP only".into()),
    };
    let mut call = ureq::post(&url).set("content-type", "application/json").set("accept", "text/event-stream");
    for (k, v) in StaticKey(key).headers(c.api).map_err(|e| e.to_string())? { call = call.set(&k, &v); }
    let started = std::time::Instant::now();
    let (status, body) = match call.send_string(&req.to_string()) {
        Ok(r) => (r.status(), r.into_string().map_err(|e| e.to_string())?),
        Err(ureq::Error::Status(s, r)) => (s, r.into_string().unwrap_or_default()),
        Err(e) => return Err(format!("transport: {e}")),
    };
    std::fs::write(format!("{}/{}-response.sse", c.dir, c.api.as_str()), &body).map_err(|e| e.to_string())?;
    let result = json!({"status":status,"ms":started.elapsed().as_millis(),"api":c.api.as_str(),"model":c.model,"url":url});
    std::fs::write(format!("{}/{}-result.json", c.dir, c.api.as_str()), serde_json::to_string_pretty(&result).unwrap()).map_err(|e| e.to_string())?;
    println!("live call: HTTP {status} in {}ms, {} response bytes -> {}/{}-response.sse", started.elapsed().as_millis(), body.len(), c.dir, c.api.as_str());
    if status != 200 { return Err(format!("provider answered HTTP {status}; response saved, replay will fail until the call succeeds")); }
    Ok(())
}

fn baseline(c: &Cfg) -> Result<(), String> {
    std::fs::create_dir_all(&c.dir).map_err(|e| e.to_string())?;
    for api in [ApiType::AnthropicMessages, ApiType::OpenAiChat, ApiType::OpenAiResponses] {
        let c2 = Cfg { api, ..Cfg { api: c.api, model: c.model.clone(), dir: c.dir.clone(), base: None, key: None } };
        let req = capture_request(&c2);
        std::fs::write(format!("{}/{}-request.json", c.dir, api.as_str()), serde_json::to_string_pretty(&req).unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(format!("{}/{}-response.sse", c.dir, api.as_str()), sample_stream(api)).map_err(|e| e.to_string())?;
        std::fs::write(format!("{}/{}-result.json", c.dir, api.as_str()), serde_json::to_string_pretty(&json!({"status":200,"baseline":true,"api":api.as_str()})).unwrap()).map_err(|e| e.to_string())?;
        println!("baseline fixture for {}", api.as_str());
    }
    Ok(())
}

fn replay(c: &Cfg) -> Result<(), String> {
    let body = std::fs::read_to_string(format!("{}/{}-response.sse", c.dir, c.api.as_str()))
        .map_err(|_| format!("no fixture for {}; run: cargo run -p reev-agent-models --bin smoke -- baseline (offline) or record (with a key)", c.api.as_str()))?;
    let (url, seen) = serve_once(&body);
    let t = run(&client_for(&url, c.api, &c.model), &fixed_request(&c.model))?;
    let mut problems = vec![];
    if t.text.trim().is_empty() { problems.push("no text decoded".to_string()); }
    if t.usage_in == 0 { problems.push("no usage decoded".to_string()); }
    if let Ok(want) = std::fs::read_to_string(format!("{}/{}-request.json", c.dir, c.api.as_str())) {
        let got: Value = serde_json::from_str(&seen.lock().unwrap().1).map_err(|e| e.to_string())?;
        let want: Value = serde_json::from_str(&want).map_err(|e| e.to_string())?;
        if got != want { problems.push(format!("request body drifted from the recorded fixture:\nrecorded: {}\nnow:      {}", serde_json::to_string(&want).unwrap(), serde_json::to_string(&got).unwrap())); }
    }
    println!("replay {}: stop={} text={:?} input_tokens={}", c.api.as_str(), t.stop, t.text, t.usage_in);
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "smoke".into());
    let c = cfg();
    let r = match mode.as_str() {
        "baseline" => baseline(&c),
        "record" => record(&c),
        "replay" => replay(&c),
        "smoke" => {
            let rec = if c.base.is_some() && c.key.is_some() { record(&c) } else { println!("no REEV_SMOKE_API_KEY/REEV_SMOKE_BASE_URL: replaying existing fixtures"); Ok(()) };
            rec.and_then(|_| replay(&c))
        }
        other => Err(format!("unknown mode {other:?} (smoke|record|baseline|replay)")),
    };
    if let Err(e) = r {
        eprintln!("smoke {mode} failed: {e}");
        std::process::exit(1);
    }
    println!("smoke {mode} OK ({})", c.api.as_str());
}
