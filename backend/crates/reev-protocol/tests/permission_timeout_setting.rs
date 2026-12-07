#![cfg(feature = "ws")]
//! `GET`/`POST /api/mobile/permission-timeout`: the settings row writes one integer into the same
//! `<files>/agent/settings.json` the engine reads, keeps every other root key, and is behind the same gate as
//! every other `/api/*` route. Over a real loopback socket, so the gate is the gate and not a direct call.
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

/// Raw request; returns (status, body).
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

#[tokio::test]
async fn the_route_writes_the_one_key_and_keeps_the_rest() {
    let t = tempfile::tempdir().unwrap();
    let settings = t.path().join("agent").join("settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let before = json!({"hooks": {"PreToolUse": [{"matcher": "Bash"}]}, "permissionTimeoutSeconds": 300});
    std::fs::write(&settings, serde_json::to_string_pretty(&before).unwrap()).unwrap();

    let addr = start(HttpOptions { settings_file: Some(settings.clone()), ..Default::default() }).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        let (s, b) = call(addr, "POST", "/api/mobile/permission-timeout", r#"{"seconds":600}"#, true);
        (s, b)
    })
    .await
    .unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["seconds"], json!(600));
    assert_eq!(body["source"], json!("file"));
    assert_eq!(body["min"], json!(30));
    assert_eq!(body["max"], json!(3600));

    let after: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(after["permissionTimeoutSeconds"], json!(600));
    assert_eq!(after["hooks"], before["hooks"], "the hooks root key survives the write");
    // The seam this whole route exists for: the engine's own reader, run over the file the row just wrote,
    // sees the number and says it came from the file rather than from the default. A route that stored a
    // key the reader does not parse would pass every assertion above and still change nothing on device.
    let (secs, source) = reev_protocol::settings_file::permission_timeout_secs(&after);
    assert_eq!(secs, 600, "the engine's reader sees what the row wrote");
    assert_eq!(source, reev_protocol::settings_file::Source::File, "and calls it a stored value, not the default");
}

#[tokio::test]
async fn the_route_is_behind_the_same_gate_as_everything_else() {
    let t = tempfile::tempdir().unwrap();
    let settings = t.path().join("agent").join("settings.json");
    let addr = start(HttpOptions { settings_file: Some(settings.clone()), ..Default::default() }).await;
    let (post, get) = tokio::task::spawn_blocking(move || {
        (
            call(addr, "POST", "/api/mobile/permission-timeout", r#"{"seconds":600}"#, false),
            call(addr, "GET", "/api/mobile/permission-timeout", "", false),
        )
    })
    .await
    .unwrap();
    assert_eq!(post.0, 401, "no bearer, no write");
    assert_eq!(get.0, 401, "no bearer, no read");
    assert!(!settings.exists(), "an unauthenticated request must not create the file");
}

#[tokio::test]
async fn out_of_range_is_a_typed_refusal_not_a_clamp() {
    let t = tempfile::tempdir().unwrap();
    let settings = t.path().join("agent").join("settings.json");
    let addr = start(HttpOptions { settings_file: Some(settings.clone()), ..Default::default() }).await;
    for (given, body_json) in [(0, r#"{"seconds":0}"#), (3601, r#"{"seconds":3601}"#), (-1, r#"{"seconds":-1}"#)] {
        let (status, body) = tokio::task::spawn_blocking(move || call(addr, "POST", "/api/mobile/permission-timeout", body_json, true))
            .await
            .unwrap();
        assert_eq!(status, 400, "{given}: {body}");
        assert_eq!(body["fault"], json!("settings.permissionTimeout.outOfRange"));
        assert_eq!(body["given"], json!(given), "the refused value is echoed back");
        assert_eq!(body["min"], json!(30));
        assert_eq!(body["max"], json!(3600));
    }
    assert!(!settings.exists(), "a refused write creates nothing");
}

#[tokio::test]
async fn read_reports_the_default_and_where_the_value_came_from() {
    let t = tempfile::tempdir().unwrap();
    let settings = t.path().join("agent").join("settings.json");
    let addr = start(HttpOptions { settings_file: Some(settings.clone()), ..Default::default() }).await;
    let (status, body) = tokio::task::spawn_blocking(move || call(addr, "GET", "/api/mobile/permission-timeout", "", true))
        .await
        .unwrap();
    assert_eq!(status, 200);
    assert_eq!(body["seconds"], json!(120));
    assert_eq!(body["source"], json!("default"), "absent is the default, not a stored 120");
}

#[tokio::test]
async fn an_unwired_route_says_so_instead_of_answering_ok() {
    let addr = start(HttpOptions::default()).await;
    let (status, body) = tokio::task::spawn_blocking(move || {
        call(addr, "POST", "/api/mobile/permission-timeout", r#"{"seconds":600}"#, true)
    })
    .await
    .unwrap();
    assert_eq!(status, 503);
    assert_eq!(body["fault"], json!("settings.notWired"));
}
