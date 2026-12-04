//! Schema stats through the real adapter: a scripted provider returns valid, schema-violating and truncated tool calls.
use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest};
use reev_agent_core::types::{Message, ToolSpec};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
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



fn sse(events: Vec<Value>) -> String { events.iter().map(|d| format!("data: {d}\n\n")).collect::<String>() + "data: [DONE]\n\n" }
fn text_turn(finish: &str, text: &str) -> String {
    let mut ev = vec![];
    if !text.is_empty() { ev.push(json!({"choices":[{"delta":{"content":text}}]})); }
    ev.push(json!({"choices":[{"delta":{},"finish_reason":finish}],"usage":{"prompt_tokens":10,"completion_tokens":5}}));
    sse(ev)
}
fn cap_of(b: &Value) -> u64 { b["max_tokens"].as_u64().or(b["max_completion_tokens"].as_u64()).expect("cap in body") }

#[test]
fn disabled_by_default_then_clamps_and_retries_once_at_full_cap_when_nothing_was_said() {
    let mut script = vec![ok(text_turn("stop", "hi"))];
    for _ in 0..8 { script.push(ok(text_turn("stop", "ok"))); }
    script.push(ok(text_turn("length", ""))); // clamped call dies on the cap with no output
    script.push(ok(text_turn("stop", "full answer")));
    let (url, seen) = serve(script);
    let dir = ProviderDirectory::fixed(vec![json!({"providerId":"p1","config":{"api":{"type":"openai-chat-completions","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["deepseek-v4-flash"]}})],
        Some(json!({"providerId":"p1","modelId":"deepseek-v4-flash"})));
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let mr = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: Some("high".into()), system: None, messages: vec![Message::user("hi", None)].into(), tools: vec![] };
    let cancel = Arc::new(AtomicBool::new(false));
    cm.stream(&mr, &cancel, &mut |_| {}).unwrap();
    let full = cap_of(&seen.lock().unwrap()[0].1);
    assert_eq!(cm.max_tokens.snapshot()["clamps"], 0);
    cm.max_tokens.call("provider.maxTokens.enable", &json!({"enabled": true})).unwrap();
    for _ in 0..8 { cm.stream(&mr, &cancel, &mut |_| {}).unwrap(); }
    let clamped = cap_of(&seen.lock().unwrap()[8].1);
    assert!(clamped < full, "clamped {clamped} < full {full}");
    let mut text = String::new();
    cm.stream(&mr, &cancel, &mut |e| if let ModelEvent::Text(t) = e { text.push_str(&t) }).unwrap();
    assert_eq!(text, "full answer");
    let s = seen.lock().unwrap();
    assert_eq!(s.len(), 11);
    assert_eq!(cap_of(&s[10].1), full, "retry goes out at the full cap");
    assert_eq!(cm.max_tokens.snapshot()["retries"], 1);
}
