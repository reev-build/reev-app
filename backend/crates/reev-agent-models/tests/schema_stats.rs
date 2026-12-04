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
fn tool_turn(args_parts: &[&str]) -> String {
    let mut ev = vec![json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"read","arguments":args_parts[0]}}]}}]})];
    for p in &args_parts[1..] { ev.push(json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":p}}]}}]})); }
    ev.push(json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":10,"completion_tokens":5}}));
    sse(ev)
}

#[test]
fn every_tool_call_is_counted_per_provider_and_model_without_changing_the_result() {
    let (url, _) = serve(vec![ok(tool_turn(&["{\"path\":", "\"a\"}"])), ok(tool_turn(&["{\"count\":1}"])), ok(tool_turn(&["{\"path\":\"SECRET-CUT"]))]);
    let dir = ProviderDirectory::fixed(vec![json!({"providerId":"p1","config":{"api":{"type":"openai-chat-completions","baseUrl":url},"access":{"type":"api-key","apiKey":"sk"},"builtinModelIds":["deepseek-v4-flash"]}})],
        Some(json!({"providerId":"p1","modelId":"deepseek-v4-flash"})));
    let cm = CoreModelClient::new(Arc::new(dir), None, Arc::new(UreqTransport::new()));
    let log = std::env::temp_dir().join(format!("e2e-schema-{}.jsonl", std::process::id()));
    let _ = std::fs::remove_file(&log);
    cm.schema_stats.set_log(Some(log.clone()));
    let tools = vec![ToolSpec { name: "read".into(), description: "d".into(), input_schema: json!({"type":"object","required":["path"],"properties":{"path":{"type":"string"}}}) }];
    let mr = ModelRequest { session_id: None, model: None, model_selection: None, thought_level: Some("high".into()), system: None, messages: vec![Message::user("hi", None)].into(), tools };
    let cancel = Arc::new(AtomicBool::new(false));
    let mut inputs: Vec<Value> = vec![];
    for _ in 0..3 {
        cm.stream(&mr, &cancel, &mut |e| if let ModelEvent::ToolCall(c) = e { inputs.push(c.input) }).unwrap();
    }
    // behaviour unchanged: the engine still gets all three calls, the truncated one still carries its _arguments_error
    assert_eq!(inputs.len(), 3);
    assert_eq!(inputs[0], json!({"path":"a"}));
    assert!(inputs[2].get("_arguments_error").is_some());
    let j = cm.schema_stats.call("provider.schemaStats").unwrap();
    let row = &j["providers"][0];
    assert_eq!((row["provider"].as_str(), row["model"].as_str(), row["calls"].as_u64(), row["invalid"].as_u64()), (Some("p1"), Some("deepseek-v4-flash"), Some(3), Some(2)));
    assert_eq!(row["byKind"]["missing_required"], 1);
    assert_eq!(row["byKind"]["truncated_or_invalid_json"], 1);
    assert!((row["invalidRate"].as_f64().unwrap() - 2.0 / 3.0).abs() < 1e-9);
    let logged = std::fs::read_to_string(&log).unwrap();
    assert_eq!(logged.lines().count(), 2);
    assert!(!logged.contains("SECRET") && !j.to_string().contains("SECRET"));
    cm.schema_stats.call("provider.schemaStats.reset").unwrap();
    assert_eq!(cm.schema_stats.snapshot()["totals"]["calls"], 0);
    let _ = std::fs::remove_file(log);
}
