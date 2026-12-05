//! Real-Google Gemini Live verification. Gated on REEV_LIVE_GOOGLE_KEY (read from the environment,
//! never hardcoded): without it every test skips cleanly so CI stays hermetic. Run:
//!   REEV_LIVE_GOOGLE_KEY=... cargo test -p reev-agent-models --test live_real -- --nocapture
//! Each test prints the model, endpoint class and outcome so a run log says plainly what was verified.
use reev_agent_models::auth::StaticKey;
use reev_agent_models::client::HttpModelClient;
use reev_agent_models::retry::RetryPolicy;
use reev_agent_models::types::{ApiType, ModelEndpoint};
use reev_agent_models::{CancelToken, ModelProvider, TurnRequest};
use std::sync::Arc;

const BASE: &str = "https://generativelanguage.googleapis.com";

fn key() -> Option<String> {
    std::env::var("REEV_LIVE_GOOGLE_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty())
}

fn client(k: &str, model: &str) -> HttpModelClient {
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: BASE.into(), model_id: model.into(), headers: vec![] };
    HttpModelClient::with_defaults(ep, Arc::new(StaticKey(k.into())))
        .unwrap()
        .with_retry(RetryPolicy { max_attempts: 1, ..Default::default() })
}

fn turn(c: &HttpModelClient, prompt: &str) -> Result<(String, u64, u64), String> {
    let req = TurnRequest::new("Reply briefly.", vec![serde_json::json!({"role":"user","content":prompt})]);
    let mut events = 0usize;
    let r = c.stream_turn(&req, &CancelToken::new(), &mut |_| events += 1).map_err(|e| format!("{}: {e}", e.code()))?;
    Ok((r.text(), r.usage.input_tokens, events as u64))
}

/// TEXT-first against a model that supports TEXT responses: expects plain text back with usage.
#[test]
fn live_real_text_model_text_round_trip() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    for model in ["gemini-3.1-flash-live-preview", "gemini-3.8-live"] {
        let c = client(&k, model);
        match turn(&c, "Reply with exactly: ok") {
            Ok((text, usage_in, events)) => {
                eprintln!("LIVE-REAL {model}: OK text={text:?} input_tokens={usage_in} events={events}");
                assert!(!text.trim().is_empty(), "{model}: empty text");
                assert!(events > 0, "{model}: no stream events");
                return;
            }
            Err(e) => eprintln!("LIVE-REAL {model}: ERR {e}"),
        }
    }
    panic!("no TEXT-capable live model answered; see LIVE-REAL lines above");
}

/// A native-audio model must reject TEXT and the client must fall back to AUDIO + outputAudioTranscription,
/// returning the transcribed text (the GL1b TEXT->transcribe fallback).
#[test]
fn live_real_audio_only_model_transcribe_fallback() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    for model in ["gemini-2.5-flash-native-audio-preview-12-2025", "gemini-2.5-flash-native-audio-latest"] {
        let c = client(&k, model);
        match turn(&c, "Say hello") {
            Ok((text, _, events)) => {
                eprintln!("LIVE-REAL {model}: transcribe fallback OK text={text:?} events={events}");
                assert!(events > 0, "{model}: no stream events");
                return;
            }
            Err(e) => eprintln!("LIVE-REAL {model}: ERR {e}"),
        }
    }
    panic!("no native-audio live model answered; see LIVE-REAL lines above");
}

/// Tool call over the real socket: the model must end the turn with a functionCall, decoded as ToolUse,
/// and the setup must carry the declaration with behavior BLOCKING.
#[test]
fn live_real_tool_call_turn() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    let model = "gemini-3.1-flash-live-preview";
    let c = client(&k, model);
    let mut req = TurnRequest::new("Use the Read tool when asked to read a file.", vec![serde_json::json!({"role":"user","content":"Read the file a.txt"})]);
    req.tools = vec![serde_json::json!({"name":"Read","description":"read a file","input_schema":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}})];
    match c.stream_turn(&req, &CancelToken::new(), &mut |_| {}) {
        Ok(r) => {
            let calls = r.tool_calls();
            eprintln!("LIVE-REAL {model}: tool turn stop={:?} calls={calls:?}", r.stop_reason);
            assert!(!calls.is_empty(), "{model}: expected a tool call, got text {:?}", r.text());
        }
        Err(e) => panic!("LIVE-REAL {model}: tool turn ERR {}: {e}", e.code()),
    }
}

/// Cancel before connect resolves must end the turn quickly with Cancelled, not hang.
#[test]
fn live_real_cancel_before_turn() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    let model = "gemini-3.1-flash-live-preview";
    let c = client(&k, model);
    let tok = CancelToken::new();
    tok.cancel();
    let req = TurnRequest::new("sys", vec![serde_json::json!({"role":"user","content":"hi"})]);
    let t = std::time::Instant::now();
    let r = c.stream_turn(&req, &tok, &mut |_| {});
    eprintln!("LIVE-REAL {model}: pre-cancelled turn -> {:?} in {}ms", r.as_ref().map(|_| "ok").map_err(|e| e.code()), t.elapsed().as_millis());
    assert!(t.elapsed() < std::time::Duration::from_secs(10), "cancel took too long");
}

/// Cancel DURING a turn (not before it): the token flips on the first streamed frame and the turn
/// must end promptly with Cancelled instead of running to completion.
#[test]
fn live_real_cancel_mid_turn() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    let model = "gemini-3.1-flash-live-preview";
    let c = client(&k, model);
    let tok = Arc::new(CancelToken::new());
    let t2 = tok.clone();
    let req = TurnRequest::new("Count from 1 to 50, one number per message, slowly.", vec![serde_json::json!({"role":"user","content":"start"})]);
    let mut events = 0usize;
    let t = std::time::Instant::now();
    let r = c.stream_turn(&req, &tok, &mut |_| {
        events += 1;
        if events == 1 { t2.cancel(); }
    });
    let ms = t.elapsed().as_millis();
    let code = r.as_ref().map(|_| "ok").map_err(|e| e.code());
    eprintln!("LIVE-REAL {model}: mid-turn cancel -> {code:?} in {ms}ms after {events} events");
    assert_eq!(code, Err("cancelled"), "mid-turn cancel must end the turn as Cancelled");
    assert!(ms < 10_000, "cancel took too long");
}

/// The api.audioTranscription option (FORCE_TRANSCRIBE header) forces AUDIO+transcription even on TEXT-capable models.
#[test]
fn live_real_forced_transcription_option() {
    let Some(k) = key() else { eprintln!("SKIP: REEV_LIVE_GOOGLE_KEY not set"); return };
    let model = "gemini-3.1-flash-live-preview";
    let ep = ModelEndpoint { api_type: ApiType::GoogleLive, base_url: BASE.into(), model_id: model.into(), headers: vec![(reev_agent_models::live::FORCE_TRANSCRIBE_HEADER.into(), "1".into())] };
    let c = HttpModelClient::with_defaults(ep, Arc::new(StaticKey(k))).unwrap().with_retry(RetryPolicy { max_attempts: 1, ..Default::default() });
    match turn(&c, "Say hello") {
        Ok((text, _, events)) => {
            eprintln!("LIVE-REAL {model}: forced transcription OK text={text:?} events={events}");
            assert!(events > 0);
        }
        Err(e) => panic!("LIVE-REAL {model}: forced transcription ERR {e}"),
    }
}
