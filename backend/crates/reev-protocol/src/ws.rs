//! WebSocket glue (tokio-tungstenite). Upgrade is checked before any protocol byte flows:
//! bearer token (header only, constant-time), Origin allow-list, Host allow-list. Messages are
//! JSON text; binary frames close the connection. Server binds loopback only by construction.
use crate::handshake::{strip_trusted_keys, ClientMode, ConnectionScope, HostCapabilities};
use crate::rpc::{self, method, Message};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message as Ws;

#[derive(Clone)]
pub struct ServerConfig {
    /// 32 random bytes, hex, from the platform keystore. Never in a URL.
    pub token: Arc<String>,
    /// Exact Origin values allowed. A missing Origin (non-browser native client) is allowed
    /// only when `allow_missing_origin` is set.
    pub allowed_origins: Vec<String>,
    pub allow_missing_origin: bool,
    pub allowed_hosts: Vec<String>,
    pub host_caps: HostCapabilities,
    /// Per-peer backoff on failed hub-token auth (F10). `None` disables; wiring should set
    /// `Some(AuthRateLimiter::for_bind(addr))` — on by default for non-loopback binds.
    pub auth_rate: Option<std::sync::Arc<crate::auth_rate::AuthRateLimiter>>,
}

/// Bind loopback only on an OS-chosen port. There is no API that binds anything else.
pub async fn bind_loopback() -> std::io::Result<(TcpListener, SocketAddr)> {
    let l = TcpListener::bind(("127.0.0.1", 0)).await?;
    let a = l.local_addr()?;
    Ok((l, a))
}

fn reject(code: StatusCode) -> ErrorResponse {
    let mut r = ErrorResponse::new(Some(code.canonical_reason().unwrap_or("").to_string()));
    *r.status_mut() = code;
    r
}

/// Permission tier of an authenticated connection. The hub's own token and `full` devices can do
/// everything; `viewer` devices are read-only (see `hub::viewer_allows`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Full,
    Viewer,
}

pub fn check_upgrade(req: &Request, cfg: &ServerConfig) -> Result<(), StatusCode> {
    check_upgrade_dev(req, cfg, None, "").map(|_| ())
}

/// As [`check_upgrade`], also accepting a paired device's bearer token (header only, never a URL).
/// The hub token stays valid. `peer` keys the per-peer auth-failure rate limit.
pub fn check_upgrade_dev(
    req: &Request,
    cfg: &ServerConfig,
    devices: Option<&reev_services::device_auth::DeviceAuthStore>,
    peer: &str,
) -> Result<Tier, StatusCode> {
    let h = req.headers();
    let bearer = h
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    // F10: backoff applies to the hub-token path only; device-token failures are already
    // rate-limited inside authenticate(). Missing-bearer requests are not tracked.
    let limiting = devices.is_none() && bearer.is_some();
    if limiting {
        if let Some(rl) = &cfg.auth_rate {
            if !rl.admit(peer) {
                return Err(StatusCode::TOO_MANY_REQUESTS);
            }
        }
    }
    let tier = match bearer {
        Some(t) if rpc::constant_time_eq(t.as_bytes(), cfg.token.as_bytes()) => {
            if limiting {
                if let Some(rl) = &cfg.auth_rate {
                    rl.record_success(peer);
                }
            }
            Tier::Full
        }
        Some(t) if devices.is_some() => match devices.unwrap().authenticate(t, peer) {
            Ok(d) if d.tier == "full" => Tier::Full,
            Ok(_) => Tier::Viewer,
            Err(x) if x.to_string().contains("auth.rateLimited") => return Err(StatusCode::TOO_MANY_REQUESTS),
            Err(_) => return Err(StatusCode::UNAUTHORIZED),
        },
        Some(_) => {
            if limiting {
                if let Some(rl) = &cfg.auth_rate {
                    rl.record_failure(peer);
                }
            }
            return Err(StatusCode::UNAUTHORIZED);
        }
        None => return Err(StatusCode::UNAUTHORIZED),
    };
    match h.get("origin").and_then(|v| v.to_str().ok()) {
        Some(o) if cfg.allowed_origins.iter().any(|a| a == o) => {}
        None if cfg.allow_missing_origin => {}
        _ => return Err(StatusCode::FORBIDDEN),
    }
    match h.get("host").and_then(|v| v.to_str().ok()) {
        Some(host) if cfg.allowed_hosts.iter().any(|a| a == host) => Ok(tier),
        _ => Err(StatusCode::FORBIDDEN),
    }
}

/// Application hook for everything after the handshake.
pub trait Handler: Send + Sync {
    /// Return Ok(result) or Err((code, message)). `scope` is already Ready.
    fn handle(
        &self,
        scope: &mut ConnectionScope,
        method: &str,
        params: Value,
    ) -> Result<Value, (String, String)>;
}

/// Pure dispatch for one request: handshake methods and readiness gating live here.
pub fn dispatch(
    scope: &mut ConnectionScope,
    handler: &dyn Handler,
    id: u64,
    method: &str,
    mut params: Value,
    now_ms: u64,
) -> Message {
    strip_trusted_keys(&mut params);
    match method {
        method::HELLO => match scope.hello(now_ms) {
            Ok(h) => Message::Success {
                id,
                result: serde_json::to_value(h).unwrap(),
            },
            Err(f) => Message::error(id, f.0, "connection closed", None),
        },
        method::INITIALIZE => match scope.initialize(&params) {
            Ok(h) => Message::Success {
                id,
                result: json!({"ok": true, "clientId": h.client_id, "protocolVersion": crate::PROTOCOL_VERSION}),
            },
            Err(e) => Message::error(id, e.code, &e.message, Some(e.to_error_data())),
        },
        method::PING => Message::Success {
            id,
            result: json!({"serverTime": now_ms}),
        },
        _ => {
            if let Err(f) = scope.require_ready() {
                return Message::error(id, f.0, "handshake required", None);
            }
            match handler.handle(scope, method, params) {
                Ok(r) => Message::Success { id, result: r },
                Err((c, m)) => Message::error(id, &c, &m, None),
            }
        }
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Accept one TCP connection: upgrade check, then serve JSON messages until close.
pub async fn serve_connection(
    stream: TcpStream,
    cfg: ServerConfig,
    handler: Arc<dyn Handler>,
    connection_id: String,
) {
    let cfg2 = cfg.clone();
    let ws_cfg = WebSocketConfig {
        max_message_size: Some(crate::limits::MAX_WS_MESSAGE_BYTES),
        max_frame_size: Some(crate::limits::MAX_WS_MESSAGE_BYTES),
        ..Default::default()
    };
    let peer = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let cb = move |req: &Request, resp: Response| match check_upgrade_dev(req, &cfg2, None, &peer) {
        Ok(_) => Ok(resp),
        Err(code) => Err(reject(code)),
    };
    let Ok(mut ws) =
        tokio_tungstenite::accept_hdr_async_with_config(stream, cb, Some(ws_cfg)).await
    else {
        return;
    };
    let mut scope = ConnectionScope::new(
        connection_id,
        ClientMode::WebRemoteReplayable,
        cfg.host_caps.clone(),
    );
    while let Some(Ok(msg)) = ws.next().await {
        match msg {
            Ws::Text(t) => match rpc::parse(&t) {
                Ok(Message::Request { id, method, params }) => {
                    let out = dispatch(&mut scope, handler.as_ref(), id, &method, params, now_ms());
                    if ws.send(Ws::text(out.to_json())).await.is_err() {
                        break;
                    }
                }
                Ok(_) => {} // clients only send requests
                Err(e) => {
                    let out = Message::error(0, "proto.invalidPayload", &e.to_string(), None);
                    let _ = ws.send(Ws::text(out.to_json())).await;
                    break;
                }
            },
            Ws::Ping(p) => {
                let _ = ws.send(Ws::Pong(p)).await;
            }
            Ws::Close(_) => break,
            Ws::Binary(_) => break, // binary frames are not part of this transport
            _ => {}
        }
    }
    let _ = scope.close(); // caller-side registries unsubscribe the returned list
}
