#![cfg(feature = "ws")]
//! `GET`/`POST /api/mobile/ask-auto-resolution`: the question switch, in the same `<files>/agent/settings.json`
//! the engine reads, behind the same gate as every other `/api/*` route. Over a real loopback socket.
use reev_protocol::handshake::HelloMessage;
use reev_protocol::http_routes::HttpOptions;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

async fn start(opts: HttpOptions) -> std::net::SocketAddr {
    let (l, addr) = bind_loopback().await.unwrap();
    let server = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec![],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    let mut cfg = HubConfig::new(server);
    cfg.http = Some(opts);
    let hub = Hub::new(cfg);
    tokio::spawn(async move { hub.serve(l).await });
    addr
}

fn call(addr: std::net::SocketAddr, method: &str, target: &str, body: &str, auth: bool) -> (u16, Value) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let auth_hdr = if auth { format!("authorization: Bearer {TOKEN}\r\n") } else { String::new() };
    let req = format!(
        "{method} {target} HTTP/1.1\r\nhost: 127.0.0.1:{}\r\n{auth_hdr}content-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        addr.port(),
        body.len()
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..split]).to_string();
    let status: u16 = head.split(' ').nth(1).unwrap().parse().unwrap();
    let body = serde_json::from_slice(&raw[split + 4..]).unwrap_or(Value::Null);
    (status, body)
}

fn settings(t: &tempfile::TempDir) -> std::path::PathBuf {
    let p = t.path().join("agent").join("settings.json");
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    p
}

#[tokio::test]
async fn the_switch_is_written_kept_and_applied_to_the_engine() {
    let t = tempfile::tempdir().unwrap();
    let file = settings(&t);
    let before = json!({"hooks": {"PreToolUse": [{"matcher": "Bash"}]}, "permissionTimeoutSeconds": 300,
                        "askUserQuestionAutoResolutionEnabled": true});
    std::fs::write(&file, serde_json::to_string_pretty(&before).unwrap()).unwrap();

    let applied: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(vec![]));
    let a2 = applied.clone();
    let opts = HttpOptions {
        settings_file: Some(file.clone()),
        // The engine's answer is the snoozed count; the route must report it, not swallow it.
        ask_auto_resolution: Some(Arc::new(move |on: bool| {
            a2.lock().unwrap().push(on);
            2
        })),
        ..Default::default()
    };
    let addr = start(opts).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr, "POST", "/api/mobile/ask-auto-resolution", r#"{"enabled":false}"#, true)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["enabled"], json!(false));
    assert_eq!(body["source"], json!("file"));
    assert_eq!(body["applied"], json!(true));
    assert_eq!(body["snoozedInteractionCount"], json!(2), "the count of snoozed countdowns is the command's answer");
    assert_eq!(*applied.lock().unwrap(), vec![false], "the running engine was told, with the value that was stored");

    let after: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(after["askUserQuestionAutoResolutionEnabled"], json!(false));
    assert_eq!(after["permissionTimeoutSeconds"], json!(300), "the other setting in the same file is kept");
    assert_eq!(after["hooks"]["PreToolUse"][0]["matcher"], json!("Bash"), "and the hooks beside it");

    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr, "GET", "/api/mobile/ask-auto-resolution", "", true)
    })
    .await
    .unwrap();
    assert_eq!(status, 200);
    assert_eq!(body["enabled"], json!(false), "the read reports the file, not the default");
}

#[tokio::test]
async fn a_host_without_an_engine_says_it_did_not_apply() {
    let t = tempfile::tempdir().unwrap();
    let file = settings(&t);
    let addr = start(HttpOptions { settings_file: Some(file), ..Default::default() }).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr, "POST", "/api/mobile/ask-auto-resolution", r#"{"enabled":true}"#, true)
    })
    .await
    .unwrap();
    assert_eq!(status, 200);
    assert_eq!(body["applied"], json!(false), "stored, but no engine received it - said out loud, not as a zero");
}

#[tokio::test]
async fn a_non_boolean_is_refused_and_an_unwired_route_says_so() {
    let t = tempfile::tempdir().unwrap();
    let file = settings(&t);
    let addr = start(HttpOptions { settings_file: Some(file.clone()), ..Default::default() }).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr, "POST", "/api/mobile/ask-auto-resolution", r#"{"enabled":"off"}"#, true)
    })
    .await
    .unwrap();
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["fault"], json!("settings.askAutoResolution.notABoolean"));
    assert!(!file.exists() || !std::fs::read_to_string(&file).unwrap().contains("askUserQuestionAutoResolutionEnabled"),
        "a refusal writes nothing");

    let addr2 = start(HttpOptions { ..Default::default() }).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr2, "POST", "/api/mobile/ask-auto-resolution", r#"{"enabled":true}"#, true)
    })
    .await
    .unwrap();
    assert_eq!(status, 503);
    assert_eq!(body["fault"], json!("settings.notWired"));

    // and the same route behind the same gate as everything else
    let addr3 = start(HttpOptions { settings_file: Some(file), ..Default::default() }).await;
    let (status, _) = tokio::task::spawn_blocking(move || {
        call(addr3, "POST", "/api/mobile/ask-auto-resolution", r#"{"enabled":true}"#, false)
    })
    .await
    .unwrap();
    assert_eq!(status, 401, "no bearer, no route");
}
