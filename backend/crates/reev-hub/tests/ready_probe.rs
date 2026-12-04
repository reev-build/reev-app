//! The supervisor's readiness probe against the real hub port. Regression guard: the probe path used to be
//! answered only by the Node server, so a supervisor pointed at the Rust hub never reached Ready.
use reev_protocol::handshake::HelloMessage;
use reev_protocol::http_routes::HttpOptions;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::ws::{bind_loopback, ServerConfig};
use std::io::{Read, Write};
use std::sync::Arc;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

async fn start() -> std::net::SocketAddr {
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
    cfg.http = Some(HttpOptions::default());
    let hub = Hub::new(cfg);
    tokio::spawn(async move { hub.serve(l).await });
    addr
}

fn get(addr: std::net::SocketAddr, target: &str) -> (u16, Vec<u8>) {
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(s, "GET {target} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", addr.port()).unwrap();
    let mut raw = vec![];
    s.read_to_end(&mut raw).unwrap();
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&raw[..i]).to_ascii_lowercase();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, raw[i + 4..].to_vec())
}

#[tokio::test]
async fn the_supervisor_probe_reaches_ready_against_the_rust_hub() {
    let addr = start().await;
    // no bearer: the probe runs before a token exists, exactly like the Java boot path
    let (status, body) = tokio::task::spawn_blocking(move || get(addr, "/api/server-info")).await.unwrap();
    assert_eq!(status, 200, "the readiness path must answer without a token");
    let v: serde_json::Value = serde_json::from_slice(&body).expect("json body");
    assert_eq!(v["protocolVersion"], serde_json::json!(reev_protocol::PROTOCOL_VERSION));
    assert_eq!(v["capabilities"]["websocketRpc"], serde_json::json!(true));
    // The supervisor's own probe: HTTP/1.0 GET, ready iff 200. It blocks, so it runs off the runtime thread -
    // on a current-thread runtime an inline call starves the hub's accept loop and every probe reads as dead.
    let (ready, dead) = tokio::task::spawn_blocking(move || {
        (
            reev_supervisor::supervisor::probe(addr, "/api/server-info"),
            reev_supervisor::supervisor::probe(addr, "/api/definitely-not-served"),
        )
    })
    .await
    .unwrap();
    assert!(ready, "supervisor must see the hub as Ready");
    // and it can still say no: a path the hub does not serve is not ready
    assert!(!dead);
}
