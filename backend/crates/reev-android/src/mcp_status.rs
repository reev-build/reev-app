//! `mcp/list` host method in the reference zcode-protocol shape
//! (`packages/shared/src/zcode-protocol/index.ts` zcodeMcpList*): per-server
//! status snapshots so the UI never waits forever on a runtime the device
//! does not have. A saved stdio server such as `npx ...` fails fast with
//! `runtime_unavailable` when its command is not on the device; http/sse
//! servers connect normally.
//!
//! Statuses are cached process-wide: `mode: "status"` polls read the cache,
//! `mode: "connect"` starts the attempts and waits a bounded time.

use reev_agent_tools::mcp_client::{McpClient, StdioTransport};
use reev_agent_tools::mcp_remote::{connect_remote_with, NoSecrets};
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
}

impl Snap {
    fn new(status: &'static str, transport: &'static str) -> Self {
        Self { status, transport, tool_count: 0, error: None, failure_kind: None, updated_at: now(), fp: 0 }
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

/// Cheap identity of the server config for cache reuse decisions.
fn fingerprint(r: &Record) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    r.enabled.hash(&mut h);
    r.config.to_string().hash(&mut h);
    h.finish()
}

fn transport_of(r: &Record) -> &'static str {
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
fn command_available(command: &str) -> bool {
    if command.contains('/') || command.contains('\\') {
        return Path::new(command).is_file();
    }
    let path = std::env::var_os("PATH").unwrap_or_else(|| std::ffi::OsString::from(DEFAULT_PATH));
    std::env::split_paths(&path).any(|dir| dir.join(command).is_file())
}

/// Map a connect error to the reference failure-kind vocabulary.
fn map_failure(e: &str) -> &'static str {
    let l = e.to_lowercase();
    if l.contains("timed out") || l.contains("timeout") {
        "connection_timeout"
    } else if l.contains("http 401") || l.contains("http 403") || l.contains("secret") {
        "not_authenticated"
    } else if l.contains("spawn") || l.contains("no such file") || l.contains("permission denied") {
        "process_start_failed"
    } else {
        "connection_failed"
    }
}

/// Blocking connect attempt; the tool count on success. Runs on a worker
/// thread so the caller can bound the wait.
fn connect_one(r: &Record) -> Result<usize, (&'static str, String)> {
    let cfg = &r.config;
    let client = if let Some(cmd) = cfg.get("command").and_then(Value::as_str) {
        let args: Vec<String> = cfg.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
        let env: Vec<(String, String)> = cfg.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
        let t = StdioTransport::spawn(cmd, &args, &env, None).map_err(|e| ("process_start_failed", e))?;
        McpClient::connect(&r.name, Arc::new(t)).map_err(|e| (map_failure(&e), e))?
    } else {
        connect_remote_with(&r.name, cfg, &NoSecrets).map_err(|e| (map_failure(&e), e))?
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
}

impl McpStatus {
    pub fn new(files_dir: &Path) -> Self {
        Self { files_dir: files_dir.to_path_buf() }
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
            // Fail fast on a stdio server whose runtime the device lacks
            // (no Node.js on Android): never leave the UI on "connecting".
            if let Some(cmd) = r.config.get("command").and_then(Value::as_str) {
                if !command_available(cmd) {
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
        assert!(s["failureKind"].as_str().is_some_and(|k| !k.is_empty()), "{s}");
        assert!(s["error"].as_str().is_some_and(|e| !e.is_empty()), "{s}");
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
}
