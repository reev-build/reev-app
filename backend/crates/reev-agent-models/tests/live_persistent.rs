//! One socket per reply: the Live transport keeps the reply's WebSocket open across its tool steps and answers each
//! `toolCall` with `toolResponse` on that same socket, so the history is sent once. Same loopback harness as
//! `live_baseline` - same scripted reply, same 100 ms simulated handshake - run against the reply-scoped path, so the two
//! `LIVE_*` lines compare line for line. The fallback gets its own case: a socket that dies mid-reply reconnects and the
//! reply still completes.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::live_ws::LiveSessions;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tungstenite::{accept, Message};

const TOOL_STEPS: usize = 3;
const HANDSHAKE_MS: u64 = 100;

#[derive(Clone, Copy)]
enum Mode {
    /// One step per connection, closed after the step (the shape `live_baseline` measures).
    PerStep,
    /// One connection for the whole reply: the tool answer comes back as `toolResponse`.
    Persistent,
    /// `Persistent`, but the server drops the socket instead of serving this step.
    DropAt(usize),
}

#[derive(Default, Clone)]
struct Seen {
    connections: usize,
    /// Bytes of each `clientContent`: the history a step sent.
    history_bytes: Vec<usize>,
    /// Bytes of each `toolResponse`.
    toolresp_bytes: Vec<usize>,
    /// Turns carried by each `clientContent`.
    turns: Vec<usize>,
    /// Steps served so far, across connections: a reconnect picks the reply up where it stopped.
    steps: usize,
    /// The `DropAt` socket has already been lost (it dies once: the reconnect must be able to finish the reply).
    dropped: bool,
}

fn serve(mode: Mode) -> (String, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { return };
            handle(conn, s2.clone(), mode);
        }
    });
    (url, seen)
}

fn handle(conn: TcpStream, seen: Arc<Mutex<Seen>>, mode: Mode) {
    let Ok(mut ws) = accept(conn) else { return };
    let _setup: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
    seen.lock().unwrap().connections += 1;
    // The simulated handshake: every connection pays it before `setupComplete`, on both paths.
    std::thread::sleep(Duration::from_millis(HANDSHAKE_MS));
    if ws.send(Message::Binary(json!({"setupComplete": {}}).to_string().into_bytes())).is_err() { return; }
    loop {
        let frame = match ws.read() { Ok(Message::Text(t)) => t, Ok(_) => continue, Err(_) => return };
        let v: Value = match serde_json::from_str(&frame) { Ok(v) => v, Err(_) => return };
        let step = {
            let mut g = seen.lock().unwrap();
            // The socket dies while this step is being served; the step stays unserved, so a reconnect gets it.
            if matches!(mode, Mode::DropAt(n) if n == g.steps) && !g.dropped {
                g.dropped = true;
                return;
            }
            g.steps
        };
        {
            let mut g = seen.lock().unwrap();
            if v.get("clientContent").is_some() {
                g.history_bytes.push(frame.len());
                g.turns.push(v["clientContent"]["turns"].as_array().map(|a| a.len()).unwrap_or(0));
            } else if v.get("toolResponse").is_some() {
                g.toolresp_bytes.push(frame.len());
            }
            g.steps += 1;
        }
        let frames = if step < TOOL_STEPS {
            vec![
                json!({"toolCall":{"functionCalls":[{"id":format!("fc-{step}"),"name":"Read","args":{"path":format!("f{step}.txt")}}]}}),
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
        if matches!(mode, Mode::PerStep) || step >= TOOL_STEPS { let _ = ws.close(None); return; }
    }
}

fn client(url: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: url.into(), model_id: "live-model-x".into(), headers: vec![] };
    HttpModelClient::with_defaults(ep, Arc::new(StaticKey("KEY".into())))
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() })
}

/// Drive one reply the way the engine does: a step per tool call, the result appended to the history, the next step sent.
/// `pause` runs between steps (the long-tool case).
fn drive(c: &HttpModelClient, mut pause: impl FnMut(usize)) -> (Vec<u128>, Vec<u128>, String) {
    let tool = json!({"name":"Read","description":"read","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}});
    let mut messages = vec![json!({"role":"user","content":"read three files"})];
    let (mut ttfb, mut step_ms) = (vec![], vec![]);
    let mut text = String::new();
    for step in 0..=TOOL_STEPS {
        let mut req = TurnRequest::new("sys", messages.clone());
        req.tools = vec![tool.clone()];
        let start = Instant::now();
        let mut first: Option<Instant> = None;
        let r = c.stream_turn(&req, &CancelToken::new(), &mut |e| {
            if first.is_none() && !matches!(e, StreamEvent::Usage(_)) { first = Some(Instant::now()); }
        }).unwrap();
        ttfb.push(first.map(|t| t.duration_since(start).as_millis()).unwrap_or(0));
        step_ms.push(start.elapsed().as_millis());
        if step < TOOL_STEPS {
            assert_eq!(r.stop_reason, StopReason::ToolUse);
            let id = r.tool_calls()[0]["id"].as_str().unwrap().to_string();
            messages.push(r.as_message());
            messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"file body"}]}));
            pause(step);
        } else {
            text = r.text().to_string();
        }
    }
    (ttfb, step_ms, text)
}

#[test]
fn one_socket_per_reply() {
    let (url, seen) = serve(Mode::Persistent);
    let sessions = Arc::new(LiveSessions::new(Duration::from_secs(60)));
    let c = client(&url).with_live_sessions(sessions.clone()).with_session(Some("sess-1".into()));
    let (ttfb, step_ms, text) = drive(&c, |_| {});
    assert_eq!(text, "done");
    let s = seen.lock().unwrap().clone();
    assert_eq!(s.connections, 1, "one WebSocket for the whole reply, whatever the tool count");
    assert_eq!(s.history_bytes.len(), 1, "the history is sent once: {:?}", s.history_bytes);
    assert_eq!(s.toolresp_bytes.len(), TOOL_STEPS, "every tool answer travels on the same socket");
    assert!(s.toolresp_bytes.iter().all(|b| *b < 200), "a tool answer is not a history replay: {:?}", s.toolresp_bytes);
    assert!(ttfb[0] >= HANDSHAKE_MS as u128, "the first step pays the handshake: {ttfb:?}");
    assert!(ttfb[1..].iter().all(|t| *t < 50), "later steps are a round trip, not a handshake: {ttfb:?}");
    assert_eq!(sessions.len(), 0, "no socket stays parked after the reply");
    println!(
        "LIVE_PERSISTENT tool_calls={TOOL_STEPS} connections={} handshake_ms={HANDSHAKE_MS} ttfb_ms={ttfb:?} step_ms={step_ms:?} history_bytes={:?} toolresp_bytes={:?} history_total_bytes={}",
        s.connections, s.history_bytes, s.toolresp_bytes, s.history_bytes.iter().sum::<usize>()
    );
}

#[test]
fn a_lost_socket_still_finishes_the_reply() {
    let (url, seen) = serve(Mode::DropAt(2));
    let sessions = Arc::new(LiveSessions::new(Duration::from_secs(60)));
    let c = client(&url).with_live_sessions(sessions.clone()).with_session(Some("sess-2".into()));
    let (ttfb, _, text) = drive(&c, |_| {});
    assert_eq!(text, "done", "the reply completes even though the socket it was holding died mid-reply");
    let s = seen.lock().unwrap().clone();
    assert_eq!(s.connections, 2, "one reconnect, and the history replay that comes with it");
    assert_eq!(s.history_bytes.len(), 2, "the fallback replays the whole history once: {:?}", s.history_bytes);
    assert_eq!(sessions.len(), 0);
    println!(
        "LIVE_FALLBACK tool_calls={TOOL_STEPS} connections={} ttfb_ms={ttfb:?} history_bytes={:?} toolresp_bytes={:?}",
        s.connections, s.history_bytes, s.toolresp_bytes
    );
}

/// The client-side half of the idle question: nothing reads the parked socket while the engine runs a tool, and the reply
/// must still continue on it afterwards. The server-side session cap can only be measured against the real API.
/// `#[ignore]`: it sleeps for a minute.
#[test]
#[ignore = "sleeps 60s: a long tool run holding a parked socket"]
fn a_minute_long_tool_keeps_its_socket() {
    let (url, seen) = serve(Mode::Persistent);
    let sessions = Arc::new(LiveSessions::new(Duration::from_secs(300)));
    let c = client(&url).with_live_sessions(sessions.clone()).with_session(Some("sess-long".into()));
    let (ttfb, _, text) = drive(&c, |step| if step == 0 { std::thread::sleep(Duration::from_secs(60)); });
    assert_eq!(text, "done");
    let s = seen.lock().unwrap().clone();
    assert_eq!(s.connections, 1, "a 60 s tool run does not cost the socket: {ttfb:?}");
    println!("LIVE_LONG_TOOL tool_calls={TOOL_STEPS} connections={} parked_ms=60000 ttfb_ms={ttfb:?}", s.connections);
}

/// The shape the transport had before this change, on the same server and the same script: one connection per step, the
/// whole history on each. Prints next to `LIVE_PERSISTENT` so the two compare line for line.
#[test]
fn one_socket_per_step_unchanged() {
    let (url, seen) = serve(Mode::PerStep);
    let c = client(&url);
    let (ttfb, step_ms, text) = drive(&c, |_| {});
    assert_eq!(text, "done");
    let s = seen.lock().unwrap().clone();
    assert_eq!(s.connections, TOOL_STEPS + 1, "a step per socket, N+1 per reply with N tool calls");
    assert!(s.history_bytes.windows(2).all(|w| w[1] > w[0]), "every step re-sends a strictly larger history: {:?}", s.history_bytes);
    println!(
        "LIVE_ONESHOT tool_calls={TOOL_STEPS} connections={} handshake_ms={HANDSHAKE_MS} ttfb_ms={ttfb:?} step_ms={step_ms:?} history_bytes={:?} history_total_bytes={}",
        s.connections, s.history_bytes, s.history_bytes.iter().sum::<usize>()
    );
}
