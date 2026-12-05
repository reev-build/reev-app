//! Engine + CoreModelClient end to end over a real local HTTP server (Arabic turn with a tool call and a model-written title).
use reev_agent_core::testing::FakeTools;
use reev_agent_core::AgentClient;
use reev_agent_core::{Engine, EngineConfig, InProcessClient, MemStore};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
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

fn text_stream(t: &str) -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}
fn tool_stream() -> String {
    sse(&[
        ("message_start", json!({"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1}}})),
        ("content_block_start", json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"tu1","name":"echo","input":{}}})),
        ("content_block_delta", json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"msg\":\"أهلا\"}"}})),
        ("content_block_stop", json!({"type":"content_block_stop","index":0})),
        ("message_delta", json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":9}})),
        ("message_stop", json!({"type":"message_stop"})),
    ])
}

#[test]
fn engine_runs_arabic_turn_with_tool_and_model_title_over_http() {
    let (url, seen) = serve(vec![ok(tool_stream()), ok(text_stream("خلصت يا باشا")), ok(text_stream("\"سلام وترحيب\""))]);
    let dir = ProviderDirectory::fixed(
        vec![json!({"providerId":"p1","config":{"api":{"type":"anthropic-messages","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["GLM-5.3"]}})],
        Some(json!({"providerId":"p1","modelId":"GLM-5.3","options":{"reasoningLevel":"high"}})),
    );
    let model = Arc::new(CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new())));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools));
    cfg.generate_titles = true;
    let e = Engine::new(cfg);
    let c = InProcessClient::new(e.clone());
    let id = c.request("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["session"]["sessionId"].as_str().unwrap().to_string();
    c.request("session/send", json!({"sessionId": id, "text": "ازيك يا باشا"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(15)));
    // The model title runs off the turn thread and lands after the session is idle (d252), so
    // wait_idle alone is not enough: read the title before that call finishes and it is still the
    // first-input truncation. Same reason agent-core's own title tests call wait_title.
    assert!(e.wait_title(&id, Duration::from_secs(15)), "the model title call never finished");
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["session"]["title"], "سلام وترحيب", "{snap}");
    let msgs = c.request("session/messages", json!({"sessionId": id})).unwrap().to_string();
    assert!(msgs.contains("خلصت يا باشا") && msgs.contains("echo"), "{msgs}");
    let reqs = seen.lock().unwrap();
    assert_eq!(reqs.len(), 3);
    // the tool result went back to the model in the second request
    assert!(reqs[1].1["messages"].to_string().contains("tool_result"));
}
