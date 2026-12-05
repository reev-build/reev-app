//! Remote MCP: streamable-HTTP and legacy SSE transports, OAuth (client-credentials, authorization-code + PKCE,
//! refresh), resources/prompts, and server test (`McpTestResult`). Blocking `ureq`, no async runtime.
use crate::mcp_client::{ConnectError, ConnectPhase, McpClient, McpErr, McpErrKind, McpTransport, NotificationHandler, PROTOCOL_VERSION};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, McpErr>>>>>;

// ------------------------------------------------------------------ helpers
pub fn url_encode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{b:02X}")) }
    }
    o
}
pub fn form(pairs: &[(&str, &str)]) -> String { pairs.iter().map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v))).collect::<Vec<_>>().join("&") }

pub fn b64url(bytes: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut o = String::new();
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        if c.len() > 1 { o.push(T[(n >> 6) as usize & 63] as char) }
        if c.len() > 2 { o.push(T[n as usize & 63] as char) }
    }
    o
}
/// PKCE S256 challenge for a verifier.
pub fn pkce_challenge(verifier: &str) -> String { b64url(&Sha256::digest(verifier.as_bytes())) }

fn resolve(base: &str, target: &str) -> String {
    if target.starts_with("http://") || target.starts_with("https://") { return target.to_string() }
    let scheme_end = base.find("://").map(|i| i + 3).unwrap_or(0);
    let origin_end = base[scheme_end..].find('/').map(|i| i + scheme_end).unwrap_or(base.len());
    if target.starts_with('/') { return format!("{}{}", &base[..origin_end], target) }
    let dir = base.rfind('/').filter(|i| *i >= origin_end).map(|i| &base[..=i]).unwrap_or(&base[..origin_end]);
    format!("{}{}{}", dir, if dir.ends_with('/') { "" } else { "/" }, target)
}

/// Read SSE events: `(event, data)` for each blank-line terminated block. Stops when `f` returns false or EOF.
fn read_sse<R: std::io::Read>(r: R, mut f: impl FnMut(&str, &str) -> bool) {
    let (mut ev, mut data) = (String::new(), String::new());
    for line in BufReader::new(r).lines() {
        let Ok(line) = line else { break };
        if line.is_empty() {
            if !data.is_empty() || !ev.is_empty() {
                let e = if ev.is_empty() { "message" } else { &ev };
                if !f(e, data.trim_end_matches('\n')) { return }
            }
            ev.clear();
            data.clear();
        } else if let Some(v) = line.strip_prefix("event:") { ev = v.trim().to_string() }
        else if let Some(v) = line.strip_prefix("data:") { data.push_str(v.strip_prefix(' ').unwrap_or(v)); data.push('\n') }
    }
}

fn rpc_result(v: &Value) -> Result<Value, McpErr> {
    match v.get("error") {
        Some(e) => Err(McpErr::rpc(e.get("message").and_then(Value::as_str).unwrap_or("MCP error"))),
        None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
    }
}

// ------------------------------------------------------------------ OAuth
#[derive(Debug, Clone, Default)]
pub struct OAuthConfig { pub token_url: String, pub client_id: String, pub client_secret: Option<String>, pub scope: Option<String>, pub grant: String, pub auth_url: Option<String> }

impl OAuthConfig {
    /// From a server config: `oauth: {tokenUrl, clientId, clientSecret, scope, grantType, authorizationUrl}`.
    pub fn from_server(cfg: &Value) -> Option<Self> {
        let o = cfg.get("oauth")?;
        let g = |k: &str| o.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
        Some(Self { token_url: g("tokenUrl")?, client_id: g("clientId")?, client_secret: g("clientSecret"), scope: g("scope"),
            grant: g("grantType").unwrap_or_else(|| "client_credentials".into()), auth_url: g("authorizationUrl") })
    }
}

pub struct TokenSource {
    cfg: OAuthConfig,
    agent: ureq::Agent,
    state: Mutex<(Option<String>, Option<Instant>, Option<String>)>, // access, expiry, refresh
}

impl TokenSource {
    pub fn new(cfg: OAuthConfig) -> Self {
        Self { cfg, agent: ureq::AgentBuilder::new().timeout(Duration::from_secs(30)).build(), state: Mutex::new((None, None, None)) }
    }
    /// Preload tokens obtained elsewhere (e.g. a stored refresh token).
    pub fn set_tokens(&self, access: Option<String>, refresh: Option<String>, ttl: Option<Duration>) {
        *crate::lock_recover(&self.state) = (access, ttl.map(|t| Instant::now() + t), refresh);
    }
    pub fn invalidate(&self) { let mut s = crate::lock_recover(&self.state); s.0 = None; s.1 = None; }

    fn post_token(&self, pairs: &[(&str, &str)]) -> Result<(), String> {
        let mut p: Vec<(&str, &str)> = pairs.to_vec();
        p.push(("client_id", &self.cfg.client_id));
        if let Some(s) = &self.cfg.client_secret { p.push(("client_secret", s)) }
        let r = self.agent.post(&self.cfg.token_url).set("Content-Type", "application/x-www-form-urlencoded").set("Accept", "application/json")
            .send_string(&form(&p)).map_err(|e| format!("token request failed: {e}"))?;
        let v: Value = serde_json::from_reader(r.into_reader()).map_err(|e| format!("bad token response: {e}"))?;
        let access = v.get("access_token").and_then(Value::as_str).ok_or("token response has no access_token")?.to_string();
        let ttl = v.get("expires_in").and_then(Value::as_u64).map(|s| Duration::from_secs(s.saturating_sub(30)));
        let mut st = crate::lock_recover(&self.state);
        st.0 = Some(access);
        st.1 = ttl.map(|t| Instant::now() + t);
        if let Some(r) = v.get("refresh_token").and_then(Value::as_str) { st.2 = Some(r.to_string()) }
        Ok(())
    }

    /// A valid access token; fetches or refreshes when missing or expired.
    pub fn token(&self) -> Result<String, String> {
        {
            let st = crate::lock_recover(&self.state);
            if let (Some(t), exp) = (&st.0, st.1) { if exp.is_none_or(|e| Instant::now() < e) { return Ok(t.clone()) } }
        }
        let refresh = crate::lock_recover(&self.state).2.clone();
        if let Some(r) = refresh {
            if self.post_token(&[("grant_type", "refresh_token"), ("refresh_token", &r)]).is_ok() { return self.token_cached() }
        }
        if self.cfg.grant == "client_credentials" {
            let mut p = vec![("grant_type", "client_credentials")];
            if let Some(s) = &self.cfg.scope { p.push(("scope", s)) }
            self.post_token(&p)?;
            return self.token_cached();
        }
        Err("authorization required: complete the OAuth sign-in".into())
    }
    fn token_cached(&self) -> Result<String, String> { crate::lock_recover(&self.state).0.clone().ok_or_else(|| "no token".into()) }

    /// Authorization-code flow step 1: the URL to open in the browser (PKCE S256).
    pub fn authorization_url(&self, redirect_uri: &str, state: &str, verifier: &str) -> Result<String, String> {
        let base = self.cfg.auth_url.as_deref().ok_or("authorizationUrl missing")?;
        let ch = pkce_challenge(verifier);
        let mut p = vec![("response_type", "code"), ("client_id", self.cfg.client_id.as_str()), ("redirect_uri", redirect_uri), ("state", state), ("code_challenge", ch.as_str()), ("code_challenge_method", "S256")];
        if let Some(s) = &self.cfg.scope { p.push(("scope", s)) }
        Ok(format!("{base}{}{}", if base.contains('?') { "&" } else { "?" }, form(&p)))
    }
    /// Step 2: exchange the code (+ verifier) for tokens.
    pub fn exchange_code(&self, code: &str, verifier: &str, redirect_uri: &str) -> Result<(), String> {
        self.post_token(&[("grant_type", "authorization_code"), ("code", code), ("code_verifier", verifier), ("redirect_uri", redirect_uri)])
    }
    pub fn refresh_token(&self) -> Option<String> { crate::lock_recover(&self.state).2.clone() }
    /// The cached access token, valid or not (persistence after exchange_code).
    pub fn access_token(&self) -> Option<String> { crate::lock_recover(&self.state).0.clone() }
}

// ------------------------------------------------------------------ streamable HTTP
pub struct HttpTransport {
    url: String,
    headers: Vec<(String, String)>,
    agent: ureq::Agent,
    session: Mutex<Option<String>>,
    next: AtomicU64,
    auth: Option<Arc<TokenSource>>,
}

impl HttpTransport {
    pub fn new(url: &str, headers: Vec<(String, String)>, auth: Option<Arc<TokenSource>>) -> Self {
        Self { url: url.into(), headers, agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).build(), session: Mutex::new(None), next: AtomicU64::new(1), auth }
    }
    fn post(&self, body: &Value, timeout: Duration) -> Result<ureq::Response, McpErr> {
        for attempt in 0..2 {
            let mut req = self.agent.post(&self.url).timeout(timeout).set("Content-Type", "application/json")
                .set("Accept", "application/json, text/event-stream").set("MCP-Protocol-Version", PROTOCOL_VERSION);
            for (k, v) in &self.headers { req = req.set(k, v) }
            if let Some(s) = crate::lock_recover(&self.session).as_ref() { req = req.set("Mcp-Session-Id", s) }
            if let Some(a) = &self.auth { req = req.set("Authorization", &format!("Bearer {}", a.token()?)) }
            match req.send_string(&body.to_string()) {
                Ok(r) => return Ok(r),
                Err(ureq::Error::Status(401, _)) if attempt == 0 && self.auth.is_some() => self.auth.as_ref().unwrap().invalidate(),
                Err(ureq::Error::Status(c, r)) => {
                    return Err(McpErr::new(McpErrKind::HttpStatus(c), format!("HTTP {c}: {}", r.into_string().unwrap_or_default().chars().take(200).collect::<String>())))
                }
                Err(e) => return Err(McpErr::transport(e.to_string())),
            }
        }
        Err(McpErr::auth("unauthorized"))
    }
}

impl McpTransport for HttpTransport {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, McpErr> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let resp = self.post(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}), timeout)?;
        if let Some(s) = resp.header("mcp-session-id") { *crate::lock_recover(&self.session) = Some(s.to_string()) }
        let ct = resp.header("content-type").unwrap_or("").to_lowercase();
        if ct.contains("text/event-stream") {
            let mut out = Err(McpErr::transport(format!("no response for {method}")));
            read_sse(resp.into_reader(), |_, data| {
                let Ok(v) = serde_json::from_str::<Value>(data) else { return true };
                if v.get("id").and_then(Value::as_u64) == Some(id) && v.get("method").is_none() { out = rpc_result(&v); return false }
                true
            });
            return out;
        }
        let v: Value = serde_json::from_reader(resp.into_reader()).map_err(|e| McpErr::new(McpErrKind::Other, format!("bad JSON response: {e}")))?;
        let v = match v { Value::Array(a) => a.into_iter().find(|x| x.get("id").and_then(Value::as_u64) == Some(id)).unwrap_or(Value::Null), o => o };
        rpc_result(&v)
    }
    fn notify(&self, method: &str, params: Value) -> Result<(), McpErr> {
        self.post(&json!({"jsonrpc":"2.0","method":method,"params":params}), Duration::from_secs(15)).map(|_| ())
    }
    fn close(&self) {
        if let Some(s) = crate::lock_recover(&self.session).take() {
            let mut req = self.agent.delete(&self.url).timeout(Duration::from_secs(5)).set("Mcp-Session-Id", &s);
            for (k, v) in &self.headers { req = req.set(k, v) }
            let _ = req.call();
        }
    }
}

// ------------------------------------------------------------------ legacy SSE
pub struct SseTransport {
    endpoint: String,
    headers: Vec<(String, String)>,
    agent: ureq::Agent,
    pending: Pending,
    next: AtomicU64,
    auth: Option<Arc<TokenSource>>,
}

impl SseTransport {
    pub fn connect(url: &str, headers: Vec<(String, String)>, auth: Option<Arc<TokenSource>>) -> Result<Self, String> {
        let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(8)).build();
        let mut req = agent.get(url).set("Accept", "text/event-stream");
        for (k, v) in &headers { req = req.set(k, v) }
        if let Some(a) = &auth { req = req.set("Authorization", &format!("Bearer {}", a.token()?)) }
        let resp = req.call().map_err(|e| format!("SSE connect failed: {e}"))?;
        let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
        let (etx, erx) = channel::<String>();
        let p2 = pending.clone();
        std::thread::spawn(move || {
            read_sse(resp.into_reader(), |ev, data| {
                if ev == "endpoint" { let _ = etx.send(data.trim().to_string()); return true }
                if let Ok(v) = serde_json::from_str::<Value>(data) {
                    if let Some(id) = v.get("id").and_then(Value::as_u64).filter(|_| v.get("method").is_none()) {
                        if let Some(tx) = crate::lock_recover(&p2).remove(&id) { let _ = tx.send(rpc_result(&v)); }
                    }
                }
                true
            });
            for (_, tx) in crate::lock_recover(&p2).drain() { let _ = tx.send(Err(McpErr::transport("SSE stream closed"))); }
        });
        let ep = erx.recv_timeout(Duration::from_secs(10)).map_err(|_| "SSE server sent no endpoint event".to_string())?;
        Ok(Self { endpoint: resolve(url, &ep), headers, agent, pending, next: AtomicU64::new(1), auth })
    }
    fn post(&self, body: &Value) -> Result<(), McpErr> {
        let mut req = self.agent.post(&self.endpoint).timeout(Duration::from_secs(30)).set("Content-Type", "application/json");
        for (k, v) in &self.headers { req = req.set(k, v) }
        if let Some(a) = &self.auth { req = req.set("Authorization", &format!("Bearer {}", a.token()?)) }
        req.send_string(&body.to_string()).map(|_| ()).map_err(|e| McpErr::transport(e.to_string()))
    }
}

impl McpTransport for SseTransport {
    fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, McpErr> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = channel();
        crate::lock_recover(&self.pending).insert(id, tx);
        if let Err(e) = self.post(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})) { crate::lock_recover(&self.pending).remove(&id); return Err(e) }
        match rx.recv_timeout(timeout) { Ok(r) => r, Err(_) => { crate::lock_recover(&self.pending).remove(&id); Err(McpErr::transport(format!("timeout waiting for {method}"))) } }
    }
    fn notify(&self, method: &str, params: Value) -> Result<(), McpErr> { self.post(&json!({"jsonrpc":"2.0","method":method,"params":params})) }
    fn close(&self) {}
}

// ------------------------------------------------------------------ connect / client extensions
fn headers_from(cfg: &Value) -> Vec<(String, String)> {
    let mut h: Vec<(String, String)> = cfg.get("headers").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
    if let Some(t) = cfg.get("bearerToken").and_then(Value::as_str) { h.push(("Authorization".into(), format!("Bearer {t}"))) }
    h
}

/// Connect a server config with `url` (type http/streamable-http/sse). Streamable HTTP first; falls back to SSE when
/// the type is `sse` or the POST handshake is rejected with 404/405.
pub fn connect_remote(name: &str, cfg: &Value) -> Result<McpClient, String> {
    connect_remote_with(name, cfg, &NoSecrets)
}

/// Resolves `${vault:NAME}` references at connect time. Implementations must never log values.
pub trait SecretResolver: Send + Sync {
    fn resolve(&self, name: &str) -> Result<String, String>;
}
/// Default: every reference is an error (a literal placeholder is never sent to a server).
pub struct NoSecrets;
impl SecretResolver for NoSecrets {
    fn resolve(&self, name: &str) -> Result<String, String> { Err(format!("no secret store available for reference `{name}`")) }
}

/// Replace `${vault:NAME}` in every string of a config. Errors name the reference, never a value.
pub fn resolve_secrets(cfg: &Value, r: &dyn SecretResolver) -> Result<Value, String> {
    match cfg {
        Value::String(s) if s.contains("${vault:") => {
            let (mut out, mut rest) = (String::new(), s.as_str());
            while let Some(i) = rest.find("${vault:") {
                out.push_str(&rest[..i]);
                let after = &rest[i + 8..];
                let end = after.find('}').ok_or("unterminated ${vault: reference")?;
                let name = &after[..end];
                out.push_str(&r.resolve(name).map_err(|e| format!("secret `{name}`: {e}"))?);
                rest = &after[end + 1..];
            }
            out.push_str(rest);
            Ok(Value::String(out))
        }
        Value::Object(m) => Ok(Value::Object(m.iter().map(|(k, v)| resolve_secrets(v, r).map(|v| (k.clone(), v))).collect::<Result<_, _>>()?)),
        Value::Array(a) => Ok(Value::Array(a.iter().map(|v| resolve_secrets(v, r)).collect::<Result<_, _>>()?)),
        o => Ok(o.clone()),
    }
}

pub fn connect_remote_with(name: &str, cfg: &Value, resolver: &dyn SecretResolver) -> Result<McpClient, String> {
    connect_remote_with_phase(name, cfg, resolver).map_err(String::from)
}

/// `connect_remote_with` keeping the failing step (`ConnectPhase`) and the failure kind, so a status
/// surface can name the reason: a missing credential is not a timeout, a 404 is not a dead socket.
pub fn connect_remote_with_phase(name: &str, cfg: &Value, resolver: &dyn SecretResolver) -> Result<McpClient, ConnectError> {
    let auth = |e: String| ConnectError { phase: ConnectPhase::Initialize, kind: McpErrKind::Auth, message: e };
    let transport = |e: String| ConnectError { phase: ConnectPhase::Initialize, kind: McpErrKind::Transport, message: e };
    let resolved = resolve_secrets(cfg, resolver).map_err(auth)?;
    let cfg = &resolved;
    let url = cfg
        .get("url")
        .and_then(Value::as_str)
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        .ok_or_else(|| ConnectError { phase: ConnectPhase::Initialize, kind: McpErrKind::Other, message: "server has neither command nor a valid url".to_string() })?;
    let ty = cfg.get("type").and_then(Value::as_str).unwrap_or("").to_lowercase();
    let token = OAuthConfig::from_server(cfg).map(|c| Arc::new(TokenSource::new(c)));
    let h = headers_from(cfg);
    if ty == "sse" {
        let t = SseTransport::connect(url, h, token).map_err(transport)?;
        return McpClient::connect_with_phase(name, Arc::new(t), false);
    }
    match McpClient::connect_with_phase(name, Arc::new(HttpTransport::new(url, h.clone(), token.clone())), false) {
        Ok(c) => Ok(c),
        Err(e) if (e.message.contains("HTTP 404") || e.message.contains("HTTP 405")) && ty != "http" && ty != "streamable-http" => {
            match SseTransport::connect(url, h, token).map_err(transport) {
                // Both attempts failed. An HTTP status from the streamable handshake is the
                // actionable fact (wrong URL, wrong endpoint), so report that rather than the
                // follow-up attempt's failure.
                Err(_) if matches!(e.kind, McpErrKind::HttpStatus(_)) => Err(e),
                Err(se) => Err(se),
                Ok(t) => McpClient::connect_with_phase(name, Arc::new(t), false),
            }
        }
        Err(e) => Err(e),
    }
}

impl McpClient {
    fn list_paged(&self, method: &str, key: &str) -> Result<Vec<Value>, String> {
        let (mut out, mut cursor) = (vec![], None::<String>);
        for _ in 0..50 {
            let r = self.transport.request(method, cursor.as_ref().map(|c| json!({"cursor": c})).unwrap_or_else(|| json!({})), Duration::from_secs(30))?;
            out.extend(r.get(key).and_then(Value::as_array).cloned().unwrap_or_default());
            cursor = r.get("nextCursor").and_then(Value::as_str).map(String::from);
            if cursor.is_none() { break }
        }
        Ok(out)
    }
    pub fn list_resources(&self) -> Result<Vec<Value>, String> { self.list_paged("resources/list", "resources") }
    pub fn list_resource_templates(&self) -> Result<Vec<Value>, String> { self.list_paged("resources/templates/list", "resourceTemplates") }
    pub fn read_resource(&self, uri: &str) -> Result<Value, String> { self.transport.request("resources/read", json!({"uri": uri}), Duration::from_secs(60)).map_err(String::from) }
    pub fn list_prompts(&self) -> Result<Vec<Value>, String> { self.list_paged("prompts/list", "prompts") }
    pub fn get_prompt(&self, name: &str, args: Value) -> Result<Value, String> { self.transport.request("prompts/get", json!({"name": name, "arguments": args}), Duration::from_secs(60)).map_err(String::from) }
}

/// `McpTestResult` for a server config: connect, list tools, report timing.
pub fn test_server(name: &str, cfg: &Value, cwd: Option<&std::path::Path>) -> Value {
    let started = Instant::now();
    let client = if cfg.get("command").and_then(Value::as_str).is_some() {
        let cmd = cfg["command"].as_str().unwrap();
        let args: Vec<String> = cfg.get("args").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default();
        let env: Vec<(String, String)> = cfg.get("env").and_then(Value::as_object).map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
        crate::mcp_client::StdioTransport::spawn(cmd, &args, &env, cwd).and_then(|t| McpClient::connect(name, Arc::new(t)))
    } else { connect_remote(name, cfg) };
    let ms = started.elapsed().as_millis() as u64;
    match client {
        Ok(c) => {
            let r = json!({"success": true, "response_time": ms,
                "serverInfo": {"name": c.init.pointer("/serverInfo/name").cloned().unwrap_or(json!(name)), "version": c.init.pointer("/serverInfo/version").cloned().unwrap_or(json!(""))},
                "tools": c.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.input_schema})).collect::<Vec<_>>()});
            c.close();
            r
        }
        Err(e) => json!({"success": false, "error": e, "response_time": ms}),
    }
}
