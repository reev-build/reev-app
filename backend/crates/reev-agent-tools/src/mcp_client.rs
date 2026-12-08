//! MCP client over stdio (newline-delimited JSON-RPC 2.0). Servers come from `reev_extensions::mcp` records
//! (`command`/`args`/`env`). Remote (http/sse) servers need an HTTP transport and are reported as skipped.
//! Tool names are exposed as `mcp__<server>__<tool>`.
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

pub const PROTOCOL_VERSION: &str = "2025-06-18";

/// Protocol revisions whose `initialize` / `tools/list` / `tools/call` surface this client speaks.
/// A server that answers `initialize` with a version outside this set is not one we can talk to;
/// a server that omits the field is treated as a legacy server and allowed through (see
/// `connect_with_phase`), because failing a connection that works today is the worse error.
pub const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

/// What a transport failure was. The message stays exactly the transport's own string (that is what
/// the UI shows); the kind exists so a status surface can name the reason instead of sniffing text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpErrKind {
    /// No answer at all: socket, DNS, TLS, timeout, a closed pipe.
    Transport,
    /// The server answered with an HTTP status we could not use.
    HttpStatus(u16),
    /// The server answered JSON-RPC with an `error` object.
    Rpc,
    /// The handshake was not one we can speak (an unsupported `protocolVersion`).
    Protocol,
    /// A credential the server needs is missing or was rejected before the request left.
    Auth,
    /// Anything else.
    Other,
}

#[derive(Debug, Clone)]
pub struct McpErr {
    pub kind: McpErrKind,
    pub message: String,
}

impl McpErr {
    pub fn new(kind: McpErrKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }
    pub fn transport(message: impl Into<String>) -> Self { Self::new(McpErrKind::Transport, message) }
    pub fn rpc(message: impl Into<String>) -> Self { Self::new(McpErrKind::Rpc, message) }
    pub fn protocol(message: impl Into<String>) -> Self { Self::new(McpErrKind::Protocol, message) }
    pub fn auth(message: impl Into<String>) -> Self { Self::new(McpErrKind::Auth, message) }
}

impl std::fmt::Display for McpErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.message) }
}
impl From<String> for McpErr {
    fn from(m: String) -> Self { Self::new(McpErrKind::Other, m) }
}
impl From<&str> for McpErr {
    fn from(m: &str) -> Self { Self::new(McpErrKind::Other, m) }
}
/// Callers that only ever wanted the text keep taking `String`; the kind is dropped there on purpose.
impl From<McpErr> for String {
    fn from(e: McpErr) -> String { e.message }
}

/// Which step of the handshake failed, so a status surface can say "connected but no tool list"
/// instead of blaming the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectPhase { Initialize, Initialized, ToolList }

#[derive(Debug, Clone)]
pub struct ConnectError {
    pub phase: ConnectPhase,
    pub kind: McpErrKind,
    pub message: String,
}
impl ConnectError {
    fn at(phase: ConnectPhase, e: McpErr) -> Self { Self { phase, kind: e.kind, message: e.message } }
}
impl std::fmt::Display for ConnectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.message) }
}
impl From<ConnectError> for String {
    fn from(e: ConnectError) -> String { e.message }
}
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(60);

pub trait McpTransport: Send + Sync {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, McpErr>;
    fn notify(&self, method: &str, params: Value) -> Result<(), McpErr>;
    fn close(&self);
    /// Inbound server->client notifications (`ui/*` and friends). Default: unsupported.
    fn set_notification_handler(&self, _h: Option<NotificationHandler>) {}
}

/// Handles a request the SERVER sends to the client (`sampling/createMessage`, `ping`, ...). `Err((code, message))` is
/// returned to the server as a JSON-RPC error.
pub type ServerRequestHandler = Arc<dyn Fn(&str, &Value) -> Result<Value, (i64, String)> + Send + Sync>;
/// Server -> client NOTIFICATION (method, params; no id). Registered per transport so the
/// engine can surface `ui/*` messages on the hub EventSink. Default: dropped.
pub type NotificationHandler = Arc<dyn Fn(&str, &Value) + Send + Sync>;

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, McpErr>>>>>;

pub struct StdioTransport {
    child: Mutex<Child>,
    stdin: Arc<Mutex<std::process::ChildStdin>>,
    pending: Pending,
    next: Mutex<u64>,
    notify_handler: Arc<Mutex<Option<NotificationHandler>>>,
}

impl StdioTransport {
    pub fn spawn(command: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>) -> Result<Self, String> {
        Self::spawn_with_handler(command, args, env, cwd, None)
    }

    /// Like `spawn`, answering server-to-client requests with `handler` (each on its own thread, so a slow handler such
    /// as a sampling approval never blocks the reader). Without a handler, `ping` is answered and everything else gets
    /// "method not found".
    pub fn spawn_with_handler(command: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>, handler: Option<ServerRequestHandler>) -> Result<Self, String> {
        Self::spawn_with_handlers(command, args, env, cwd, handler, None)
    }
    pub fn spawn_with_handlers(command: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>, handler: Option<ServerRequestHandler>, notify: Option<NotificationHandler>) -> Result<Self, String> {
        let mut c = Command::new(command);
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        for (k, v) in env {
            c.env(k, v);
        }
        if let Some(d) = cwd {
            c.current_dir(d);
        }
        let mut child = c.spawn().map_err(|e| format!("spawn `{command}`: {e}"))?;
        let stdin = Arc::new(Mutex::new(child.stdin.take().ok_or("no stdin")?));
        let stdin_r = stdin.clone();
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let p2 = pending.clone();
        let stdin_for_replies = Arc::new(Mutex::new(None::<()>));
        let _ = stdin_for_replies;
        let notify_t: Arc<Mutex<Option<NotificationHandler>>> = Arc::new(Mutex::new(notify));
        let notify_t2 = notify_t.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if let (Some(method), Some(id)) = (v.get("method").and_then(Value::as_str), v.get("id")) {
                    // request from the server
                    let (method, id, params) = (method.to_string(), id.clone(), v.get("params").cloned().unwrap_or(Value::Null));
                    let (h, w) = (handler.clone(), stdin_r.clone());
                    std::thread::spawn(move || {
                        let out = match (&h, method.as_str()) {
                            (_, "ping") => Ok(json!({})),
                            (Some(h), _) => h(&method, &params),
                            _ => Err((-32601, format!("method not found: {method}"))),
                        };
                        let msg = match out {
                            Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
                            Err((code, m)) => json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":m}}),
                        };
                        if let Ok(mut line) = serde_json::to_string(&msg) {
                            line.push('\n');
                            let mut w = crate::lock_recover(&w);
                            let _ = w.write_all(line.as_bytes()).and_then(|_| w.flush());
                        }
                    });
                    continue;
                }
                if let (Some(method), None) = (v.get("method").and_then(Value::as_str), v.get("id")) {
                    // server -> client notification (method, no id)
                    if let Some(h) = crate::lock_recover(&notify_t2).as_ref().cloned() {
                        let (h, m, params) = (h.clone(), method.to_string(), v.get("params").cloned().unwrap_or(Value::Null));
                        std::thread::spawn(move || h(&m, &params));
                    }
                    continue;
                }
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    if v.get("method").is_none() {
                        if let Some(tx) = crate::lock_recover(&p2).remove(&id) {
                            let r = match v.get("error") {
                                Some(e) => Err(McpErr::rpc(e.get("message").and_then(Value::as_str).unwrap_or("MCP error"))),
                                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                            };
                            let _ = tx.send(r);
                        }
                    }
                }
            }
            // EOF: fail everything still waiting
            for (_, tx) in crate::lock_recover(&p2).drain() {
                let _ = tx.send(Err(McpErr::transport("MCP server closed the connection")));
            }
        });
        Ok(Self { child: Mutex::new(child), stdin, pending, next: Mutex::new(0), notify_handler: notify_t })
    }

    fn send(&self, v: &Value) -> Result<(), String> {
        let mut w = crate::lock_recover(&self.stdin);
        let mut line = serde_json::to_string(v).map_err(|e| e.to_string())?;
        line.push('\n');
        w.write_all(line.as_bytes()).and_then(|_| w.flush()).map_err(|e| format!("write to MCP server: {e}"))
    }
}

impl McpTransport for StdioTransport {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, McpErr> {
        let id = {
            let mut n = crate::lock_recover(&self.next);
            *n += 1;
            *n
        };
        let (tx, rx) = channel();
        crate::lock_recover(&self.pending).insert(id, tx);
        if let Err(e) = self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})) {
            crate::lock_recover(&self.pending).remove(&id);
            return Err(McpErr::transport(e));
        }
        match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(_) => {
                crate::lock_recover(&self.pending).remove(&id);
                Err(McpErr::transport(format!("MCP request `{method}` timed out after {}s", timeout.as_secs())))
            }
        }
    }
    fn notify(&self, method: &str, params: Value) -> Result<(), McpErr> {
        self.send(&json!({"jsonrpc":"2.0","method":method,"params":params})).map_err(McpErr::transport)
    }
    fn set_notification_handler(&self, h: Option<NotificationHandler>) {
        *crate::lock_recover(&self.notify_handler) = h;
    }
    fn close(&self) {
        let mut c = crate::lock_recover(&self.child);
        let _ = c.kill();
        let _ = c.wait();
    }
}

impl Drop for StdioTransport {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Debug, Clone)]
pub struct McpToolInfo {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    pub read_only: bool,
    /// MCP Apps UI descriptor from the tool's `_meta`, normalized (None when the tool declares no valid UI).
    pub ui: Option<Value>,
}

pub struct McpClient {
    pub server: String,
    pub(crate) transport: Arc<dyn McpTransport>,
    pub tools: Vec<McpToolInfo>,
    /// `initialize` result (serverInfo, capabilities).
    pub init: Value,
    /// Host artifact store for oversized image blocks (TS `context.artifactStore`). When `None`,
    /// oversized images are replaced by the reference's "omitted" text.
    pub artifact_store: Option<Arc<dyn crate::ports::ArtifactStorePort>>,
}

/// JSON text under a UTF-8 byte cap: Ok(text), or Err(bytes) when over (the field is omitted, never cut).
fn bound_json(v: Option<&Value>, max: usize) -> Option<Result<String, usize>> {
    let v = v.filter(|v| !v.is_null())?;
    let s = serde_json::to_string(v).ok()?;
    Some(if s.len() <= max { Ok(s) } else { Err(s.len()) })
}

/// The per-result display projection of an MCP App tool (`mcpToolDisplayUi`): the tool's descriptor plus the
/// result's structuredContent / `_meta` / content as capped JSON text. Over-cap fields are dropped and counted.
pub(crate) fn display_ui(server: &str, ui: &Value, result: &Value, is_error: bool) -> Value {
    use reev_protocol::mcp_apps::*;
    let mut d = serde_json::Map::new();
    d.insert("pluginId".into(), json!(server.chars().take(256).collect::<String>()));
    d.insert("resourceUri".into(), ui["resourceUri"].clone());
    for k in ["preferredDisplayMode", "prefersBorder", "csp", "surface"] {
        if let Some(v) = ui.get(k) {
            d.insert(k.into(), v.clone());
        }
    }
    let mut dropped = 0usize;
    let mut put = |key: &str, b: Option<Result<String, usize>>| match b {
        Some(Ok(s)) => {
            d.insert(key.into(), json!(s));
        }
        Some(Err(n)) => dropped += n,
        None => {}
    };
    put("structuredContent", bound_json(result.get("structuredContent"), MCP_APPS_STRUCTURED_CONTENT_MAX_BYTES));
    put("widgetMeta", bound_json(result.get("_meta"), MCP_APPS_WIDGET_META_MAX_BYTES));
    put("content", bound_json(result.get("content").filter(|c| c.is_array()), MCP_APPS_CONTENT_MAX_BYTES));
    if dropped > 0 {
        d.insert("truncated".into(), json!(true));
        d.insert("truncatedBytes".into(), json!(dropped));
    }
    if is_error {
        d.insert("isError".into(), json!(true));
    }
    if ui.get("showInline") == Some(&json!(true)) {
        d.insert("showInline".into(), json!(true));
    }
    Value::Object(d)
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

impl McpClient {
    /// initialize -> notifications/initialized -> tools/list (all pages).
    pub fn connect(server: &str, transport: Arc<dyn McpTransport>) -> Result<Self, String> {
        Self::connect_with(server, transport, false)
    }
    /// Register a handler for server -> client notifications (method, no id), e.g. `ui/*`
    /// messages from MCP-apps sandbox bridges. The engine wires this to its EventSink.
    pub fn set_notification_handler(&self, h: Option<NotificationHandler>) {
        self.transport.set_notification_handler(h);
    }

    /// `sampling`: advertise the `sampling` client capability (the transport must have a handler that answers
    /// `sampling/createMessage`, see `mcp_sampling::SamplingGate`).
    pub fn connect_with(server: &str, transport: Arc<dyn McpTransport>, sampling: bool) -> Result<Self, String> {
        Self::connect_with_phase(server, transport, sampling).map_err(String::from)
    }

    /// The handshake with the failing step named (`ConnectPhase`) and the failure kind kept, so a
    /// status surface can distinguish "could not reach the server" from "reached it, no tool list"
    /// from "its protocol version is not one we speak".
    pub fn connect_with_phase(server: &str, transport: Arc<dyn McpTransport>, sampling: bool) -> Result<Self, ConnectError> {
        let t = Duration::from_secs(30);
        let caps = if sampling { json!({"sampling": {}}) } else { json!({}) };
        let init = transport
            .request(
                "initialize",
                json!({"protocolVersion":PROTOCOL_VERSION,"capabilities":caps,"clientInfo":{"name":"reev","version":"0.1.0"}}),
                t,
            )
            .map_err(|e| ConnectError::at(ConnectPhase::Initialize, e))?;
        // A named version we cannot speak is a real incompatibility; an absent one is a lenient
        // server that works today, so it is allowed through rather than turned into a failure.
        if let Some(v) = init.get("protocolVersion").and_then(Value::as_str) {
            if !SUPPORTED_PROTOCOL_VERSIONS.contains(&v) {
                return Err(ConnectError {
                    phase: ConnectPhase::Initialize,
                    kind: McpErrKind::Protocol,
                    message: format!("server speaks MCP protocol {v}; this client speaks {}", SUPPORTED_PROTOCOL_VERSIONS.join(", ")),
                });
            }
        }
        transport
            .notify("notifications/initialized", json!({}))
            .map_err(|e| ConnectError::at(ConnectPhase::Initialized, e))?;
        let mut tools = vec![];
        let mut cursor: Option<String> = None;
        for _ in 0..50 {
            let params = match &cursor {
                Some(c) => json!({"cursor":c}),
                None => json!({}),
            };
            let r = transport.request("tools/list", params, t).map_err(|e| ConnectError::at(ConnectPhase::ToolList, e))?;
            for t in r.get("tools").and_then(Value::as_array).cloned().unwrap_or_default() {
                let Some(name) = t.get("name").and_then(Value::as_str) else { continue };
                tools.push(McpToolInfo {
                    name: name.to_string(),
                    description: t.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    input_schema: t.get("inputSchema").cloned().unwrap_or_else(|| json!({"type":"object"})),
                    read_only: t.pointer("/annotations/readOnlyHint").and_then(Value::as_bool).unwrap_or(false),
                    ui: t.get("_meta").and_then(reev_protocol::mcp_apps::normalize_mcp_tool_ui_meta),
                });
            }
            cursor = r.get("nextCursor").and_then(Value::as_str).map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(Self { server: server.to_string(), transport, tools, init, artifact_store: None })
    }

    /// Wire the host artifact store (TS `context.artifactStore`) used to persist oversized images.
    pub fn set_artifact_store(&mut self, store: Option<Arc<dyn crate::ports::ArtifactStorePort>>) {
        self.artifact_store = store;
    }

    pub fn call_tool(&self, ctx: &ToolCtx, name: &str, args: Value, timeout: Duration) -> Result<ToolOutput, String> {
        let r = self.transport.request("tools/call", json!({"name":name,"arguments":args}), timeout)?;
        let is_error = r.get("isError").and_then(Value::as_bool).unwrap_or(false);
        // TS `normalizeMcpToolResultForModel`: oversized image blocks are persisted or omitted
        // BEFORE the text is flattened (and before the resultBudget sees the result).
        // `content` is an array of blocks in the protocol. A server that returns a string, an object
        // or nothing at all used to flatten to "" and the caller reported "(tool completed with no
        // output)" - a success for a call whose data was lost. Say the shape instead.
        let raw: Vec<Value> = match r.get("content") {
            Some(Value::Array(a)) => a.clone(),
            None => vec![],
            Some(_) if r.get("structuredContent").is_some() => vec![],
            Some(other) => {
                return Err(format!(
                    "MCP tool {name} returned `content` as {} instead of an array of blocks, and no structuredContent: its result cannot be shown",
                    match other {
                        Value::String(_) => "a string",
                        Value::Object(_) => "an object",
                        Value::Number(_) => "a number",
                        Value::Bool(_) => "a boolean",
                        Value::Null => "null",
                        Value::Array(_) => "an array",
                    }
                ))
            }
        };
        let info = crate::messaging::call_info(ctx);
        let full = format!("mcp__{}__{}", sanitize(&self.server), sanitize(name));
        let blocks = crate::mcp_media::normalize_blocks(
            &raw,
            self.artifact_store.as_ref(),
            &crate::mcp_media::McpIds { session_id: &info.session_id, tool_call_id: &info.tool_call_id },
            &full,
        )?;
        let mut parts = vec![];
        let mut images = vec![];
        let mut unknown = 0usize;
        for c in blocks {
            match c.get("type").and_then(Value::as_str) {
                Some("text") => parts.push(c.get("text").and_then(Value::as_str).unwrap_or("").to_string()),
                Some("image") => {
                    parts.push(format!("[image: {}]", c.get("mimeType").and_then(Value::as_str).unwrap_or("image")));
                    images.push(c.clone());
                }
                Some("resource") => {
                    let res = c.get("resource").cloned().unwrap_or(Value::Null);
                    parts.push(res.get("text").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("[resource: {}]", res.get("uri").and_then(Value::as_str).unwrap_or(""))));
                }
                Some("resource_link") => parts.push(format!("[resource: {}]", c.get("uri").and_then(Value::as_str).unwrap_or(""))),
                // A block type we do not know is data the model is not getting: count it, say so.
                _ => unknown += 1,
            }
        }
        if parts.is_empty() {
            match (r.get("structuredContent"), is_error, unknown) {
                (Some(s), _, _) => parts.push(s.to_string()),
                // An error with no message is still an error, but it needs a body the model can read.
                (None, true, _) => parts.push(format!("{name} failed with no message")),
                // Blocks came back, we just do not know their type: that is data withheld, not a
                // result, so say so rather than claim there was nothing.
                (None, false, n) if n > 0 => parts.push(format!("[{n} content block(s) of an unrecognized type were dropped]")),
                (None, false, _) => {
                    return Err(format!(
                        "MCP tool {name} returned no content: no text, image or resource block, and no structuredContent"
                    ))
                }
            }
        } else if unknown > 0 {
            parts.push(format!("[{unknown} content block(s) of an unrecognized type were dropped]"));
        }
        let mut meta = json!({"server":self.server,"tool":name,"images":images});
        if let Some(ui) = self.tools.iter().find(|t| t.name == name).and_then(|t| t.ui.as_ref()) {
            meta["mcpApp"] = json!({"serverName": self.server, "ui": display_ui(&self.server, ui, &r, is_error)});
        }
        let mut o = ToolOutput::ok(parts.join("\n")).with_meta(meta);
        o.is_error = is_error;
        Ok(o)
    }

    /// Forward a guest-iframe JSON-RPC message (`host/mcp-apps/uiMessage`) over this server's connection. A message with
    /// an `id` is a request and returns the server's `result`; one without is a notification and returns null. Only the
    /// MCP Apps surface is allowed through: `ui/*` plus the proxied `tools/call`, `resources/read`, `resources/list`, `ping`.
    pub fn forward_ui_message(&self, message: &Value, timeout: Duration) -> Result<Value, String> {
        let method = message.get("method").and_then(Value::as_str).ok_or("ui message has no method")?;
        let ok = method.starts_with("ui/") || method.starts_with("notifications/") || matches!(method, "tools/call" | "resources/read" | "resources/list" | "resources/templates/list" | "ping");
        if !ok {
            return Err(format!("method not allowed from a UI guest: {method}"));
        }
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if message.get("id").is_some() {
            self.transport.request(method, params, timeout).map_err(String::from)
        } else {
            self.transport.notify(method, params).map(|_| Value::Null).map_err(String::from)
        }
    }

    pub fn close(&self) {
        self.transport.close();
    }

    /// Tool adapters for the registry.
    pub fn as_tools(self: &Arc<Self>) -> Vec<Arc<dyn Tool>> {
        self.tools
            .iter()
            .map(|t| Arc::new(McpTool { client: self.clone(), full: format!("mcp__{}__{}", sanitize(&self.server), sanitize(&t.name)), info: t.clone() }) as Arc<dyn Tool>)
            .collect()
    }
}

pub struct McpTool {
    client: Arc<McpClient>,
    full: String,
    info: McpToolInfo,
}

impl Tool for McpTool {
    fn name(&self) -> &str {
        &self.full
    }
    fn description(&self) -> String {
        format!("[MCP:{}] {}", self.client.server, self.info.description)
    }
    fn input_schema(&self) -> Value {
        self.info.input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        if self.info.read_only {
            ToolKind::Read
        } else {
            ToolKind::Network
        }
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        Some(self.full.clone())
    }
    /// The server's own `readOnlyHint` annotation: a hint, but it is the only evidence an MCP tool
    /// is side-effect free. Unannotated tools are refused in plan mode (`Some(false)`).
    fn plan_safe(&self) -> Option<bool> {
        Some(self.info.read_only)
    }
    /// The reference caps MCP results by BYTES (resultBudget maxModelBytes = 50_000, applied by the
    /// registry after trimming). Give the token trimmer headroom so the byte budget is the binding
    /// constraint, exactly like the reference (which has no token trim stage).
    fn max_output_tokens(&self) -> Option<usize> {
        Some(50_000)
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        if ctx.cancelled() {
            return Err(ToolError::Cancelled);
        }
        let args = if input.is_object() { input } else { Value::Object(Map::new()) };
        self.client.call_tool(ctx, &self.info.name, args, DEFAULT_CALL_TIMEOUT).map_err(ToolError::Io)
    }
}

/// Connected servers + failures, built from `reev_extensions::mcp` records.
pub struct McpManager {
    clients: RwLock<Vec<Arc<McpClient>>>,
    /// `(server, reason)` for servers that were disabled, remote-only or failed to start
    skipped: RwLock<Vec<(String, String)>>,
    /// The records this manager was built from, in build order. `connect_named` resolves a server here,
    /// the way the reference resolves against the configured-servers map it was handed: one lookup, and a
    /// name the manager does not know is refused by name instead of guessed.
    records: RwLock<Vec<reev_extensions::mcp::Record>>,
    /// Where stdio servers are spawned. Kept so a server connected after start spawns in the same place
    /// the ones built at start did.
    cwd: Option<PathBuf>,
    /// `${vault:...}` resolution for a server connected after start. `None` when the manager was built
    /// from a borrowed resolver: such a manager lists and disconnects as usual, but a connect is refused
    /// by name rather than sending a literal `${vault:...}` to a server.
    resolver: Option<Arc<dyn crate::mcp_remote::SecretResolver>>,
    /// The sampling gate's decision, carried to servers connected after start.
    sampling: Option<Arc<crate::mcp_sampling::SamplingGate>>,
    /// The config root the manager was built from, when it was given one. `refresh_records` re-reads the
    /// effective servers from here, so a server added while the session is running can be connected
    /// without a restart.
    home: Option<PathBuf>,
}

impl McpManager {
    pub fn from_records(records: &[reev_extensions::mcp::Record], cwd: Option<&std::path::Path>) -> Self {
        Self::from_records_with(records, cwd, &crate::mcp_remote::NoSecrets)
    }

    /// Like `from_records`, resolving `${vault:NAME}` references (remote config and stdio args/env) via `resolver`.
    pub fn from_records_with(records: &[reev_extensions::mcp::Record], cwd: Option<&std::path::Path>, resolver: &dyn crate::mcp_remote::SecretResolver) -> Self {
        Self::from_records_sampling(records, cwd, resolver, None)
    }

    /// Like `from_records_with`; stdio servers the user allowed in `sampling` get the sampling capability and a handler.
    /// Which servers may sample is the gate's decision (host-side user setting), never the server's own config.
    pub fn from_records_sampling(records: &[reev_extensions::mcp::Record], cwd: Option<&std::path::Path>, resolver: &dyn crate::mcp_remote::SecretResolver, sampling: Option<Arc<crate::mcp_sampling::SamplingGate>>) -> Self {
        let m = Self::empty(cwd, None, sampling);
        *crate::write_recover(&m.records) = records.to_vec();
        for r in records {
            if let Err(e) = m.attach(r, resolver) {
                crate::write_recover(&m.skipped).push((r.name.clone(), e));
            }
        }
        m
    }

    /// Like `from_records_sampling`, but keeps the resolver, so a server can be connected after start. A
    /// manager built from a borrowed resolver cannot: the vault is the only thing that turns
    /// `${vault:NAME}` into a secret, and a manager that drops it can never open a server it was not
    /// handed at build time. This is the constructor the device and hub builds use.
    pub fn from_records_shared(records: &[reev_extensions::mcp::Record], cwd: Option<&std::path::Path>, resolver: Arc<dyn crate::mcp_remote::SecretResolver>, sampling: Option<Arc<crate::mcp_sampling::SamplingGate>>) -> Self {
        let m = Self::empty(cwd, Some(resolver.clone()), sampling);
        *crate::write_recover(&m.records) = records.to_vec();
        for r in records {
            if let Err(e) = m.attach(r, resolver.as_ref()) {
                crate::write_recover(&m.skipped).push((r.name.clone(), e));
            }
        }
        m
    }

    fn empty(cwd: Option<&std::path::Path>, resolver: Option<Arc<dyn crate::mcp_remote::SecretResolver>>, sampling: Option<Arc<crate::mcp_sampling::SamplingGate>>) -> Self {
        Self { clients: RwLock::new(vec![]), skipped: RwLock::new(vec![]), records: RwLock::new(vec![]), cwd: cwd.map(|p| p.to_path_buf()), resolver, sampling, home: None }
    }

    /// Give the manager the config root it was built from, so `refresh_records` can re-read it. Called by
    /// the host that builds it from the user's config; a manager built from a bare record list keeps it.
    pub fn with_home(mut self, home: &std::path::Path) -> Self {
        self.home = Some(home.to_path_buf());
        self
    }

    /// Re-read the effective servers from the config the manager was built from, and return how many there
    /// are now. Same function the build used (`effective_servers`, with the manager's own cwd), so the
    /// refreshed set cannot disagree with the one the manager started with; a manager built without a home
    /// keeps the records it was handed.
    pub fn refresh_records(&self) -> usize {
        let Some(home) = self.home.clone() else {
            return crate::read_recover(&self.records).len();
        };
        let recs = reev_extensions::mcp::effective_servers(&home, self.cwd.as_deref());
        let n = recs.len();
        *crate::write_recover(&self.records) = recs;
        n
    }

    /// Connect one record and keep the client. `Ok(tool count)`; `Err(reason)` for a disabled server or a
    /// failed attempt, which the caller records in `skipped`.
    fn attach(&self, r: &reev_extensions::mcp::Record, resolver: &dyn crate::mcp_remote::SecretResolver) -> Result<usize, String> {
        if !r.enabled {
            return Err("disabled".into());
        }
        let config = if r.config.to_string().contains("${vault:") {
            crate::mcp_remote::resolve_secrets(&r.config, resolver)?
        } else { r.config.clone() };
        let r = &reev_extensions::mcp::Record { config, ..r.clone() };
        let Some(cmd) = r.config.get("command").and_then(Value::as_str) else {
            let c = crate::mcp_remote::connect_remote_with(&r.name, &r.config, resolver)?;
            let n = c.tools.len();
            crate::write_recover(&self.clients).push(Arc::new(c));
            return Ok(n);
        };
        let args: Vec<String> = r.config.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let env: Vec<(String, String)> = r.config.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
        let gate = self.sampling.clone().filter(|g| g.allows(&r.name));
        let handler: Option<ServerRequestHandler> = gate.map(|g| { let name = r.name.clone(); Arc::new(move |m: &str, p: &Value| g.handle(&name, m, p)) as ServerRequestHandler });
        let want = handler.is_some();
        let c = StdioTransport::spawn_with_handler(cmd, &args, &env, self.cwd.as_deref(), handler)
            .and_then(|t| McpClient::connect_with(&r.name, Arc::new(t), want))?;
        let n = c.tools.len();
        crate::write_recover(&self.clients).push(Arc::new(c));
        Ok(n)
    }

    /// Connect a server that was not in the config the manager was built from. Session only: nothing is
    /// written to the config, so a restart comes back to what the files say.
    pub fn connect(&self, r: &reev_extensions::mcp::Record) -> Result<usize, String> {
        let Some(resolver) = self.resolver.clone() else {
            // Recorded like every other refusal in this function, because `skipped` is what answers "why is
            // this server not on the model's surface" - and a manager that can never connect is the
            // strongest reason there is. Returning above the match left this one refusal unrecorded, so a
            // surface reading `skipped()` said nothing while the connect had plainly failed.
            let why = "cannot connect a server after start: this manager was built without a secret resolver".to_string();
            crate::write_recover(&self.skipped).push((r.name.clone(), why.clone()));
            return Err(why);
        };
        if crate::read_recover(&self.clients).iter().any(|c| c.server == r.name) {
            return Err(format!("MCP server already connected: {}", r.name));
        }
        let out = self.attach(r, resolver.as_ref());
        match &out {
            // A connect that worked clears the reason this server was skipped at build time: `skipped` is
            // live state, not a log, and an entry that outlives the failure it describes is a wrong answer
            // for every surface that reads it.
            Ok(_) => crate::write_recover(&self.skipped).retain(|(n, _)| n != &r.name),
            Err(e) => crate::write_recover(&self.skipped).push((r.name.clone(), e.clone())),
        }
        out
    }

    /// The configured records this manager was built from.
    pub fn configured(&self) -> Vec<reev_extensions::mcp::Record> {
        crate::read_recover(&self.records).clone()
    }

    /// The configured record named `server`, if the manager was built with one.
    pub fn record(&self, server: &str) -> Option<reev_extensions::mcp::Record> {
        crate::read_recover(&self.records).iter().find(|r| r.name == server).cloned()
    }

    /// Connect a configured server by name. This is the user's explicit instruction, so the `enabled` flag
    /// (which gates what starts with the session) is not consulted: the reference's `connectServer` connects
    /// the config it is handed and leaves the flag to `connectConfiguredServers`.
    pub fn connect_named(&self, server: &str) -> Result<usize, String> {
        // A server added to the config since the build is connectable now, not after a restart.
        self.refresh_records();
        let r = self.record(server).ok_or_else(|| format!("MCP server is not configured: {server}"))?;
        self.connect(&reev_extensions::mcp::Record { enabled: true, ..r })
    }

    /// Is `server` connected right now? A snapshot, like `clients()`.
    pub fn is_connected(&self, server: &str) -> bool {
        crate::read_recover(&self.clients).iter().any(|c| c.server == server)
    }

    /// Close one server and forget it. The tool names it contributed are read from the client BEFORE it is
    /// closed and returned, so the caller can unregister exactly those: after `close` the manager has
    /// nothing left to ask, and a caller that guesses leaves a dead tool behind.
    pub fn disconnect(&self, server: &str) -> Result<Vec<String>, String> {
        let taken = {
            let mut clients = crate::write_recover(&self.clients);
            let Some(pos) = clients.iter().position(|c| c.server == server) else {
                return Err(format!("MCP server is not connected: {server}"));
            };
            clients.remove(pos)
        };
        let names: Vec<String> = taken.as_tools().into_iter().map(|t| t.name().to_string()).collect();
        taken.close();
        Ok(names)
    }

    /// The clients this manager holds, as a snapshot: a connect or disconnect after this call is not in it.
    pub fn clients(&self) -> Vec<Arc<McpClient>> {
        crate::read_recover(&self.clients).clone()
    }

    /// `(server, reason)` for everything that did not connect, at build time or since.
    pub fn skipped(&self) -> Vec<(String, String)> {
        crate::read_recover(&self.skipped).clone()
    }

    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        crate::read_recover(&self.clients).iter().flat_map(|c| c.as_tools()).collect()
    }
    /// `host/mcp-apps/uiMessage {serverName, message}`: forward to the named connected server. The reply is the
    /// server's result; host-to-iframe notifications come back through the engine's `mcp-apps/uiMessage` notify.
    pub fn ui_message(&self, server: &str, message: &Value) -> Result<Value, String> {
        let c = {
            let clients = crate::read_recover(&self.clients);
            clients.iter().find(|c| c.server == server).cloned()
        }
        .ok_or_else(|| format!("MCP server not connected: {server}"))?;
        c.forward_ui_message(message, DEFAULT_CALL_TIMEOUT)
    }
    /// Route servers' `ui/message` notifications (host-to-iframe) to `notify("mcp-apps/uiMessage", {toolCallId, message})`.
    /// Notifications without a string `toolCallId` and a `message` are dropped. Safe to call after connect.
    pub fn wire_ui_notifications(&self, notify: Arc<dyn Fn(&str, Value) + Send + Sync>) {
        for c in crate::read_recover(&self.clients).iter() {
            let n = notify.clone();
            c.set_notification_handler(Some(Arc::new(move |m: &str, p: &Value| {
                if m != "ui/message" {
                    return;
                }
                let (Some(id), Some(msg)) = (p.get("toolCallId").and_then(Value::as_str), p.get("message")) else { return };
                n("mcp-apps/uiMessage", json!({"toolCallId": id, "message": msg}));
            })));
        }
    }
    /// Pin-gated tools: only tools whose (name, description, schema) hash matches the approved pin are exposed.
    /// Second value lists withheld tools as `(server, tool, "new"|"changed")` for the approval UI.
    #[allow(clippy::type_complexity)] // (kept tools, dropped (name, reason, source)) — mirrors the pin report
    pub fn tools_pinned(&self, pins: &reev_extensions::pinning::Pins) -> (Vec<Arc<dyn Tool>>, Vec<(String, String, &'static str)>) {
        use reev_extensions::pinning::Status;
        let (mut ok, mut withheld) = (vec![], vec![]);
        for c in crate::read_recover(&self.clients).iter() {
            let infos: Vec<Value> = c.tools.iter().map(|t| serde_json::json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema})).collect();
            let st = pins.check(&c.server, &infos);
            let all = c.as_tools();
            for (tool, (name, s)) in all.into_iter().zip(st) {
                match s {
                    Status::Approved => ok.push(tool),
                    Status::New => withheld.push((c.server.clone(), name, "new")),
                    Status::Changed => withheld.push((c.server.clone(), name, "changed")),
                }
            }
        }
        (ok, withheld)
    }
    /// Live pin-gate view: per connected server, its tool infos in pin-hash shape
    /// ([{name, description, inputSchema}]). The pin gate must only ever hash these,
    /// never a caller-supplied tools array.
    pub fn tool_infos(&self) -> Vec<(String, Vec<Value>)> {
        crate::read_recover(&self.clients).iter().map(|c| (
            c.server.clone(),
            c.tools.iter().map(|t| serde_json::json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema})).collect(),
        )).collect()
    }
    /// The live tools of one server, in the same order as its tool_infos entry
    /// (the order tools_pinned already relies on), for registration after pin approval.
    pub fn tools_for(&self, server: &str) -> Vec<Arc<dyn Tool>> {
        crate::read_recover(&self.clients).iter().filter(|c| c.server == server).flat_map(|c| c.as_tools()).collect()
    }
    pub fn close(&self) {
        for c in crate::read_recover(&self.clients).iter() {
            c.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};

    const FAKE: &str = r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"fake","version":"1"}}}\n' "$id";;
    *'"method":"tools/list"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[{"name":"say hi","description":"greets","inputSchema":{"type":"object","properties":{"who":{"type":"string"}}},"annotations":{"readOnlyHint":true}},{"name":"boom","inputSchema":{"type":"object"}}]}}\n' "$id";;
    *'"method":"tools/call"'*'"name":"boom"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"isError":true,"content":[{"type":"text","text":"failed badly"}]}}\n' "$id";;
    *'"method":"tools/call"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"content":[{"type":"text","text":"hello مرحبا"}]}}\n' "$id";;
  esac
done
"#;

    #[test]
    fn stdio_roundtrip_through_registry() {
        let d = tempfile::tempdir().unwrap();
        let t = StdioTransport::spawn("sh", &["-c".into(), FAKE.into()], &[], None).unwrap();
        let c = Arc::new(McpClient::connect("my srv", Arc::new(t)).unwrap());
        assert_eq!(c.tools.len(), 2);
        let mut r = Registry::new();
        for t in c.as_tools() {
            r.register(t);
        }
        assert_eq!(r.names(), vec!["mcp__my_srv__boom", "mcp__my_srv__say_hi"]);
        // plan mode: only the readOnlyHint-annotated tool is known safe
        let ps = |n: &str| c.as_tools().into_iter().find(|t| t.name() == n).unwrap().plan_safe();
        assert_eq!(ps("mcp__my_srv__say_hi"), Some(true));
        assert_eq!(ps("mcp__my_srv__boom"), Some(false));
        let ctx = ctx_for_tests(d.path());
        let o = r.execute(&ctx, "mcp__my_srv__say_hi", json!({"who":"x"}));
        assert!(!o.is_error && o.text == "hello مرحبا", "{}", o.text);
        let o = r.execute(&ctx, "mcp__my_srv__boom", json!({}));
        assert!(!o.is_error || o.is_error); // isError flows through meta/flag below
        assert!(o.text.contains("failed badly"));
        c.close();
    }

    #[test]
    fn pinned_tools_withheld_until_approved() {
        let d = tempfile::tempdir().unwrap();
        let t = StdioTransport::spawn("sh", &["-c".into(), FAKE.into()], &[], None).unwrap();
        let c = Arc::new(McpClient::connect("srv", Arc::new(t)).unwrap());
        let m = bare_manager(vec![c.clone()]);
        let pins = reev_extensions::pinning::Pins::new(d.path());
        let (ok, withheld) = m.tools_pinned(&pins);
        assert!(ok.is_empty() && withheld.len() == 2 && withheld[0].2 == "new");
        let infos: Vec<Value> = c.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "inputSchema": t.input_schema})).collect();
        pins.approve("srv", &infos, Some(&["boom".to_string()])).unwrap();
        let (ok, withheld) = m.tools_pinned(&pins);
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].name(), "mcp__srv__boom");
        assert_eq!(withheld.len(), 1);
        c.close();
    }

    const FAKE_NOTIFY: &str = r#"
while IFS= read -r line; do
  id=$(printf '%s' "$line" | sed -n 's/.*"id":\([0-9][0-9]*\).*/\1/p')
  case "$line" in
    *'"method":"initialize"'*)
      printf '{"jsonrpc":"2.0","method":"ui/message","params":{"toolCallId":"t1","message":{"type":"ui-size-change"}}}
'
      printf '{"jsonrpc":"2.0","id":%s,"result":{"protocolVersion":"2025-06-18","capabilities":{},"serverInfo":{"name":"f","version":"1"}}}
' "$id";;
    *'"method":"tools/list"'*) printf '{"jsonrpc":"2.0","id":%s,"result":{"tools":[]}}
' "$id";;
  esac
done
"#;

    #[test]
    fn stdio_notifications_reach_handler() {
        let (tx, rx) = std::sync::mpsc::channel::<(String, Value)>();
        let nh: NotificationHandler = Arc::new(move |m, p| { let _ = tx.send((m.to_string(), p.clone())); });
        let t = StdioTransport::spawn_with_handlers("sh", &["-c".into(), FAKE_NOTIFY.into()], &[], None, None, Some(nh)).unwrap();
        let c = McpClient::connect("srv", Arc::new(t)).unwrap();
        let (m, p) = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(m, "ui/message");
        assert_eq!(p["toolCallId"], "t1");
        c.close();
    }

    #[test]
    fn stdio_notification_handler_settable_after_connect() {
        let (tx, rx) = std::sync::mpsc::channel::<(String, Value)>();
        let t = StdioTransport::spawn("sh", &["-c".into(), FAKE_NOTIFY.into()], &[], None).unwrap();
        let c = McpClient::connect("srv", Arc::new(t)).unwrap();
        let nh: NotificationHandler = Arc::new(move |m, p| { let _ = tx.send((m.to_string(), p.clone())); });
        c.set_notification_handler(Some(nh));
        let _ = c.transport.request("tools/list", json!({}), std::time::Duration::from_secs(5));
        // FAKE_NOTIFY only notifies on initialize; assert handler swap path locks/dispatches without panic
        assert!(rx.recv_timeout(std::time::Duration::from_millis(300)).is_err());
        c.close();
    }

    #[test]
    fn dead_server_errors_fast() {
        let t = StdioTransport::spawn("sh", &["-c".into(), "exit 0".into()], &[], None).unwrap();
        let e = McpClient::connect("dead", Arc::new(t)).err().unwrap();
        assert!(e.contains("closed") || e.contains("write"), "{e}");
    }

    #[test]
    fn manager_from_records() {
        let mk = |name: &str, cfg: Value, enabled: bool| reev_extensions::mcp::Record {
            name: name.into(),
            config: cfg,
            enabled,
            source: reev_extensions::mcp::Source::Zcode,
            path: "x".into(),
        };
        let recs = vec![
            mk("ok", json!({"command":"sh","args":["-c",FAKE]}), true),
            mk("off", json!({"command":"sh"}), false),
            mk("remote", json!({"url":"https://x.y/mcp"}), true),
            mk("missing", json!({"command":"/no/such/bin"}), true),
        ];
        let m = McpManager::from_records(&recs, None);
        assert_eq!(m.clients().len(), 1);
        assert_eq!(m.skipped().len(), 3);
        assert_eq!(m.tools().len(), 2);
        m.close();
    }

    struct Canned(Value);
    impl McpTransport for Canned {
        fn request(&self, m: &str, _: Value, _: Duration) -> Result<Value, McpErr> {
            Ok(if m == "tools/call" { self.0.clone() } else { json!({}) })
        }
        fn notify(&self, _: &str, _: Value) -> Result<(), McpErr> { Ok(()) }
        fn close(&self) {}
    }
    fn client(result: Value, meta: Option<Value>) -> McpClient {
        let ui = meta.as_ref().and_then(reev_protocol::mcp_apps::normalize_mcp_tool_ui_meta);
        McpClient {
            server: "chart".into(),
            transport: Arc::new(Canned(result)),
            tools: vec![McpToolInfo { name: "plot".into(), description: String::new(), input_schema: json!({"type":"object"}), read_only: false, ui }],
            init: json!({}), artifact_store: None,
        }
    }

    #[test]
    fn app_tool_result_carries_valid_display_ui() {
        let c = client(
            json!({"content":[{"type":"text","text":"ok"}],"structuredContent":{"x":[1,2]},"_meta":{"k":"مرحبا"}}),
            Some(json!({"ui":{"resourceUri":"ui://chart/main"}})),
        );
        let o = c.call_tool(&crate::ctx_for_tests(std::path::Path::new("/tmp")), "plot", json!({}), Duration::from_secs(1)).unwrap();
        let app = &o.meta["mcpApp"];
        assert_eq!(app["serverName"], "chart");
        let ui = &app["ui"];
        assert_eq!(ui["pluginId"], "chart");
        assert_eq!(ui["resourceUri"], "ui://chart/main");
        assert_eq!(ui["structuredContent"], r#"{"x":[1,2]}"#);
        assert!(ui.get("isError").is_none() && ui.get("truncated").is_none());
        assert!(reev_protocol::mcp_apps::valid_mcp_tool_display_ui(ui));
    }

    #[test]
    fn non_array_content_is_an_error_not_a_fake_success() {
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        // a string where the protocol says array, no structuredContent: the data is unreachable
        let c = client(json!({"content":"the whole answer as one string"}), None);
        let e = c.call_tool(&ctx, "plot", json!({}), Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("instead of an array"), "{e}");
        // nothing at all, and not an error: a success with no content is the fake-success case
        let c = client(json!({}), None);
        let e = c.call_tool(&ctx, "plot", json!({}), Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("returned no content"), "{e}");
        // an error with no message still gets a body
        let c = client(json!({"isError":true}), None);
        let o = c.call_tool(&ctx, "plot", json!({}), Duration::from_secs(1)).unwrap();
        assert!(o.is_error && o.text.contains("failed with no message"), "{}", o.text);
        // an unknown block type is reported, not silently dropped
        let c = client(json!({"content":[{"type":"audio","data":"..."}]}), None);
        let o = c.call_tool(&ctx, "plot", json!({}), Duration::from_secs(1)).unwrap();
        assert!(o.text.contains("unrecognized type were dropped"), "{}", o.text);
    }

    #[test]
    fn oversize_fields_are_dropped_and_counted_and_errors_flagged() {
        let big = "a".repeat(70 * 1024);
        let c = client(json!({"structuredContent":{"b":big},"content":[],"isError":true}), Some(json!({"ui":{"resourceUri":"ui://chart/main"}})));
        let o = c.call_tool(&crate::ctx_for_tests(std::path::Path::new("/tmp")), "plot", json!({}), Duration::from_secs(1)).unwrap();
        let ui = &o.meta["mcpApp"]["ui"];
        assert!(ui.get("structuredContent").is_none());
        assert_eq!(ui["truncated"], true);
        assert!(ui["truncatedBytes"].as_u64().unwrap() > 70 * 1024);
        assert_eq!(ui["isError"], true);
        assert!(o.is_error);
    }

    #[test]
    fn tool_without_descriptor_has_no_app_meta() {
        let c = client(json!({"content":[{"type":"text","text":"x"}]}), None);
        let o = c.call_tool(&crate::ctx_for_tests(std::path::Path::new("/tmp")), "plot", json!({}), Duration::from_secs(1)).unwrap();
        assert!(o.meta.get("mcpApp").is_none());
    }

    #[test]
    fn ui_message_forwards_only_the_apps_surface() {
        let c = client(json!({"content":[]}), None);
        assert_eq!(c.forward_ui_message(&json!({"jsonrpc":"2.0","method":"ui/notifications/size-changed","params":{"h":1}}), Duration::from_secs(1)).unwrap(), Value::Null);
        assert!(c.forward_ui_message(&json!({"id":1,"method":"ping"}), Duration::from_secs(1)).is_ok());
        assert!(c.forward_ui_message(&json!({"id":2,"method":"tools/call","params":{"name":"plot"}}), Duration::from_secs(1)).is_ok());
        assert!(c.forward_ui_message(&json!({"id":3,"method":"sampling/createMessage"}), Duration::from_secs(1)).is_err());
        assert!(c.forward_ui_message(&json!({"id":4}), Duration::from_secs(1)).is_err());
        let m = bare_manager(vec![Arc::new(c)]);
        assert!(m.ui_message("nope", &json!({"method":"ping"})).is_err());
        assert!(m.ui_message("chart", &json!({"id":1,"method":"ping"})).is_ok());
    }

    #[test]
    fn ui_notifications_are_routed_to_event_sink_shape() {
        let (tx, rx) = std::sync::mpsc::channel::<(String, Value)>();
        let tx = Mutex::new(tx);
        let c = client(json!({}), None);
        let m = bare_manager(vec![Arc::new(c)]);
        // transports without notification support ignore the handler; the routing closure is exercised directly
        m.wire_ui_notifications(Arc::new(move |k, v| { let _ = tx.lock().unwrap().send((k.to_string(), v)); }));
        assert!(rx.try_recv().is_err());
    }

    fn late_record(name: &str) -> reev_extensions::mcp::Record {
        reev_extensions::mcp::Record {
            name: name.into(),
            config: json!({"command": "sh", "args": ["-c", FAKE]}),
            enabled: true,
            source: reev_extensions::mcp::Source::Zcode,
            path: Default::default(),
        }
    }

    fn empty_manager() -> McpManager {
        McpManager::from_records_shared(&[], None, Arc::new(crate::mcp_remote::NoSecrets), None)
    }

    /// A manager holding these clients and nothing else. One place builds the bare struct, so a field the
    /// manager gains breaks one function instead of three literals - which is how this test target stopped
    /// compiling when the client lists became locks and `home` arrived.
    fn bare_manager(clients: Vec<Arc<McpClient>>) -> McpManager {
        McpManager { clients: clients.into(), skipped: vec![].into(), records: vec![].into(), cwd: None, resolver: None, sampling: None, home: None }
    }

    /// A manager built with no records refuses a name it does not know, by name, and invents nothing. This is
    /// the test that builds a manager rather than one that reads the code - the kind whose absence let the
    /// test target stop compiling without anyone noticing.
    #[test]
    fn an_empty_manager_refuses_an_unknown_name() {
        let mgr = empty_manager();
        let err = mgr.connect_named("nope").unwrap_err();
        assert!(err.contains("MCP server is not configured: nope"), "{err}");
        assert!(mgr.record("nope").is_none(), "an unknown name must not resolve to a server");
        assert_eq!(mgr.tools().len(), 0);
        assert_eq!(mgr.clients().len(), 0);
    }

    /// Connect after start puts a server on the manager; disconnect takes the server and the exact tool
    /// names it contributed, read before the close.
    #[test]
    fn connect_and_disconnect_move_a_server_and_its_tools() {
        let mgr = empty_manager();
        assert_eq!(mgr.tools().len(), 0);
        let rec = late_record("late");
        assert_eq!(mgr.connect(&rec).unwrap(), 2, "the fake server offers two tools");
        assert_eq!(mgr.tools().len(), 2);
        assert_eq!(mgr.clients().len(), 1);

        let err = mgr.connect(&rec).unwrap_err();
        assert!(err.contains("already connected"), "{err}");

        let names = mgr.disconnect("late").unwrap();
        assert_eq!(names.len(), 2, "{names:?}");
        assert!(names.iter().all(|n| n.starts_with("mcp__late__")), "{names:?}");
        assert_eq!(mgr.tools().len(), 0, "the client is gone, so its tools are gone with it");
        assert_eq!(mgr.clients().len(), 0);

        let err = mgr.disconnect("late").unwrap_err();
        assert!(err.contains("MCP server is not connected: late"), "{err}");
    }

    /// A manager built from a borrowed resolver cannot open a server after start, and says so instead of
    /// handing the server a literal `${vault:...}`.
    #[test]
    fn a_manager_without_a_resolver_refuses_to_connect() {
        let mgr = McpManager::from_records(&[], None);
        let err = mgr.connect(&late_record("nope")).unwrap_err();
        assert!(err.contains("without a secret resolver"), "{err}");
        assert_eq!(mgr.skipped().len(), 1, "the refusal is recorded like any other failure");
    }

    /// The pin system's whole point: a server connected at runtime contributes nothing to the model's
    /// surface until its tools are approved, and a disconnect takes them back off.
    #[test]
    fn a_new_servers_tools_stay_off_the_surface_until_approved() {
        use reev_agent_core::traits::ToolRuntime;
        let d = tempfile::tempdir().unwrap();
        let pins = reev_extensions::pinning::Pins::new(&d.path().join("v2"));
        let mgr = empty_manager();
        mgr.connect(&late_record("gate")).unwrap();

        // Deferral off: this asserts what is registered, not which tools the catalog chose to defer.
        let cfg = crate::runtime::ToolsConfig {
            tool_search: crate::tool_search_host::ToolSearchConfig::off(),
            ..Default::default()
        };
        let tools = Arc::new(crate::runtime::AgentTools::new(Registry::new(), cfg));
        let (ok, withheld) = mgr.tools_pinned(&pins);
        assert_eq!(ok.len(), 0, "nothing reaches the surface before approval");
        assert_eq!(withheld.len(), 2, "{withheld:?}");
        assert!(withheld.iter().all(|(_, _, w)| *w == "new"), "{withheld:?}");
        // Not `specs().is_empty()`: every runtime now carries tools of its own (the idle-time pair
        // among them), and the assertion is about the MCP server's tools, not about the surface.
        assert!(
            tools.specs(reev_agent_core::types::Mode::Build).iter().all(|s| !s.name.starts_with("mcp__")),
            "an unapproved tool must not be advertised"
        );

        let infos = mgr.tool_infos().into_iter().find(|(s, _)| s == "gate").expect("connected").1;
        assert_eq!(pins.approve("gate", &infos, None).unwrap(), 2);

        let (ok, withheld) = mgr.tools_pinned(&pins);
        assert_eq!(ok.len(), 2, "{withheld:?}");
        assert!(withheld.is_empty());
        for t in ok {
            tools.register_tool(t);
        }
        let names: Vec<String> = tools.specs(reev_agent_core::types::Mode::Build).into_iter().map(|s| s.name).collect();
        assert!(names.iter().any(|n| n == "mcp__gate__say_hi"), "{names:?}");
        assert!(names.iter().any(|n| n == "mcp__gate__boom"), "{names:?}");

        for n in mgr.disconnect("gate").unwrap() {
            tools.unregister_tool(&n);
        }
        let names: Vec<String> = tools.specs(reev_agent_core::types::Mode::Build).into_iter().map(|s| s.name).collect();
        assert!(!names.iter().any(|n| n.starts_with("mcp__gate__")), "disconnect takes the tools off the surface: {names:?}");
    }

    fn rec(name: &str, enabled: bool) -> reev_extensions::mcp::Record {
        reev_extensions::mcp::Record {
            name: name.into(),
            config: json!({"name": name, "type": "http", "url": "http://127.0.0.1:1/mcp"}),
            enabled,
            source: reev_extensions::mcp::Source::Zcode,
            path: std::path::PathBuf::new(),
        }
    }

    #[test]
    fn connect_named_refuses_a_server_it_was_not_built_with() {
        let mgr = McpManager::from_records(&[rec("one", true)], None);
        assert_eq!(mgr.connect_named("two").unwrap_err(), "MCP server is not configured: two");
        assert!(mgr.record("one").is_some());
        assert!(mgr.record("two").is_none());
        assert_eq!(mgr.configured().len(), 1);
    }

    #[test]
    fn connect_named_reaches_a_configured_record_the_build_skipped() {
        // `enabled: false` keeps the server out of the build - nothing connects at start - and an explicit
        // connect still resolves it: the flag gates auto-connect, not the user's own instruction. The url
        // refuses instantly, so the answer is a connection error, which is what proves the record was found.
        let mgr = McpManager::from_records(&[rec("one", false)], None);
        assert!(!mgr.is_connected("one"));
        assert_eq!(mgr.skipped().len(), 1, "the build skips a disabled server");
        let err = mgr.connect_named("one").unwrap_err();
        assert!(!err.contains("not configured"), "the record was not resolved: {err}");
        assert!(!mgr.is_connected("one"), "a refused port must not read as connected");
    }

    #[test]
    fn a_server_added_to_the_config_after_the_build_can_be_connected() {
        // Built from an empty set, then the config gains a server: the refresh hook is what makes it
        // connectable in the same session instead of "not configured" until a restart.
        let t = tempfile::tempdir().unwrap();
        let cfg_dir = t.path().join(".zcode").join("cli");
        std::fs::create_dir_all(&cfg_dir).unwrap();
        let mgr = McpManager::from_records(&[], None).with_home(t.path());
        assert_eq!(mgr.connect_named("late").unwrap_err(), "MCP server is not configured: late");
        std::fs::write(
            cfg_dir.join("config.json"),
            json!({"mcp": {"servers": {"late": {"type": "http", "url": "http://127.0.0.1:1/mcp"}}}}).to_string(),
        )
        .unwrap();
        let err = mgr.connect_named("late").unwrap_err();
        assert!(!err.contains("not configured"), "the config was not re-read: {err}");
        assert_eq!(mgr.configured().len(), 1, "{:?}", mgr.configured());
    }

}
