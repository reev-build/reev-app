//! `POST /api/v1/pair/redeem` — a new device trades the one-time pairing code for its device token.
//! Unauthenticated by design (the code is the secret): single-use, 5 minutes, failures lock pairing
//! (all enforced by `DeviceAuthStore`). Body `{"code","deviceName"}`, JSON out; the token is in the
//! response body only, never in a URL or a log. Answers only on a plain-HTTP head; anything else
//! (a WebSocket upgrade, other paths) is left untouched.
use crate::ws::ServerConfig;
use reev_services::device_auth::DeviceAuthStore;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const MAX_HEAD: usize = 8192;
const MAX_BODY: usize = 4096;
pub const REDEEM_PATH: &str = "/api/v1/pair/redeem";

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// Pure core, exposed for tests: `(status, body)`.
pub fn redeem_json(devices: &DeviceAuthStore, body: &[u8]) -> (u16, Value) {
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return (400, json!({"error": "proto.invalidPayload"}));
    };
    let (Some(code), Some(name)) = (v.get("code").and_then(Value::as_str), v.get("deviceName").and_then(Value::as_str)) else {
        return (400, json!({"error": "proto.invalidPayload"}));
    };
    match devices.redeem(code, name) {
        Ok(r) => (200, r),
        Err(e) => {
            let s = e.to_string();
            if s.contains("pairing.locked") {
                (429, json!({"error": "pairing.locked"}))
            } else if s.contains("pairing.invalidCode") {
                (401, json!({"error": "pairing.invalidCode"}))
            } else {
                (400, json!({"error": "proto.invalidPayload"}))
            }
        }
    }
}

pub async fn try_redeem(stream: &mut TcpStream, _server: &ServerConfig, devices: &DeviceAuthStore) -> bool {
    let mut buf = vec![0u8; MAX_HEAD];
    let mut end = None;
    for _ in 0..500 {
        let Ok(got) = stream.peek(&mut buf).await else { return false };
        if let Some(p) = find(&buf[..got], b"\r\n\r\n") {
            end = Some(p + 4);
            break;
        }
        if got >= MAX_HEAD {
            return false;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let Some(end) = end else { return false };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    if !head.starts_with(&format!("POST {REDEEM_PATH} ")) {
        return false;
    }
    let mut consume = vec![0u8; end];
    if stream.read_exact(&mut consume).await.is_err() {
        return true;
    }
    let len = head
        .split("\r\n")
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
        .unwrap_or(0);
    let (status, out) = if len == 0 || len > MAX_BODY {
        (400, json!({"error": "proto.invalidPayload"}))
    } else {
        let mut body = vec![0u8; len];
        match tokio::time::timeout(std::time::Duration::from_secs(5), stream.read_exact(&mut body)).await {
            Ok(Ok(_)) => {
                let d = devices_ref(devices);
                redeem_json(d, &body)
            }
            _ => (400, json!({"error": "proto.invalidPayload"})),
        }
    };
    let text = out.to_string();
    let reason = match status {
        200 => "OK",
        401 => "Unauthorized",
        429 => "Too Many Requests",
        _ => "Bad Request",
    };
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: application/json\r\ncache-control: no-store\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{text}",
        text.len()
    );
    let _ = stream.write_all(resp.as_bytes()).await;
    let _ = stream.shutdown().await;
    true
}

fn devices_ref(d: &DeviceAuthStore) -> &DeviceAuthStore {
    d
}
