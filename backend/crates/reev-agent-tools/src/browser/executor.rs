//! Rust port of `server/mobileBrowserExecutor.ts` (the REEV D32 Android relay).
//! One channel owner: `write_request` stdout / `on_response` stdin. Per-command timeout,
//! pending cleanup on dispose; no business state here (relay only).

use super::validate;
use super::{DEFAULT_TIMEOUT_MS, REQUEST_PREFIX, RESPONSE_PREFIX};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Injected for tests; the production channel is `StdioBrowserBridge`.
pub trait MobileBrowserBridge: Send + Sync {
    fn write_request(&self, payload: &str);
    /// Register the response handler; the returned closure unsubscribes.
    fn on_response(&self, handler: Arc<dyn Fn(&str) + Send + Sync>) -> Box<dyn FnOnce() + Send>;
    /// Whether a host is attached right now. Default true (the stdio peer's presence is
    /// unknown until it answers); the in-process Android bridge overrides this so a command
    /// with no WebView host fails fast instead of burning the full timeout.
    fn is_attached(&self) -> bool {
        true
    }
}

pub trait MobileBrowserLogger: Send + Sync {
    fn info(&self, message: &str);
    fn warn(&self, message: &str);
}

struct PendingEntry {
    slot: Arc<(Mutex<Option<Value>>, Condvar)>,
}

pub struct MobileBrowserExecutor {
    bridge: Arc<dyn MobileBrowserBridge>,
    timeout: Duration,
    logger: Option<Arc<dyn MobileBrowserLogger>>,
    pending: Mutex<HashMap<String, PendingEntry>>,
    response_line: Mutex<String>,
    disposed: Mutex<bool>,
    unsubscribe: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    now: fn() -> u64,
}

/// MobileBrowserRequestContext (letter-for-letter field set).
#[derive(Debug, Clone, Default)]
pub struct MobileBrowserRequestContext {
    pub request_id: String,
    pub session_id: String,
    pub turn_id: Option<String>,
    pub workspace_key: String,
    pub workspace_path: String,
    pub workspace_identity: Option<String>,
    pub remote_session_id: Option<String>,
    pub client_mode: String,
    pub session_context: String, // "live" | "cached"
}

impl MobileBrowserRequestContext {
    fn to_json(&self) -> Value {
        let mut v = json!({
            "requestId": self.request_id,
            "sessionId": self.session_id,
            "workspaceKey": self.workspace_key,
            "workspacePath": self.workspace_path,
            "clientMode": self.client_mode,
            "sessionContext": self.session_context,
        });
        if let Some(t) = &self.turn_id { v["turnId"] = json!(t); }
        if let Some(w) = &self.workspace_identity { v["workspaceIdentity"] = json!(w); }
        if let Some(r) = &self.remote_session_id { v["remoteSessionId"] = json!(r); }
        v
    }
}

/// The fixed Android WebView descriptor (verbatim capability surface).
pub fn android_webview_descriptor() -> Value {
    json!({
        "id": "iab-android-webview",
        "generation": 0,
        "type": "iab",
        "name": "Android WebView",
        "capabilities": {
            "browser": [
                {"id": "newTab", "description": "Open a new browser tab"},
                {"id": "navigate", "description": "Navigate a tab to a URL"},
                {"id": "list", "description": "List controlled tabs"},
                {"id": "closeSession", "description": "Close agent browser session"},
                {"id": "browserViewportSet", "description": "Set viewport size (320..3840 x 320..2160)"},
                {"id": "capabilities", "description": "List what this backend implements"},
            ],
            "tab": [
                {"id": "back", "description": "Go back in tab history"},
                {"id": "forward", "description": "Go forward in tab history"},
                {"id": "reload", "description": "Reload the current tab"},
                {"id": "close", "description": "Close the tab (destroys the WebView, lazily rebuilt on next command)"},
                {"id": "activateTab", "description": "Activate the tab (single-tab backend)"},
                {"id": "getState", "description": "Read tab url/title/history/viewport state (no page text; use snapshot for content)"},
                {"id": "snapshot", "description": "Read page text snapshot with element refs (e1..eN) for the ref actions (the page content; use this for questions about what the page says)"},
                {"id": "screenshot", "description": "Capture a PNG screenshot of the viewport"},
                {"id": "click", "description": "Click by snapshot ref (ref) or viewport coordinates (x,y); modifiers, right/middle button and doubleClick are synthetic MouseEvents (PARTIAL: a page that requires trusted input will not react)"},
                {"id": "type", "description": "Type text into the focused editable element, or append to the element a ref names"},
                {"id": "fill", "description": "Set the value of the input/textarea a ref names and fire input+change"},
                {"id": "hover", "description": "Dispatch mouseover/mouseenter/mousemove over the element a ref names (PARTIAL: synthetic events, no real pointer)"},
                {"id": "select", "description": "Select options of the <select> a ref names, matching option value first then visible text"},
                {"id": "check", "description": "Set the checked state of the checkbox/radio a ref names"},
                {"id": "press", "description": "Press navigation keys (Enter/Backspace/Escape/Tab/Arrow*)"},
                {"id": "scroll", "description": "Scroll viewport by scrollX/scrollY pixel deltas"},
                {"id": "waitFor", "description": "Wait for selector or text (or text gone) up to timeoutMs"},
                {"id": "playwright", "description": "Only waitForLoadState and waitForTimeout actions are implemented"},
                // delta 28 bridge extensions (PARTIAL where noted; shell implements natively).
                // throttle is intentionally NOT advertised: offline (503) and added latency work, but
                // throughput is not shaped, so the facade hides setNetworkThrottle/getNetworkThrottle.
                // The command variants and result keys still exist for backends that do shape throughput.
                {"id": "network", "description": "Watch requests (PARTIAL: no response bodies, no 2xx response headers; success timing via PerformanceResourceTiming)"},
                {"id": "blocking", "description": "Glob/domain block list evaluated in shouldInterceptRequest; blockedCount in tab state"},
                {"id": "console", "description": "console.* via onConsoleMessage (ring 1000); page errors pulled from an injected buffer (PARTIAL)"},
                {"id": "cookies", "description": "CookieManager get/set/clear (PARTIAL: httpOnly/expiry/SameSite not readable)"},
                {"id": "storage", "description": "localStorage/sessionStorage via evaluateJavascript (current origin only)"},
                {"id": "emulation", "description": "userAgent from next navigation; device metrics as viewport + page-level dpr/touch overrides (PARTIAL)"},
            ],
        },
        "apiSupportOverrides": {
            "playwright.locator": false,
            "playwright.evaluate": false,
            "playwright.domSnapshot": false,
            "click.ref": true,
            "fill.ref": true,
        },
        "metadata": {"platform": "android", "engine": "webview"},
    })
}

impl MobileBrowserExecutor {
    pub fn new(bridge: Arc<dyn MobileBrowserBridge>, timeout_ms: Option<u64>, logger: Option<Arc<dyn MobileBrowserLogger>>) -> Arc<Self> {
        let executor = Arc::new(Self {
            bridge,
            timeout: Duration::from_millis(timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS)),
            logger,
            pending: Mutex::new(HashMap::new()),
            response_line: Mutex::new(String::new()),
            disposed: Mutex::new(false),
            unsubscribe: Mutex::new(None),
            now: || {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
            },
        });
        let weak = Arc::downgrade(&executor);
        let unsub = executor.bridge.on_response(Arc::new(move |payload: &str| {
            if let Some(exec) = weak.upgrade() {
                exec.on_payload(payload);
            }
        }));
        *crate::lock_recover(&executor.unsubscribe) = Some(unsub);
        executor
    }

    fn on_payload(&self, payload: &str) {
        let mut lines = Vec::new();
        {
            let mut acc = crate::lock_recover(&self.response_line);
            acc.push_str(payload);
            while let Some(i) = acc.find('\n') {
                let line = acc[..i].trim().to_string();
                acc.drain(..=i);
                lines.push(line);
            }
        }
        for line in lines {
            if let Some(raw) = line.strip_prefix(RESPONSE_PREFIX) {
                self.settle_response(raw.trim());
            }
        }
    }

    fn settle_response(&self, raw: &str) {
        let parsed: Value = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(_) => {
                if let Some(l) = &self.logger {
                    l.warn(&format!("mobile browser response not JSON: {}", &raw[..raw.len().min(120)]));
                }
                return;
            }
        };
        let Some(id) = parsed.get("id").and_then(Value::as_str) else { return };
        let entry = { crate::lock_recover(&self.pending).remove(id) };
        let Some(entry) = entry else { return };
        let mut result_value = parsed.get("result").cloned().unwrap_or(Value::Null);
        // Device 3a0d21b: the Kotlin WebView host returned snapshot.dom as one text string where
        // the protocol (shared/src/browser-use/snapshot.ts) has an array of nodes. Coerce so DOM
        // reads work instead of failing schema validation: a string that itself parses as a JSON
        // array is a double-encoded node array (host built dom with a nested serializer); unwrap
        // it. Any other string becomes a single text node.
        if let Some(dom) = result_value.pointer("/snapshot/dom").and_then(Value::as_str) {
            match serde_json::from_str::<Value>(dom) {
                Ok(v) if v.is_array() => {
                    if let Some(l) = &self.logger {
                        l.warn("browser host double-encoded snapshot.dom; unwrapped the JSON string");
                    }
                    result_value["snapshot"]["dom"] = v;
                }
                _ => {
                    if let Some(l) = &self.logger {
                        l.warn("browser host returned snapshot.dom as a string; coerced to a text node");
                    }
                    result_value["snapshot"]["dom"] = json!([{
                        "tag": "#text", "depth": 0, "inViewport": true, "text": dom,
                    }]);
                }
            }
        }
        let result = match validate::command_result(&result_value) {
            Ok(()) => result_value,
            Err(violations) => {
                let detail = violations
                    .iter()
                    .take(3)
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join("; ");
                if let Some(l) = &self.logger {
                    l.warn(&format!("browser backend returned invalid result: {detail}"));
                }
                json!({
                    "ok": false,
                    "error": {"code": "execution_error",
                        "message": format!("browser backend returned invalid result: {detail}")},
                    "elapsedMs": 0,
                })
            }
        };
        let (lock, cv) = &*entry.slot;
        *crate::lock_recover(&lock) = Some(result);
        cv.notify_all();
    }

    /// request(): write one REEV_BROWSER_REQ line and await the matching response.
    pub fn request(&self, command: Value, context: &MobileBrowserRequestContext) -> Result<Value, String> {
        if *crate::lock_recover(&self.disposed) {
            return Err("mobile browser executor disposed".into());
        }
        if !self.bridge.is_attached() {
            return Err("browser backend unavailable: no WebView host is attached (the app has not opened the in-app browser)".into());
        }
        let id = super::uuid_v4();
        let slot = Arc::new((Mutex::new(None), Condvar::new()));
        crate::lock_recover(&self.pending).insert(id.clone(), PendingEntry { slot: slot.clone() });
        let started = Instant::now();
        let line = format!("{}{}\n", REQUEST_PREFIX, json!({"id": id, "command": command, "context": context.to_json()}));
        self.bridge.write_request(&line);
        let method = command.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
        let (lock, cv) = &*slot;
        let mut guard = crate::lock_recover(&lock);
        loop {
            if let Some(v) = guard.take() {
                crate::lock_recover(&self.pending).remove(&id);
                if let Some(l) = &self.logger {
                    l.info(&format!("command {method} settled in {}ms", started.elapsed().as_millis()));
                }
                return Ok(v);
            }
            let (g, timeout) = cv.wait_timeout(guard, self.timeout).unwrap();
            guard = g;
            if timeout.timed_out() && guard.is_none() {
                crate::lock_recover(&self.pending).remove(&id);
                return Err(format!("mobile browser command timeout: {method}"));
            }
        }
    }

    /// executor.list: the backend itself is the source of truth — a real `list` request;
    /// a channel failure (no bridge yet) returns an empty list, not an error.
    pub fn list(&self, context: &MobileBrowserRequestContext) -> Vec<Value> {
        match self.request(json!({"method": "list"}), context) {
            Ok(result) if result.get("ok").and_then(Value::as_bool).unwrap_or(false) => {
                vec![android_webview_descriptor()]
            }
            _ => vec![],
        }
    }

    /// executor.execute.
    pub fn execute(&self, command: Value, context: &MobileBrowserRequestContext) -> Result<Value, String> {
        self.request(command, context)
    }

    pub fn pending_count(&self) -> usize {
        crate::lock_recover(&self.pending).len()
    }

    pub fn dispose(&self) {
        {
            let mut disposed = crate::lock_recover(&self.disposed);
            if *disposed {
                return;
            }
            *disposed = true;
        }
        if let Some(unsub) = crate::lock_recover(&self.unsubscribe).take() {
            unsub();
        }
        let entries: Vec<PendingEntry> = crate::lock_recover(&self.pending).drain().map(|(_, e)| e).collect();
        for entry in entries {
            let (lock, cv) = &*entry.slot;
            *crate::lock_recover(&lock) = Some(json!({"ok": false,
                "error": {"code": "cancelled", "message": "mobile browser executor disposed"},
                "elapsedMs": 0}));
            cv.notify_all();
        }
        let _ = self.now;
    }
}

// ---------------------------------------------------------------------------
// Stdio bridge (createStdioBrowserBridge)
// ---------------------------------------------------------------------------

use super::MAX_RESPONSE_BYTES;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// The default channel: requests on the process stdout (the Supervisor reads them),
/// responses on its stdin. Active only under the mobile supervisor (ZCODE_MOBILE_BROWSER=1),
/// same gate as the reference.
pub struct StdioBrowserBridge {
    writer: Mutex<Box<dyn Write + Send>>,
    #[allow(clippy::type_complexity)] // event handler registry
    handlers: Arc<Mutex<Vec<Arc<dyn Fn(&str) + Send + Sync>>>>,
    disposed: Arc<AtomicBool>,
    #[allow(dead_code)] // join handle kept so the reader thread is owned by the bridge
    reader: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl StdioBrowserBridge {
    pub fn stdio() -> Arc<Self> {
        Self::new(Box::new(std::io::stdin()), Box::new(std::io::stdout()))
    }

    /// Generic over the byte streams for tests (e.g. a socket pair).
    pub fn new(reader: Box<dyn Read + Send>, writer: Box<dyn Write + Send>) -> Arc<Self> {
        #[allow(clippy::type_complexity)]
        let handlers: Arc<Mutex<Vec<Arc<dyn Fn(&str) + Send + Sync>>>> = Arc::new(Mutex::new(Vec::new()));
        let disposed = Arc::new(AtomicBool::new(false));
        let h2 = handlers.clone();
        let d2 = disposed.clone();
        let reader_thread = std::thread::spawn(move || {
            let mut reader = reader;
            let mut buffer: Vec<u8> = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                if d2.load(Ordering::SeqCst) {
                    break;
                }
                match reader.read(&mut chunk) {
                    Ok(0) => break, // stdin closed
                    Ok(n) => {
                        buffer.extend_from_slice(&chunk[..n]);
                        if buffer.len() > MAX_RESPONSE_BYTES {
                            // channel wedged: keep only the tail, like the reference slice(-1024)
                            let tail = buffer.split_off(buffer.len() - 1024);
                            buffer = tail;
                        }
                        while let Some(i) = buffer.iter().position(|b| *b == b'\n') {
                            let line: Vec<u8> = buffer.drain(..=i).collect();
                            let text = String::from_utf8_lossy(&line).to_string();
                            for handler in crate::lock_recover(&h2).iter() {
                                handler(&text);
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Arc::new(Self { writer: Mutex::new(writer), handlers, disposed, reader: Mutex::new(Some(reader_thread)) })
    }

    /// Removes the stdin listener; in-flight writes still flush.
    pub fn dispose(&self) {
        self.disposed.store(true, Ordering::SeqCst);
        crate::lock_recover(&self.handlers).clear();
    }
}

impl MobileBrowserBridge for StdioBrowserBridge {
    fn write_request(&self, payload: &str) {
        let mut w = crate::lock_recover(&self.writer);
        let _ = w.write_all(payload.as_bytes());
        let _ = w.flush();
    }
    fn on_response(&self, handler: Arc<dyn Fn(&str) + Send + Sync>) -> Box<dyn FnOnce() + Send> {
        let handlers = self.handlers.clone();
        crate::lock_recover(&handlers).push(handler.clone());
        Box::new(move || {
            crate::lock_recover(&handlers).retain(|h| !Arc::ptr_eq(h, &handler));
        })
    }
}
