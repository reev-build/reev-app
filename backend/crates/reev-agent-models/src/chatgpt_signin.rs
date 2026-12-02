//! "Sign in with ChatGPT" for the provider runtime: RPCs `provider.auth.chatgpt.{begin,complete,status,signOut}` and an
//! `AccountSource` that marks the built-in `account:chatgpt-plan` provider entitled only while `AuthManager` holds a
//! valid ChatGPT token set with the plan-usage scope (`chatgpt.tokens.use.direct`).
//!
//! The official flow's token is a bearer for the public Responses API, so the entitled rule points at
//! `https://api.openai.com/v1` with a plain `token-source` bearer (key `chatgpt`), NOT at the undocumented Codex
//! backend and without Codex-CLI identity headers. `Target::CodexLegacy` keeps the old rule for a token held under
//! `chatgpt-codex` (opt-in; OpenAI can block that client).
//!
//! Loopback sign-in runs where the browser is: the shell hosts `http://127.0.0.1:<port>/auth/callback`, calls `begin`
//! with that redirect, opens `authorizeUrl`, then posts the captured callback URL (or the pasted redirect URL) to `complete`.
use crate::directory::ProviderDirectory;
use crate::runtime::{fail_closed_account_rules, AccountSource, ProviderRuntime};
use reev_agent_auth::chatgpt::{ChatGpt, PendingAuth, Registration, PROVIDER_KEY};
use reev_agent_auth::manager::AuthManager;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PLAN_PROVIDER_ID: &str = "account:chatgpt-plan";
pub const OFFICIAL_BASE_URL: &str = "https://api.openai.com/v1";
const PENDING_TTL: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target { Official, CodexLegacy }
impl Target {
    pub fn token_key(self) -> &'static str { match self { Self::Official => PROVIDER_KEY, Self::CodexLegacy => "chatgpt-codex" } }
}

/// Entitlement check: a usable (refreshable) token set that carries the plan scope.
pub fn plan_entitled(auth: &AuthManager, key: &str) -> bool {
    match auth.load_token_set(key) { Ok(t) => t.has_scope(reev_agent_auth::chatgpt::SCOPE_PLAN_USAGE) || key != PROVIDER_KEY, Err(_) => false }
}

pub struct ChatGptAccountSource { auth: Arc<AuthManager>, builtin: Vec<Value>, target: Target }
impl ChatGptAccountSource {
    pub fn new(auth: Arc<AuthManager>, dir: &ProviderDirectory, target: Target) -> Self { Self { auth, builtin: dir.builtin_account_rules(), target } }
}
impl AccountSource for ChatGptAccountSource {
    fn snapshot(&self) -> Result<Vec<Value>, String> {
        let mut rules = fail_closed_account_rules(&self.builtin);
        if plan_entitled(&self.auth, self.target.token_key()) {
            if let Some(r) = rules.iter_mut().find(|r| r["providerId"] == PLAN_PROVIDER_ID) {
                let cfg = &mut r["config"];
                match self.target {
                    Target::Official => {
                        cfg["access"] = json!({"type": "token-source", "accountType": PROVIDER_KEY, "bearer": true, "entitled": true});
                        cfg["api"] = json!({"type": "openai-responses", "baseUrl": OFFICIAL_BASE_URL});
                    }
                    Target::CodexLegacy => {
                        cfg["access"] = json!({"type": "chatgpt-account", "accountType": "chatgpt-codex", "entitled": true});
                    }
                }
            }
        }
        Ok(rules)
    }
}

/// Shared state (cloned into the loopback listener thread).
#[derive(Clone)]
struct Parts {
    auth: Arc<AuthManager>,
    chatgpt: Arc<ChatGpt>,
    runtime: Option<Arc<ProviderRuntime>>,
    pending: Arc<Mutex<HashMap<String, (PendingAuth, Instant)>>>,
    /// Outcome of loopback sign-ins by state: `{status: "done"|"error", ...}` (absent = still waiting).
    results: Arc<Mutex<HashMap<String, Value>>>,
}
pub struct ChatGptSignIn {
    p: Parts,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// A friendly, stable error: `<code>: <message>`. Codes: chatgpt.network, chatgpt.denied, chatgpt.expired,
/// chatgpt.invalidState, chatgpt.notEntitled, chatgpt.listenerUnavailable, chatgpt.failed.
fn coded(e: &reev_agent_auth::error::AuthError) -> String {
    use reev_agent_auth::error::AuthError as E;
    match e {
        E::Network(m) => format!("chatgpt.network: could not reach ChatGPT, check the connection ({m})"),
        E::Denied(m) => format!("chatgpt.denied: sign-in was cancelled or denied ({m})"),
        E::State(m) => format!("chatgpt.invalidState: this sign-in link is not valid anymore, start again ({m})"),
        E::SignInExpired(_) | E::DeviceExpired => "chatgpt.expired: sign-in expired, start again".into(),
        E::PlanUsageNotGranted => "chatgpt.notEntitled: this account has no ChatGPT plan usage".into(),
        other => format!("chatgpt.failed: {other}"),
    }
}

impl Parts {
    fn refresh_runtime(&self, why: &str) { if let Some(r) = &self.runtime { r.refresh(why); } }
    fn complete(&self, state: &str, callback: &str) -> Result<Value, String> {
        let (p, at) = lock(&self.pending).remove(state).ok_or("chatgpt.invalidState: unknown or already used sign-in state")?;
        if at.elapsed() >= PENDING_TTL { return Err("chatgpt.expired: sign-in expired, start again".into()); }
        let t = self.chatgpt.complete(&p, callback).map_err(|e| coded(&e))?;
        let granted = ChatGpt::plan_usage_granted(&t);
        if granted { self.auth.save(PROVIDER_KEY, &t).map_err(|e| coded(&e))?; }
        self.refresh_runtime("chatgpt-signin");
        Ok(json!({"signedIn": granted, "planUsageGranted": granted, "email": t.account.email, "expiresAt": t.expires_at,
                  "message": if granted { Value::Null } else { json!("Signed in, but ChatGPT did not grant plan usage for this account; nothing was saved.") }}))
    }
}

/// Serve exactly one `GET /auth/callback?...` on the loopback listener, answer the browser, return the request target.
fn serve_callback(l: &std::net::TcpListener, deadline: Instant, alive: &dyn Fn() -> bool) -> Option<String> {
    use std::io::{Read, Write};
    l.set_nonblocking(true).ok()?;
    while Instant::now() < deadline && alive() {
        match l.accept() {
            Ok((mut s, _)) => {
                let _ = s.set_nonblocking(false);
                let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let target = req.lines().next().and_then(|l| l.strip_prefix("GET ")).and_then(|l| l.split(' ').next()).unwrap_or("").to_string();
                if !target.starts_with("/auth/callback") {
                    let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }
                let body = "<!doctype html><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>Signed in</title><body style='font-family:sans-serif;text-align:center;padding:3em'><h2>You can return to the app</h2><p>ChatGPT sign-in finished.</p>";
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes());
                return Some(target);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => return None,
        }
    }
    None
}

impl ChatGptSignIn {
    /// Registers `chatgpt` as the refresher for the `chatgpt` key.
    pub fn new(auth: Arc<AuthManager>, chatgpt: Arc<ChatGpt>, runtime: Option<Arc<ProviderRuntime>>) -> Self {
        auth.register(PROVIDER_KEY, chatgpt.clone());
        Self { p: Parts { auth, chatgpt, runtime, pending: Default::default(), results: Default::default() } }
    }

    /// `{redirectUri?, reauthorize?}` -> `{authorizeUrl, state, redirectUri, expiresInSec, loopback}`.
    /// Without `redirectUri` the engine hosts the loopback listener itself (`http://127.0.0.1:<port>/auth/callback`, bound
    /// on the device) and completes the sign-in when the browser is redirected back: open `authorizeUrl`, then poll
    /// `provider.auth.chatgpt.poll {state}` (or `status`) until `status` is `done` or `error`. With an explicit
    /// `redirectUri` (it must be `http://127.0.0.1:<port>/auth/callback`) the caller owns the listener and posts the
    /// captured URL to `complete`. With `reauthorize` and a stored token, the existing registration is reused.
    pub fn begin(&self, args: &Value) -> Result<Value, String> {
        let explicit = args["redirectUri"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        // Host the loopback listener here whenever possible: on the explicit redirect's port, or a free one.
        let want_port: Option<u16> = match &explicit {
            Some(r) => r.strip_prefix("http://127.0.0.1:").and_then(|x| x.split('/').next()).and_then(|x| x.parse().ok()),
            None => Some(0),
        };
        let listener = want_port.and_then(|port| std::net::TcpListener::bind(("127.0.0.1", port)).ok());
        if explicit.is_none() && listener.is_none() {
            return Err("chatgpt.listenerUnavailable: cannot listen for the sign-in redirect on this device".into());
        }
        let redirect = match (&explicit, &listener) {
            (Some(r), _) => r.clone(),
            (None, Some(l)) => format!("http://127.0.0.1:{}/auth/callback", l.local_addr().map_err(|e| format!("chatgpt.listenerUnavailable: {e}"))?.port()),
            _ => unreachable!(),
        };
        let reg = if args["reauthorize"] == true {
            match self.p.auth.token_set(PROVIDER_KEY).map_err(|e| coded(&e))? {
                Some(t) => Registration::Existing { client_id: t.client_id.clone().ok_or("chatgpt.failed: stored sign-in has no client id")?, id_token_hint: t.id_token.clone(), login_hint: t.account.email.clone() },
                None => Registration::New,
            }
        } else { Registration::New };
        let p = self.p.chatgpt.begin(&reg, &redirect).map_err(|e| coded(&e))?;
        let mut m = lock(&self.p.pending);
        m.retain(|_, (_, at)| at.elapsed() < PENDING_TTL);
        if m.len() >= MAX_PENDING { return Err("chatgpt.failed: too many sign-ins in progress, finish or wait for one to expire".into()); }
        let out = json!({"authorizeUrl": p.authorize_url, "state": p.state, "redirectUri": p.redirect_uri, "expiresInSec": PENDING_TTL.as_secs(), "loopback": listener.is_some()});
        let state = p.state.clone();
        m.insert(state.clone(), (p, Instant::now()));
        drop(m);
        lock(&self.p.results).remove(&state);
        if let Some(l) = listener {
            let parts = self.p.clone();
            let st = state.clone();
            std::thread::Builder::new().name("chatgpt-loopback".into()).spawn(move || {
                let deadline = Instant::now() + PENDING_TTL;
                let alive = { let p = parts.clone(); let st = st.clone(); move || lock(&p.pending).contains_key(&st) };
                let res = match serve_callback(&l, deadline, &alive) {
                    Some(target) => match parts.complete(&st, &target) {
                        Ok(mut v) => { v["status"] = json!("done"); v }
                        Err(e) => json!({"status": "error", "error": e, "code": e.split(':').next().unwrap_or("chatgpt.failed")}),
                    },
                    None => {
                        if lock(&parts.pending).remove(&st).is_none() { return; } // finished through `complete`
                        json!({"status": "error", "error": "chatgpt.expired: sign-in expired, start again", "code": "chatgpt.expired"})
                    }
                };
                lock(&parts.results).insert(st, res);
            }).map_err(|e| format!("chatgpt.listenerUnavailable: {e}"))?;
        }
        Ok(out)
    }

    /// `{state}` -> `{status: "pending"|"done"|"error", ...}`. `done` carries the `complete` result, `error` carries `{code, error}`.
    pub fn poll(&self, args: &Value) -> Result<Value, String> {
        let state = args["state"].as_str().filter(|s| !s.is_empty()).ok_or("chatgpt.invalidState: state is required")?;
        if let Some(v) = lock(&self.p.results).get(state).cloned() { return Ok(v); }
        if lock(&self.p.pending).contains_key(state) { Ok(json!({"status": "pending"})) }
        else { Err("chatgpt.invalidState: unknown or already used sign-in state".into()) }
    }

    /// `{state, callback}` (callback = full redirected URL, query string or captured loopback request) ->
    /// `{signedIn, planUsageGranted, email?, expiresAt}`. The pending sign-in is single use. No token is ever returned.
    pub fn complete(&self, args: &Value) -> Result<Value, String> {
        let state = args["state"].as_str().filter(|s| !s.is_empty()).ok_or("state is required")?;
        let callback = args["callback"].as_str().filter(|s| !s.is_empty()).ok_or("callback is required")?;
        self.p.complete(state, callback)
    }

    pub fn status(&self) -> Value {
        let pending = lock(&self.p.pending).len();
        match self.p.auth.token_set(PROVIDER_KEY) {
            Ok(Some(t)) => json!({"signedIn": true, "planUsageGranted": ChatGpt::plan_usage_granted(&t), "email": t.account.email, "expiresAt": t.expires_at, "pending": pending}),
            _ => json!({"signedIn": false, "planUsageGranted": false, "email": null, "expiresAt": null, "pending": pending}),
        }
    }
    pub fn sign_out(&self) -> Result<Value, String> {
        let remote = self.p.auth.sign_out(PROVIDER_KEY).map_err(|e| coded(&e))?;
        self.p.refresh_runtime("chatgpt-signout");
        Ok(json!({"signedIn": false, "remoteRevoked": remote}))
    }
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "provider.auth.chatgpt.begin" => self.begin(args),
            "provider.auth.chatgpt.complete" => self.complete(args),
            "provider.auth.chatgpt.poll" => self.poll(args),
            "provider.auth.chatgpt.status" => Ok(self.status()),
            "provider.auth.chatgpt.signOut" => self.sign_out(),
            _ => Err(format!("unknown method {method}")),
        }
    }
}
