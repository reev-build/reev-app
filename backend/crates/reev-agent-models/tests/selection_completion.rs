//! A selection built when a client picks a model (or on a fresh session) carries the model's highest
//! declared reasoning level, exactly the reference's `completeNewModelSelection`
//! (provider/src/model-selection-config.ts:58-73, `optionSpecs.reasoningLevel.values.at(-1)`).
//!
//! Execution still never fills a level: a selection that reaches the send path without one fails
//! validation there (packages/provider/src/registry.ts:129-150). These tests cover the two states that broke on device: a
//! fresh session on a model whose level pill was never opened, and a model that declares no levels.
use reev_agent_core::testing::FakeTools;
use reev_agent_core::{AgentClient, Engine, EngineConfig, InProcessClient, MemStore};
use reev_agent_models::core_adapter::CoreModelClient;
use reev_agent_models::directory::ProviderDirectory;
use reev_agent_models::transport::UreqTransport;
use reev_services::provider_config::ProviderConfigService;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

fn serve(n: usize) -> (String, Arc<Mutex<Vec<Value>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    std::thread::spawn(move || {
        for _ in 0..n {
            let (mut c, _) = l.accept().unwrap();
            let mut buf = vec![];
            let mut tmp = [0u8; 4096];
            let (head_end, clen) = loop {
                let k = c.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..k]);
                if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                    let cl = h.lines().find_map(|x| x.strip_prefix("content-length: ")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
                    break (p + 4, cl);
                }
            };
            while buf.len() < head_end + clen {
                let k = c.read(&mut tmp).unwrap();
                buf.extend_from_slice(&tmp[..k]);
            }
            let body: Value = serde_json::from_slice(&buf[head_end..head_end + clen]).unwrap_or(Value::Null);
            s2.lock().unwrap().push(body);
            let ev = |v: Value| format!("data: {v}\n\n");
            let out = format!(
                "HTTP/1.1 200 X\r\nConnection: close\r\nContent-Type: text/event-stream\r\n\r\n{}{}data: [DONE]\n\n",
                ev(json!({"choices":[{"delta":{"content":"hi"},"finish_reason":null}]})),
                ev(json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":1}}))
            );
            let _ = c.write_all(out.as_bytes());
            let _ = c.flush();
        }
    });
    (url, seen)
}

/// Personal provider on `url` with one model. `config` is what the Settings model editor saved.
fn doc(tag: &str, url: &str, config: Value) -> (std::path::PathBuf, String) {
    let d = std::env::temp_dir().join(format!("reev-selc-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let file = d.join("provider_config.json");
    let svc = ProviderConfigService::new(file.clone());
    svc.create_personal_provider(&json!({
        "providerName": "Stub",
        "initialConfig": {
            "api": {"type": "openai-chat-completions", "baseUrl": url},
            "access": {"type": "api-key", "apiKey": "k"}
        }
    }))
    .unwrap();
    let pid = svc.get_view().unwrap()["providers"][0]["providerId"].as_str().unwrap().to_string();
    svc.add_personal_model(&pid, "stub-levels-multi", &json!({})).unwrap();
    if config != Value::Null {
        svc.set_personal_model_config(&pid, "stub-levels-multi", &config).unwrap();
    }
    (file, pid)
}

fn engine(dir: Arc<ProviderDirectory>) -> (Engine, InProcessClient) {
    let model = Arc::new(CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new())));
    let catalog_dir = dir.clone();
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools));
    cfg.catalog_fn = Some(Arc::new(move || catalog_dir.catalog(&catalog_dir.rules())));
    let e = Engine::new(cfg);
    let c = InProcessClient::new(e.clone());
    (e, c)
}

/// A send is queued: the turn runs on the session actor. Wait for the stub to receive the request,
/// and on timeout fail with the session's events so a refused turn is visible.
fn wire_body(c: &InProcessClient, id: &str, seen: &Arc<Mutex<Vec<Value>>>) -> Value {
    for _ in 0..400 {
        if let Some(b) = seen.lock().unwrap().first().cloned() {
            return b;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    let ev = c.request("session/events", json!({"sessionId": id})).unwrap_or(Value::Null);
    panic!("no request reached the model endpoint; session events: {ev}");
}

#[test]
fn a_fresh_session_on_a_model_never_opened_sends_at_the_highest_level() {
    let (url, seen) = serve(1);
    let (file, pid) = doc(
        "fresh",
        &url,
        json!({"reasoningLevels": ["low", "high", "max"], "reasoningMapping": "{\"reasoning_effort\": reasoningLevel}"}),
    );
    let (_e, c) = engine(Arc::new(ProviderDirectory::from_file(file.clone())));
    // The client picks the model and sends no options: the level pill was never opened.
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo", "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi"}}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    c.request("session/send", json!({"sessionId": id, "text": "hi"})).expect("send accepted");
    let body = wire_body(&c, &id, &seen);
    assert_eq!(body["reasoning_effort"], json!("max"), "highest declared level reaches the wire: {body}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

/// The level picked on the pill rides the model switch as the selection's level. The turn's request reads the
/// session's stored `thought_level` before the selection's level, and a same-model switch used to be dropped as
/// "already active", so the pick never landed and every request kept the level the session was created with.
#[test]
fn a_level_picked_on_the_pill_reaches_the_wire() {
    let (url, seen) = serve(1);
    let (file, pid) = doc(
        "pill",
        &url,
        json!({"reasoningLevels": ["low", "high", "max"], "reasoningMapping": "{\"reasoning_effort\": reasoningLevel}"}),
    );
    let (_e, c) = engine(Arc::new(ProviderDirectory::from_file(file.clone())));
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo", "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi"}}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    // Created at the construction default: the highest declared level.
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["thoughtLevel"]["current"], json!("max"), "{snap}");
    // The user picks "low": the pick is a switch to the same model with a different level.
    c.request("session/setModel", json!({"sessionId": id, "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi", "options": {"reasoningLevel": "low"}}}))
        .expect("the pick is accepted as a switch");
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["thoughtLevel"]["current"], json!("low"), "the picked level becomes the session's: {snap}");
    c.request("session/send", json!({"sessionId": id, "text": "hi"})).expect("send accepted");
    let body = wire_body(&c, &id, &seen);
    assert_eq!(body["reasoning_effort"], json!("low"), "the picked level reaches the wire: {body}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

/// Picking the level the session already carries is a no-op, not a revert loop; picking back to the model's
/// default keeps that level explicitly on the session (it is not cleared), so the snapshot and the wire agree.
#[test]
fn picking_the_default_level_again_is_a_no_op_and_going_back_keeps_it() {
    let (file, pid) = doc("pill-default", "http://127.0.0.1:9/v1", json!({"reasoningLevels": ["low", "high", "max"]}));
    let (_e, c) = engine(Arc::new(ProviderDirectory::from_file(file.clone())));
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo", "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi"}}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    let sel = |lvl: &str| json!({"sessionId": id, "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi", "options": {"reasoningLevel": lvl}}});
    // The session was created at the construction default, "max"; picking "max" asks for what is already active.
    let r = c.request("session/setModel", sel("max")).unwrap();
    assert!(r["modelSwitch"]["pending"].is_null(), "no switch is queued for a no-op pick: {r}");
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["thoughtLevel"]["current"], json!("max"), "{snap}");
    // A real pick moves it, and picking the default again keeps it rather than clearing the session's level.
    c.request("session/setModel", sel("low")).unwrap();
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["thoughtLevel"]["current"], json!("low"), "{snap}");
    c.request("session/setModel", sel("max")).unwrap();
    let snap = c.request("session/read", json!({"sessionId": id})).unwrap();
    assert_eq!(snap["settings"]["thoughtLevel"]["current"], json!("max"), "back at the default keeps the level: {snap}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn a_model_with_no_declared_levels_still_sends() {
    let (url, seen) = serve(1);
    let (file, pid) = doc("none", &url, Value::Null);
    let dir = Arc::new(ProviderDirectory::from_file(file.clone()));
    // Empty the catch-all level list for this endpoint, the shape of a model that declares no reasoning.
    dir.set_capability_overrides(vec![json!({
        "modelMatch": ".*",
        "apiTypeMatch": "openai-chat-completions",
        "baseUrlMatch": url,
        "config": {"optionSpecs": {"reasoningLevel": {"values": []}}}
    })]);
    let (_e, c) = engine(dir);
    let id = c
        .request("session/create", json!({"cwd": "/w", "mode": "yolo", "modelSelection": {"providerId": pid, "modelId": "stub-levels-multi"}}))
        .unwrap()["session"]["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    c.request("session/send", json!({"sessionId": id, "text": "hi"})).expect("send accepted");
    let body = wire_body(&c, &id, &seen);
    assert!(body.get("reasoning_effort").is_none(), "nothing level-shaped on the wire: {body}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}

#[test]
fn the_default_level_is_the_last_declared_value() {
    let (file, _pid) = doc(
        "default",
        "http://127.0.0.1:9/v1",
        json!({"reasoningLevels": ["low", "high", "max"]}),
    );
    let dir = ProviderDirectory::from_file(file.clone());
    let c = dir.catalog(&dir.rules());
    let e = c.iter().find(|e| e["ref"]["modelId"] == "stub-levels-multi").expect("model listed");
    assert_eq!(e["reasoning"]["defaultLevel"], json!("max"), "{e}");
    // The out-of-the-box default selection carries that same level.
    let sel = dir.default_selection(&dir.rules()).expect("a default selection");
    assert_eq!(sel["options"]["reasoningLevel"], json!("max"), "{sel}");
    let _ = std::fs::remove_dir_all(file.parent().unwrap());
}
