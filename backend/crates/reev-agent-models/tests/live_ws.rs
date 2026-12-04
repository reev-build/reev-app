//! Gemini Live over a real local WebSocket (no network): frames, fallback to transcription, tools, errors, cancel.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::{accept_hdr, handshake::server::{Request, Response}, Message};

#[derive(Default, Clone)]
struct Seen { setups: Vec<Value>, contents: Vec<Value>, headers: Vec<Vec<(String, String)>> }

/// `script(conn_index, setup) -> Action`.
enum Action { Frames(Vec<Value>), CloseBeforeSetup(u16, &'static str), Http401, Silent }
fn serve(script: impl Fn(usize, &Value) -> Action + Send + 'static) -> (String, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for (i, conn) in l.incoming().enumerate() {
            let Ok(conn) = conn else { return };
            let s = s2.clone();
            handle(i, conn, &script, s);
        }
    });
    (url, seen)
}
fn handle(i: usize, conn: TcpStream, script: &dyn Fn(usize, &Value) -> Action, seen: Arc<Mutex<Seen>>) {
    let hdrs = Arc::new(Mutex::new(vec![]));
    let h2 = hdrs.clone();
    let cb = move |req: &Request, resp: Response| {
        *h2.lock().unwrap() = req.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect::<Vec<_>>();
        Ok(resp)
    };
    let mut peek = [0u8; 1];
    let _ = conn.peek(&mut peek);
    let Ok(mut ws) = accept_hdr(conn, cb) else { return };
    let setup: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
    seen.lock().unwrap().headers.push(hdrs.lock().unwrap().clone());
    seen.lock().unwrap().setups.push(setup["setup"].clone());
    match script(i, &setup["setup"]) {
        Action::CloseBeforeSetup(code, why) => {
            let _ = ws.close(Some(tungstenite::protocol::CloseFrame { code: code.into(), reason: why.into() }));
            let _ = ws.flush();
            while ws.read().is_ok() {}
        }
        Action::Silent => { std::thread::sleep(Duration::from_secs(3)); }
        Action::Http401 => {}
        Action::Frames(frames) => {
            // Gemini Live sends JSON as binary frames.
            ws.send(Message::Binary(json!({"setupComplete": {}}).to_string().into_bytes())).unwrap();
            let c: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
            seen.lock().unwrap().contents.push(c["clientContent"].clone());
            for f in frames { if ws.send(Message::Binary(f.to_string().into_bytes())).is_err() { return; } }
            let _ = ws.read();
        }
    }
}
fn client(url: &str, headers: Vec<(String, String)>) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: url.into(), model_id: "live-model-x".into(), headers };
    HttpModelClient::with_defaults(ep, Arc::new(StaticKey("KEY123".into()))).unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() })
}
fn req() -> TurnRequest { TurnRequest::new("sys", vec![json!({"role":"user","content":"hello"})]) }
fn text_turn() -> Vec<Value> {
    vec![
        json!({"serverContent":{"modelTurn":{"parts":[{"text":"Hi "}]}}}),
        json!({"serverContent":{"modelTurn":{"parts":[{"text":"there"}]}}}),
        json!({"serverContent":{"generationComplete":true},"usageMetadata":{"promptTokenCount":7,"responseTokenCount":2}}),
        json!({"serverContent":{"turnComplete":true}}),
    ]
}

#[test]
fn text_round_trip_sends_text_setup_with_header_key() {
    let (url, seen) = serve(|_, _| Action::Frames(text_turn()));
    let c = client(&url, vec![]);
    let mut evs = vec![];
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |e| evs.push(e)).unwrap();
    assert_eq!(r.text(), "Hi there");
    assert_eq!(r.stop_reason, StopReason::EndTurn);
    assert_eq!(r.usage.input_tokens, 7);
    assert_eq!(evs.iter().filter(|e| matches!(e, StreamEvent::Usage(_))).count(), 1);
    let s = seen.lock().unwrap();
    assert_eq!(s.setups[0]["model"], "models/live-model-x");
    assert_eq!(s.setups[0]["generationConfig"]["responseModalities"], json!(["TEXT"]));
    assert_eq!(s.contents[0]["turns"][0]["parts"][0]["text"], "hello");
    assert_eq!(s.contents[0]["turnComplete"], true);
    assert!(s.headers[0].iter().any(|(k, v)| k == "x-goog-api-key" && v == "KEY123"));
}

#[test]
fn audio_only_model_falls_back_to_transcription_and_is_remembered() {
    let (url, seen) = serve(|_, setup| {
        if setup["generationConfig"]["responseModalities"][0] == "TEXT" { return Action::CloseBeforeSetup(1007, "invalid payload"); }
        Action::Frames(vec![
            json!({"serverContent":{"modelTurn":{"parts":[{"inlineData":{"mimeType":"audio/pcm;rate=24000","data":"AAAA"}}]}}}),
            json!({"serverContent":{"outputTranscription":{"text":"Hi "}}}),
            json!({"serverContent":{"outputTranscription":{"text":"there"}}}),
            json!({"serverContent":{"turnComplete":true}}),
        ])
    });
    let c = client(&url, vec![]);
    let r = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r.text(), "Hi there");
    let r2 = c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(r2.text(), "Hi there");
    let s = seen.lock().unwrap();
    let modes: Vec<&str> = s.setups.iter().map(|x| x["generationConfig"]["responseModalities"][0].as_str().unwrap()).collect();
    assert_eq!(modes, ["TEXT", "AUDIO", "AUDIO"], "second turn goes straight to transcription");
    assert_eq!(s.setups[1]["outputAudioTranscription"], json!({}));
    assert!(s.setups[1].get("speechConfig").is_none());
}

#[test]
fn forced_option_uses_transcription_and_marker_header_is_not_sent() {
    let (url, seen) = serve(|_, _| Action::Frames(vec![json!({"serverContent":{"outputTranscription":{"text":"ok"},"turnComplete":true}})]));
    let c = client(&url, vec![(reev_agent_models::live::FORCE_TRANSCRIBE_HEADER.into(), "1".into()), ("x-extra".into(), "1".into())]);
    assert_eq!(c.stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap().text(), "ok");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups.len(), 1);
    assert_eq!(s.setups[0]["generationConfig"]["responseModalities"], json!(["AUDIO"]));
    assert!(s.headers[0].iter().all(|(k, _)| !k.starts_with("x-reev")));
    assert!(s.headers[0].iter().any(|(k, _)| k == "x-extra"));
}

#[test]
fn tool_call_turn_then_function_response_in_next_history() {
    let (url, seen) = serve(|i, _| if i == 0 {
        Action::Frames(vec![json!({"toolCall":{"functionCalls":[{"id":"fc1","name":"Read","args":{"path":"a.txt"}}]}})])
    } else { Action::Frames(text_turn()) });
    let c = client(&url, vec![]);
    let mut r1 = req();
    r1.tools = vec![json!({"name":"Read","description":"read","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}})];
    let t1 = c.stream_turn(&r1, &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(t1.stop_reason, StopReason::ToolUse);
    assert_eq!(t1.tool_calls()[0]["input"], json!({"path":"a.txt"}));
    let mut r2 = req();
    r2.tools = r1.tools.clone();
    r2.messages.push(t1.as_message());
    r2.messages.push(json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"fc1","content":"file body"}]}));
    assert_eq!(c.stream_turn(&r2, &CancelToken::new(), &mut |_| {}).unwrap().text(), "Hi there");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups[0]["tools"][0]["functionDeclarations"][0]["name"], "Read");
    assert_eq!(s.setups[0]["tools"][0]["functionDeclarations"][0]["behavior"], "BLOCKING");
    let turns = s.contents[1]["turns"].as_array().unwrap();
    assert_eq!(turns[1]["parts"][0]["functionCall"]["id"], "fc1");
    assert_eq!(turns[2]["parts"][0]["functionResponse"]["response"]["output"], "file body");
}

#[test]
fn blocking_behavior_rejected_retries_without_it() {
    let (url, seen) = serve(|_, setup| {
        if setup["tools"][0]["functionDeclarations"][0].get("behavior").is_some() {
            return Action::CloseBeforeSetup(1007, "Unknown field behavior in function declaration");
        }
        Action::Frames(text_turn())
    });
    let c = client(&url, vec![]);
    let mut r = req();
    r.tools = vec![json!({"name":"Read","description":"read","input_schema":{"type":"object","properties":{"path":{"type":"string"}}}})];
    let t = c.stream_turn(&r, &CancelToken::new(), &mut |_| {}).unwrap();
    assert_eq!(t.text(), "Hi there");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups.len(), 2, "one attempt with BLOCKING, one without");
    assert_eq!(s.setups[0]["tools"][0]["functionDeclarations"][0]["behavior"], "BLOCKING");
    assert!(s.setups[1]["tools"][0]["functionDeclarations"][0].get("behavior").is_none());
    assert_eq!(s.setups[1]["generationConfig"]["responseModalities"], json!(["TEXT"]), "behavior retry keeps TEXT");
}

#[test]
fn handshake_401_is_auth_error() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut s, _) = l.accept().unwrap();
        let mut buf = [0u8; 2048];
        let _ = s.read(&mut buf);
        let body = r#"{"error":{"message":"API key not valid"}}"#;
        let _ = s.write_all(format!("HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes());
    });
    let e = client(&url, vec![]).stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(&e, ModelError::Auth { status: 401, message } if message.contains("API key not valid")), "{e:?}");
}

#[test]
fn text_rejection_that_persists_in_transcription_mode_is_a_clear_error() {
    let (url, seen) = serve(|_, _| Action::CloseBeforeSetup(1007, "invalid payload"));
    let e = client(&url, vec![]).stream_turn(&req(), &CancelToken::new(), &mut |_| {}).unwrap_err();
    assert!(matches!(e, ModelError::BadRequest { status: 400, .. }), "{e:?}");
    assert_eq!(seen.lock().unwrap().setups.len(), 2, "one TEXT attempt, one transcription attempt, no more");
}

#[test]
fn cancel_stops_a_silent_connection() {
    let (url, _) = serve(|_, _| Action::Silent);
    let c = client(&url, vec![]);
    let tok = CancelToken::new();
    let t2 = tok.clone();
    std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(400)); t2.cancel(); });
    let t = std::time::Instant::now();
    let e = c.stream_turn(&req(), &tok, &mut |_| {}).unwrap_err();
    assert_eq!(e, ModelError::Cancelled);
    assert!(t.elapsed() < Duration::from_secs(2));
}
