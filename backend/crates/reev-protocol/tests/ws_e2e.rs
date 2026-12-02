#![cfg(feature = "ws")]
//! Real WebSocket loopback: upgrade security, handshake over the wire, JSON framing limits.
use futures_util::{SinkExt, StreamExt};
use reev_protocol::handshake::{ConnectionScope, HelloMessage};
use reev_protocol::rpc::{self, method, Message};
use reev_protocol::ws::*;
use serde_json::{json, Value};
use std::sync::Arc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as Ws;

struct Echo;
impl Handler for Echo {
    fn handle(
        &self,
        _s: &mut ConnectionScope,
        m: &str,
        p: Value,
    ) -> Result<Value, (String, String)> {
        match m {
            "test/echo" => Ok(p),
            _ => Err(("fault.method.unknown".into(), m.into())),
        }
    }
}

const TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

async fn start() -> std::net::SocketAddr {
    let (l, addr) = bind_loopback().await.unwrap();
    assert!(addr.ip().is_loopback(), "must bind loopback only");
    let cfg = ServerConfig {
        token: Arc::new(TOKEN.into()),
        allowed_origins: vec!["https://reev.local".into()],
        allow_missing_origin: true,
        allowed_hosts: vec![format!("127.0.0.1:{}", addr.port())],
        host_caps: HelloMessage::mobile_default_capabilities(),
        auth_rate: None,
    };
    tokio::spawn(async move {
        let mut n = 0;
        loop {
            let (s, _) = l.accept().await.unwrap();
            n += 1;
            tokio::spawn(serve_connection(
                s,
                cfg.clone(),
                Arc::new(Echo),
                format!("conn-{n}"),
            ));
        }
    });
    addr
}

async fn connect(
    addr: std::net::SocketAddr,
    token: Option<&str>,
    origin: Option<&str>,
    host: Option<&str>,
) -> Result<
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
    u16,
> {
    let mut req = format!("ws://{addr}/ws").into_client_request().unwrap();
    if let Some(t) = token {
        req.headers_mut()
            .insert("authorization", format!("Bearer {t}").parse().unwrap());
    }
    if let Some(o) = origin {
        req.headers_mut().insert("origin", o.parse().unwrap());
    }
    if let Some(h) = host {
        req.headers_mut().insert("host", h.parse().unwrap());
    }
    match tokio_tungstenite::connect_async(req).await {
        Ok((ws, _)) => Ok(ws),
        Err(tokio_tungstenite::tungstenite::Error::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

type Conn =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;
async fn call(ws: &mut Conn, id: u64, m: &str, params: Value) -> Message {
    ws.send(Ws::text(
        Message::Request {
            id,
            method: m.into(),
            params,
        }
        .to_json(),
    ))
    .await
    .unwrap();
    loop {
        match ws.next().await.unwrap().unwrap() {
            Ws::Text(t) => return rpc::parse(&t).unwrap(),
            Ws::Ping(_) | Ws::Pong(_) => {}
            o => panic!("{o:?}"),
        }
    }
}

#[tokio::test]
async fn upgrade_is_authenticated_and_origin_checked() {
    let addr = start().await;
    let ok_host = format!("127.0.0.1:{}", addr.port());
    assert_eq!(
        connect(addr, None, None, None).await.err(),
        Some(401),
        "no token"
    );
    assert_eq!(
        connect(addr, Some("wrong"), None, None).await.err(),
        Some(401),
        "bad token"
    );
    assert_eq!(
        connect(addr, Some(&TOKEN[..63]), None, None).await.err(),
        Some(401),
        "short token"
    );
    assert_eq!(
        connect(addr, Some(TOKEN), Some("https://evil.example"), None)
            .await
            .err(),
        Some(403),
        "bad origin"
    );
    assert_eq!(
        connect(
            addr,
            Some(TOKEN),
            Some("https://reev.local"),
            Some("attacker.example:80")
        )
        .await
        .err(),
        Some(403),
        "bad host (DNS rebinding)"
    );
    assert!(connect(
        addr,
        Some(TOKEN),
        Some("https://reev.local"),
        Some(&ok_host)
    )
    .await
    .is_ok());
    assert!(
        connect(addr, Some(TOKEN), None, None).await.is_ok(),
        "native client without Origin"
    );
    // token in the query string is never accepted
    let mut req = format!("ws://{addr}/ws?token={TOKEN}")
        .into_client_request()
        .unwrap();
    req.headers_mut().remove("authorization");
    assert!(
        matches!(tokio_tungstenite::connect_async(req).await, Err(tokio_tungstenite::tungstenite::Error::Http(r)) if r.status() == 401)
    );
}

#[tokio::test]
async fn handshake_over_the_wire() {
    let addr = start().await;
    let mut ws = connect(addr, Some(TOKEN), None, None).await.unwrap();
    // gated before handshake
    match call(&mut ws, 1, "test/echo", json!({})).await {
        Message::Error { id: 1, error } => {
            assert_eq!(error.code, "fault.connection.handshakeRequired")
        }
        m => panic!("{m:?}"),
    }
    match call(
        &mut ws,
        2,
        method::INITIALIZE,
        json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c", "appVersion": "4"}),
    )
    .await
    {
        Message::Error { error, .. } => assert_eq!(error.code, "fault.connection.helloRequired"),
        m => panic!("{m:?}"),
    }
    let hello = match call(&mut ws, 3, method::HELLO, json!({})).await {
        Message::Success { result, .. } => result,
        m => panic!("{m:?}"),
    };
    assert_eq!(hello["protocolVersion"], 3);
    assert_eq!(hello["kind"], "hello");
    assert!(reev_protocol::handshake::check_server_hello(&hello).is_ok());
    // wrong version: typed error with supported versions
    match call(
        &mut ws,
        4,
        method::INITIALIZE,
        json!({"kind": "clientHello", "protocolVersion": 2, "clientId": "c", "appVersion": "3"}),
    )
    .await
    {
        Message::Error { error, .. } => {
            assert_eq!(error.code, "fault.connection.versionMismatch");
            assert_eq!(error.data.unwrap()["supportedVersions"], json!([3]));
        }
        m => panic!("{m:?}"),
    }
    // client-supplied trusted keys are stripped, valid initialize works
    match call(&mut ws, 5, method::INITIALIZE, json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "c", "appVersion": "4", "connectionId": "forged"})).await {
        Message::Success { result, .. } => assert_eq!(result["clientId"], "c"), m => panic!("{m:?}") }
    match call(
        &mut ws,
        6,
        "test/echo",
        json!({"connectionId": "forged", "x": "مرحبا"}),
    )
    .await
    {
        Message::Success { result, .. } => assert_eq!(result, json!({"x": "مرحبا"})),
        m => panic!("{m:?}"),
    }
    match call(&mut ws, 7, "nope", json!({})).await {
        Message::Error { error, .. } => assert_eq!(error.code, "fault.method.unknown"),
        m => panic!("{m:?}"),
    }
    match call(&mut ws, 8, method::PING, json!({})).await {
        Message::Success { result, .. } => {
            assert!(result["serverTime"].as_u64().unwrap() > 1_600_000_000_000)
        }
        m => panic!("{m:?}"),
    }
    // client change on the same connection
    match call(&mut ws, 9, method::INITIALIZE, json!({"kind": "clientHello", "protocolVersion": 3, "clientId": "other", "appVersion": "4"})).await {
        Message::Error { error, .. } => assert_eq!(error.code, "fault.connection.clientChanged"), m => panic!("{m:?}") }
}

#[tokio::test]
async fn bad_frames_close_the_connection() {
    let addr = start().await;
    // malformed JSON: typed error then close
    let mut ws = connect(addr, Some(TOKEN), None, None).await.unwrap();
    ws.send(Ws::text("{broken")).await.unwrap();
    match ws.next().await.unwrap().unwrap() {
        Ws::Text(t) => assert!(matches!(rpc::parse(&t).unwrap(), Message::Error { .. })),
        o => panic!("{o:?}"),
    }
    assert!(matches!(
        ws.next().await,
        None | Some(Ok(Ws::Close(_))) | Some(Err(_))
    ));
    // binary frame: closed
    let mut ws = connect(addr, Some(TOKEN), None, None).await.unwrap();
    ws.send(Ws::Binary(vec![1, 0, 0, 0, 0])).await.unwrap();
    assert!(matches!(
        ws.next().await,
        None | Some(Ok(Ws::Close(_))) | Some(Err(_))
    ));
    // oversized message (> 1 MiB): closed, server stays up
    let mut ws = connect(addr, Some(TOKEN), None, None).await.unwrap();
    let _ = ws
        .send(Ws::text(
            "x".repeat(reev_protocol::limits::MAX_WS_MESSAGE_BYTES + 10),
        ))
        .await;
    assert!(matches!(
        ws.next().await,
        None | Some(Ok(Ws::Close(_))) | Some(Err(_))
    ));
    let mut ws = connect(addr, Some(TOKEN), None, None).await.unwrap();
    assert!(matches!(
        call(&mut ws, 1, method::HELLO, json!({})).await,
        Message::Success { .. }
    ));
}
