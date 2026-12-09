//! `mcp/list` host method in the reference zcode-protocol shape
//! (`packages/shared/src/zcode-protocol/index.ts` zcodeMcpList*): per-server
//! status snapshots so the UI never waits forever on a runtime the device
//! does not have. A saved stdio server such as `npx ...` fails fast with
//! `runtime_unavailable` when its command is not on the device; http/sse
//! servers connect normally.
//!
//! Statuses are cached process-wide: `mode: "status"` polls read the cache,
//! `mode: "connect"` starts the attempts and waits a bounded time.

use reev_agent_tools::mcp_client::{ConnectError, ConnectPhase, McpClient, McpErrKind, StdioTransport};
use reev_agent_tools::mcp_remote::{connect_remote_with_phase, NoSecrets};
use reev_extensions::mcp::{effective_user_servers, is_enabled, Record, Source};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

/// How long a `connect` call waits for attempts before reporting `connecting`.
const CONNECT_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// Search path when the process env carries none (Android app process).
const DEFAULT_PATH: &str = if cfg!(target_os = "android") { "/system/bin:/system/xbin" } else { "/usr/bin:/bin" };

type PErr = (String, String);

fn bad(m: impl Into<String>) -> PErr { ("fault.agent.-32602".into(), m.into()) }

/// RFC3339 UTC without a date crate (same algorithm as plugins_agent::now).
fn now() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = ((d / 86400) as i64, d % 86400);
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[derive(Clone)]
struct Snap {
    status: &'static str,
    transport: &'static str,
    tool_count: usize,
    error: Option<String>,
    failure_kind: Option<&'static str>,
    updated_at: String,
    /// Config fingerprint the snapshot was taken against; a `connected` /
    /// `connecting` entry is only reused while the config is unchanged.
    fp: u64,
    /// The user disconnected this server by hand. A status poll reports the disconnect instead of
    /// starting the server again: a poll is not an instruction.
    user_off: bool,
}

impl Snap {
    fn new(status: &'static str, transport: &'static str) -> Self {
        Self { status, transport, tool_count: 0, error: None, failure_kind: None, updated_at: now(), fp: 0, user_off: false }
    }
    fn failed(transport: &'static str, failure_kind: &'static str, error: String) -> Self {
        Self { status: "failed", failure_kind: Some(failure_kind), error: Some(error), ..Self::new("failed", transport) }
    }
    fn to_json(&self) -> Value {
        let mut v = json!({
            "status": self.status,
            "transport": self.transport,
            "toolCount": self.tool_count,
            "updatedAt": self.updated_at,
        });
        if let Some(e) = &self.error {
            v["error"] = json!(e);
        }
        if let Some(k) = self.failure_kind {
            v["failureKind"] = json!(k);
        }
        v
    }
}

fn cache() -> &'static Mutex<HashMap<String, Snap>> {
    static C: OnceLock<Mutex<HashMap<String, Snap>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

fn cached(name: &str) -> Option<Snap> {
    crate::lock_recover(cache()).get(name).cloned()
}

/// Record a server the live session connected, so a `status` poll in this process reports it instead of
/// reading an empty cache. The fingerprint is the one a connect-mode poll would compute for the same
/// record, so that poll reuses this entry rather than opening a second connection to the same server.
pub(crate) fn note_connected(r: &Record, tool_count: usize) -> Value {
    let snap = Snap { status: "connected", tool_count, fp: fingerprint(r), ..Snap::new("connected", transport_of(r)) };
    crate::lock_recover(cache()).insert(r.name.clone(), snap.clone());
    snap.to_json()
}

/// Record a server the user disconnected. `user_off` keeps a later connect-mode poll from starting it
/// again; see the guard in `list`.
pub(crate) fn note_disconnected(r: &Record) -> Value {
    let snap = Snap { status: "disconnected", fp: fingerprint(r), user_off: true, ..Snap::new("disconnected", transport_of(r)) };
    crate::lock_recover(cache()).insert(r.name.clone(), snap.clone());
    snap.to_json()
}

/// Cheap identity of the server config for cache reuse decisions.
fn fingerprint(r: &Record) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    r.enabled.hash(&mut h);
    r.config.to_string().hash(&mut h);
    h.finish()
}

pub(crate) fn transport_of(r: &Record) -> &'static str {
    if r.config.get("command").and_then(Value::as_str).is_some() {
        "stdio"
    } else if r.config.get("type").and_then(Value::as_str).map(|t| t.eq_ignore_ascii_case("sse")).unwrap_or(false) {
        "sse"
    } else {
        "http"
    }
}

/// Is `command` runnable on this device: absolute/relative path that exists,
/// or a name found on PATH (with the platform default when PATH is unset).
/// `search_path` is the PATH to search; `None` is the process's own (production). A caller that wants
/// to model a device without a runtime passes a directory instead of editing the process environment.
fn command_available(command: &str, search_path: Option<&std::ffi::OsStr>) -> bool {
    if command.contains('/') || command.contains('\\') {
        return Path::new(command).is_file();
    }
    let path = search_path
        .map(std::ffi::OsString::from)
        .or_else(|| std::env::var_os("PATH"))
        .unwrap_or_else(|| std::ffi::OsString::from(DEFAULT_PATH));
    std::env::split_paths(&path).any(|dir| dir.join(command).is_file())
}

/// Map a connect error to the reference failure-kind vocabulary.
/// The failure kind for a transport error. Everything except a socket failure arrives with a kind
/// (HTTP status, JSON-RPC error, credential); a socket failure has only its text, so DNS / refused /
/// timeout are read from the string ureq produced. Order matters: "timed out" also appears in
/// messages that mention a refused connect, so it is tested first.
fn kind_of_err(kind: &McpErrKind, message: &str) -> &'static str {
    match kind {
        McpErrKind::HttpStatus(401) | McpErrKind::HttpStatus(403) | McpErrKind::Auth => "not_authenticated",
        McpErrKind::HttpStatus(404) => "server_not_found",
        McpErrKind::HttpStatus(429) => "rate_limited",
        McpErrKind::HttpStatus(503) => "server_unavailable",
        McpErrKind::HttpStatus(c) if *c >= 500 => "server_internal_error",
        McpErrKind::HttpStatus(_) => "connection_failed",
        McpErrKind::Rpc => "protocol_error",
        McpErrKind::Protocol => "protocol_negotiation_failed",
        McpErrKind::Other => "connection_failed",
        McpErrKind::Transport => {
            let l = message.to_lowercase();
            if l.contains("timed out") || l.contains("timeout") {
                "connection_timeout"
            } else if l.contains("dns")
                || l.contains("failed to lookup")
                || l.contains("name or service not known")
                || l.contains("no address associated")
                || l.contains("connection refused")
                || l.contains("connection failed")
                || l.contains("network is unreachable")
            {
                "network_unreachable"
            } else {
                "connection_failed"
            }
        }
    }
}

/// A handshake that reached the server but failed afterwards is a tool-list failure, not a
/// connection failure: the l10n text for `tool_list_failed` says exactly that ("Connected ... but
/// failed to retrieve its tool list"). An unsupported protocol version wins over the phase.
fn kind_of_connect(e: &ConnectError) -> &'static str {
    if e.kind == McpErrKind::Protocol {
        return "protocol_negotiation_failed";
    }
    if e.phase == ConnectPhase::ToolList {
        return "tool_list_failed";
    }
    kind_of_err(&e.kind, &e.message)
}

/// Blocking connect attempt; the tool count on success. Runs on a worker
/// thread so the caller can bound the wait.
fn connect_one(r: &Record) -> Result<usize, (&'static str, String)> {
    let cfg = &r.config;
    let cmd = cfg.get("command").and_then(Value::as_str).map(str::trim).filter(|c| !c.is_empty());
    let url = cfg.get("url").and_then(Value::as_str).filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    // Nothing to connect to is a config problem, not a failed connection: checked before any
    // attempt so the reason names the config instead of blaming the network.
    if cmd.is_none() && url.is_none() {
        return Err(("config_invalid", "server has neither a command nor a valid http(s) url".to_string()));
    }
    let client = if let Some(cmd) = cmd {
        let args: Vec<String> = cfg.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let env: Vec<(String, String)> = cfg.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
        let t = StdioTransport::spawn(cmd, &args, &env, None).map_err(|e| ("process_start_failed", e))?;
        McpClient::connect_with_phase(&r.name, Arc::new(t), false).map_err(|e| (kind_of_connect(&e), e.message))?
    } else {
        connect_remote_with_phase(&r.name, cfg, &NoSecrets).map_err(|e| (kind_of_connect(&e), e.message))?
    };
    let c = Arc::new(client);
    Ok(c.as_tools().len())
}

/// Hub WS service wrapper: channel `mcp`, command `list` — the shell's
/// `host/mcp/list` call path (same host/ prefix as `host/plugins/*`).
/// The engine extension below answers the bare `mcp/list` agent method;
/// the hub never forwards `host/*` calls to agent extensions, so both
/// registrations share this one handler.
pub struct McpStatusSvc(pub McpStatus);

impl reev_protocol::services::Service for McpStatusSvc {
    fn channel(&self) -> &'static str {
        "mcp"
    }
    fn commands(&self) -> &'static [&'static str] {
        &["list"]
    }
    fn call(&self, c: &str, p: Value) -> reev_protocol::services::SvcResult {
        match self.0.handle("mcp/list", &p) {
            Some(r) => r,
            None => Err(("fault.service.unknownCommand".into(), format!("mcp/{c}"))),
        }
    }
}

/// `mcp/list` extension handler. Holds the user-config root (`files_dir`).
pub struct McpStatus {
    files_dir: PathBuf,
    /// Overrides the PATH searched for a stdio command (tests); `None` uses the process's.
    search_path: Option<std::ffi::OsString>,
}

impl McpStatus {
    pub fn new(files_dir: &Path) -> Self {
        Self { files_dir: files_dir.to_path_buf(), search_path: None }
    }

    /// Same, searching `path` for stdio commands instead of the process PATH.
    #[cfg(test)]
    fn with_search_path(files_dir: &Path, path: &Path) -> Self {
        Self { files_dir: files_dir.to_path_buf(), search_path: Some(path.as_os_str().to_owned()) }
    }

    /// Extension dispatch entry: `Some` only for `mcp/list`.
    pub fn handle(&self, method: &str, params: &Value) -> Option<Result<Value, PErr>> {
        if method != "mcp/list" {
            return None;
        }
        Some(self.list(params))
    }

    fn servers(&self, params: &Value) -> Vec<Record> {
        if let Some(arr) = params.get("mcpServers").and_then(Value::as_array) {
            return arr
                .iter()
                .filter_map(|c| {
                    let name = c.get("name").and_then(Value::as_str)?.to_string();
                    Some(Record {
                        name,
                        config: c.clone(),
                        enabled: is_enabled(c),
                        source: Source::Zcode,
                        path: PathBuf::new(),
                    })
                })
                .collect();
        }
        effective_user_servers(&self.files_dir)
    }

    fn list(&self, params: &Value) -> Result<Value, PErr> {
        // The saved config is only read when the caller passes no server list. A config file that
        // exists but cannot be parsed reads as "you have no servers" everywhere else in the tree;
        // here it is an error, so the screen can say the status could not be read instead of
        // showing an empty list that looks like a deliberate choice.
        if params.get("mcpServers").and_then(Value::as_array).is_none() {
            for src in [Source::Zcode, Source::Agents] {
                if let Some(e) = reev_extensions::mcp::config_error(src, &self.files_dir, None) {
                    return Err(("fault.mcp.statusUnavailable".into(), format!("Unable to retrieve MCP status: {e}")));
                }
            }
        }
        let mode = params.get("mode").and_then(Value::as_str).unwrap_or("connect");
        let records = self.servers(params);
        let mut out: HashMap<String, Snap> = HashMap::new();

        if mode == "status" {
            for r in &records {
                let snap = cached(&r.name).unwrap_or_else(|| Snap::new("disconnected", transport_of(r)));
                out.insert(r.name.clone(), snap);
            }
            return Ok(json!({ "statuses": out.into_iter().map(|(k, v)| (k, v.to_json())).collect::<serde_json::Map<_, _>>() }));
        }

        // mode == "connect"
        let mut pending: Vec<(String, mpsc::Receiver<Snap>)> = vec![];
        for r in &records {
            let transport = transport_of(r);
            let fp = fingerprint(r);
            if !r.enabled {
                let snap = Snap { fp, ..Snap::new("disabled", transport) };
                crate::lock_recover(cache()).insert(r.name.clone(), snap.clone());
                out.insert(r.name.clone(), snap);
                continue;
            }
            // A server the user disconnected by hand stays disconnected across polls: a poll is not an
            // instruction, and silently undoing a disconnect is the plausible wrong answer this tree has
            // already paid for.
            if let Some(c) = cached(&r.name) {
                if c.user_off {
                    out.insert(r.name.clone(), c);
                    continue;
                }
            }
            // Fail fast on a stdio server whose runtime the device lacks
            // (no Node.js on Android): never leave the UI on "connecting".
            if let Some(cmd) = r.config.get("command").and_then(Value::as_str) {
                if !command_available(cmd, self.search_path.as_deref()) {
                    let snap = Snap {
                        fp,
                        ..Snap::failed(
                            transport,
                            "runtime_unavailable",
                            format!(
                                "runtime unavailable: `{cmd}` is not installed on this device. stdio MCP servers need a local runtime (Node.js, Python, ...); this build does not ship one. Use an http/sse MCP server instead."
                            ),
                        )
                    };
                    crate::lock_recover(cache()).insert(r.name.clone(), snap.clone());
                    out.insert(r.name.clone(), snap);
                    continue;
                }
            }
            // A live or in-flight attempt on the SAME config is not restarted
            // on re-poll; a changed config (edit, re-add) starts a fresh one.
            if let Some(c) = cached(&r.name) {
                if c.fp == fp && (c.status == "connected" || c.status == "connecting") {
                    out.insert(r.name.clone(), c);
                    continue;
                }
            }
            let (tx, rx) = mpsc::channel();
            let rec = r.clone();
            let name = r.name.clone();
            std::thread::spawn(move || {
                let snap = match connect_one(&rec) {
                    Ok(n) => Snap { status: "connected", tool_count: n, fp, ..Snap::new("connected", transport) },
                    Err((kind, e)) => Snap { fp, ..Snap::failed(transport, kind, e) },
                };
                crate::lock_recover(cache()).insert(name, snap.clone());
                let _ = tx.send(snap);
            });
            pending.push((r.name.clone(), rx));
            out.insert(r.name.clone(), Snap { fp, ..Snap::new("connecting", transport) });
        }

        let deadline = std::time::Instant::now() + CONNECT_WAIT;
        for (name, rx) in pending {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            match rx.recv_timeout(remaining) {
                Ok(snap) => {
                    out.insert(name, snap);
                }
                Err(_) => {
                    // Still working: report "connecting" now and cache it; the
                    // worker thread overwrites the cache when it finishes.
                    if let Some(s) = out.get(&name) {
                        crate::lock_recover(cache()).insert(name.clone(), s.clone());
                    }
                }
            }
        }

        Ok(json!({ "statuses": out.into_iter().map(|(k, v)| (k, v.to_json())).collect::<serde_json::Map<_, _>>() }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(servers: Value, mode: &str) -> Value {
        let ms = McpStatus::new(std::path::Path::new("/nonexistent-reev-mcp-home"));
        ms.handle("mcp/list", &json!({"mcpServers": servers, "mode": mode}))
            .expect("handled")
            .expect("ok")
    }

    /// The end-to-end reading for the plugin the store ships: with the user's approval recorded and
    /// no `node` on the device (the Local profile), host/mcp/list names office-tools and says it
    /// failed with runtime_unavailable. Before the manifest loader, `statuses` was empty: the server
    /// was neither healthy nor failed, it was not there. Reference for the declaration and the
    /// variables: adapters/src/plugins/mcp.ts:23-30, :185-303. The device is modelled by an empty
    /// search directory handed to McpStatus; the process PATH is never touched.
    #[test]
    fn an_approved_office_tools_without_node_reports_failed_runtime_unavailable() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
        let seeded = reev_extensions::plugins_seed::seed(&home.join(".zcode"), &assets);
        assert!(seeded.seeded.iter().any(|(n, _)| n == "office-tools"), "{seeded:?}");
        let id = "office-tools@zcode-plugins-official";
        reev_extensions::bundles::Registry { root: home.join(".zcode/plugins") }.set_allow(id, "mcp", true).unwrap();

        let empty = tmp.path().join("empty-bin");
        std::fs::create_dir_all(&empty).unwrap();
        let r = McpStatus::with_search_path(home, &empty)
            .handle("mcp/list", &json!({"mode": "connect"}))
            .expect("handled")
            .expect("ok");
        let s = &r["statuses"][format!("{id}:office-tools")];
        assert_eq!(s["status"], "failed", "{r}");
        assert_eq!(s["failureKind"], "runtime_unavailable", "{r}");
        assert_eq!(s["transport"], "stdio");
    }

    #[test]
    fn stdio_missing_command_fails_fast_runtime_unavailable() {
        let r = list(json!([{"name": "mcpt-missing", "command": "reev-no-such-cmd-xyz", "args": ["-y", "srv"]}]), "connect");
        let s = &r["statuses"]["mcpt-missing"];
        assert_eq!(s["status"], "failed");
        assert_eq!(s["transport"], "stdio");
        assert_eq!(s["failureKind"], "runtime_unavailable");
        assert!(s["error"].as_str().unwrap().contains("reev-no-such-cmd-xyz"), "{}", s["error"]);
        assert!(!s["updatedAt"].as_str().unwrap().is_empty());
        // cached for status polls
        let r = list(json!([{"name": "mcpt-missing", "command": "reev-no-such-cmd-xyz"}]), "status");
        assert_eq!(r["statuses"]["mcpt-missing"]["failureKind"], "runtime_unavailable");
    }

    #[test]
    fn disabled_server_reports_disabled() {
        let r = list(json!([{"name": "mcpt-disabled", "enabled": false, "command": "reev-no-such-cmd-xyz"}]), "connect");
        assert_eq!(r["statuses"]["mcpt-disabled"]["status"], "disabled");
    }

    #[test]
    fn status_mode_unknown_server_is_disconnected() {
        let r = list(json!([{"name": "mcpt-unknown", "type": "http", "url": "http://127.0.0.1:1/mcp"}]), "status");
        let s = &r["statuses"]["mcpt-unknown"];
        assert_eq!(s["status"], "disconnected");
        assert_eq!(s["transport"], "http");
    }

    #[test]
    fn http_server_connect_failure_has_kind() {
        // 127.0.0.1:1 refuses instantly, so this never waits the full window.
        let r = list(json!([{"name": "mcpt-http", "type": "http", "url": "http://127.0.0.1:1/mcp"}]), "connect");
        let s = &r["statuses"]["mcpt-http"];
        assert_eq!(s["status"], "failed");
        assert_eq!(s["transport"], "http");
        assert_eq!(s["failureKind"], "network_unreachable", "{s}");
        assert!(s["error"].as_str().is_some_and(|e| !e.is_empty()), "{s}");
    }

    /// One request per connection, answering with the queued raw responses in order.
    fn http_server(responses: Vec<String>) -> String {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for resp in responses {
                let Ok((mut sock, _)) = l.accept() else { return };
                let mut buf = [0u8; 8192];
                let _ = sock.read(&mut buf);
                let _ = sock.write_all(resp.as_bytes());
            }
        });
        format!("http://{addr}/mcp")
    }

    fn http_json(status: u16, body: &str) -> String {
        format!("HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
    }

    const INIT_OK: &str = r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"t","version":"1"}}}"#;

    fn one(name: &str, url: &str) -> Value {
        json!([{"name": name, "type": "http", "url": url}])
    }

    #[test]
    fn http_status_maps_to_the_kind_the_server_returned() {
        for (status, kind) in [(404u16, "server_not_found"), (429, "rate_limited"), (503, "server_unavailable"), (500, "server_internal_error"), (400, "connection_failed")] {
            let url = http_server(vec![http_json(status, "nope")]);
            let name = format!("mcpt-status-{status}");
            let r = list(one(&name, &url), "connect");
            let s = &r["statuses"][&name];
            assert_eq!(s["failureKind"], kind, "status {status}: {s}");
            assert!(s["error"].as_str().unwrap().contains(&format!("HTTP {status}")), "{s}");
        }
    }

    #[test]
    fn jsonrpc_error_is_protocol_error() {
        let url = http_server(vec![http_json(200, r#"{"jsonrpc":"2.0","id":1,"error":{"code":-32601,"message":"Method not found"}}"#)]);
        let r = list(one("mcpt-rpc", &url), "connect");
        assert_eq!(r["statuses"]["mcpt-rpc"]["failureKind"], "protocol_error", "{}", r["statuses"]["mcpt-rpc"]);
    }

    #[test]
    fn unsupported_protocol_version_is_a_negotiation_failure() {
        let url = http_server(vec![http_json(200, r#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2023-01-01","capabilities":{},"serverInfo":{"name":"old","version":"1"}}}"#)]);
        let r = list(one("mcpt-old", &url), "connect");
        let s = &r["statuses"]["mcpt-old"];
        assert_eq!(s["failureKind"], "protocol_negotiation_failed", "{s}");
        assert!(s["error"].as_str().unwrap().contains("2023-01-01"), "{s}");
    }

    #[test]
    fn a_failed_tool_list_after_a_good_handshake_is_tool_list_failed() {
        let url = http_server(vec![
            http_json(200, INIT_OK),
            http_json(200, "{}"),
            http_json(200, r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32601,"message":"no tools"}}"#),
        ]);
        let r = list(one("mcpt-tools", &url), "connect");
        let s = &r["statuses"]["mcpt-tools"];
        assert_eq!(s["failureKind"], "tool_list_failed", "{s}");
    }

    #[test]
    fn a_server_with_no_command_and_no_url_is_config_invalid() {
        let r = list(json!([{"name": "mcpt-cfg", "type": "http"}]), "connect");
        assert_eq!(r["statuses"]["mcpt-cfg"]["failureKind"], "config_invalid", "{}", r["statuses"]["mcpt-cfg"]);
    }

    #[test]
    fn an_unreadable_saved_config_is_status_unavailable() {
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join(".zcode").join("cli");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("config.json"), "{not json").unwrap();
        let ms = McpStatus::new(t.path());
        let e = ms.handle("mcp/list", &json!({"mode": "status"})).expect("handled").unwrap_err();
        assert_eq!(e.0, "fault.mcp.statusUnavailable");
        assert!(e.1.contains("Unable to retrieve MCP status"), "{e:?}");
        // A missing file is not an error: an empty list is the honest answer there.
        let empty = tempfile::tempdir().unwrap();
        let ms = McpStatus::new(empty.path());
        let ok = ms.handle("mcp/list", &json!({"mode": "status"})).expect("handled").expect("ok");
        assert_eq!(ok["statuses"], json!({}));
    }

    #[test]
    fn same_config_reuses_cached_connecting() {
        let name = "mcpt-reuse";
        let rec = Record { name: name.into(), config: json!({"name": name, "type": "http", "url": "http://127.0.0.1:4/mcp"}), enabled: true, source: Source::Zcode, path: PathBuf::new() };
        cache().lock().unwrap().insert(name.into(), Snap { fp: fingerprint(&rec), ..Snap::new("connecting", "http") });
        let r = list(json!([{"name": name, "type": "http", "url": "http://127.0.0.1:4/mcp"}]), "connect");
        assert_eq!(r["statuses"][name]["status"], "connecting");
    }

    #[test]
    fn changed_config_restarts_cached_connecting() {
        let name = "mcpt-refresh";
        let old = Record { name: name.into(), config: json!({"name": name, "type": "http", "url": "http://127.0.0.1:2/mcp"}), enabled: true, source: Source::Zcode, path: PathBuf::new() };
        cache().lock().unwrap().insert(name.into(), Snap { fp: fingerprint(&old), ..Snap::new("connecting", "http") });
        // Edited config must start a fresh attempt, not reuse the stale entry.
        let r = list(json!([{"name": name, "type": "http", "url": "http://127.0.0.1:3/mcp"}]), "connect");
        assert_eq!(r["statuses"][name]["status"], "failed");
    }

    #[test]
    fn hub_service_dispatches_host_prefixed_call() {
        let mut reg = reev_protocol::services::ServiceRegistry::new();
        reg.register(Arc::new(McpStatusSvc(McpStatus::new(std::path::Path::new("/nonexistent-reev-mcp-home")))));
        let v = reg
            .dispatch("host/mcp/list", json!({"mcpServers": [{"name": "mcpt-svc", "command": "reev-no-such-cmd-xyz"}], "mode": "connect"}))
            .expect("routed")
            .expect("ok");
        assert_eq!(v["statuses"]["mcpt-svc"]["status"], "failed");
        assert_eq!(v["statuses"]["mcpt-svc"]["failureKind"], "runtime_unavailable");
    }

    #[test]
    fn other_methods_pass_through() {
        let ms = McpStatus::new(std::path::Path::new("/nonexistent-reev-mcp-home"));
        assert!(ms.handle("plugins/list", &json!({})).is_none());
    }

    #[test]
    fn a_connected_server_is_not_connected_again_by_a_poll() {
        let cfg = json!({"name": "mcpt-live", "type": "http", "url": "http://127.0.0.1:1/mcp"});
        let rec = Record { name: "mcpt-live".into(), config: cfg.clone(), enabled: true, source: Source::Zcode, path: PathBuf::new() };
        let v = note_connected(&rec, 3);
        assert_eq!(v["status"], "connected");
        assert_eq!(v["toolCount"], 3);
        // A connect-mode poll over the same config must reuse this entry instead of opening a second
        // connection: 127.0.0.1:1 refuses instantly, so a second attempt would show up here as `failed`.
        let r = list(json!([cfg]), "connect");
        assert_eq!(r["statuses"]["mcpt-live"]["status"], "connected", "{}", r["statuses"]["mcpt-live"]);
        assert_eq!(r["statuses"]["mcpt-live"]["toolCount"], 3);
    }

    #[cfg(unix)]
    #[test]
    fn a_poll_does_not_reconnect_a_server_the_user_disconnected() {
        let t = tempfile::tempdir().unwrap();
        let marker = t.path().join("started");
        let cfg = json!({"name": "mcpt-off", "command": "/bin/sh", "args": ["-c", format!("touch {}", marker.display())]});
        let rec = Record { name: "mcpt-off".into(), config: cfg.clone(), enabled: true, source: Source::Zcode, path: PathBuf::new() };
        note_disconnected(&rec);
        let r = list(json!([cfg.clone()]), "connect");
        assert_eq!(r["statuses"]["mcpt-off"]["status"], "disconnected");
        assert!(!marker.exists(), "a poll started a server the user had disconnected");
        // The guard, not a broken command, is what kept it down: without the note the same list starts it,
        // so the absence above is meaningful rather than an artifact of a command that never ran.
        cache().lock().unwrap().remove("mcpt-off");
        let r = list(json!([cfg]), "connect");
        assert_eq!(r["statuses"]["mcpt-off"]["status"], "failed", "{}", r["statuses"]["mcpt-off"]);
        assert!(marker.exists(), "the absence above proves nothing unless this same list creates the marker");
    }
}
