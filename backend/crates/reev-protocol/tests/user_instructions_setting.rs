#![cfg(feature = "ws")]
//! `GET`/`POST /api/mobile/user-instructions`: the person's standing instructions, over a real loopback socket,
//! behind the same bearer gate as every other `/api/*` route.
//!
//! The route exists so the Personalization editor has one document to open and one to save. What it must not do is
//! answer a read it could not perform with an empty document: the editor would take that as the baseline and the
//! next save would overwrite a file the person never saw. The missing-file case is the one exception, and it is
//! named in the answer (`exists: false`) rather than inferred.
use reev_protocol::handshake::HelloMessage;
use reev_protocol::http_routes::HttpOptions;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::sync::Arc;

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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_file_that_was_never_written_opens_as_an_empty_document() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join(".zcode").join("AGENTS.md");
    let addr = start(HttpOptions { user_instructions_file: Some(file.clone()), ..Default::default() }).await;

    let (status, body) = call(addr, "GET", "/api/mobile/user-instructions", "", true);
    assert_eq!(status, 200);
    assert_eq!(body["content"], json!(""));
    assert_eq!(body["exists"], json!(false));
    assert_eq!(body["maxBytes"], json!(102400));
    assert!(!file.exists(), "opening the editor does not create the file");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_save_is_the_file_and_a_read_after_it_returns_what_was_saved() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join(".zcode").join("AGENTS.md");
    let addr = start(HttpOptions { user_instructions_file: Some(file.clone()), ..Default::default() }).await;

    let (status, body) = call(
        addr,
        "POST",
        "/api/mobile/user-instructions",
        &json!({"content": "Answer in Arabic.\nNever push to main."}).to_string(),
        true,
    );
    assert_eq!(status, 200);
    assert_eq!(body["content"], json!("Answer in Arabic.\nNever push to main."));
    assert_eq!(body["exists"], json!(true));
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "Answer in Arabic.\nNever push to main.",
        "the bytes are on disk, not merely acknowledged"
    );

    let (status, body) = call(addr, "GET", "/api/mobile/user-instructions", "", true);
    assert_eq!(status, 200);
    assert_eq!(body["content"], json!("Answer in Arabic.\nNever push to main."));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_document_at_the_cap_travels_whole_over_http() {
    // The cap is 100 KiB and the transport's own bound used to be 64 KiB, so a document the editor's counter calls
    // legal was answered 413 by the HTTP layer before the handler ran - a refusal with no fault name, from the wrong
    // layer. This test is the one that fails if that bound is ever narrowed again: it saves a document of exactly
    // 102,400 UTF-8 bytes, which is the largest legal one, over a real socket.
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join(".zcode").join("AGENTS.md");
    let addr = start(HttpOptions { user_instructions_file: Some(file.clone()), ..Default::default() }).await;

    let at_cap = "ع".repeat(51200); // 2 bytes each, and JSON escaping leaves them alone
    assert_eq!(at_cap.len(), 102400);
    let (status, body) = call(
        addr,
        "POST",
        "/api/mobile/user-instructions",
        &json!({"content": at_cap}).to_string(),
        true,
    );
    assert_eq!(status, 200, "the largest legal document must not be refused by the transport");
    assert_eq!(body["bytes"], json!(102400));
    assert_eq!(std::fs::read_to_string(&file).unwrap().len(), 102400);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_oversized_save_is_refused_and_the_previous_document_stays() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join(".zcode").join("AGENTS.md");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "keep me").unwrap();
    let addr = start(HttpOptions { user_instructions_file: Some(file.clone()), ..Default::default() }).await;

    let too_big = "x".repeat(102401);
    let (status, body) = call(
        addr,
        "POST",
        "/api/mobile/user-instructions",
        &json!({"content": too_big}).to_string(),
        true,
    );
    assert_eq!(status, 400);
    assert_eq!(body["fault"], json!("settings.userInstructions.tooLarge"));
    assert_eq!(body["code"], json!("user_instructions_too_large"));
    assert_eq!(body["maxBytes"], json!(102400));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "keep me", "a refused save changes nothing");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_routes_are_behind_the_bearer_gate_like_every_other_api_route() {
    let t = tempfile::tempdir().unwrap();
    let file = t.path().join(".zcode").join("AGENTS.md");
    let addr = start(HttpOptions { user_instructions_file: Some(file.clone()), ..Default::default() }).await;

    let (status, _) = call(addr, "GET", "/api/mobile/user-instructions", "", false);
    assert_eq!(status, 401);
    let (status, _) = call(
        addr,
        "POST",
        "/api/mobile/user-instructions",
        &json!({"content": "written by nobody"}).to_string(),
        false,
    );
    assert_eq!(status, 401);
    assert!(!file.exists(), "an unauthenticated write reaches no file");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_unwired_host_says_so_instead_of_pretending_the_document_is_empty() {
    let addr = start(HttpOptions::default()).await;
    let (status, body) = call(addr, "GET", "/api/mobile/user-instructions", "", true);
    assert_eq!(status, 503);
    assert_eq!(body["fault"], json!("settings.notWired"));
    let (status, body) = call(
        addr,
        "POST",
        "/api/mobile/user-instructions",
        &json!({"content": "x"}).to_string(),
        true,
    );
    assert_eq!(status, 503);
    assert_eq!(body["fault"], json!("settings.notWired"));
}
