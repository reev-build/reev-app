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
use reev_agent_auth::codex_legacy::{CodexLegacy, CodexPending, CodexRefresher, CODEX_PORT};
use reev_agent_auth::http::Http;
use reev_agent_auth::manager::AuthManager;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PLAN_PROVIDER_ID: &str = "account:chatgpt-plan";
pub const OFFICIAL_BASE_URL: &str = "https://api.openai.com/v1";
const PENDING_TTL: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target { Official, CodexLegacy, CodexPlan }
impl Target {
    pub fn token_key(self) -> &'static str { match self { Self::Official | Self::CodexPlan => PROVIDER_KEY, Self::CodexLegacy => "chatgpt-codex" } }
    /// The siwc flow carries the plan-usage scope; the Codex flows request identity scopes only
    /// (plan gating is server-side), so a valid token is the entitlement signal there.
    fn requires_plan_scope(self) -> bool { matches!(self, Self::Official) }
}

/// Entitlement check: a usable (refreshable) token set that carries the plan scope.
pub fn plan_entitled(auth: &AuthManager, key: &str) -> bool {
    match auth.load_token_set(key) { Ok(t) => t.has_scope(reev_agent_auth::chatgpt::SCOPE_PLAN_USAGE) || key != PROVIDER_KEY, Err(_) => false }
}

/// Target-aware entitlement: siwc requires the plan scope, Codex flows accept any valid token.
fn entitled_for(auth: &AuthManager, target: Target) -> bool {
    match auth.load_token_set(target.token_key()) {
        Ok(t) => !target.requires_plan_scope() || t.has_scope(reev_agent_auth::chatgpt::SCOPE_PLAN_USAGE),
        Err(_) => false,
    }
}

/// The Codex backend a ChatGPT sign-in points at (`<codex base>/responses` for a completion).
pub const CODEX_BASE_URL: &str = "https://chatgpt.com/backend-api/codex";
/// Codex backend model catalog (what the Codex CLI lists): `GET <codex base>/models?client_version=`.
pub const CODEX_MODELS_URL: &str = "https://chatgpt.com/backend-api/codex/models";
/// The backend gates the catalog on this query value; bump it if the list comes back empty.
pub const CODEX_CLIENT_VERSION: &str = "0.142.5";
const MODELS_TIMEOUT: Duration = Duration::from_secs(10);
const MODELS_TTL: Duration = Duration::from_secs(600);

/// Codex `/models` body -> `[{id, displayName, ...}]` in the backend's priority order. Keeps entries the picker
/// would show (`visibility` absent or "list", `supported_in_api` not false), drops blank/duplicate slugs.
/// Pure; unit-tested without network.
pub fn parse_codex_models(body: &Value) -> Vec<Value> {
    let mut rows: Vec<(i64, usize, Value)> = vec![];
    let mut seen = std::collections::HashSet::new();
    for (i, m) in body["models"].as_array().into_iter().flatten().enumerate() {
        let id = m["slug"].as_str().or(m["id"].as_str()).unwrap_or("").trim();
        let vis = m["visibility"].as_str().unwrap_or("list");
        if id.is_empty() || vis != "list" || m["supported_in_api"] == json!(false) || !seen.insert(id.to_string()) { continue; }
        let mut v = json!({"id": id, "displayName": m["display_name"].as_str().filter(|d| !d.is_empty()).unwrap_or(id)});
        if let Some(c) = m["context_window"].as_u64().or(m["max_context_window"].as_u64()) { v["contextWindow"] = json!(c); }
        if let Some(l) = m["default_reasoning_level"].as_str() { v["defaultReasoningLevel"] = json!(l); }
        rows.push((m["priority"].as_i64().unwrap_or(i64::MAX), i, v));
    }
    rows.sort_by_key(|r| (r.0, r.1));
    rows.into_iter().map(|r| r.2).collect()
}

/// A failed model discovery, as the provider rule publishes it: `{state:"failed", code, message}`. The `code` is the
/// contract the UI maps to its own catalog strings (`not_signed_in`, `network`, `http_<status>`, `not_json`,
/// `empty_catalog`, and `unknown` for anything new), so the message never has to be shown raw.
pub fn discovery_from_error(err: &str) -> Value {
    let code = if err.contains("notSignedIn") {
        "not_signed_in"
    } else if err.contains("could not reach") {
        "network"
    } else if let Some(n) = err.split("answered HTTP ").nth(1).and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next()) {
        return json!({"state": "failed", "code": format!("http_{n}"), "message": "ChatGPT refused to list its models."});
    } else if err.contains("not JSON") {
        "not_json"
    } else if err.contains("no visible models") {
        "empty_catalog"
    } else {
        "unknown"
    };
    let message = match code {
        "not_signed_in" => "Sign in with ChatGPT to list its models.",
        "network" => "Could not reach ChatGPT.",
        "not_json" => "ChatGPT answered with something other than a model list.",
        "empty_catalog" => "This ChatGPT account returned no models.",
        _ => "ChatGPT could not list its models.",
    };
    json!({"state": "failed", "code": code, "message": message})
}

/// Live model list for the signed-in ChatGPT account (bearer + `chatgpt-account-id`, like the Codex CLI).
pub fn fetch_codex_models(auth: &AuthManager, key: &str) -> Result<Vec<Value>, String> {
    fetch_codex_models_within(auth, key, MODELS_TIMEOUT)
}

/// The settings Test button's catalog pre-step: a short cap, because the verdict there is the completion that
/// follows and a cold catalog must not hold the button.
pub const MODELS_PRESTEP_TIMEOUT: Duration = Duration::from_secs(3);

/// `fetch_codex_models` with an explicit whole-call budget.
pub fn fetch_codex_models_within(auth: &AuthManager, key: &str, timeout: Duration) -> Result<Vec<Value>, String> {
    let t = auth.load_token_set(key).map_err(|_| "chatgpt.notSignedIn: sign in with ChatGPT first".to_string())?;
    let mut headers: Vec<(String, String)> = vec![
        ("Authorization".into(), format!("Bearer {}", t.access_token)),
        ("Accept".into(), "application/json".into()),
        ("originator".into(), "codex_cli_rs".into()),
    ];
    if let Some(id) = t.account.account_id { headers.push(("chatgpt-account-id".into(), id)); }
    let url = format!("{CODEX_MODELS_URL}?client_version={CODEX_CLIENT_VERSION}");
    let http = Http::new("reev/reev-agent-auth");
    let resp = run_with_timeout(timeout, move || {
        http.request("GET", &url, &headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>(), reev_agent_auth::http::Body::None)
            .map_err(|e| format!("chatgpt.network: could not reach ChatGPT ({e})"))
    })?;
    if !(200..300).contains(&resp.status) { return Err(format!("chatgpt.network: the models endpoint answered HTTP {}", resp.status)); }
    let data: Value = serde_json::from_str(&resp.body).map_err(|e| format!("chatgpt.failed: the models response was not JSON ({e})"))?;
    let list = parse_codex_models(&data);
    if list.is_empty() { return Err("chatgpt.failed: the account has no visible models (client_version may need a bump)".into()); }
    Ok(list)
}

/// Source of the account's model catalog: `(auth, token key) -> catalog entries`. Default `fetch_codex_models`; tests inject a stub.
pub type CatalogFn = Arc<dyn Fn(&AuthManager, &str) -> Result<Vec<Value>, String> + Send + Sync>;
pub struct ChatGptAccountSource { auth: Arc<AuthManager>, builtin: Vec<Value>, target: Target, models: Mutex<Option<(Instant, Vec<String>)>>, catalog: CatalogFn }
impl ChatGptAccountSource {
    pub fn new(auth: Arc<AuthManager>, dir: &ProviderDirectory, target: Target) -> Self { Self { auth, builtin: dir.builtin_account_rules(), target, models: Mutex::new(None), catalog: Arc::new(fetch_codex_models) } }
    /// Replace the live catalog fetch (tests; no network).
    pub fn with_catalog(mut self, f: CatalogFn) -> Self { self.catalog = f; self }
    /// Account model ids: cached live list, refreshed after MODELS_TTL; `None` when the fetch fails (the provider then lists no
    /// models but stays entitled, so Discover still works; there are no built-in ids).
    fn live_models(&self) -> Result<Vec<String>, String> {
        if let Some((at, ids)) = &*lock(&self.models) { if at.elapsed() < MODELS_TTL { return Ok(ids.clone()); } }
        match (self.catalog)(&self.auth, self.target.token_key()) {
            Ok(list) => {
                let ids: Vec<String> = list.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
                *lock(&self.models) = Some((Instant::now(), ids.clone()));
                Ok(ids)
            }
            Err(e) => { eprintln!("chatgpt models: {e}"); Err(e) }
        }
    }
}
impl AccountSource for ChatGptAccountSource {
    fn snapshot(&self) -> Result<Vec<Value>, String> {
        let mut rules = fail_closed_account_rules(&self.builtin);
        if entitled_for(&self.auth, self.target) {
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
                    // Device path: the builtin rule already points at the Codex backend with the
                    // `chatgpt` account key the Codex sign-in saves under; only the flag changes.
                    Target::CodexPlan => {
                        cfg["access"]["entitled"] = json!(true);
                    }
                }
                // No hardcoded ids (they are not valid for every account): publish the account's own catalog in the
                // backend's priority order. A failed fetch leaves the list empty and the provider entitled.
                match self.live_models() {
                    Ok(ids) => { cfg["builtinModelIds"] = json!(ids); cfg["discovery"] = json!({"state": "ok"}); }
                    Err(e) => { cfg["discovery"] = discovery_from_error(&e); }
                }
            }
        }
        Ok(rules)
    }
}

/// Which sign-in engine serves the `provider.auth.chatgpt.*` RPCs.
/// `Codex` is the default on device: the Codex-CLI-shaped browser flow (public client id, fixed loopback
/// port, identity scopes) that 9router and the Codex CLI use. `Official` is the documented siwc
/// dynamic-client flow, kept available; it hit `account_deactivated` on auth.openai.com for some accounts.
#[derive(Clone)]
enum Engine {
    Official(Arc<ChatGpt>),
    Codex { legacy: Arc<CodexLegacy>, http: Arc<Http> },
}

#[derive(Clone)]
enum PendingKind {
    Official(PendingAuth),
    Codex(CodexPending),
}

/// Shared state (cloned into the loopback listener thread).
#[derive(Clone)]
struct Parts {
    auth: Arc<AuthManager>,
    engine: Engine,
    runtime: Option<Arc<ProviderRuntime>>,
    pending: Arc<Mutex<HashMap<String, (PendingKind, Instant)>>>,
    /// Outcome of loopback sign-ins by state: `{status: "done"|"error", ...}` (absent = still waiting).
    results: Arc<Mutex<HashMap<String, Value>>>,
    /// Pending-sign-in lifetime; also the loopback listener's serve deadline. PENDING_TTL in production.
    ttl: Duration,
    /// Last successful quota fetch (9router/Claude cache ~5 min to dodge provider 429s).
    quota_cache: Arc<Mutex<Option<(Instant, Value)>>>,
}
pub struct ChatGptSignIn {
    p: Parts,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }


/// ChatGPT plan usage probe (9router's Codex quota tracker): GET the Codex backend usage endpoint
/// with the saved access token. `chatgpt-account-id` is sent when the token carries it; the
/// reset-credits endpoints (not used here) are the ones that also require OpenAI-Beta/originator.
pub const QUOTA_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
/// Whole-call budget, DNS included (ureq cannot time out getaddrinfo).
const QUOTA_TIMEOUT: Duration = Duration::from_secs(20);
/// Cached this long to keep provider 429s away; `force` bypasses.
const QUOTA_CACHE_TTL: Duration = Duration::from_secs(300);

/// One rate-limit window as the shell renders it: used/remaining percent + when it resets.
fn quota_window(w: &Value) -> Option<Value> {
    let used = w.get("used_percent").or_else(|| w.get("percent_used")).and_then(Value::as_f64)?;
    let used = used.clamp(0.0, 100.0);
    let reset_at = w.get("reset_at").or_else(|| w.get("resets_at")).or_else(|| w.get("resetAt")).and_then(reset_iso);
    Some(json!({"usedPercent": used, "remainingPercent": (100.0 - used).max(0.0), "resetAt": reset_at,
                "limitReached": w.get("limit_reached").and_then(Value::as_bool).unwrap_or(false)}))
}

/// reset_at comes as epoch seconds (Codex) or an ISO string; both become ISO. None if unparseable.
fn reset_iso(v: &Value) -> Option<Value> {
    match v {
        Value::Number(n) => n.as_i64().map(|s| json!(epoch_to_iso(if s < 1_000_000_000_000 { s } else { s / 1000 }))),
        Value::String(t) => {
            if t.chars().all(|c| c.is_ascii_digit()) {
                t.parse::<i64>().ok().map(|s| json!(epoch_to_iso(if s < 1_000_000_000_000 { s } else { s / 1000 })))
            } else {
                Some(json!(t))
            }
        }
        _ => None,
    }
}

/// Seconds since the Unix epoch -> `YYYY-MM-DDTHH:MM:SSZ` (UTC). Days-from-civil inverse.
fn epoch_to_iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", y, m, d, sod / 3600, (sod % 3600) / 60, sod % 60)
}

/// Normalized quota payload (also the shape on a transport/parse failure).
fn quota_error(message: &str) -> Value {
    json!({"success": false, "error": {"message": message, "code": message.split(':').next().unwrap_or("chatgpt.failed")}})
}

impl ChatGptSignIn {
    /// `provider.auth.chatgpt.quota {force?}` -> `{success:true, plan, limitReached, resetCredits,
    /// quotas:{session?, weekly?}}` | `{success:false, error:{message, code}}`.
    pub fn quota(&self, args: &Value) -> Value {
        let force = args["force"].as_bool().unwrap_or(false);
        if !force {
            if let Some((at, v)) = &*lock(&self.p.quota_cache) {
                if at.elapsed() < QUOTA_CACHE_TTL {
                    return v.clone();
                }
            }
        }
        let v = self.fetch_quota();
        if v["success"] == json!(true) {
            *lock(&self.p.quota_cache) = Some((Instant::now(), v.clone()));
        }
        v
    }

    /// The last successful quota read, with no network call: the settings view serves this so it never
    /// blocks on the usage endpoint. `None` until some fetch succeeded; `quota {force:true}` is the live read.
    pub fn cached_quota(&self) -> Option<Value> {
        lock(&self.p.quota_cache).as_ref().map(|(_, v)| v.clone())
    }

    fn fetch_quota(&self) -> Value {
        let t = match self.p.auth.load_token_set(PROVIDER_KEY) {
            Ok(t) => t,
            Err(_) => return quota_error("chatgpt.notSignedIn: sign in with ChatGPT first"),
        };
        let mut headers: Vec<(String, String)> = vec![
            ("Authorization".into(), format!("Bearer {}", t.access_token)),
            ("Accept".into(), "application/json".into()),
            ("originator".into(), "codex_cli_rs".into()),
        ];
        if let Some(id) = t.account.account_id {
            headers.push(("chatgpt-account-id".into(), id));
        }
        let http = Http::new("reev/reev-agent-auth");
        let r = run_with_timeout(QUOTA_TIMEOUT, move || {
            http.request("GET", QUOTA_URL, &headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>(), reev_agent_auth::http::Body::None)
                .map_err(|e| format!("chatgpt.network: could not reach ChatGPT, check the connection ({e})"))
        });
        let resp = match r {
            Ok(r) => r,
            Err(e) => return quota_error(&e),
        };
        if !(200..300).contains(&resp.status) {
            return quota_error(&format!("chatgpt.network: the usage endpoint answered HTTP {}", resp.status));
        }
        let data: Value = match serde_json::from_str(&resp.body) {
            Ok(v) => v,
            Err(e) => return quota_error(&format!("chatgpt.failed: the usage response was not JSON ({e})")),
        };
        normalize_quota_body(&data)
    }
}

/// wham/usage body -> the shell's quota shape. Pure; unit-tested without network.
#[doc(hidden)]
pub fn normalize_quota_body(data: &Value) -> Value {
    let rl = data.get("rate_limit").cloned().unwrap_or_else(|| json!({}));
    let mut quotas = Map::new();
    if let Some(w) = rl.get("primary_window").and_then(quota_window) {
        quotas.insert("session".into(), w);
    }
    if let Some(w) = rl.get("secondary_window").and_then(quota_window) {
        quotas.insert("weekly".into(), w);
    }
    let limit_reached = rl.get("limit_reached").and_then(Value::as_bool).unwrap_or(false);
    let credits = data.get("rate_limit_reset_credits").and_then(|c| c.get("available_count")).and_then(Value::as_i64).unwrap_or(0);
    json!({"success": true,
           "plan": data.get("plan_type").cloned().unwrap_or(Value::Null),
           "limitReached": limit_reached,
           "resetCredits": {"availableCount": credits},
           "quotas": Value::Object(quotas)})
}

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
        if at.elapsed() >= self.ttl {
            let v = json!({"status": "error", "error": "chatgpt.expired: sign-in expired, start again", "code": "chatgpt.expired"});
            lock(&self.results).insert(state.to_string(), v);
            return Err("chatgpt.expired: sign-in expired, start again".into());
        }
        // Pending is consumed, so from here until the terminal result lands `results` carries a
        // placeholder: a poll during the exchange window must read "pending", never "unknown state".
        lock(&self.results).insert(state.to_string(), json!({"status": "pending"}));
        // The exchange runs behind a watchdog: ureq times out on connect and read but NOT on DNS
        // resolution, and a panic inside the exchange must not kill the sign-in silently. Either way
        // the caller gets a terminal error instead of an endless "pending".
        let engine = self.engine.clone();
        let auth = self.auth.clone();
        let callback = callback.to_string();
        let r = run_with_timeout(EXCHANGE_TIMEOUT, move || complete_exchange(&engine, &auth, p, &callback));
        let terminal = match &r {
            Ok(v) => {
                let mut v = v.clone();
                v["status"] = json!("done");
                v
            }
            Err(e) => json!({"status": "error", "error": e.clone(), "code": e.split(':').next().unwrap_or("chatgpt.failed").to_string()}),
        };
        lock(&self.results).insert(state.to_string(), terminal);
        match r {
            Ok(v) => {
                self.refresh_runtime("chatgpt-signin");
                Ok(v)
            }
            Err(e) => {
                log::warn!(target: "REEV", "REEV_AUTH exchange failed state={:.8} {e}", state);
                Err(e)
            }
        }
    }
}

/// Outer bound on the token exchange (ureq's own connect+read timeouts are ~75s; DNS hangs are not
/// covered by those, hence the watchdog).
const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(90);

/// The network leg of `complete`: exchange the code and persist the token set. Runs on the watchdog thread.
fn complete_exchange(engine: &Engine, auth: &AuthManager, p: PendingKind, callback: &str) -> Result<Value, String> {
    match (engine, p) {
        (Engine::Official(chatgpt), PendingKind::Official(p)) => {
            let t = chatgpt.complete(&p, callback).map_err(|e| coded(&e))?;
            let granted = ChatGpt::plan_usage_granted(&t);
            if granted { auth.save(PROVIDER_KEY, &t).map_err(|e| coded(&e))?; }
            Ok(json!({"signedIn": granted, "planUsageGranted": granted, "email": t.account.email, "expiresAt": t.expires_at,
                      "message": if granted { Value::Null } else { json!("Signed in, but ChatGPT did not grant plan usage for this account; nothing was saved.") }}))
        }
        (Engine::Codex { legacy, http }, PendingKind::Codex(p)) => {
            let t = legacy.complete_browser(http, &p, callback).map_err(|e| coded(&e))?;
            auth.save(PROVIDER_KEY, &t).map_err(|e| coded(&e))?;
            // Plan gating happens server-side on the Codex backend; any issued token is a signed-in account.
            Ok(json!({"signedIn": true, "planUsageGranted": true, "email": t.account.email, "expiresAt": t.expires_at, "message": Value::Null}))
        }
        _ => Err("chatgpt.invalidState: this sign-in link is not valid anymore, start again".into()),
    }
}

/// Run `f` on a worker thread with a hard deadline. A hang (DNS resolution has no timeout in ureq)
/// becomes a network error; a panicking worker (the channel disconnects) becomes a clean failure
/// instead of a silently dead sign-in thread. A worker that outlives the deadline simply fails to send.
#[doc(hidden)]
pub fn run_with_timeout<T, F>(dur: Duration, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("chatgpt-exchange".into())
        .spawn(move || {
            let _ = tx.send(f());
        })
        .map_err(|e| format!("chatgpt.failed: {e}"))?;
    match rx.recv_timeout(dur) {
        Ok(r) => r,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            Err("chatgpt.network: the sign-in server did not answer in time (DNS or network block); check the connection or try another network".into())
        }
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err("chatgpt.failed: the sign-in worker stopped unexpectedly".into()),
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
    /// Official siwc dynamic-client flow. Registers `chatgpt` as the refresher for the `chatgpt` key.
    pub fn new(auth: Arc<AuthManager>, chatgpt: Arc<ChatGpt>, runtime: Option<Arc<ProviderRuntime>>) -> Self {
        auth.register(PROVIDER_KEY, chatgpt.clone());
        Self { p: Parts { auth, engine: Engine::Official(chatgpt), runtime, pending: Default::default(), results: Default::default(), ttl: PENDING_TTL, quota_cache: Default::default() } }
    }

    /// Codex-CLI-shaped browser flow (the 9router/Codex login): public client id, loopback port 1455,
    /// identity scopes. Tokens are stored under the same `chatgpt` key so the `account:chatgpt-plan` rule,
    /// the Codex-backend headers and refresh keep working unchanged.
    pub fn new_codex(auth: Arc<AuthManager>, legacy: Arc<CodexLegacy>, http: Arc<Http>, runtime: Option<Arc<ProviderRuntime>>) -> Self {
        auth.register(PROVIDER_KEY, Arc::new(CodexRefresher { legacy: (*legacy).clone(), http: (*http).clone() }));
        Self { p: Parts { auth, engine: Engine::Codex { legacy, http }, runtime, pending: Default::default(), results: Default::default(), ttl: PENDING_TTL, quota_cache: Default::default() } }
    }

    /// Test hook: shorten the pending TTL so expiry paths are exercisable without a 10-minute wait.
    #[doc(hidden)]
    pub fn with_pending_ttl(self, ttl: Duration) -> Self {
        let mut s = self;
        s.p.ttl = ttl;
        s
    }

    /// `{redirectUri?, reauthorize?}` -> `{authorizeUrl, state, redirectUri, expiresInSec, loopback}`.
    /// Without `redirectUri` the engine hosts the loopback listener itself (`http://127.0.0.1:<port>/auth/callback`, bound
    /// on the device) and completes the sign-in when the browser is redirected back: open `authorizeUrl`, then poll
    /// `provider.auth.chatgpt.poll {state}` (or `status`) until `status` is `done` or `error`. With an explicit
    /// `redirectUri` (it must be `http://127.0.0.1:<port>/auth/callback`) the caller owns the listener and posts the
    /// captured URL to `complete`. With `reauthorize` and a stored token, the existing registration is reused.
    pub fn begin(&self, args: &Value) -> Result<Value, String> {
        let explicit = args["redirectUri"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        let port_of = |r: &str| -> Option<u16> {
            r.strip_prefix("http://127.0.0.1:").or_else(|| r.strip_prefix("http://localhost:")).and_then(|x| x.split('/').next()).and_then(|x| x.parse().ok())
        };
        // Host the loopback listener here whenever possible. The Codex engine prefers the Codex CLI's
        // registered port 1455, falling back to a free port. The redirect always uses the numeric
        // loopback: the listener binds 127.0.0.1 only, and on Android "localhost" resolves to ::1
        // first, so a `localhost` redirect lands on a port nobody serves ("site can't be reached").
        // The Codex client registers both loopback aliases (codex_legacy.rs), so 127.0.0.1 is accepted.
        let codex = matches!(self.p.engine, Engine::Codex { .. });
        let (listener, redirect) = match (&explicit, codex) {
            (Some(r), _) => {
                let port = port_of(r);
                (port.and_then(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok()), r.clone())
            }
            (None, true) => match std::net::TcpListener::bind(("127.0.0.1", CODEX_PORT)) {
                Ok(l) => (Some(l), format!("http://127.0.0.1:{CODEX_PORT}/auth/callback")),
                Err(_) => {
                    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).ok();
                    let r = match &l {
                        Some(l) => format!("http://127.0.0.1:{}/auth/callback", l.local_addr().map_err(|e| format!("chatgpt.listenerUnavailable: {e}"))?.port()),
                        None => return Err("chatgpt.listenerUnavailable: cannot listen for the sign-in redirect on this device".into()),
                    };
                    (l, r)
                }
            },
            (None, false) => {
                let l = std::net::TcpListener::bind(("127.0.0.1", 0)).ok();
                let r = match &l {
                    Some(l) => format!("http://127.0.0.1:{}/auth/callback", l.local_addr().map_err(|e| format!("chatgpt.listenerUnavailable: {e}"))?.port()),
                    None => return Err("chatgpt.listenerUnavailable: cannot listen for the sign-in redirect on this device".into()),
                };
                (l, r)
            }
        };
        let (pending, authorize_url, state) = match &self.p.engine {
            Engine::Official(chatgpt) => {
                let reg = if args["reauthorize"] == true {
                    match self.p.auth.token_set(PROVIDER_KEY).map_err(|e| coded(&e))? {
                        Some(t) => Registration::Existing { client_id: t.client_id.clone().ok_or("chatgpt.failed: stored sign-in has no client id")?, id_token_hint: t.id_token.clone(), login_hint: t.account.email.clone() },
                        None => Registration::New,
                    }
                } else { Registration::New };
                let p = chatgpt.begin(&reg, &redirect).map_err(|e| coded(&e))?;
                let u = p.authorize_url.clone();
                let s = p.state.clone();
                (PendingKind::Official(p), u, s)
            }
            Engine::Codex { legacy, .. } => {
                let p = legacy.begin_browser(&redirect).map_err(|e| coded(&e))?;
                let u = p.authorize_url.clone();
                let s = p.state.clone();
                (PendingKind::Codex(p), u, s)
            }
        };
        let mut m = lock(&self.p.pending);
        m.retain(|_, (_, at)| at.elapsed() < self.p.ttl);
        if m.len() >= MAX_PENDING { return Err("chatgpt.failed: too many sign-ins in progress, finish or wait for one to expire".into()); }
        let out = json!({"authorizeUrl": authorize_url, "state": state, "redirectUri": redirect, "expiresInSec": self.p.ttl.as_secs(), "loopback": listener.is_some()});
        m.insert(state.clone(), (pending, Instant::now()));
        drop(m);
        lock(&self.p.results).remove(&state);
        log::info!(target: "REEV", "REEV_AUTH begin engine={} redirect={} loopback={} state={:.8}",
            if codex { "codex" } else { "official" }, out["redirectUri"].as_str().unwrap_or("?"), listener.is_some(), state);
        if let Some(l) = listener {
            let parts = self.p.clone();
            let st = state.clone();
            std::thread::Builder::new().name("chatgpt-loopback".into()).spawn(move || {
                let deadline = Instant::now() + parts.ttl;
                log::info!(target: "REEV", "REEV_AUTH listener up state={:.8}", st);
                let alive = { let p = parts.clone(); let st = st.clone(); move || lock(&p.pending).contains_key(&st) };
                match serve_callback(&l, deadline, &alive) {
                    Some(target) => {
                        log::info!(target: "REEV", "REEV_AUTH callback captured state={:.8} oauth_error={}", st, target.contains("error="));
                        // complete() writes the terminal result into `results` itself.
                        match parts.complete(&st, &target) {
                            Ok(v) => log::info!(target: "REEV", "REEV_AUTH complete done state={:.8} signedIn={}", st, v["signedIn"]),
                            Err(e) => log::warn!(target: "REEV", "REEV_AUTH complete error state={:.8} {e}", st),
                        }
                    }
                    None => {
                        if lock(&parts.pending).remove(&st).is_none() { return; } // finished through `complete`
                        log::warn!(target: "REEV", "REEV_AUTH callback never arrived (deadline or cancel) state={:.8}", st);
                        lock(&parts.results).insert(st, json!({"status": "error", "error": "chatgpt.expired: sign-in expired, start again", "code": "chatgpt.expired"}));
                    }
                }
            }).map_err(|e| format!("chatgpt.listenerUnavailable: {e}"))?;
        }
        Ok(out)
    }

    /// `{state}` -> `{status: "pending"|"done"|"error", ...}`. `done` carries the `complete` result, `error` carries `{code, error}`.
    pub fn poll(&self, args: &Value) -> Result<Value, String> {
        let state = args["state"].as_str().filter(|s| !s.is_empty()).ok_or("chatgpt.invalidState: state is required")?;
        if let Some(v) = lock(&self.p.results).get(state).cloned() { return Ok(v); }
        let mut m = lock(&self.p.pending);
        match m.get(state) {
            // An aged-out pending must surface as a terminal error, not "pending" forever: the app's
            // poll loop treats transport errors as transient, so an endless pending is an endless spinner.
            Some((_, at)) if at.elapsed() >= self.p.ttl => {
                m.remove(state);
                drop(m);
                let v = json!({"status": "error", "error": "chatgpt.expired: sign-in expired, start again", "code": "chatgpt.expired"});
                lock(&self.p.results).insert(state.to_string(), v.clone());
                Ok(v)
            }
            Some(_) => Ok(json!({"status": "pending"})),
            None => Err("chatgpt.invalidState: unknown or already used sign-in state".into()),
        }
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
            Ok(Some(t)) => {
                // Codex flow: identity scopes only; plan gating is server-side, so a valid token is "granted".
                let granted = match &self.p.engine {
                    Engine::Official(_) => ChatGpt::plan_usage_granted(&t),
                    Engine::Codex { .. } => true,
                };
                json!({"signedIn": true, "planUsageGranted": granted, "email": t.account.email, "expiresAt": t.expires_at, "pending": pending})
            }
            _ => json!({"signedIn": false, "planUsageGranted": false, "email": null, "expiresAt": null, "pending": pending}),
        }
    }
    pub fn sign_out(&self) -> Result<Value, String> {
        let mut remote = self.p.auth.sign_out(PROVIDER_KEY).map_err(|e| coded(&e))?;
        // The public Codex client has no revocation endpoint; sign-out is local-only there.
        if matches!(self.p.engine, Engine::Codex { .. }) { remote = false; }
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
            "provider.auth.chatgpt.quota" => Ok(self.quota(args)),
            // Discover models for the signed-in account: {success:true, models:[{id, displayName, ...}]}.
            "provider.auth.chatgpt.models" => Ok(match fetch_codex_models(&self.p.auth, PROVIDER_KEY) {
                Ok(models) => json!({"success": true, "models": models}),
                Err(e) => quota_error(&e),
            }),
            _ => Err(format!("unknown method {method}")),
        }
    }
}

#[cfg(test)]
mod codex_models_tests {
    use super::*;
    /// Shape of the Codex backend catalog (fields as listed by the Codex CLI and proxies that read it).
    #[test]
    fn catalog_is_filtered_and_ordered_by_priority() {
        let body = json!({"models":[
            {"slug":"gpt-5.5-mini","display_name":"GPT-5.5 Mini","visibility":"list","supported_in_api":true,"priority":3},
            {"slug":"gpt-5.5","display_name":"GPT-5.5","visibility":"list","supported_in_api":true,"priority":1,"context_window":272000,"default_reasoning_level":"medium"},
            {"slug":"internal-x","visibility":"hide","priority":0},
            {"slug":"no-api","visibility":"list","supported_in_api":false,"priority":2},
            {"slug":"gpt-5.5","visibility":"list","priority":9},
            {"slug":" ","visibility":"list"}]});
        let l = parse_codex_models(&body);
        let ids: Vec<&str> = l.iter().filter_map(|m| m["id"].as_str()).collect();
        assert_eq!(ids, ["gpt-5.5", "gpt-5.5-mini"]);
        assert_eq!((l[0]["displayName"].clone(), l[0]["contextWindow"].clone(), l[0]["defaultReasoningLevel"].clone()), (json!("GPT-5.5"), json!(272000), json!("medium")));
        assert!(parse_codex_models(&json!({"models":[]})).is_empty() && parse_codex_models(&json!({"error":"x"})).is_empty());
    }
}
