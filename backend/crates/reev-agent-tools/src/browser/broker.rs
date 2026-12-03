//! Rust port of `bootstrap/src/app/node-repl-browser-broker.ts`: a unix-socket broker that
//! lets the Rust REPL (the Node replacement) reach browser backends through the host's
//! BrowserControlPort. One request per connection: one JSON line in, one JSON line out.

use super::validate;
use super::{broker_token, uuid_v4, MAX_REQUEST_BYTES, NODE_REPL_BROWSER_BROKER_SOCKET_ENV, NODE_REPL_BROWSER_BROKER_TOKEN_ENV};
use crate::ports::BrowserControlPort;
use serde_json::{json, Value};
use std::io::{BufReader, Read, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// `^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$` (case-insensitive).
fn is_uuid(s: &str) -> bool {
    let re = regex::Regex::new("(?i)^[0-9a-f]{8}-[0-9a-f]{4}-[1-8][0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$").unwrap();
    re.is_match(s)
}

pub trait BrokerLogger: Send + Sync {
    fn warn(&self, event: &str, message: &str);
    fn error(&self, event: &str, message: &str);
    fn debug(&self, event: &str, message: &str);
}

pub struct NodeReplBrowserBroker {
    pub socket_path: PathBuf,
    pub token: String,
    shutdown: Arc<AtomicBool>,
    accept_thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

/// createNodeReplBrowserBroker: listen on tmpdir()/znr-<uuid>.sock, token = 32 random
/// bytes hex. The win32 named-pipe branch does not exist here (Android/unix only).
pub fn create_node_repl_browser_broker(
    port: Arc<dyn BrowserControlPort>,
    logger: Option<Arc<dyn BrokerLogger>>,
) -> std::io::Result<NodeReplBrowserBroker> {
    let socket_path = std::env::temp_dir().join(format!("znr-{}.sock", uuid_v4()));
    let token = broker_token();
    let listener = UnixListener::bind(&socket_path)?;
    listener.set_nonblocking(true)?;
    let shutdown = Arc::new(AtomicBool::new(false));
    let flag = shutdown.clone();
    let path = socket_path.clone();
    let accept_token = token.clone();
    let accept_thread = std::thread::spawn(move || {
        loop {
            if flag.load(Ordering::SeqCst) {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let port = port.clone();
                    let logger = logger.clone();
                    let token = accept_token.clone();
                    std::thread::spawn(move || handle_socket(stream, port, logger, token));
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Err(e) => {
                    if let Some(l) = &logger {
                        l.error("node_repl.browser_broker.failed", &format!("Node REPL browser broker failed: {e}"));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
        }
        drop(path);
    });
    Ok(NodeReplBrowserBroker { socket_path, token, shutdown, accept_thread: Mutex::new(Some(accept_thread)) })
}

impl NodeReplBrowserBroker {
    /// close(): stop accepting, join, remove the socket file (the reference's rm force).
    pub fn close(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
        if let Some(handle) = crate::lock_recover(&self.accept_thread).take() {
            let _ = handle.join();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

impl Drop for NodeReplBrowserBroker {
    fn drop(&mut self) {
        self.close();
    }
}

/// injectNodeReplBrowserBroker: add the socket/token env to the node_repl MCP server
/// config. The MCP stdio config owns its env map; this is the exact pair added.
pub fn inject_broker_env(env: &mut std::collections::BTreeMap<String, String>, broker: &NodeReplBrowserBroker) {
    env.insert(NODE_REPL_BROWSER_BROKER_SOCKET_ENV.to_string(), broker.socket_path.to_string_lossy().to_string());
    env.insert(NODE_REPL_BROWSER_BROKER_TOKEN_ENV.to_string(), broker.token.clone());
}

fn respond(stream: &mut std::os::unix::net::UnixStream, response: &Value) {
    // The peer may already be gone after a steer cancel; a failed write only means EPIPE.
    let _ = stream.write_all(format!("{}\n", response).as_bytes());
    let _ = stream.flush();
}

fn handle_socket(
    stream: std::os::unix::net::UnixStream,
    port: Arc<dyn BrowserControlPort>,
    logger: Option<Arc<dyn BrokerLogger>>,
    token: String,
) {
    let mut stream = stream;
    // A dropped connection cancels the current request instead of becoming a process error.
    let mut request_id = uuid_v4();
    let outcome = (|| -> Result<Value, String> {
        let mut reader = BufReader::new(stream.try_clone().map_err(|e| e.to_string())?);
        let mut raw = String::new();
        // readLine with the 1 MiB cap.
        let mut byte = [0u8; 1];
        loop {
            match reader.read_exact(&mut byte) {
                Ok(()) => {
                    if byte[0] == b'\n' {
                        break;
                    }
                    raw.push(byte[0] as char);
                    if raw.len() > MAX_REQUEST_BYTES {
                        return Err("Node REPL browser broker request exceeded 1 MiB".to_string());
                    }
                }
                Err(e) => {
                    if let Some(l) = &logger {
                        l.debug("node_repl.browser_broker.connection.dropped", &format!("connection dropped: {e}"));
                    }
                    return Err("aborted".to_string());
                }
            }
        }
        let payload: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        // Echo the real id even when full validation fails, so parameter errors are not
        // swallowed by the client's response-id-mismatch check.
        if let Some(id) = payload.get("id").and_then(Value::as_str) {
            if is_uuid(id) {
                request_id = id.to_string();
            }
        }
        validate::broker_request(&payload).map_err(|vs| {
            vs.iter().take(3).map(|v| v.to_string()).collect::<Vec<_>>().join("; ")
        })?;
        request_id = payload["id"].as_str().unwrap_or_default().to_string();
        // timing-safe token compare: length check + constant-time equality.
        let actual = payload["token"].as_str().unwrap_or_default().as_bytes();
        let expected = token.as_bytes();
        if actual.len() != expected.len() || !constant_time_eq(actual, expected) {
            return Err("Node REPL browser broker request is not authorized".to_string());
        }
        let trace = payload.get("trace").cloned();
        let op = payload["op"].as_str().unwrap_or_default();
        if op == "list" {
            let browsers = port.list(
                payload["sessionId"].as_str().unwrap_or_default(),
                payload.get("turnId").and_then(Value::as_str),
                trace.as_ref(),
            )?;
            Ok(json!({"id": request_id, "ok": true, "browsers": browsers}))
        } else {
            let result = port.execute(
                payload["browserId"].as_str().unwrap_or_default(),
                payload["browserGeneration"].as_u64().unwrap_or(0),
                payload["sessionId"].as_str().unwrap_or_default(),
                payload.get("turnId").and_then(Value::as_str),
                payload["command"].clone(),
                trace.as_ref(),
            )?;
            Ok(json!({"id": request_id, "ok": true, "result": result}))
        }
    })();
    let response = match outcome {
        Ok(v) => v,
        Err(e) => json!({"id": request_id, "ok": false, "error": e}),
    };
    respond(&mut stream, &response);
}

/// timingSafeEqual over equal-length buffers.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
