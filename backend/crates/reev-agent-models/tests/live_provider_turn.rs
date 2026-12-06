//! The Google Live API provider end to end, through the engine: a provider entry whose `api.type` is
//! `google-liveapi` (what the `google-ai-studio-liveapi` template writes) takes a text turn and gets text back,
//! and a Live model that declares no reasoning levels still sends - the two things that blocked the device.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::rules::ModelRules;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::retry::RetryPolicy;
use reev_services::provider_config::ProviderConfigService;
use reev_agent_models::*;
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tungstenite::{accept, Message};

#[derive(Default, Clone)]
struct Seen { setups: Vec<Value>, contents: Vec<Value> }

/// A Gemini Live endpoint: reads the setup frame, answers `setupComplete`, reads the client content, replies
/// with two text parts and a turn-complete marker (the shape `live_ws.rs` verifies against the decoder).
fn serve() -> (String, Arc<Mutex<Seen>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Seen::default()));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { return };
            let s = s2.clone();
            std::thread::spawn(move || handle(conn, s));
        }
    });
    (url, seen)
}

fn handle(conn: TcpStream, seen: Arc<Mutex<Seen>>) {
    let Ok(mut ws) = accept(conn) else { return };
    let setup: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
    seen.lock().unwrap().setups.push(setup["setup"].clone());
    let _ = ws.send(Message::Binary(json!({"setupComplete": {}}).to_string().into_bytes()));
    let c: Value = match ws.read() { Ok(Message::Text(t)) => serde_json::from_str(&t).unwrap(), _ => return };
    seen.lock().unwrap().contents.push(c["clientContent"].clone());
    for f in [
        json!({"serverContent":{"modelTurn":{"parts":[{"text":"Hi "}]}}}),
        json!({"serverContent":{"modelTurn":{"parts":[{"text":"there"}]}}}),
        json!({"serverContent":{"generationComplete":true},"usageMetadata":{"promptTokenCount":7,"responseTokenCount":2}}),
        json!({"serverContent":{"turnComplete":true}}),
    ] {
        if ws.send(Message::Binary(f.to_string().into_bytes())).is_err() { return; }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
}

/// An endpoint that accepts the upgrade and then closes before it answers `setupComplete`: a refused setup, which is
/// what a Live model that is not enabled for the account answers with. Counts the sockets it accepted.
fn serve_closing_before_setup(reason: &str) -> (String, Arc<Mutex<usize>>) {
    use tungstenite::protocol::frame::coding::CloseCode;
    use tungstenite::protocol::CloseFrame;
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let conns = Arc::new(Mutex::new(0usize));
    let n2 = conns.clone();
    let reason = reason.to_string();
    std::thread::spawn(move || {
        for conn in l.incoming() {
            let Ok(conn) = conn else { return };
            let n = n2.clone();
            let reason = reason.clone();
            std::thread::spawn(move || {
                let Ok(mut ws) = accept(conn) else { return };
                *n.lock().unwrap() += 1;
                let _ = ws.read(); // the setup frame, which is what gets refused
                let _ = ws.close(Some(CloseFrame { code: CloseCode::Error, reason: reason.into() }));
                let _ = ws.flush();
            });
        }
    });
    (url, conns)
}

/// A provider exactly as the `google-ai-studio-liveapi` template writes it. `config` is what the model editor
/// saved for the model (an empty list of levels when the user never opened the pill).
fn doc(tag: &str, url: &str, config: Value) -> (std::path::PathBuf, String) {
    let d = std::env::temp_dir().join(format!("reev-liveprov-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("provider_config.json");
    let svc = ProviderConfigService::new(file.clone());
    svc.create_personal_provider(&json!({
        "templateId": "google-ai-studio-liveapi",
        "providerName": "Google AI Studio (Live API)",
        "initialConfig": {
            "api": {"type": "google-liveapi", "baseUrl": url},
            "access": {"type": "api-key", "apiKey": "gk"}
        }
    }))
    .unwrap();
    let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
    svc.add_personal_model(&pid, "gemini-3.1-flash-live-preview", &json!({})).unwrap();
    if config != Value::Null {
        svc.set_personal_model_config(&pid, "gemini-3.1-flash-live-preview", &config).unwrap();
    }
    (file, pid)
}

/// A Live client over the provider entry the template writes: the api type, the base URL and the key come from
/// the provider row, the model id is the one the row lists, and the level is the one the catalog publishes for it.
fn live_client(url: &str, model_id: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: url.into(), model_id: model_id.into(), headers: vec![] };
    HttpModelClient::with_defaults(ep, Arc::new(StaticKey("gk".into())))
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() })
}

#[test]
fn a_live_provider_entry_takes_a_text_turn_and_returns_text() {
    let (url, seen) = serve();
    let (file, _pid) = doc("text", &url, Value::Null);
    let dir = ProviderDirectory::from_file(file.clone());
    let entry = dir.catalog(&dir.rules()).into_iter().find(|e| e["ref"]["modelId"] == "gemini-3.1-flash-live-preview").expect("the row lists the model");
    // The provider entry is a Live one and its model id comes from the row, not from a built-in list.
    let pid = entry["ref"]["providerId"].as_str().unwrap();
    assert!(pid.starts_with("personal-google-ai-studio-liveapi"), "the row is the Live template's provider: {pid}");
    let level = entry["reasoning"]["defaultLevel"].as_str().unwrap_or_default().to_string();
    let mut req = TurnRequest::new("sys prompt", vec![json!({"role":"user","content":"hello live"})]);
    req.reasoning_level = level;
    let mut evs = vec![];
    let r = live_client(&url, "gemini-3.1-flash-live-preview").stream_turn(&req, &CancelToken::new(), &mut |e| evs.push(e)).unwrap();
    assert_eq!(r.text(), "Hi there", "text in, text out");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups[0]["model"], json!("models/gemini-3.1-flash-live-preview"), "the provider's own model id, as a resource");
    assert_eq!(s.setups[0]["generationConfig"]["responseModalities"], json!(["TEXT"]), "text out, not audio");
    assert_eq!(s.setups[0]["systemInstruction"]["parts"][0]["text"], json!("sys prompt"));
    assert_eq!(s.contents[0]["turns"][0]["parts"][0]["text"], json!("hello live"));
    assert_eq!(s.contents[0]["turnComplete"], json!(true));
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_live_model_with_no_documented_levels_still_sends() {
    let (url, seen) = serve();
    // 3.8 Live has no thinkingLevel at all (ai.google.dev/gemini-api/docs/live-guide#thinking): nothing declared, no
    // effort control, and nothing thinking-related on the setup frame.
    let resolved = ModelRules::builtin().resolve("gemini-3.8-live", ApiType::GoogleLive, &url).unwrap();
    assert!(resolved.info.reasoning_levels.is_empty(), "3.8 Live documents no thinking level");
    let mut req = TurnRequest::new("sys prompt", vec![json!({"role":"user","content":"hello live"})]);
    req.reasoning_level = "enabled".into();
    live_client(&url, "gemini-3.8-live").stream_turn(&req, &CancelToken::new(), &mut |_| {}).expect("a model with no levels sends");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups[0]["model"], json!("models/gemini-3.8-live"));
    assert!(s.setups[0]["generationConfig"].get("thinkingConfig").is_none(), "no level declared, no thinking config sent");
}

#[test]
fn a_live_model_that_declares_thinking_levels_sends_the_selected_one() {
    let (url, seen) = serve();
    // 3.1 Flash Live Preview takes thinkingLevel minimal|low|medium|high: the catalog publishes those four and the
    // selection's level reaches the setup frame.
    let (file, _pid) = doc("family", &url, Value::Null);
    let dir = ProviderDirectory::from_file(file.clone());
    let entry = dir.catalog(&dir.rules()).into_iter().find(|e| e["ref"]["modelId"] == "gemini-3.1-flash-live-preview").expect("model listed");
    assert_eq!(entry["reasoning"]["levels"], json!([{"value":"minimal","label":"minimal"},{"value":"low","label":"low"},{"value":"medium","label":"medium"},{"value":"high","label":"high"}]), "{entry}");
    let level = entry["reasoning"]["defaultLevel"].as_str().unwrap().to_string();
    let mut req = TurnRequest::new("sys prompt", vec![json!({"role":"user","content":"hello live"})]);
    req.reasoning_level = level.clone();
    live_client(&url, "gemini-3.1-flash-live-preview").stream_turn(&req, &CancelToken::new(), &mut |_| {}).expect("the level the catalog publishes sends");
    let s = seen.lock().unwrap();
    assert_eq!(s.setups[0]["model"], json!("models/gemini-3.1-flash-live-preview"));
    assert_eq!(s.setups[0]["generationConfig"]["thinkingConfig"]["thinkingLevel"], json!(level.to_uppercase()), "the selection's level is on the frame");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_close_before_setup_complete_is_retried_three_times_and_then_surfaced() {
    // A setup that is refused closes the same way every time, so the budget for it is short: three attempts, then the
    // close code and the server's own reason go to the user. Before this cap it spent the full budget on it.
    let (url, _conns) = serve_closing_before_setup("setup refused: model not enabled for this account");
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: url, model_id: "gemini-3.1-flash-live-preview".into(), headers: vec![] };
    let client = HttpModelClient::with_defaults(ep, Arc::new(StaticKey("gk".into())))
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 10, base: Duration::from_millis(1), cap: Duration::from_millis(2), max_total_delay: Duration::from_secs(5), ..Default::default() });
    let mut req = TurnRequest::new("sys prompt", vec![json!({"role":"user","content":"hello live"})]);
    req.reasoning_level = "medium".into(); // one of the levels this model documents, so the option check passes
    let mut retries = vec![];
    let e = client.stream_turn(&req, &CancelToken::new(), &mut |ev| {
        if let StreamEvent::Retrying { attempt, max_attempts, .. } = ev { retries.push((attempt, max_attempts)); }
    })
    .expect_err("a refused setup ends the turn");
    let text = e.to_string();
    assert!(text.contains("1011"), "the close code is surfaced: {text}");
    assert!(text.contains("setup refused: model not enabled"), "and the server's reason: {text}");
    assert_eq!(retries.len(), 2, "two retries, three attempts in total: {retries:?}");
    assert!(retries.iter().all(|(_, max)| *max == 3), "the budget shown is the one in force: {retries:?}");
}
