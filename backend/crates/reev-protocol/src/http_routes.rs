//! Plain-HTTP routes served on the hub port next to the WebSocket upgrade:
//! `GET /api/v1/workspace-html?path=` (agent-generated HTML previews) and
//! `GET /api/v1/webview-proxy?u=` (frame-friendly proxy for the side WebView).
//! Ported from the original server (`packages/server/src/http.ts`). Same auth as the upgrade:
//! bearer token header, Origin and Host allow-lists. Anything that is not a GET to these two
//! routes is refused. Connections that ask for a WebSocket upgrade are left untouched.
use crate::ws::ServerConfig;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Component, Path, PathBuf};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub const PROXY_TIMEOUT: Duration = Duration::from_secs(15);
pub const PROXY_MAX_HTML_BYTES: usize = 5 * 1024 * 1024;
pub const PROXY_MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const MAX_HTML_FILE_BYTES: u64 = 8 * 1024 * 1024;
const MAX_HEAD: usize = 16 * 1024;
/// Largest request body buffered for the host's JSON routes (`POST`/`PUT`); the pressure route keeps
/// its own, much smaller bound below.
///
/// Audited route by route (2026-12-10) after the instructions route was found answering 413 to a document its own
/// limit called legal. Every route on this listener that reads a body, and why this bound is enough for it:
/// - `{seconds}`, `{enabled}`, `{minutes}`, `{powerMode, turnNotifications}`, `{sessionId}` (the handler caps the id
///   at 128) and `{path, title}` (a filesystem path, so PATH_MAX) - one scalar or one short string each;
/// - the host's `api` hook (`/api/v1/model-provider/*`, `/api/v1/db-profile*`, `/api/v1/execution-profile*`) - one
///   settings form each: a base URL, a key, a host/port pair;
/// - `/api/v1/pair/redeem` never reaches this bound: `pairing.rs` answers it first with its own 4 KiB limit.
/// The instructions document is the only body that is a whole file a person wrote, which is why it is the only one
/// with more room than this. If a route is ever added whose legal payload is bigger than a form, it needs its own
/// arm in the match below and a test that saves its largest legal body over a socket - the instructions route has
/// exactly that test, and it is the reason this comment exists.
const MAX_BODY: usize = 64 * 1024;
/// Largest static file buffered into one response.
const MAX_STATIC_BYTES: u64 = 64 * 1024 * 1024;

/// The device pressure route (Java: `MainActivity.notifyServerPressure`).
pub const PRESSURE_PATH: &str = "/api/mobile/system-pressure";
/// Levels the route accepts; anything else is treated as `running_low`.
const PRESSURE_LEVELS: &[&str] = &["running_low", "running_critical", "thermal_moderate", "thermal_severe"];

#[derive(Clone)]
pub struct HttpOptions {
    /// Directories whose `.html` files may be served (workspace dirs, data root, generated
    /// artifacts dir, exec home). `/sdcard/` and `/storage/` are always allowed.
    pub roots: Vec<PathBuf>,
    /// Holds the `artifact-cache/` directory (a copy of every served file, served as stale when
    /// the original disappears). `None` disables the cache.
    pub cache_dir: Option<PathBuf>,
    /// Test hook: allow loopback/private upstreams in the proxy.
    pub allow_private_hosts: bool,
    /// OAuth loopback redirect target (`GET /oauth/mcp/callback`, MCP authorization-code
    /// flows). Receives the parsed query parameters; the bearer/Origin gate is skipped
    /// for this path because the provider redirect arrives from the user's browser
    /// without hub credentials - the unguessable `state` is the credential.
    pub oauth_callback: Option<std::sync::Arc<dyn Fn(std::collections::HashMap<String, String>) -> Result<String, String> + Send + Sync>>,
    /// Roots added at runtime (user-chosen folders); checked in addition to `roots`.
    pub dyn_roots: Option<std::sync::Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>>,
    /// `POST /api/mobile/system-pressure`: the host's reclaim hook. Given the pressure level
    /// (`running_low | running_critical | thermal_moderate | thermal_severe`) it returns
    /// `(reclaimed, bytes_released)`. `None` means nothing is wired, and the route says so with a 503
    /// rather than answering 200 while doing nothing.
    pub pressure: Option<std::sync::Arc<dyn Fn(&str) -> (usize, usize) + Send + Sync>>,
    /// JSON routes the in-process host adds on top of this router (`POST/PUT /api/...`), called with the
    /// already-read body, behind the same bearer/Origin gate as every other `/api/*` route. `None` leaves
    /// them unanswered, as before. The hook returns `None` for paths it does not own, so this router's own
    /// routes keep their behaviour.
    pub api: Option<std::sync::Arc<dyn Fn(&str, &str, &[u8]) -> Option<(u16, serde_json::Value)> + Send + Sync>>,
    /// `<files>/agent/settings.json`: the file the in-process engine reads `permissionTimeoutSeconds` and `hooks`
    /// from. `GET`/`POST /api/mobile/permission-timeout` read and write exactly one top-level integer in it,
    /// preserving every other root key. `None` leaves the route answering 503 with a named fault rather than
    /// pretending a setting was stored.
    pub settings_file: Option<PathBuf>,
    /// `~/.zcode/AGENTS.md`: the user-level instruction file the CLI injects into every session. `GET`/`POST
    /// /api/mobile/user-instructions` read and write the whole document through `crate::user_instructions`, which
    /// owns the 100 KiB cap and the private atomic write. `None` leaves the routes answering 503 with a named fault
    /// rather than handing the editor an empty document it would then save over.
    pub user_instructions_file: Option<PathBuf>,
    /// Directory of the staged web UI (`index.html` + assets), served for non-API GETs without a credential:
    /// a WebView page navigation cannot carry a bearer, and a 401 there is a blank page. `None` disables it.
    pub static_root: Option<PathBuf>,
    /// Answer unknown non-API paths with `index.html` (client-side routes). Default true.
    pub spa_fallback: bool,
    /// Liveness probe behind `POST /api/mobile/runtime/ensure`; `None` reports alive (the in-process engine lives
    /// and dies with the hub, so the hub answering is the proof).
    pub runtime_ensure: Option<std::sync::Arc<dyn Fn() -> bool + Send + Sync>>,
    /// Apply a changed AskUserQuestion auto-resolution to the running engine: `(enabled) -> how many live
    /// countdowns it snoozed`. `None` means there is no in-process engine to apply to, and the route says so
    /// (`applied: false`) instead of reporting a change nobody received.
    pub ask_auto_resolution: Option<std::sync::Arc<dyn Fn(bool) -> usize + Send + Sync>>,
}

impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            roots: Vec::new(),
            cache_dir: None,
            allow_private_hosts: false,
            oauth_callback: None,
            dyn_roots: None,
            pressure: None,
            api: None,
            static_root: None,
            settings_file: None,
            user_instructions_file: None,
            spa_fallback: true,
            runtime_ensure: None,
            ask_auto_resolution: None,
        }
    }
}

impl HttpOptions {
    /// Static plus runtime roots.
    pub fn all_roots(&self) -> Vec<PathBuf> {
        let mut v = self.roots.clone();
        if let Some(f) = &self.dyn_roots {
            v.extend(f());
        }
        v
    }
}

pub struct Resp {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
impl Resp {
    fn oauth_html(status: u16, body: &str) -> Self {
        Resp { status, headers: vec![("content-type".into(), "text/html; charset=utf-8".into())], body: body.as_bytes().to_vec() }
    }
    fn json(status: u16, v: serde_json::Value) -> Self {
        Self { status, headers: vec![("content-type".into(), "application/json".into())], body: v.to_string().into_bytes() }
    }
    fn err(status: u16, msg: &str) -> Self {
        Self::json(status, json!({ "error": msg }))
    }
    fn html(body: Vec<u8>, extra: &[(&str, &str)]) -> Self {
        let mut headers = vec![
            ("content-type".to_string(), "text/html; charset=utf-8".to_string()),
            ("cache-control".to_string(), "no-store".to_string()),
        ];
        headers.extend(extra.iter().map(|(a, b)| (a.to_string(), b.to_string())));
        Self { status: 200, headers, body }
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

fn status_text(c: u16) -> &'static str {
    match c {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        502 => "Bad Gateway",
        _ => "OK",
    }
}

/// If the connection is a plain HTTP request, answer it and return `true`. A WebSocket upgrade
/// (or anything unreadable) returns `false` with no bytes consumed.
pub async fn try_serve(stream: &mut TcpStream, server: &ServerConfig, opts: &HttpOptions) -> bool {
    let peer = stream.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let mut buf = vec![0u8; MAX_HEAD];
    let mut end = None;
    for _ in 0..500 {
        let got = match stream.peek(&mut buf).await {
            Ok(g) => g,
            Err(_) => return false,
        };
        if let Some(p) = find(&buf[..got], b"\r\n\r\n") {
            end = Some(p + 4);
            break;
        }
        if got >= MAX_HEAD {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let Some(end) = end else { return false };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let lower = head.to_ascii_lowercase();
    if lower.contains("upgrade: websocket") || lower.contains("upgrade:websocket") {
        return false;
    }
    let mut consume = vec![0u8; end];
    if stream.read_exact(&mut consume).await.is_err() {
        return true;
    }
    // Body: the device pressure signal keeps its tiny bound; host JSON routes (`POST`/`PUT /api/...`)
    // get the wider MAX_BODY. Bounded either way so an oversized body cannot make the hub buffer for a
    // client that was never going to be served.
    let mut body = Vec::new();
    let mut too_large = false;
    if let Some(n) = content_length(&head) {
        let limit = match head_path(&head) {
            p if p == PRESSURE_PATH => MAX_PRESSURE_BODY,
            // The instructions document is the one route whose body is a whole file the person wrote, so it gets
            // room for the 100 KiB it may legitimately hold plus JSON escaping. Without this the transport's 64 KiB
            // bound would answer 413 to a document the editor's counter calls legal, and the named refusal below
            // would never be reached.
            p if p == crate::user_instructions::PATH => crate::user_instructions::MAX_BODY,
            _ => MAX_BODY,
        };
        if n > limit {
            too_large = true;
        } else {
            body = vec![0u8; n];
            if stream.read_exact(&mut body).await.is_err() {
                return true;
            }
        }
    }
    // Server-sent events keep the connection open, so this one GET cannot go through the buffered path below.
    // It is still `/api/*`: the same bearer/Origin gate decides first, and a refusal is a plain response.
    let first = head.split("\r\n").next().unwrap_or("");
    let mut fp = first.split(' ');
    let (fm, ft) = (fp.next().unwrap_or(""), fp.next().unwrap_or(""));
    if fm == "GET" && ft.split('?').next().unwrap_or("") == "/api/v1/preview-events" {
        if let Err(code) = gate_ok(&head, server, &peer) {
            let resp = Resp::err(code, status_text(code));
            let mut out = format!("HTTP/1.1 {} {}\r\n", resp.status, status_text(resp.status)).into_bytes();
            for (k, v) in &resp.headers {
                out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
            }
            out.extend_from_slice(format!("content-length: {}\r\nconnection: close\r\n\r\n", resp.body.len()).as_bytes());
            out.extend_from_slice(&resp.body);
            let _ = stream.write_all(&out).await;
            let _ = stream.shutdown().await;
            return true;
        }
        serve_preview_events(stream).await;
        return true;
    }
    let resp = if too_large { Resp::err(413, "payload too large") } else { handle_request(&head, &body, server, opts, &peer).await };
    let mut out = format!("HTTP/1.1 {} {}\r\n", resp.status, status_text(resp.status)).into_bytes();
    for (k, v) in &resp.headers {
        out.extend_from_slice(format!("{k}: {v}\r\n").as_bytes());
    }
    out.extend_from_slice(format!("content-length: {}\r\nconnection: close\r\n\r\n", resp.body.len()).as_bytes());
    out.extend_from_slice(&resp.body);
    let _ = stream.write_all(&out).await;
    let _ = stream.shutdown().await;
    true
}

fn find(h: &[u8], n: &[u8]) -> Option<usize> {
    h.windows(n.len()).position(|w| w == n)
}

/// Route one parsed request head. `peer` keys the auth-failure rate limiter. Exposed for tests.
pub async fn handle_head(head: &str, server: &ServerConfig, opts: &HttpOptions, peer: &str) -> Resp {
    handle_request(head, b"", server, opts, peer).await
}

/// Largest pressure body accepted (`{"level":"..."}` is 30 bytes).
const MAX_PRESSURE_BODY: usize = 4096;

/// Request target path from a head: first line, second token, query stripped.
fn head_path(head: &str) -> &str {
    head.split("\r\n")
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .map(|t| t.split('?').next().unwrap_or(t))
        .unwrap_or("")
}

/// `content-length` from a request head, when it is a plain number.
fn content_length(head: &str) -> Option<usize> {
    head.split("\r\n")
        .skip(1)
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<usize>().ok()
            } else {
                None
            }
        })
}

pub async fn handle_request(head: &str, body: &[u8], server: &ServerConfig, opts: &HttpOptions, peer: &str) -> Resp {
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    // same gate as the WebSocket upgrade
    let mut rb = tokio_tungstenite::tungstenite::http::Request::builder().method("GET").uri("/");
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            rb = rb.header(k.trim(), v.trim());
        }
    }
    let Ok(req) = rb.body(()) else { return Resp::err(400, "bad request") };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // Non-GET is refused here, except the pressure signal and `/api/*` POST/PUT: those must reach the
    // bearer/Origin gate below before the host hook is consulted, so an unauthenticated write is a 401,
    // never a 405.
    let api_candidate = path != PRESSURE_PATH && path.starts_with("/api/") && (method == "POST" || method == "PUT");
    if method != "GET" && !(method == "POST" && path == PRESSURE_PATH) && !api_candidate {
        return Resp::err(405, "method not allowed");
    }
    let q = |k: &str| -> Option<String> {
        url::form_urlencoded::parse(query.as_bytes()).find(|(a, _)| a == k).map(|(_, v)| v.into_owned())
    };
    // The OAuth loopback redirect arrives from the user's browser without hub
    // credentials; the unguessable `state` is the credential, so it bypasses the
    // bearer/Origin gate (the listener itself is loopback-only).
    if path == "/oauth/mcp/callback" {
        let Some(cb) = &opts.oauth_callback else { return Resp::err(404, "not found") };
        let params: std::collections::HashMap<String, String> =
            url::form_urlencoded::parse(query.as_bytes()).map(|(a, b)| (a.into_owned(), b.into_owned())).collect();
        return match cb(params) {
            Ok(msg) => Resp::oauth_html(200, &format!("<html><body><p>{msg} You can close this tab.</p></body></html>")),
            Err(e) => Resp::oauth_html(400, &format!("<html><body><p>Authorization failed: {e}</p></body></html>")),
        };
    }
    // Readiness: the supervisor polls GET /api/server-info (crates/reev-supervisor/src/supervisor.rs:58) and the
    // Java boot path probes the same path (TermuxBridgeSupervisor.java:546), both before a bearer exists, so this
    // path is exempt from the token gate the same way the OAuth callback above is: the listener is loopback-only
    // and the payload is server identity, nothing private.
    if path == "/api/server-info" {
        if method != "GET" {
            return Resp::err(405, "method not allowed");
        }
        return Resp::json(200, server_info());
    }
    // Staged web UI: GET on anything outside `/ws` and `/api/*` (the reference `isTokenProtectedPath`) is a static
    // file or the SPA entry, no credential (listener is loopback-only; the files carry nothing private). Every
    // `/ws` and `/api/*` path, and every non-GET, still goes through the gate below.
    if method == "GET" && !is_token_protected(path) {
        if let Some(root) = &opts.static_root {
            if let Some(r) = serve_static(root, path, opts.spa_fallback) {
                return r;
            }
        }
    }
    if let Err(code) = crate::ws::check_upgrade_dev(&req, server, None, peer) {
        return Resp::err(code.as_u16(), code.canonical_reason().unwrap_or("denied"));
    }
    // Host-added JSON routes (`POST`/`PUT /api/...`, e.g. model-provider discovery and db-profile). Behind
    // the same bearer/Origin gate as everything else, only for POST/PUT on `/api/*` (the pressure route and
    // every GET stay with this router), and only for paths the hook claims; `None` falls through.
    if api_candidate {
        if let Some(api) = opts.api.clone() {
            let (m, p, b) = (method.to_string(), path.to_string(), body.to_vec());
            if let Some((status, v)) = tokio::task::spawn_blocking(move || api(&m, &p, &b)).await.ok().flatten() {
                return Resp::json(status, v);
            }
        }
    }
    // Mobile bridge: the shell asks whether the runtime is up before it connects (behind the gate above).
    if method == "POST" && path == "/api/mobile/runtime/ensure" {
        let alive = opts.runtime_ensure.as_ref().map(|f| f()).unwrap_or(true);
        return Resp::json(200, json!({"ok": true, "alive": alive, "serverPid": std::process::id()}));
    }
    if method == "POST" && path == "/api/mobile/power-settings" {
        let v: Option<serde_json::Value> = serde_json::from_slice(body).ok();
        let mode = match v.as_ref().and_then(|v| v.get("powerMode")).and_then(|x| x.as_str()) {
            Some(m @ ("performance" | "saver" | "balanced")) => m,
            _ => "balanced",
        };
        let turn_notifications = v.as_ref().and_then(|v| v.get("turnNotifications")).and_then(|x| x.as_bool()).unwrap_or(true);
        // Answered in band so the host can apply it from the response; this router stores nothing.
        return Resp::json(200, json!({"ok": true, "powerMode": mode, "turnNotifications": turn_notifications}));
    }
    // Permission timeout: the one setting the engine reads from `<files>/agent/settings.json`. One top-level
    // integer, read-modify-write, every other root key preserved (the same file carries `hooks`). Behind the same
    // bearer/Origin gate as every other `/api/*` route - no exemption.
    if method == "POST" && path == "/api/mobile/permission-timeout" {
        let Some(file) = opts.settings_file.as_ref() else {
            return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
            return Resp::json(400, json!({"ok": false, "fault": "proto.invalidPayload"}));
        };
        let requested = v.get("seconds").cloned().unwrap_or(serde_json::Value::Null);
        return match crate::settings_file::write_permission_timeout(file, &requested) {
            Ok(stored) => Resp::json(200, stored),
            Err((code, fault)) => Resp::json(code, fault),
        };
    }
    // AskUserQuestion auto-resolution: the question switch, in the same settings file and by the same rules.
    // The file is written FIRST and the running engine second: the file is what a restart reads, so a crash
    // between the two leaves the engine on the old value until the next start - it can never leave a countdown
    // running for a person who switched the feature off. Pending interactions live in memory and do not survive a
    // restart at all, so there is nothing to resurrect from the other side either.
    if method == "POST" && path == "/api/mobile/ask-auto-resolution" {
        let Some(file) = opts.settings_file.as_ref() else {
            return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
            return Resp::json(400, json!({"ok": false, "fault": "proto.invalidPayload"}));
        };
        let requested = v.get("enabled").cloned().unwrap_or(serde_json::Value::Null);
        return match crate::settings_file::write_ask_auto_resolution(file, &requested) {
            Ok(mut stored) => {
                let enabled = stored["enabled"]
                    .as_bool()
                    .unwrap_or(crate::settings_file::ASK_AUTO_RESOLUTION_DEFAULT);
                match opts.ask_auto_resolution.as_ref() {
                    Some(apply) => {
                        stored["applied"] = json!(true);
                        stored["snoozedInteractionCount"] = json!(apply(enabled));
                    }
                    None => stored["applied"] = json!(false),
                }
                Resp::json(200, stored)
            }
            Err((code, fault)) => Resp::json(code, fault),
        };
    }
    // 2P pool idle window: the same file and the same one-key rules. There is no apply hook here on purpose -
    // the worker reads the window at every idle check, so a write lands on the next request without anything
    // having to be told about it. `minutes: 0` means never close, and the response says so in words.
    if method == "POST" && path == "/api/mobile/db-pool-idle" {
        let Some(file) = opts.settings_file.as_ref() else {
            return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
            return Resp::json(400, json!({"ok": false, "fault": "proto.invalidPayload"}));
        };
        let requested = v.get("minutes").cloned().unwrap_or(serde_json::Value::Null);
        return match crate::settings_file::write_pool_idle(file, &requested) {
            Ok(stored) => Resp::json(200, stored),
            Err((code, fault)) => Resp::json(code, fault),
        };
    }
    // The person's own instructions: one markdown document, saved whole. The cap and the private atomic write live
    // in `crate::user_instructions`, so a caller that skips this editor still cannot store a file the CLI would
    // silently truncate, and a refused save leaves the previous document on disk.
    if method == "POST" && path == crate::user_instructions::PATH {
        let Some(file) = opts.user_instructions_file.as_ref() else {
            return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
        };
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
            return Resp::json(400, json!({"ok": false, "fault": "proto.invalidPayload"}));
        };
        let requested = v.get("content").cloned().unwrap_or(serde_json::Value::Null);
        return match crate::user_instructions::write_user_instructions(file, &requested) {
            Ok(stored) => Resp::json(200, stored),
            Err((code, fault)) => Resp::json(code, fault),
        };
    }
    if method == "POST" && path == "/api/mobile/notify-visibility" {
        let v: Option<serde_json::Value> = serde_json::from_slice(body).ok();
        let session = v
            .as_ref()
            .and_then(|v| v.get("sessionId"))
            .and_then(|x| x.as_str())
            .filter(|x| !x.is_empty() && x.len() <= 128)
            .map(|x| x.to_string());
        return Resp::json(200, json!({"ok": true, "sessionId": session}));
    }
    // Agent -> UI preview channel: the agent POSTs a path, every open EventSource tab opens it.
    if method == "POST" && path == "/api/v1/preview-open" {
        let v: Option<serde_json::Value> = serde_json::from_slice(body).ok();
        let Some(v) = v else { return Resp::err(400, "invalid JSON body") };
        let path = v.get("path").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if path.is_empty() {
            return Resp::err(400, "path is required");
        }
        // The reference stats the file and refuses a path that is not there, so the agent's 200 is a real
        // success signal.
        if std::fs::metadata(&path).is_err() {
            return Resp::err(404, "file not found");
        }
        let mut event = json!({"path": path});
        if let Some(t) = v.get("title").and_then(|x| x.as_str()).map(str::trim).filter(|t| !t.is_empty()) {
            event["title"] = json!(t);
        }
        let listeners = publish_preview(event);
        return Resp::json(200, json!({"ok": true, "listeners": listeners}));
    }
    // A POST/PUT that the hook did not claim is still not a route here.
    if api_candidate {
        return Resp::err(405, "method not allowed");
    }
    match path {
        // What the engine would actually use right now, and whether it came from the file or the 120 default.
        "/api/mobile/permission-timeout" => {
            let Some(file) = opts.settings_file.as_ref() else {
                return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
            };
            return Resp::json(200, crate::settings_file::read_permission_timeout(file));
        }
        // The question switch, read the same way: what the engine would use right now and where it came from.
        "/api/mobile/ask-auto-resolution" => {
            let Some(file) = opts.settings_file.as_ref() else {
                return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
            };
            return Resp::json(200, crate::settings_file::read_ask_auto_resolution(file));
        }
        // The 2P pool's idle window, read the same way: what the worker would use right now and where it came from.
        "/api/mobile/db-pool-idle" => {
            let Some(file) = opts.settings_file.as_ref() else {
                return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
            };
            return Resp::json(200, crate::settings_file::read_pool_idle(file));
        }
        // The instructions document, read as it stands: a missing file is an empty document, a read that failed is
        // a 500 the editor turns into a retry - never an empty baseline it could then save over.
        crate::user_instructions::PATH => {
            let Some(file) = opts.user_instructions_file.as_ref() else {
                return Resp::json(503, json!({"ok": false, "fault": "settings.notWired"}));
            };
            return match crate::user_instructions::read_user_instructions(file) {
                Ok(doc) => Resp::json(200, doc),
                Err((code, fault)) => Resp::json(code, fault),
            };
        }
        // Device pressure signal (MainActivity: onTrimMemory RUNNING_LOW/CRITICAL and the thermal listener
        // MODERATE+, throttled to one call per 10 s, bearer attached). Behind the same bearer/Origin gate as
        // everything else on this listener - it is the authenticated user's own device talking.
        PRESSURE_PATH => {
            let Some(sink) = opts.pressure.as_ref() else {
                log::info!(target: "REEV", "REEV_PRESSURE off reason=noSink"); // logcat marker
                return Resp::err(503, "pressure sink not configured");
            };
            let level = serde_json::from_slice::<serde_json::Value>(body)
                .ok()
                .and_then(|v| v.get("level").and_then(|l| l.as_str()).map(str::to_string))
                .filter(|l| PRESSURE_LEVELS.contains(&l.as_str()))
                .unwrap_or_else(|| "running_low".to_string());
            let (reclaimed, bytes) = sink(&level);
            log::info!(target: "REEV", "REEV_PRESSURE level={level} reclaimed={reclaimed} bytes={bytes}"); // logcat marker
            return Resp::json(200, json!({
                "ok": true, "level": level, "reclaimed": reclaimed,
                "memoryReleased": bytes > 0, "bytesReleased": bytes,
            }));
        }
        // A GET on the preview channel is not a route: the POST above publishes, the stream below reads.
        "/api/v1/preview-open" => Resp::err(405, "method not allowed"),
        p if p.starts_with("/api/v1/plugin-sandbox/") => Resp::err(404, "sandbox not found"),
        // Progress file written by the CLI while a plugin install runs; missing means idle.
        "/api/v1/plugin-install-progress" => {
            let file = opts.cache_dir.as_ref().map(|d| d.join("cli").join("plugins").join("install-progress.json"));
            let body = file
                .and_then(|f| std::fs::read_to_string(f).ok())
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .unwrap_or_else(|| json!({"phase": "idle"}));
            Resp::json(200, body)
        }
        // docx/xlsx/pptx -> HTML. This host has no converter: it answers with an honest "unavailable" page (200,
        // same shape as the reference's converter-failure page) instead of pretending the document rendered.
        "/api/v1/office-preview" => {
            let p = q("path").unwrap_or_default().trim().to_string();
            if p.is_empty() || office_kind(&p).is_none() {
                return Resp::err(400, "path with office extension is required");
            }
            if !office_path_allowed(&p, opts) {
                return Resp::err(403, "path outside workspace roots");
            }
            Resp::html(
                b"<!doctype html><html><body style=\"font-family:system-ui;margin:16px\"><p>Office preview is unavailable: this host has no document converter.</p><p style=\"opacity:.65;font-size:12px\">Open the file in the in-app viewer instead.</p></body></html>".to_vec(),
                &[("cache-control", "no-store")],
            )
        }
        "/api/v1/workspace-html" => {
            let (p, o) = (q("path").unwrap_or_default().trim().to_string(), opts.clone());
            tokio::task::spawn_blocking(move || workspace_html(&p, &o)).await.unwrap_or_else(|_| Resp::err(500, "internal"))
        }
        "/api/v1/webview-proxy" => {
            let (u, o) = (q("u").unwrap_or_default().trim().to_string(), opts.clone());
            let lang = req.headers().get("accept-language").and_then(|v| v.to_str().ok()).map(String::from);
            tokio::task::spawn_blocking(move || webview_proxy(&u, lang, &o)).await.unwrap_or_else(|_| Resp::err(500, "internal"))
        }
        _ => Resp::err(404, "not found"),
    }
}

/// `/api/server-info` payload. Deliberately small: the reference shape also carries workspaces, compatibility
/// and os identity, and neither the readiness probe nor the Java boot path reads any of it.
fn server_info() -> serde_json::Value {
    json!({
        "serverId": "reev-hub",
        "version": env!("CARGO_PKG_VERSION"),
        "protocolVersion": crate::PROTOCOL_VERSION,
        "authRequired": true,
        "capabilities": { "websocketRpc": true },
    })
}

/// Paths the reference server keeps behind the bearer token: `/ws`, `/ws/*`, `/api/*`.
fn is_token_protected(path: &str) -> bool {
    path == "/ws" || path.starts_with("/ws/") || path.starts_with("/api/")
}

/// Percent-decode a request path. `None` when the bytes are not UTF-8 (nothing to serve).
fn percent_decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| -> Option<u8> {
                match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                }
            };
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Windows drive-qualified path (`Z:/x`, `Z:\x`, `Z:x`): never resolved against the static root.
fn is_drive_qualified(rel: &str) -> bool {
    let b = rel.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

/// Port of the reference `resolveStaticFile`: `/` maps to `index.html`, a real file is served as
/// itself, a directory serves its own `index.html`, and an unknown path falls back to the SPA
/// entry unless it is token-protected. Escapes (`..`, symlinks, drive paths) resolve to `None`.
pub fn resolve_static_file(root: &Path, pathname: &str, spa_fallback: bool) -> Option<PathBuf> {
    let root = lexical(root);
    let normalized = if pathname == "/" { "/index.html" } else { pathname };
    let decoded = percent_decode(normalized)?;
    if decoded.contains('\0') {
        return None;
    }
    let rel = decoded.trim_start_matches('/');
    if is_drive_qualified(rel) {
        return None;
    }
    let candidate = lexical(&root.join(rel));
    if !candidate.starts_with(&root) {
        return None;
    }
    if let Ok(meta) = std::fs::metadata(&candidate) {
        // A symlink inside the root can still point outside it: check the canonical target too.
        let real = std::fs::canonicalize(&candidate).unwrap_or_else(|_| candidate.clone());
        let real_root = std::fs::canonicalize(&root).unwrap_or_else(|_| root.clone());
        if !real.starts_with(&real_root) {
            return None;
        }
        if meta.is_dir() {
            let idx = real.join("index.html");
            return idx.is_file().then_some(idx);
        }
        if meta.is_file() {
            return Some(real);
        }
    }
    if !spa_fallback || is_token_protected(pathname) {
        return None;
    }
    let index = root.join("index.html");
    index.is_file().then_some(index)
}

/// Content types the reference server maps; anything else is `application/octet-stream`.
fn static_content_type(path: &Path) -> &'static str {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "css" => "text/css; charset=utf-8",
        "gif" => "image/gif",
        "html" => "text/html; charset=utf-8",
        "ico" => "image/x-icon",
        "jpg" | "jpeg" => "image/jpeg",
        "js" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "png" => "image/png",
        "svg" => "image/svg+xml",
        "txt" => "text/plain; charset=utf-8",
        "wasm" => "application/wasm",
        "webp" => "image/webp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "eot" => "application/vnd.ms-fontobject",
        "mjs" => "text/javascript; charset=utf-8",
        "webmanifest" => "application/manifest+json; charset=utf-8",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

fn serve_static(root: &Path, pathname: &str, spa_fallback: bool) -> Option<Resp> {
    let file = resolve_static_file(root, pathname, spa_fallback)?;
    let meta = std::fs::metadata(&file).ok()?;
    if meta.len() > MAX_STATIC_BYTES {
        return None;
    }
    let body = std::fs::read(&file).ok()?;
    let is_index = file.file_name().and_then(|n| n.to_str()) == Some("index.html");
    Some(Resp {
        status: 200,
        headers: vec![
            ("content-type".into(), static_content_type(&file).into()),
            // Hashed asset names never change; the entry document must always be revalidated.
            (
                "cache-control".into(),
                if is_index { "no-cache".into() } else { "public, max-age=31536000, immutable".into() },
            ),
            ("x-content-type-options".into(), "nosniff".into()),
        ],
        body,
    })
}

/// Open `EventSource` subscribers waiting for `/api/v1/preview-open` events.
fn preview_waiters() -> &'static std::sync::Mutex<Vec<std::sync::mpsc::Sender<serde_json::Value>>> {
    static W: std::sync::OnceLock<std::sync::Mutex<Vec<std::sync::mpsc::Sender<serde_json::Value>>>> = std::sync::OnceLock::new();
    W.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// Fan an event out to every open subscriber; returns how many were open before the send.
pub fn publish_preview(event: serde_json::Value) -> usize {
    let mut w = preview_waiters().lock().unwrap();
    let before = w.len();
    w.retain(|tx| tx.send(event.clone()).is_ok());
    before
}

pub fn subscribe_preview() -> std::sync::mpsc::Receiver<serde_json::Value> {
    let (tx, rx) = std::sync::mpsc::channel();
    preview_waiters().lock().unwrap().push(tx);
    rx
}

/// Bearer/Origin gate for the one route that cannot go through the buffered path. Same check as every other
/// `/api/*` path; only the answer path differs (a plain response instead of a stream).
fn gate_ok(head: &str, server: &ServerConfig, peer: &str) -> Result<(), u16> {
    let mut lines = head.split("\r\n");
    lines.next();
    let mut rb = tokio_tungstenite::tungstenite::http::Request::builder().method("GET").uri("/");
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            rb = rb.header(k.trim(), v.trim());
        }
    }
    let Ok(req) = rb.body(()) else { return Err(400) };
    crate::ws::check_upgrade_dev(&req, server, None, peer).map(|_| ()).map_err(|c| c.as_u16())
}

/// `GET /api/v1/preview-events`: text/event-stream, one `data:` line per preview-open, a comment every 15s so a
/// dead peer is noticed. Ends when the client goes away.
async fn serve_preview_events(stream: &mut TcpStream) {
    let head = b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\ncache-control: no-store\r\nconnection: keep-alive\r\n\r\n: connected\n\n";
    if stream.write_all(head).await.is_err() {
        return;
    }
    let rx = subscribe_preview();
    // One blocking thread owns the std receiver; the connection loop waits on a tokio channel.
    let (tx, mut events) = tokio::sync::mpsc::unbounded_channel::<Option<serde_json::Value>>();
    std::thread::spawn(move || loop {
        match rx.recv() {
            Ok(v) => {
                if tx.send(Some(v)).is_err() {
                    break;
                }
            }
            Err(_) => {
                let _ = tx.send(None);
                break;
            }
        }
    });
    loop {
        let frame = match tokio::time::timeout(Duration::from_secs(15), events.recv()).await {
            Ok(Some(Some(event))) => format!("data: {event}\n\n"),
            Ok(Some(None)) | Ok(None) => break,
            Err(_) => ": keepalive\n\n".to_string(),
        };
        if stream.write_all(frame.as_bytes()).await.is_err() {
            break;
        }
    }
    let _ = stream.shutdown().await;
}

/// Office extensions the preview route accepts, mapped to the converter kind.
fn office_kind(path: &str) -> Option<&'static str> {
    let ext = Path::new(path).extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
    match ext.as_str() {
        "docx" | "doc" | "odt" | "rtf" => Some("writer"),
        "xlsx" | "xls" | "ods" | "csv" => Some("calc"),
        "pptx" | "ppt" | "odp" => Some("impress"),
        _ => None,
    }
}

/// Office files are only read from the workspace roots (same allow-list as HTML previews).
fn office_path_allowed(path: &str, opts: &HttpOptions) -> bool {
    if !path.starts_with('/') {
        return false;
    }
    let c = canon(Path::new(path));
    opts.roots.iter().any(|r| c.starts_with(canon(r))) || is_removable(path)
}

/// Lexically resolve `.` and `..` so a missing file cannot escape a root through `..`.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            o => out.push(o.as_os_str()),
        }
    }
    out
}
fn canon(p: &Path) -> PathBuf {
    let l = lexical(p);
    std::fs::canonicalize(&l).unwrap_or(l)
}

/// Removable-media roots always allowed next to the workspace roots.
const REMOVABLE_ROOTS: [&str; 2] = ["/sdcard", "/storage"];

fn is_removable(path: &str) -> bool {
    let l = lexical(Path::new(path));
    REMOVABLE_ROOTS.iter().any(|r| l.starts_with(r) && l != Path::new(r))
}

/// Canonical-target check: does `real` (already canonicalized) stay inside one of the bases?
fn resolved_within(real: &Path, bases: &[&str]) -> bool {
    bases.iter().any(|b| real.starts_with(canon(Path::new(b))))
}

pub fn is_allowed_html_path(path: &str, opts: &HttpOptions) -> bool {
    if !path.to_ascii_lowercase().ends_with(".html") || !path.starts_with('/') {
        return false;
    }
    let c = canon(Path::new(path));
    if opts.all_roots().iter().any(|r| {
        let r = canon(r);
        c.starts_with(&r)
    }) {
        return true;
    }
    is_removable(path)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn cache_path(requested: &str, opts: &HttpOptions) -> Option<PathBuf> {
    let dir = opts.cache_dir.as_ref()?.join("artifact-cache");
    let h = Sha256::digest(requested.as_bytes());
    let hex: String = h.iter().map(|b| format!("{b:02x}")).collect();
    let base = Path::new(requested).file_name().and_then(|s| s.to_str()).unwrap_or("index.html");
    Some(dir.join(format!("{}-{}", &hex[..24], base)))
}

pub fn workspace_html(requested: &str, opts: &HttpOptions) -> Resp {
    if requested.is_empty() {
        return Resp::err(400, "path is required");
    }
    if !is_allowed_html_path(requested, opts) {
        return Resp::err(403, "path outside workspace roots");
    }
    let real = canon(Path::new(requested));
    // F9: the removable-media allowance above is lexical (canonical roots cannot cover
    // Android's /sdcard -> /storage symlink chain in every environment). When the file
    // exists, canonicalize resolved it; that target must still sit under a removable root,
    // or a symlink inside /sdcard could point the read anywhere on disk.
    let root_allowed = opts.all_roots().iter().any(|r| real.starts_with(canon(r)));
    if !root_allowed && is_removable(requested) {
        let lex = lexical(Path::new(requested));
        if real != lex && !resolved_within(&real, &REMOVABLE_ROOTS) {
            return Resp::err(403, "path outside workspace roots");
        }
    }
    // Bounded read: the length limit is enforced while reading, not from metadata, so a
    // swapped or still-growing file cannot exceed it (TOCTOU on metadata().len()).
    use std::io::Read as _;
    let read = std::fs::File::open(&real)
        .map_err(|e| e.to_string())
        .and_then(|f| {
            let mut b = Vec::new();
            f.take(MAX_HTML_FILE_BYTES + 1).read_to_end(&mut b).map_err(|e| e.to_string())?;
            if b.len() as u64 > MAX_HTML_FILE_BYTES { Err("not a file or too large".to_string()) } else { Ok(b) }
        });
    match read {
        Ok(bytes) => {
            if let Some(c) = cache_path(requested, opts) {
                if let Some(d) = c.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                let _ = std::fs::write(c, &bytes);
            }
            // served as is (no script injection) but sandboxed: an opaque origin cannot reach hub routes (F5)
            Resp::html(bytes, &[("content-security-policy", "sandbox allow-scripts allow-forms allow-popups"), ("x-content-type-options", "nosniff"), ("referrer-policy", "no-referrer")])
        }
        Err(reason) => {
            if let Some(b) = cache_path(requested, opts).and_then(|c| std::fs::read(c).ok()) {
                return Resp::html(b, &[("x-reev-artifact-stale", "1")]);
            }
            let reason: String = reason.chars().take(160).collect();
            let page = format!(
                "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Preview unavailable</title><style>body{{font-family:system-ui;margin:24px;color:#eee;background:#141414}}code{{display:block;margin:10px 0;padding:10px;border-radius:8px;background:#1f1f1f;font-size:12px;word-break:break-all;user-select:all}}p{{line-height:1.6}}</style></head><body><h2 style=\"margin-top:0\">Preview unavailable</h2><p>The file is no longer at its original path (temporary workspaces are recreated). Ask the agent to regenerate it, then open the new preview.</p><code>{}</code><p style=\"opacity:.65;font-size:12px\">{}</p></body></html>",
                esc(requested),
                esc(&reason)
            );
            Resp::html(page.into_bytes(), &[])
        }
    }
}

fn blocked_host(host: &str) -> bool {
    reev_services::net_guard::blocked_host_literal(host)
}
fn private_ip(ip: IpAddr) -> bool {
    reev_services::net_guard::is_blocked_ip(ip)
}

/// Reject a URL whose host (or any address it resolves to) is local or private.
fn check_target(u: &url::Url, opts: &HttpOptions) -> Result<(), Resp> {
    if opts.allow_private_hosts {
        return Ok(());
    }
    let host = u.host_str().unwrap_or("");
    if blocked_host(host) {
        return Err(Resp::err(403, "blocked host"));
    }
    let port = u.port_or_known_default().unwrap_or(80);
    if let Ok(addrs) = (host.trim_matches(|c| c == '[' || c == ']'), port).to_socket_addrs() {
        if addrs.into_iter().any(|a| private_ip(a.ip())) {
            return Err(Resp::err(403, "blocked host"));
        }
    }
    Ok(())
}

struct Upstream {
    content_type: String,
    status: u16,
    final_url: String,
    body: Vec<u8>,
}

fn fetch(start: &url::Url, lang: &str, opts: &HttpOptions) -> Result<Upstream, Result<Resp, String>> {
    // F4: connect only to addresses the guarded resolver verified (single lookup, no rebinding window).
    let b = ureq::AgentBuilder::new().redirects(0).timeout(PROXY_TIMEOUT).resolver(reev_services::net_guard::GuardedResolver { allow_private: opts.allow_private_hosts, allow_local: vec![] });
    let agent = b.build();
    let mut cur = start.clone();
    for _ in 0..=5 {
        check_target(&cur, opts).map_err(Ok)?;
        let r = agent
            .get(cur.as_str())
            .set("user-agent", "Mozilla/5.0 (Linux; Android 13) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124 Mobile Safari/537.36")
            .set("accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
            .set("accept-language", lang)
            .call();
        let resp = match r {
            Ok(r) => r,
            Err(ureq::Error::Status(_, r)) => r,
            Err(e) => return Err(Err(e.to_string())),
        };
        let status = resp.status();
        if (300..400).contains(&status) {
            if let Some(loc) = resp.header("location") {
                match cur.join(loc) {
                    Ok(n) if matches!(n.scheme(), "http" | "https") => {
                        cur = n;
                        continue;
                    }
                    _ => return Err(Ok(Resp::err(502, "bad redirect"))),
                }
            }
        }
        let content_type = resp.header("content-type").unwrap_or("application/octet-stream").to_string();
        let mut body = Vec::new();
        use std::io::Read;
        resp.into_reader().take(PROXY_MAX_RESPONSE_BYTES as u64 + 1).read_to_end(&mut body).map_err(|e| Err(e.to_string()))?;
        if body.len() > PROXY_MAX_RESPONSE_BYTES {
            return Err(Err("response too large".into()));
        }
        return Ok(Upstream { content_type, status, final_url: cur.to_string(), body });
    }
    Err(Err("too many redirects".into()))
}

pub fn webview_proxy(raw: &str, lang: Option<String>, opts: &HttpOptions) -> Resp {
    let Ok(target) = url::Url::parse(raw) else { return Resp::err(400, "invalid url") };
    if !matches!(target.scheme(), "http" | "https") {
        return Resp::err(400, "only http/https");
    }
    if let Err(r) = check_target(&target, opts) {
        return r;
    }
    let lang = lang.unwrap_or_else(|| "en-US,en;q=0.9,ar;q=0.8".into());
    let up = match fetch(&target, &lang, opts) {
        Ok(u) => u,
        Err(Ok(r)) => return r,
        Err(Err(detail)) => return Resp::json(502, json!({"error": "upstream fetch failed", "detail": detail})),
    };
    if !up.content_type.to_ascii_lowercase().contains("text/html") {
        return Resp {
            status: up.status,
            headers: vec![("content-type".into(), up.content_type), ("cache-control".into(), "no-store".into())],
            body: up.body,
        };
    }
    let html = String::from_utf8_lossy(&up.body).to_string();
    if html.len() > PROXY_MAX_HTML_BYTES {
        return Resp::err(502, "page too large");
    }
    let final_url = if up.final_url.starts_with("http://") || up.final_url.starts_with("https://") { up.final_url.clone() } else { target.to_string() };
    // 1) absolute <a>/href links go through the proxy (before <base> is injected)
    let href = regex::Regex::new(r#"(?i)(\shref=)(["'])(https?://[^"'\s>]+)(["'])"#).unwrap();
    let mut body = href
        .replace_all(&html, |c: &regex::Captures| {
            if c[2] != c[4] {
                return c[0].to_string();
            }
            let enc: String = url::form_urlencoded::byte_serialize(c[3].as_bytes()).collect();
            format!("{}{}/api/v1/webview-proxy?u={}{}", &c[1], &c[2], enc, &c[4])
        })
        .to_string();
    // 2) <base> so relative resources load from the origin
    let base = format!("<base href=\"{}\">", final_url.replace('"', "&quot;"));
    let head = regex::Regex::new(r"(?i)<head[^>]*>").unwrap();
    body = if let Some(m) = head.find(&body) {
        format!("{}{}{}", &body[..m.end()], base, &body[m.end()..])
    } else {
        format!("{base}{body}")
    };
    // X-Frame-Options / CSP are not forwarded: the response is built from scratch.
    Resp {
        status: 200,
        headers: vec![
            ("content-type".into(), "text/html; charset=utf-8".into()),
            ("cache-control".into(), "no-store".into()),
            ("x-reev-proxy-final-url".into(), final_url),
        ],
        body: body.into_bytes(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolved_within_confines_canonical_targets() {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().join("base");
        let outside = t.path().join("outside");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(base.join("ok.html"), "x").unwrap();
        std::fs::write(outside.join("secret.html"), "y").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.join("secret.html"), base.join("link.html")).unwrap();
        let bases = [base.to_string_lossy().into_owned()];
        // a real file inside the base resolves inside
        assert!(resolved_within(&canon(&base.join("ok.html")), &bases.iter().map(String::as_str).collect::<Vec<_>>()));
        // a symlink inside the base resolves OUTSIDE and is caught
        #[cfg(unix)]
        assert!(!resolved_within(&canon(&base.join("link.html")), &bases.iter().map(String::as_str).collect::<Vec<_>>()));
    }

    fn static_tree() -> tempfile::TempDir {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("web");
        std::fs::create_dir_all(root.join("assets")).unwrap();
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("index.html"), "<!doctype html><title>reev</title>").unwrap();
        std::fs::write(root.join("assets/app.js"), "console.log(1)").unwrap();
        std::fs::write(root.join("docs/index.html"), "docs index").unwrap();
        std::fs::write(t.path().join("secret.txt"), "secret").unwrap();
        std::fs::create_dir_all(t.path().join("outside")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(t.path().join("secret.txt"), root.join("link.txt")).unwrap();
        t
    }

    #[test]
    fn static_resolution_matches_the_reference() {
        let t = static_tree();
        let root = t.path().join("web");
        // `/` is the entry document
        assert_eq!(resolve_static_file(&root, "/", true), Some(root.join("index.html")));
        assert_eq!(resolve_static_file(&root, "/index.html", true), Some(root.join("index.html")));
        // a real file is served as itself
        assert_eq!(resolve_static_file(&root, "/assets/app.js", true), Some(root.join("assets/app.js")));
        // a directory serves its own index
        assert_eq!(resolve_static_file(&root, "/docs", true), Some(root.join("docs/index.html")));
        // unknown non-API path falls back to the SPA entry (the reference has no extension test)
        assert_eq!(resolve_static_file(&root, "/settings/models", true), Some(root.join("index.html")));
        assert_eq!(resolve_static_file(&root, "/assets/missing.js", true), Some(root.join("index.html")));
        // SPA fallback off
        assert_eq!(resolve_static_file(&root, "/settings/models", false), None);
        // token-protected paths never fall back
        assert_eq!(resolve_static_file(&root, "/api/v1/nope", true), None);
        assert_eq!(resolve_static_file(&root, "/ws/nope", true), None);
        // traversal and escapes are refused, not redirected to index
        assert_eq!(resolve_static_file(&root, "/../secret.txt", true), None);
        assert_eq!(resolve_static_file(&root, "/%2e%2e/secret.txt", true), None);
        assert_eq!(resolve_static_file(&root, "/assets/../../secret.txt", true), None);
        assert_eq!(resolve_static_file(&root, "/%00index.html", true), None);
        assert_eq!(resolve_static_file(&root, "/C:/windows/win.ini", true), None);
        // a symlink inside the root that points outside is refused
        #[cfg(unix)]
        assert_eq!(resolve_static_file(&root, "/link.txt", true), None);
    }

    #[test]
    fn static_content_types_cover_the_bundle() {
        assert_eq!(static_content_type(Path::new("a/index.html")), "text/html; charset=utf-8");
        assert_eq!(static_content_type(Path::new("a/app.js")), "text/javascript; charset=utf-8");
        assert_eq!(static_content_type(Path::new("a/app.mjs")), "text/javascript; charset=utf-8");
        assert_eq!(static_content_type(Path::new("a/app.css")), "text/css; charset=utf-8");
        assert_eq!(static_content_type(Path::new("a/f.woff2")), "font/woff2");
        assert_eq!(static_content_type(Path::new("a/s.wasm")), "application/wasm");
        assert_eq!(static_content_type(Path::new("a/x.map")), "application/json; charset=utf-8");
        assert_eq!(static_content_type(Path::new("a/blob.bin")), "application/octet-stream");
    }

    #[test]
    fn is_removable_is_component_wise() {
        assert!(is_removable("/sdcard/a.html"));
        assert!(is_removable("/storage/x/y.html"));
        assert!(!is_removable("/sdcard"));
        assert!(!is_removable("/sdcardx/a.html"));
        assert!(!is_removable("/work/sdcard/a.html"));
        // lexical .. cannot escape the prefix check into a different root
        assert!(is_removable("/sdcard/../sdcard/a.html"));
        assert!(!is_removable("/sdcard/../etc/a.html"));
    }
}

mod oauth_route_tests {
    use super::*;
    use crate::handshake::HostCapabilities;
    use std::collections::HashMap;
    use std::sync::Arc;

    fn server() -> ServerConfig {
        ServerConfig {
            token: Arc::new("deadbeef".into()),
            allowed_origins: vec![],
            allow_missing_origin: true,
            allowed_hosts: vec![],
            host_caps: HostCapabilities {
                native_dialogs: false, local_terminal: true, binary_frames: false,
                compression: "none".into(), workspace_hook_review: None,
                independent_plan_state: None, workflow_run_deltas: None, history_first: None,
            },
            auth_rate: None,
        }
    }

    #[tokio::test]
    async fn oauth_callback_route_bypasses_bearer_and_handles_result() {
        let mut opts = HttpOptions::default();
        opts.oauth_callback = Some(Arc::new(|params: HashMap<String, String>| {
            if params.get("state").map(String::as_str) == Some("ok-state") {
                Ok("authorized".to_string())
            } else {
                Err("state mismatch".to_string())
            }
        }));
        // success: 200 without an Authorization header (the browser redirect carries none)
        let ok = handle_head("GET /oauth/mcp/callback?state=ok-state&code=c1 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", &server(), &opts, "127.0.0.1").await;
        assert_eq!(ok.status, 200);
        assert!(String::from_utf8_lossy(&ok.body).contains("authorized"));
        assert_eq!(ok.headers.iter().find(|(k, _)| k == "content-type").map(|(_, v)| v.as_str()), Some("text/html; charset=utf-8"));
        // bad state: 400
        let bad = handle_head("GET /oauth/mcp/callback?state=nope HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", &server(), &opts, "127.0.0.1").await;
        assert_eq!(bad.status, 400);
        // route unknown when no callback is wired
        let none_opts = HttpOptions::default();
        let r404 = handle_head("GET /oauth/mcp/callback?state=ok-state HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", &server(), &none_opts, "127.0.0.1").await;
        assert_eq!(r404.status, 404);
        // other paths still behind the bearer gate
        let gated = handle_head("GET /api/v1/workspace-html?path=/tmp HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n", &server(), &opts, "127.0.0.1").await;
        assert_eq!(gated.status, 401);
    }
}
