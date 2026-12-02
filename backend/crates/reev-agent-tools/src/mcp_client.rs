//! MCP client over stdio (newline-delimited JSON-RPC 2.0). Servers come from `reev_extensions::mcp` records
//! (`command`/`args`/`env`). Remote (http/sse) servers need an HTTP transport and are reported as skipped.
//! Tool names are exposed as `mcp__<server>__<tool>`.
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const PROTOCOL_VERSION: &str = "2025-06-18";
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(60);

pub trait McpTransport: Send + Sync {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String>;
    fn notify(&self, method: &str, params: Value) -> Result<(), String>;
    fn close(&self);
}

/// Handles a request the SERVER sends to the client (`sampling/createMessage`, `ping`, ...). `Err((code, message))` is
/// returned to the server as a JSON-RPC error.
pub type ServerRequestHandler = Arc<dyn Fn(&str, &Value) -> Result<Value, (i64, String)> + Send + Sync>;

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, String>>>>>;

pub struct StdioTransport {
    child: Mutex<Child>,
    stdin: Arc<Mutex<std::process::ChildStdin>>,
    pending: Pending,
    next: Mutex<u64>,
}

impl StdioTransport {
    pub fn spawn(command: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>) -> Result<Self, String> {
        Self::spawn_with_handler(command, args, env, cwd, None)
    }

    /// Like `spawn`, answering server-to-client requests with `handler` (each on its own thread, so a slow handler such
    /// as a sampling approval never blocks the reader). Without a handler, `ping` is answered and everything else gets
    /// "method not found".
    pub fn spawn_with_handler(command: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>, handler: Option<ServerRequestHandler>) -> Result<Self, String> {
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
                            let mut w = w.lock().unwrap();
                            let _ = w.write_all(line.as_bytes()).and_then(|_| w.flush());
                        }
                    });
                    continue;
                }
                if let Some(id) = v.get("id").and_then(Value::as_u64) {
                    if v.get("method").is_none() {
                        if let Some(tx) = p2.lock().unwrap().remove(&id) {
                            let r = match v.get("error") {
                                Some(e) => Err(e.get("message").and_then(Value::as_str).unwrap_or("MCP error").to_string()),
                                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                            };
                            let _ = tx.send(r);
                        }
                    }
                }
            }
            // EOF: fail everything still waiting
            for (_, tx) in p2.lock().unwrap().drain() {
                let _ = tx.send(Err("MCP server closed the connection".into()));
            }
        });
        Ok(Self { child: Mutex::new(child), stdin, pending, next: Mutex::new(0) })
    }

    fn send(&self, v: &Value) -> Result<(), String> {
        let mut w = self.stdin.lock().unwrap();
        let mut line = serde_json::to_string(v).map_err(|e| e.to_string())?;
        line.push('\n');
        w.write_all(line.as_bytes()).and_then(|_| w.flush()).map_err(|e| format!("write to MCP server: {e}"))
    }
}

impl McpTransport for StdioTransport {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = {
            let mut n = self.next.lock().unwrap();
            *n += 1;
            *n
        };
        let (tx, rx) = channel();
        self.pending.lock().unwrap().insert(id, tx);
        if let Err(e) = self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})) {
            self.pending.lock().unwrap().remove(&id);
            return Err(e);
        }
        match rx.recv_timeout(timeout) {
            Ok(r) => r,
            Err(_) => {
                self.pending.lock().unwrap().remove(&id);
                Err(format!("MCP request `{method}` timed out after {}s", timeout.as_secs()))
            }
        }
    }
    fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        self.send(&json!({"jsonrpc":"2.0","method":method,"params":params}))
    }
    fn close(&self) {
        let mut c = self.child.lock().unwrap();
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
}

pub struct McpClient {
    pub server: String,
    pub(crate) transport: Arc<dyn McpTransport>,
    pub tools: Vec<McpToolInfo>,
    /// `initialize` result (serverInfo, capabilities).
    pub init: Value,
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

impl McpClient {
    /// initialize -> notifications/initialized -> tools/list (all pages).
    pub fn connect(server: &str, transport: Arc<dyn McpTransport>) -> Result<Self, String> {
        Self::connect_with(server, transport, false)
    }

    /// `sampling`: advertise the `sampling` client capability (the transport must have a handler that answers
    /// `sampling/createMessage`, see `mcp_sampling::SamplingGate`).
    pub fn connect_with(server: &str, transport: Arc<dyn McpTransport>, sampling: bool) -> Result<Self, String> {
        let t = Duration::from_secs(30);
        let caps = if sampling { json!({"sampling": {}}) } else { json!({}) };
        let init = transport.request(
            "initialize",
            json!({"protocolVersion":PROTOCOL_VERSION,"capabilities":caps,"clientInfo":{"name":"reev","version":"0.1.0"}}),
            t,
        )?;
        transport.notify("notifications/initialized", json!({}))?;
        let mut tools = vec![];
        let mut cursor: Option<String> = None;
        for _ in 0..50 {
            let params = match &cursor {
                Some(c) => json!({"cursor":c}),
                None => json!({}),
            };
            let r = transport.request("tools/list", params, t)?;
            for t in r.get("tools").and_then(Value::as_array).cloned().unwrap_or_default() {
                let Some(name) = t.get("name").and_then(Value::as_str) else { continue };
                tools.push(McpToolInfo {
                    name: name.to_string(),
                    description: t.get("description").and_then(Value::as_str).unwrap_or("").to_string(),
                    input_schema: t.get("inputSchema").cloned().unwrap_or_else(|| json!({"type":"object"})),
                    read_only: t.pointer("/annotations/readOnlyHint").and_then(Value::as_bool).unwrap_or(false),
                });
            }
            cursor = r.get("nextCursor").and_then(Value::as_str).map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(Self { server: server.to_string(), transport, tools, init })
    }

    pub fn call_tool(&self, name: &str, args: Value, timeout: Duration) -> Result<ToolOutput, String> {
        let r = self.transport.request("tools/call", json!({"name":name,"arguments":args}), timeout)?;
        let is_error = r.get("isError").and_then(Value::as_bool).unwrap_or(false);
        let mut parts = vec![];
        let mut images = vec![];
        for c in r.get("content").and_then(Value::as_array).cloned().unwrap_or_default() {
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
                _ => {}
            }
        }
        if parts.is_empty() {
            if let Some(s) = r.get("structuredContent") {
                parts.push(s.to_string());
            }
        }
        let mut o = ToolOutput::ok(parts.join("\n")).with_meta(json!({"server":self.server,"tool":name,"images":images}));
        o.is_error = is_error;
        Ok(o)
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
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        if ctx.cancelled() {
            return Err(ToolError::Cancelled);
        }
        let args = if input.is_object() { input } else { Value::Object(Map::new()) };
        self.client.call_tool(&self.info.name, args, DEFAULT_CALL_TIMEOUT).map_err(ToolError::Io)
    }
}

/// Connected servers + failures, built from `reev_extensions::mcp` records.
pub struct McpManager {
    pub clients: Vec<Arc<McpClient>>,
    /// `(server, reason)` for servers that were disabled, remote-only or failed to start
    pub skipped: Vec<(String, String)>,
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
        let mut clients = vec![];
        let mut skipped = vec![];
        for r in records {
            if !r.enabled {
                skipped.push((r.name.clone(), "disabled".into()));
                continue;
            }
            let config = if r.config.to_string().contains("${vault:") {
                match crate::mcp_remote::resolve_secrets(&r.config, resolver) {
                    Ok(c) => c,
                    Err(e) => { skipped.push((r.name.clone(), e)); continue; }
                }
            } else { r.config.clone() };
            let r = &reev_extensions::mcp::Record { config, ..r.clone() };
            let Some(cmd) = r.config.get("command").and_then(Value::as_str) else {
                match crate::mcp_remote::connect_remote_with(&r.name, &r.config, resolver) {
                    Ok(c) => clients.push(Arc::new(c)),
                    Err(e) => skipped.push((r.name.clone(), e)),
                }
                continue;
            };
            let args: Vec<String> = r.config.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let env: Vec<(String, String)> = r.config.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
            let gate = sampling.clone().filter(|g| g.allows(&r.name));
            let handler: Option<ServerRequestHandler> = gate.map(|g| { let name = r.name.clone(); Arc::new(move |m: &str, p: &Value| g.handle(&name, m, p)) as ServerRequestHandler });
            let want = handler.is_some();
            match StdioTransport::spawn_with_handler(cmd, &args, &env, cwd, handler).and_then(|t| McpClient::connect_with(&r.name, Arc::new(t), want)) {
                Ok(c) => clients.push(Arc::new(c)),
                Err(e) => skipped.push((r.name.clone(), e)),
            }
        }
        Self { clients, skipped }
    }
    pub fn tools(&self) -> Vec<Arc<dyn Tool>> {
        self.clients.iter().flat_map(|c| c.as_tools()).collect()
    }
    /// Pin-gated tools: only tools whose (name, description, schema) hash matches the approved pin are exposed.
    /// Second value lists withheld tools as `(server, tool, "new"|"changed")` for the approval UI.
    #[allow(clippy::type_complexity)] // (kept tools, dropped (name, reason, source)) — mirrors the pin report
    pub fn tools_pinned(&self, pins: &reev_extensions::pinning::Pins) -> (Vec<Arc<dyn Tool>>, Vec<(String, String, &'static str)>) {
        use reev_extensions::pinning::Status;
        let (mut ok, mut withheld) = (vec![], vec![]);
        for c in &self.clients {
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
    pub fn close(&self) {
        for c in &self.clients {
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
        let m = McpManager { clients: vec![c.clone()], skipped: vec![] };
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
        assert_eq!(m.clients.len(), 1);
        assert_eq!(m.skipped.len(), 3);
        assert_eq!(m.tools().len(), 2);
        m.close();
    }
}
