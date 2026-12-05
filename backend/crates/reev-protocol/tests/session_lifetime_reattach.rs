#![cfg(feature = "ws")]
//! Ahmed's case, at the hub boundary: a turn is in flight, the app closes, a fresh client attaches.
//! The hub must serve the LIVE projection - phase running, canStop true - not a seed rebuilt from the
//! message log. The seed rebuild normalizes "running" to idle on the assumption that a log without an
//! end event means the process died; that assumption is false whenever the hub outlives the UI, which is
//! exactly what the Android foreground service is for.
use futures_util::SinkExt;
use reev_protocol::frame::Delta;
use reev_protocol::handshake::HelloMessage;
use reev_protocol::hub::{Hub, HubConfig};
use reev_protocol::publisher::SessionSeed;
use reev_protocol::ws::{bind_loopback, ServerConfig};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
type Conn = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(addr: std::net::SocketAddr) -> Conn {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    req.headers_mut().insert("authorization", format!("Bearer {TOKEN}").parse().unwrap());
    tokio_tungstenite::connect_async(req).await.unwrap().0
}

async fn handshake(ws: &mut Conn) {
    for (id, m, p) in [
        (1u64, "v4/hello", json!({})),
        (2, "v4/initialize", json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c1", "appVersion": "4"})),
    ] {
        ws.send(tokio_tungstenite::tungstenite::Message::text(json!({"id": id, "method": m, "params": p}).to_string()))
            .await
            .unwrap();
    }
    // read both results, then nothing is queued
    for _ in 0..2 {
        let _ = next_json(ws).await.expect("handshake response");
    }
}

async fn next_json(ws: &mut Conn) -> Option<Value> {
    use futures_util::StreamExt;
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.ok()??.ok()? {
            tokio_tungstenite::tungstenite::Message::Text(t) => return Some(serde_json::from_str(&t).unwrap()),
            tokio_tungstenite::tungstenite::Message::Ping(_) | tokio_tungstenite::tungstenite::Message::Pong(_) => {}
            _ => return None,
        }
    }
}

/// Subscribe and return the first frame that carries the snapshot.
async fn subscribe_snapshot(ws: &mut Conn) -> Value {
    ws.send(tokio_tungstenite::tungstenite::Message::text(
        json!({"id": 3, "method": "v4/conversation/subscribe", "params": {"topic": "conversation/s1"}}).to_string(),
    ))
    .await
    .unwrap();
    loop {
        let v = next_json(ws).await.expect("frame or ack");
        // the wire wraps each logical frame in a chunk: payload.frame.payload carries the frame body
        let fp = &v["payload"]["frame"]["payload"];
        if fp.get("kind").and_then(Value::as_str) == Some("snapshot") {
            return fp["snapshot"].clone();
        }
    }
}

#[tokio::test]
async fn a_fresh_client_attach_finds_the_turn_still_running() {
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
    // The seed is what a cold store rebuild would hand over: no turn in it at all.
    let loads = Arc::new(AtomicUsize::new(0));
    let l2 = loads.clone();
    cfg.provider = Arc::new(move |id: &str| {
        l2.fetch_add(1, Ordering::SeqCst);
        (id == "s1").then(|| SessionSeed::empty(id))
    });
    let hub = Hub::new(cfg);
    let h2 = hub.clone();
    tokio::spawn(async move { h2.serve(l).await });

    // the app is open, a turn starts
    let mut a = connect(addr).await;
    handshake(&mut a).await;
    let snap = subscribe_snapshot(&mut a).await;
    assert_eq!(snap.pointer("/control/phase").and_then(Value::as_str), Some("idle"), "{snap}");
    let mut patch = serde_json::Map::new();
    patch.insert("control".into(), json!({"phase": "running", "canStop": true, "activeWorks": [{"kind": "primaryTurn"}]}));
    hub.publish("s1", vec![Delta::StateUpdated { patch }]).unwrap();
    // let the delta reach the subscriber before the app goes away
    let _ = next_json(&mut a).await;

    // the app closes: the connection goes, the hub does not
    a.close(None).await.ok();
    drop(a);
    tokio::time::sleep(Duration::from_millis(100)).await;

    // the app comes back cold
    let mut b = connect(addr).await;
    handshake(&mut b).await;
    let snap = subscribe_snapshot(&mut b).await;
    assert_eq!(
        snap.pointer("/control/phase").and_then(Value::as_str),
        Some("running"),
        "a reattaching client must be told the turn is still running: {snap}"
    );
    assert_eq!(
        snap.pointer("/control/canStop").and_then(Value::as_bool),
        Some(true),
        "and that it can still be stopped: {snap}"
    );
    assert_eq!(loads.load(Ordering::SeqCst), 1, "the live session must not be re-seeded for a new client");
}
