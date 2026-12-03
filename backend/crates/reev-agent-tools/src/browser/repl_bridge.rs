//! Rust port of `node-repl-host/src/browser-bridge.ts`: the REPL-side client of the
//! browser broker. Reads the socket/token from the broker env vars, one connection per
//! request, 30s in-kernel list cache, and the response-meta merge helpers.

use super::validate;
use super::{uuid_v4, LIST_CACHE_TTL_MS, MAX_RESPONSE_BYTES, NODE_REPL_BROWSER_BROKER_SOCKET_ENV, NODE_REPL_BROWSER_BROKER_TOKEN_ENV};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// BrokerContext (requestMeta projection).
#[derive(Debug, Clone)]
pub struct BrokerContext {
    pub runtime_scope: String, // "main" | "subagent"
    pub session_id: String,
    pub turn_id: Option<String>,
    pub trace: Option<Value>,
}

impl BrokerContext {
    fn base_fields(&self, out: &mut Value) {
        out["runtimeScope"] = json!(self.runtime_scope);
        out["sessionId"] = json!(self.session_id);
        if let Some(t) = &self.turn_id {
            out["turnId"] = json!(t);
        }
        if let Some(t) = &self.trace {
            out["trace"] = t.clone();
        }
    }
}

pub struct BrokerTransport {
    socket_path: String,
    token: String,
    list_cache: Mutex<Option<(Instant, Vec<Value>)>>,
    /// Socket read/write timeout (broker/mod.rs DEFAULT_TIMEOUT_MS). A hung broker must not
    /// wedge the REPL worker: without this the js tool blocks in a read forever and neither
    /// the model timeout nor cancel can reach it.
    timeout: Duration,
}

impl BrokerTransport {
    /// Reads the two broker env vars; missing either means browser control is
    /// unavailable for this REPL session (exact reference wording).
    pub fn from_env() -> Result<Self, String> {
        let socket_path = std::env::var(NODE_REPL_BROWSER_BROKER_SOCKET_ENV).unwrap_or_default().trim().to_string();
        let token = std::env::var(NODE_REPL_BROWSER_BROKER_TOKEN_ENV).unwrap_or_default().trim().to_string();
        if socket_path.is_empty() || token.is_empty() {
            return Err("Browser control is unavailable for this node_repl session".to_string());
        }
        Ok(Self {
            socket_path,
            token,
            list_cache: Mutex::new(None),
            timeout: Duration::from_millis(super::DEFAULT_TIMEOUT_MS),
        })
    }

    /// Transport for an explicit broker endpoint (socket path, token).
    pub fn new(socket_path: String, token: String) -> Self {
        Self {
            socket_path,
            token,
            list_cache: Mutex::new(None),
            timeout: Duration::from_millis(super::DEFAULT_TIMEOUT_MS),
        }
    }

    /// Override the socket timeout (tests; production uses DEFAULT_TIMEOUT_MS).
    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// (socket path, token) this transport talks to.
    pub fn endpoint(&self) -> (String, String) {
        (self.socket_path.clone(), self.token.clone())
    }

    /// transport.list: 30s TTL cache inside one kernel generation.
    pub fn list(&self, ctx: &BrokerContext) -> Result<Vec<Value>, String> {
        {
            let cache = crate::lock_recover(&self.list_cache);
            if let Some((at, browsers)) = &*cache {
                if at.elapsed().as_millis() < LIST_CACHE_TTL_MS as u128 {
                    return Ok(browsers.clone());
                }
            }
        }
        let mut request = json!({"op": "list"});
        ctx.base_fields(&mut request);
        let response = self.send_broker_request(request)?;
        let browsers = response.get("browsers").and_then(Value::as_array).cloned().unwrap_or_default();
        *crate::lock_recover(&self.list_cache) = Some((Instant::now(), browsers.clone()));
        Ok(browsers)
    }

    /// transport.execute.
    pub fn execute(&self, browser_id: &str, browser_generation: u64, command: Value, ctx: &BrokerContext) -> Result<Value, String> {
        let mut request = json!({
            "op": "execute",
            "browserId": browser_id,
            "browserGeneration": browser_generation,
            "command": command,
        });
        ctx.base_fields(&mut request);
        let response = self.send_broker_request(request)?;
        match response.get("result") {
            Some(r) => Ok(r.clone()),
            None => Err("Browser broker returned no command result".to_string()),
        }
    }

    /// sendBrokerRequest: connect, one line out, one line in (32 MiB cap), validate,
    /// id echo check, ok:false -> Err(error).
    fn send_broker_request(&self, request: Value) -> Result<Value, String> {
        let id = uuid_v4();
        let mut payload = request;
        payload["id"] = json!(id);
        payload["token"] = json!(self.token);
        let mut socket = UnixStream::connect(&self.socket_path)
            .map_err(|e| e.to_string())?;
        socket.set_read_timeout(Some(self.timeout)).map_err(|e| e.to_string())?;
        socket.set_write_timeout(Some(self.timeout)).map_err(|e| e.to_string())?;
        socket
            .write_all(format!("{}\n", payload).as_bytes())
            .map_err(|e| e.to_string())?;
        socket.flush().map_err(|e| e.to_string())?;
        let mut buffer: Vec<u8> = Vec::new();
        let mut chunk = [0u8; 8192];
        let line: String = loop {
            match socket.read(&mut chunk) {
                Ok(0) => return Err("Browser broker closed before returning a response".to_string()),
                Ok(n) => {
                    buffer.extend_from_slice(&chunk[..n]);
                    if buffer.len() > MAX_RESPONSE_BYTES {
                        return Err("Browser broker response exceeded the 32 MiB limit".to_string());
                    }
                    if let Some(pos) = buffer.iter().position(|b| *b == b'\n') {
                        break String::from_utf8_lossy(&buffer[..pos]).to_string();
                    }
                }
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::WouldBlock
                        || e.kind() == std::io::ErrorKind::TimedOut
                    {
                        return Err(format!(
                            "Browser broker did not answer within {}s",
                            self.timeout.as_secs()
                        ));
                    }
                    return Err(e.to_string());
                }
            }
        };
        let raw: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        validate::broker_response(&raw).map_err(|vs| {
            vs.iter().take(3).map(|v| v.to_string()).collect::<Vec<_>>().join("; ")
        })?;
        if raw["id"].as_str() != Some(id.as_str()) {
            return Err("Browser broker response id mismatch".to_string());
        }
        if raw["ok"].as_bool() == Some(false) {
            return Err(raw["error"].as_str().unwrap_or_default().to_string());
        }
        Ok(raw)
    }
}

/// The REPL session half of mergeBrowserResponseMeta.
pub trait SessionMetaSink: Send + Sync {
    fn record_browser_screenshot(&self, base64: &str, mime_type: &str);
    fn merge_response_meta(&self, meta: Value);
}

/// browser-bridge.ts isAutoScreenshotTriggerCommand.
pub fn is_auto_screenshot_trigger_command(command: &Value) -> bool {
    let method = command.get("method").and_then(Value::as_str).unwrap_or_default();
    if matches!(method, "capabilities" | "list" | "listUserTabs" | "browserVisibilityGet") {
        return false;
    }
    // delta 28: data reads and configuration commands never change the page, so no auto screenshot.
    if matches!(
        method,
        "networkEnable" | "networkDisable" | "getNetworkEvents" | "setBlockList" | "getBlockList"
            | "clearBlockList" | "getConsoleLogs" | "getPageErrors" | "clearConsoleLogs" | "getCookies"
            | "setCookie" | "clearCookies" | "getStorage" | "setStorageItem" | "removeStorageItem"
            | "clearStorage" | "exportSession" | "setUserAgent" | "setDeviceMetrics"
            | "setTouchEmulation" | "setNetworkThrottle" | "getNetworkThrottle"
    ) {
        return false;
    }
    !matches!(method, "cancelRequest" | "closeSession" | "finalizeTabs" | "nameSession" | "turnEnded")
}

/// browser-bridge.ts isBrowserSurfaceSideEffect.
pub fn is_browser_surface_side_effect(command: &Value) -> bool {
    let method = command.get("method").and_then(Value::as_str).unwrap_or_default();
    if method == "playwright"
        && command.pointer("/action/name").and_then(Value::as_str) == Some("locator")
    {
        return matches!(
            command.pointer("/action/operation").and_then(Value::as_str).unwrap_or_default(),
            "click" | "dblclick" | "downloadMedia" | "fill" | "press" | "selectOption" | "setChecked"
        );
    }
    matches!(
        method,
        "navigate" | "back" | "forward" | "reload" | "click" | "fill" | "type" | "press"
            | "scroll" | "hover" | "select" | "check" | "drag" | "handleDialog" | "close"
    )
}

/// browser-bridge.ts mergeBrowserResponseMeta: navigate/screenshot images become recorded
/// page screenshots; surface side effects publish openTabIds; finalizeTabs ends the session.
pub fn merge_browser_response_meta(session: &dyn SessionMetaSink, command: &Value, result: &Value) {
    let method = command.get("method").and_then(Value::as_str).unwrap_or_default();
    let ok = result.get("ok").and_then(Value::as_bool).unwrap_or(false);
    if ok && (method == "screenshot" || method == "navigate") {
        if let Some(image) = result.get("image") {
            session.record_browser_screenshot(
                image.get("base64").and_then(Value::as_str).unwrap_or_default(),
                image.get("mimeType").and_then(Value::as_str).unwrap_or("image/png"),
            );
        }
    }
    let Some(meta) = result.get("meta") else { return };
    let finalized = ok && method == "finalizeTabs";
    let include_open_tabs = ok && is_browser_surface_side_effect(command);
    let mut tool_surface = json!({
        "kind": "browserUse",
        "backend": meta.get("backendType").cloned().unwrap_or(Value::Null),
        "browserId": meta.get("browserId").cloned().unwrap_or(Value::Null),
    });
    if include_open_tabs || finalized {
        tool_surface["openTabIds"] = meta.get("openTabIds").cloned().unwrap_or(json!([]));
    }
    if finalized {
        tool_surface["sessionEnded"] = json!(true);
    }
    let mut merged = json!({
        "zcode/browserUse": true,
        "zcode/toolSurface": tool_surface,
        "browser_use": match meta.get("currentUrl").and_then(Value::as_str) {
            Some(url) => json!({"url": url}),
            None => json!({}),
        },
    });
    if ok && meta.get("tabId").is_some() && is_auto_screenshot_trigger_command(command) {
        merged["zcode/browserTurnScreenshot"] = json!({
            "browserGeneration": meta.get("browserGeneration").cloned().unwrap_or(json!(0)),
            "browserId": meta.get("browserId").cloned().unwrap_or(Value::Null),
            "tabId": meta.get("tabId").cloned().unwrap_or(Value::Null),
        });
    }
    session.merge_response_meta(merged);
}
