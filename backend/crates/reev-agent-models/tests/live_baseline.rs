//! Live transport baseline (measurement only, no transport change): one reply with N tool calls costs N+1
//! WebSocket connections today, each re-sending the whole history. A loopback server plays Gemini Live with a
//! 100ms simulated handshake; the client is the real `stream_turn` path, driven the way the engine drives it
//! (tool result appended, next turn reconnects). Prints a LIVE_BASELINE line per run for the record.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::{accept, Message};

const TOOL_STEPS: usize = 3;
const HANDSHAKE_MS: u64 = 100;

#[derive(Default, Clone)]
struct Seen { connections: usize, history_bytes: Vec<usize>, turns: Vec<usize> }

/// Connection i < TOOL_STEPS answers a tool call (plus turnComplete, so no quiet-tick wait); the last one answers
/// text. Every connection waits HANDSHAKE_MS before setupComplete, a stand-in for the real handshake latency.
fn serve() -> (String, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { return };
            handle(conn, s2.clone());
        }
    });
    (url, seen)
}

fn handle(conn: TcpStream, seen: Arc<Mutex<Seen>>) {
    let Ok(mut ws) = accept(conn) else { return };
    let _setup: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
    std::thread::sleep(Duration::from_millis(HANDSHAKE_MS));
    if ws.send(Message::Binary(json!({"setupComplete": {}}).to_string().into_bytes())).is_err() { return; }
    let (i, raw) = {
        let mut g = seen.lock().unwrap();
        g.connections += 1;
        (g.connections - 1, String::new())
    };
    let c = match ws.read() { Ok(Message::Text(t)) => t, _ => return };
    let cc: Value = serde_json::from_str(&c).unwrap();
    {
        let mut g = seen.lock().unwrap();
        g.history_bytes.push(c.len());
        g.turns.push(cc["clientContent"]["turns"].as_array().map(|a| a.len()).unwrap_or(0));
    }
    let _ = raw;
    let frames = if i < TOOL_STEPS {
        vec![
            json!({"toolCall":{"functionCalls":[{"id":format!("fc-{i}"),"name":"Read","args":{"path":format!("f{i}.txt")}}]}}),
            json!({"serverContent":{"turnComplete":true}}),
        ]
    } else {
        vec![
            json!({"serverContent":{"modelTurn":{"parts":[{"text":"done"}]}}}),
            json!({"serverContent":{"generationComplete":true},"usageMetadata":{"promptTokenCount":10,"responseTokenCount":1}}),
            json!({"serverContent":{"turnComplete":true}}),
        ]
    };
    for f in frames { if ws.send(Message::Binary(f.to_string().into_bytes())).is_err() { return; } }
    let _ = ws.read();
}

fn client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: url.into(), model_id: "live-model-x".into(), headers: vec![] };
    HttpModelClient::with_defaults(ep, Arc::new(StaticKey("KEY".into())))
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() })
}

#[test]
fn baseline_connections_ttfb_and_history_bytes_per_reply() {
    let (url, seen) = serve();
    let c = client(&url);
    let tool = json!({"name":"Read","description":"read","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}});
    let mut messages = vec![json!({"role":"user","content":"read three files"})];
    let mut ttfb_ms = vec![];
    let mut step_ms = vec![];
    for step in 0..=TOOL_STEPS {
        let mut req = TurnRequest::new("sys", messages.clone());
        req.tools = vec![tool.clone()];
        let start = Instant::now();
        let mut first: Option<Instant> = None;
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |e| {
            if first.is_none() && !matches!(e, StreamEvent::Usage(_)) { first = Some(Instant::now()); }
        }).unwrap();
        ttfb_ms.push(first.map(|t| t.duration_since(start).as_millis()).unwrap_or(0));
        step_ms.push(start.elapsed().as_millis());
        if step < TOOL_STEPS {
            assert_eq!(r.stop_reason, StopReason::ToolUse);
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
        } else {
            assert_eq!(r.text(), "done");
        }
    }
    let s = seen.lock().unwrap().clone();
    // The baseline facts the connection rework is measured against.
    assert_eq!(s.connections, TOOL_STEPS + 1, "one WebSocket per model step, N+1 per reply with N tool calls");
    assert!(s.history_bytes.windows(2).all(|w| w[1] > w[0]), "every step re-sends a strictly larger history: {:?}", s.history_bytes);
    let total_history: usize = s.history_bytes.iter().sum();
    println!(
        "LIVE_BASELINE tool_calls={TOOL_STEPS} connections={} handshake_ms={HANDSHAKE_MS} ttfb_ms={:?} step_ms={:?} history_bytes={:?} turns={:?} history_total_bytes={total_history}",
        s.connections, ttfb_ms, step_ms, s.history_bytes, s.turns
    );
}
