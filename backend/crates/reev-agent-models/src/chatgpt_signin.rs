//! "Sign in with ChatGPT" for the provider runtime: RPCs `provider.auth.chatgpt.{begin,complete,cancel,status,signOut}` and an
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
/// The Codex client version this app claims when it asks for the catalog. The endpoint answers with the
/// manifest for that version, and a version it no longer serves comes back with nothing listable in it - which
/// is why a stale constant here shows up as "no visible models" on Discover rather than as an HTTP error.
/// Kept to the published CLI (`@openai/codex` on npm, 0.174.0 at the time of this line); bump it with the
/// registry value, never with a guess.
pub const CODEX_CLIENT_VERSION: &str = "0.174.0";
const MODELS_TIMEOUT: Duration = Duration::from_secs(10);
const MODELS_TTL: Duration = Duration::from_secs(600);

/// Codex `/models` body -> `[{id, displayName, ...}]` in the backend's priority order. Keeps the entries the picker
/// would show - `visibility` absent or "list" - and drops blank or duplicate slugs. `visibility` is the only filter
/// because it is the only one the reference has: in openai/codex, models-manager/src/manager.rs (1378 lines at
/// `main`) builds the picker from the catalog and never reads `supported_in_api`, so filtering on that flag dropped
/// models the reference shows. A listed model the API then refuses fails its own turn with the provider's error;
/// nothing re-filters the published catalog afterwards.
/// Pure; unit-tested without network.
pub fn parse_codex_models(body: &Value) -> Vec<Value> {
    let mut rows: Vec<(i64, usize, Value)> = vec![];
    let mut seen = std::collections::HashSet::new();
    for (i, m) in body["models"].as_array().into_iter().flatten().enumerate() {
        let id = m["slug"].as_str().or(m["id"].as_str()).unwrap_or("").trim();
        let vis = m["visibility"].as_str().unwrap_or("list");
        if id.is_empty() || vis != "list" || !seen.insert(id.to_string()) { continue; }
        let mut v = json!({"id": id, "displayName": m["display_name"].as_str().filter(|d| !d.is_empty()).unwrap_or(id)});
        if let Some(c) = m["context_window"].as_u64().or(m["max_context_window"].as_u64()) { v["contextWindow"] = json!(c); }
        if let Some(l) = m["default_reasoning_level"].as_str() { v["defaultReasoningLevel"] = json!(l); }
        // The allowed-levels array: `supported_reasoning_levels`, an array of objects carrying `effort` - the same
        // field and shape this tree already reads from this body in `reev-agent-auth`'s Codex catalog parser
        // (`chatgpt.rs`, `ModelInfo.reasoning_efforts`). Plain strings are accepted too. `discovered_model_rules`
        // publishes the result as `config.discovery.reasoningLevels`, which is where the picker row's
        // `optionSpecs.reasoningLevel.values` comes from.
        if let Some(a) = m["supported_reasoning_levels"].as_array() {
            let levels: Vec<&str> = a.iter().filter_map(|x| x.as_str().or_else(|| x.get("effort").and_then(|e| e.as_str()))).collect();
            if !levels.is_empty() { v["reasoningLevels"] = json!(levels); }
        }
        rows.push((m["priority"].as_i64().unwrap_or(i64::MAX), i, v));
    }
    rows.sort_by_key(|r| (r.0, r.1));
    rows.into_iter().map(|r| r.2).collect()
}

/// What a `/models` body contained, for the error above: how many entries, how many carried each `visibility`
/// value (`ModelVisibility` in the Codex CLI is `list` / `hide` / `none`), and how many were marked
/// `supported_in_api: false`. `<absent>` counts entries with no visibility field at all, which the parser keeps.
fn catalog_tally(body: &Value) -> (usize, Vec<String>, usize) {
    let mut total = 0usize;
    let mut by_visibility: std::collections::BTreeMap<String, usize> = Default::default();
    let mut api_hidden = 0usize;
    for m in body["models"].as_array().into_iter().flatten() {
        total += 1;
        *by_visibility.entry(m["visibility"].as_str().unwrap_or("<absent>").to_string()).or_insert(0) += 1;
        if m["supported_in_api"] == json!(false) { api_hidden += 1; }
    }
    (total, by_visibility.into_iter().map(|(k, c)| format!("{k}={c}")).collect(), api_hidden)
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
        // Unreachable from the fetch below by design: every error it builds has one of the codes above. This is
        // the safety net for a failure shape added later - an unrecognised error still says something true
        // instead of showing a raw string - so it is not dead code to delete.
        "unknown"
    };
    let message = match code {
        "not_signed_in" => "Sign in with ChatGPT to list its models.",
        "network" => "Could not reach ChatGPT.",
        "not_json" => "ChatGPT answered with something other than a model list.",
        "empty_catalog" => "ChatGPT returned no models this app can list.",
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
    fetch_codex_models_at(&format!("{CODEX_MODELS_URL}?client_version={CODEX_CLIENT_VERSION}"), auth, key, timeout)
}

/// The catalog fetch against an explicit URL. Production only ever passes `CODEX_MODELS_URL`; the simulation in
/// `discovery_sim` points it at a loopback server that answers like the Codex backend, so the account headers, the
/// status handling and the catalog parse run for real, with no network and no real sign-in. Crate-private on purpose:
/// a function that attaches the user's ChatGPT bearer to an arbitrary URL is not something another crate should reach.
pub(crate) fn fetch_codex_models_at(url: &str, auth: &AuthManager, key: &str, timeout: Duration) -> Result<Vec<Value>, String> {
    let t = auth.load_token_set(key).map_err(|_| "chatgpt.notSignedIn: sign in with ChatGPT first".to_string())?;
    let mut headers: Vec<(String, String)> = vec![
        ("Authorization".into(), format!("Bearer {}", t.access_token)),
        ("Accept".into(), "application/json".into()),
        ("originator".into(), "codex_cli_rs".into()),
    ];
    if let Some(id) = t.account.account_id { headers.push(("chatgpt-account-id".into(), id)); }
    let url = url.to_string();
    let http = Http::new("reev/reev-agent-auth");
    let resp = run_with_timeout(timeout, move || {
        http.request("GET", &url, &headers.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>(), reev_agent_auth::http::Body::None)
            .map_err(|e| format!("chatgpt.network: could not reach ChatGPT ({e})"))
    })?;
    if !(200..300).contains(&resp.status) { return Err(format!("chatgpt.network: the models endpoint answered HTTP {}{}", resp.status, body_hint(&resp.body))); }
    let data: Value = serde_json::from_str(&resp.body).map_err(|e| format!("chatgpt.failed: the models response was not JSON ({e})"))?;
    let list = parse_codex_models(&data);
    if list.is_empty() {
        // A populated `models` array can still leave this list empty: every entry is dropped by the filters in
        // `parse_codex_models`. Say which entries came back and why none survived, instead of telling the user
        // their account has no models - that reads as their problem and hides the one fact needed to fix it.
        let (total, by_visibility, api_hidden) = catalog_tally(&data);
        return Err(format!(
            "chatgpt.failed: no visible models: the endpoint returned {total} entr{}, none with visibility \"list\" (visibility: {}; supported_in_api=false: {}; client_version {}){}",
            if total == 1 { "y" } else { "ies" },
            if by_visibility.is_empty() { "none".to_string() } else { by_visibility.join(", ") },
            api_hidden,
            CODEX_CLIENT_VERSION,
            body_hint(&resp.body),
        ));
    }
    Ok(list)
}

/// The first 300 chars of a response body, one line, appended to an error so the device log shows what the
/// endpoint actually answered (the only window into a catalog rejection - e.g. a client_version gate's payload).
fn body_hint(body: &str) -> String {
    let b: String = body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect();
    if b.is_empty() { String::new() } else { format!("; body starts: {b}") }
}

/// Source of the account's model catalog: `(auth, token key) -> catalog entries`. Default `fetch_codex_models`; tests inject a stub.
pub type CatalogFn = Arc<dyn Fn(&AuthManager, &str) -> Result<Vec<Value>, String> + Send + Sync>;
pub struct ChatGptAccountSource { auth: Arc<AuthManager>, builtin: Vec<Value>, target: Target, models: Mutex<Option<(Instant, Vec<Value>)>>, catalog: CatalogFn }
impl ChatGptAccountSource {
    pub fn new(auth: Arc<AuthManager>, dir: &ProviderDirectory, target: Target) -> Self { Self { auth, builtin: dir.builtin_account_rules(), target, models: Mutex::new(None), catalog: Arc::new(fetch_codex_models) } }
    /// Replace the live catalog fetch (tests; no network).
    pub fn with_catalog(mut self, f: CatalogFn) -> Self { self.catalog = f; self }
    /// Install a catalog the caller already fetched - Settings > Discover models - so the runtime can publish it
    /// without a second request. The list is cached exactly as a live fetch would cache it, so the refresh that
    /// follows reads it instead of going back to the endpoint.
    pub fn prime(&self, list: Vec<Value>) { *lock(&self.models) = Some((Instant::now(), list)); }
    /// The account's catalog entries: cached live list, refreshed after MODELS_TTL; `Err` when the fetch fails (the
    /// provider then lists no models but stays entitled, so Discover still works; there are no built-in ids).
    fn live_models(&self) -> Result<Vec<Value>, String> {
        if let Some((at, list)) = &*lock(&self.models) { if at.elapsed() < MODELS_TTL { return Ok(list.clone()); } }
        match (self.catalog)(&self.auth, self.target.token_key()) {
            Ok(list) => {
                *lock(&self.models) = Some((Instant::now(), list.clone()));
                Ok(list)
            }
            Err(e) => { eprintln!("chatgpt models: {e}"); Err(e) }
        }
    }
    /// What the account's catalog says about each model, as a model rule per discovered id: the display name, the
    /// context window and the default reasoning level the endpoint reports. It goes in the rule's own `discovery`
    /// section, so a refresh can never overwrite a field the user edited, and it is read only from the cache this
    /// source just filled - `model_rules` never triggers a fetch of its own.
    fn discovered_model_rules(&self) -> Option<crate::rules::ModelRules> {
        let entries = lock(&self.models).as_ref().map(|(_, l)| l.clone())?;
        if entries.is_empty() { return None; }
        let rules: Vec<Value> = entries
            .iter()
            .filter_map(|m| {
                let id = m["id"].as_str().filter(|i| !i.is_empty())?;
                let mut d = Map::new();
                if let Some(n) = m["displayName"].as_str().filter(|n| !n.trim().is_empty()) { d.insert("displayName".into(), json!(n)); }
                if let Some(c) = m["contextWindow"].as_u64() { d.insert("contextWindow".into(), json!(c)); }
                if let Some(l) = m["defaultReasoningLevel"].as_str() { d.insert("defaultReasoningLevel".into(), json!(l)); }
                if let Some(lv) = m["reasoningLevels"].as_array().filter(|a| !a.is_empty()) { d.insert("reasoningLevels".into(), json!(lv)); }
                if d.is_empty() { return None; }
                Some(json!({"modelMatch": format!("^{}$", regex_escape(id)), "config": {"discovery": Value::Object(d)}}))
            })
            .collect();
        crate::rules::ModelRules::from_json(&json!({"modelRules": rules})).ok()
    }
}

/// A model id as a literal regex (the rule patterns are anchored full-string matches).
fn regex_escape(id: &str) -> String {
    let mut out = String::with_capacity(id.len());
    for c in id.chars() {
        if "\\^$.|?*+()[]{}".contains(c) { out.push('\\'); }
        out.push(c);
    }
    out
}
impl AccountSource for ChatGptAccountSource {
    fn model_rules(&self) -> Option<crate::rules::ModelRules> { self.discovered_model_rules() }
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
                    Ok(list) => {
                        let ids: Vec<String> = list.iter().filter_map(|m| m["id"].as_str().map(String::from)).collect();
                        cfg["builtinModelIds"] = json!(ids);
                        cfg["discovery"] = json!({"state": "ok"});
                    }
                    Err(e) => { cfg["discovery"] = discovery_from_error(&e); }
                }
            }
        } else if let Some(r) = rules.iter_mut().find(|r| r["providerId"] == PLAN_PROVIDER_ID) {
            // Signed out: say so, instead of publishing an absence. The provider stays fail-closed either way; this is
            // what the shell has to show a user who has not signed in yet.
            r["config"]["discovery"] = discovery_from_error("chatgpt.notSignedIn: sign in with ChatGPT first");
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
impl PendingKind {
    /// The URL the browser was sent to, for the app to show again after a restart.
    fn authorize_url(&self) -> &str {
        match self { Self::Official(p) => &p.authorize_url, Self::Codex(p) => &p.authorize_url }
    }
}

/// One hosted sign-in attempt: what the engine needs to finish it, when it started, and the loopback redirect the
/// browser was sent to. The redirect is kept because the app asks for it back - after a restart it has to show the
/// address and keep polling, and a bare count of attempts gave it nothing to resume.
struct Pending {
    kind: PendingKind,
    at: Instant,
    redirect: String,
}

/// Shared state (cloned into the loopback listener thread).
#[derive(Clone)]
struct Parts {
    auth: Arc<AuthManager>,
    engine: Engine,
    runtime: Option<Arc<ProviderRuntime>>,
    pending: Arc<Mutex<HashMap<String, Pending>>>,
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
/// How long a read stays current. Past this the settings view asks for a new one, so a
/// reached state cannot outlive the window it described: 9router re-probes a limited
/// account at most once a minute (src/sse/services/codexQuotaRecovery.js:19-21).
const QUOTA_CACHE_TTL: Duration = Duration::from_secs(60);

/// `used_percent` is a number in most bodies and a string ("1") in others; both are the same
/// percent. A window with no percent at all is not a zero: it is a window we were not told
/// about, so it renders nothing rather than an invented "100% left".
fn percent(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// One rate-limit window as the shell renders it: used/remaining percent + when it resets.
/// No per-window `limit_reached`: the body carries that flag on the rate-limit envelope, and
/// a window whose numbers are spent is what the card reads instead.
fn quota_window(w: &Value) -> Option<Value> {
    let used = percent(w.get("used_percent").or_else(|| w.get("percent_used"))?)?;
    let used = used.clamp(0.0, 100.0);
    let reset_at = w.get("reset_at").or_else(|| w.get("resets_at")).or_else(|| w.get("resetAt")).and_then(reset_iso);
    Some(json!({"usedPercent": used, "remainingPercent": (100.0 - used).max(0.0), "resetAt": reset_at}))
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
    /// `provider.auth.chatgpt.quota {force?}` -> `{success:true, plan, limitReached, fetchedAt, resetCredits,
    /// quotas:{session?, weekly?}}` | `{success:false, error:{message, code}}`. `fetchedAt` is the read's own
    /// clock (ms since the epoch), so a consumer can age it instead of trusting it forever.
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

    /// True when there is no read yet, or the one on hand is older than [`QUOTA_CACHE_TTL`].
    /// The settings view answers from the cache and asks for a refresh off the view path, so a
    /// card opened after a window reset is never painted from a read that predates it.
    pub fn quota_is_stale(&self) -> bool {
        lock(&self.p.quota_cache).as_ref().is_none_or(|(at, _)| at.elapsed() >= QUOTA_CACHE_TTL)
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
        // One line, debug: the body is usage numbers, so it answers "was that a real limit or a
        // stale flag" the next time the card looks wrong. Headers and the token are never logged.
        log::debug!(target: "REEV", "REEV_AUTH chatgpt usage body {} bytes: {}", resp.body.len(), resp.body);
        let data: Value = match serde_json::from_str(&resp.body) {
            Ok(v) => v,
            Err(e) => return quota_error(&format!("chatgpt.failed: the usage response was not JSON ({e})")),
        };
        let mut v = normalize_quota_body(&data);
        // The read carries its own time, so the card can age it instead of guessing.
        v["fetchedAt"] = json!(crate::usage::now_ms());
        v
    }
}

/// wham/usage body -> the shell's quota shape. Pure; unit-tested without network.
#[doc(hidden)]
pub fn normalize_quota_body(data: &Value) -> Value {
    // The windows sit under `rate_limit`; some accounts answer `rate_limits` or
    // `rate_limits_by_limit_id.codex` instead, and that last one wraps them one level deeper.
    // All three are the same snapshot (9router open-sse/services/usage/codex.js:35-38,122).
    let rl = ["rate_limit", "rate_limits"]
        .iter()
        .find_map(|k| data.get(*k).filter(|v| v.is_object()))
        .or_else(|| data.get("rate_limits_by_limit_id").and_then(|m| m.get("codex")).filter(|v| v.is_object()))
        .map(|v| v.get("rate_limit").filter(|r| r.is_object()).unwrap_or(v))
        .cloned()
        .unwrap_or_else(|| json!({}));
    let mut quotas = Map::new();
    if let Some(w) = rl.get("primary_window").or_else(|| rl.get("primary")).and_then(quota_window) {
        quotas.insert("session".into(), w);
    }
    if let Some(w) = rl.get("secondary_window").or_else(|| rl.get("secondary")).and_then(quota_window) {
        quotas.insert("weekly".into(), w);
    }
    let limit_reached = rl.get("limit_reached").and_then(Value::as_bool).unwrap_or(false);
    let credits = data.get("rate_limit_reset_credits").and_then(|c| c.get("available_count")).and_then(Value::as_i64).unwrap_or(0);
    let plan = data.get("plan_type").cloned()
        .or_else(|| data.get("summary").and_then(|s| s.get("plan")).cloned())
        .unwrap_or(Value::Null);
    json!({"success": true,
           "plan": plan,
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
    /// End a pending attempt the caller has given up on: dropping it from the map is what makes its loopback thread's
    /// `alive` check fail, so the thread exits and releases the port, and the terminal result stops a poller spinning to
    /// the TTL. False when the state was not pending - already completed, expired or retired - and then nothing recorded
    /// is touched.
    fn retire(&self, state: &str, code: &str, message: &str) -> bool {
        let was_pending = lock(&self.pending).remove(state).is_some();
        if !was_pending { return false; }
        lock(&self.results).insert(state.to_string(), json!({"status": "error", "error": message, "code": code}));
        true
    }
    fn complete(&self, state: &str, callback: &str) -> Result<Value, String> {
        let pending = lock(&self.pending).remove(state).ok_or("chatgpt.invalidState: unknown or already used sign-in state")?;
        if pending.at.elapsed() >= self.ttl {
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
        let p = pending.kind;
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

/// How long a fresh Codex sign-in waits for the previous attempt's listener to unwind: that thread checks for its
/// cancellation every 100ms, so this covers a just-retired attempt with room to spare.
const BIND_WAIT: Duration = Duration::from_millis(1_000);

/// Bind the Codex client's registered loopback port, waiting briefly while a just-retired attempt releases it. `None`
/// means something else on the device holds 1455 and the caller has to fall back to a free port.
fn bind_codex_port(wait: Duration) -> Option<std::net::TcpListener> {
    let deadline = Instant::now() + wait;
    loop {
        match std::net::TcpListener::bind(("127.0.0.1", CODEX_PORT)) {
            Ok(l) => return Some(l),
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(25)),
            Err(_) => return None,
        }
    }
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
    // One loopback port per attempt: a fresh begin closes whatever this instance still has pending. The Codex client is
    // only redirected back to its registered 1455, so an abandoned attempt that kept its listener sent the next sign-in
    // to a random port the browser cannot reach - and at MAX_PENDING it refused the next one outright. Retiring first is
    // also what makes the freed port the one the next bind gets. Explicit-redirect callers own their listener, so they
    // are left alone.
    if codex && explicit.is_none() {
        let stale: Vec<String> = lock(&self.p.pending).keys().cloned().collect();
        for st in stale {
            self.p.retire(&st, "chatgpt.superseded", "chatgpt.superseded: a newer sign-in was started, use that one");
        }
    }
        let (listener, redirect) = match (&explicit, codex) {
            (Some(r), _) => {
                let port = port_of(r);
                (port.and_then(|p| std::net::TcpListener::bind(("127.0.0.1", p)).ok()), r.clone())
            }
            (None, true) => match bind_codex_port(BIND_WAIT) {
                Some(l) => (Some(l), format!("http://127.0.0.1:{CODEX_PORT}/auth/callback")),
                None => {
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
        m.retain(|_, p| p.at.elapsed() < self.p.ttl);
        if m.len() >= MAX_PENDING { return Err("chatgpt.failed: too many sign-ins in progress, finish or wait for one to expire".into()); }
        let out = json!({"authorizeUrl": authorize_url, "state": state, "redirectUri": redirect, "expiresInSec": self.p.ttl.as_secs(), "loopback": listener.is_some()});
        m.insert(state.clone(), Pending { kind: pending, at: Instant::now(), redirect: redirect.clone() });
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
            Some(p) if p.at.elapsed() >= self.p.ttl => {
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
        // The newest attempt as an object, not a count: the app needs the state to keep polling and the redirect to show,
        // and after a restart that is the only way it can pick up a flow that is still in flight. `null` when none.
        let pending = lock(&self.p.pending).iter().max_by(|a, b| a.1.at.cmp(&b.1.at)).map(|(st, p)| json!({
            "state": st, "authorizeUrl": p.kind.authorize_url(), "redirectUri": p.redirect,
        }));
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
    /// `{state}` -> `{cancelled}`. Ends a pending sign-in the caller has given up on: its loopback listener is released
    /// and a later `poll` reads a terminal `chatgpt.cancelled` instead of waiting out the TTL. Idempotent - a state that
    /// is no longer pending answers `{cancelled:false}` and changes nothing.
    pub fn cancel(&self, args: &Value) -> Result<Value, String> {
        let state = args["state"].as_str().filter(|s| !s.is_empty()).ok_or("chatgpt.invalidState: state is required")?;
        let cancelled = self.p.retire(state, "chatgpt.cancelled", "chatgpt.cancelled: sign-in cancelled");
        log::info!(target: "REEV", "REEV_AUTH cancel state={:.8} cancelled={cancelled}", state);
        Ok(json!({"cancelled": cancelled, "state": state}))
    }

    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "provider.auth.chatgpt.begin" => self.begin(args),
            "provider.auth.chatgpt.complete" => self.complete(args),
            "provider.auth.chatgpt.cancel" => self.cancel(args),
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
        // "no-api" carries supported_in_api false and is still listed: the reference's picker filters on visibility
        // only, so the flag is metadata here, not a filter.
        assert_eq!(ids, ["gpt-5.5", "no-api", "gpt-5.5-mini"]);
        assert_eq!((l[0]["displayName"].clone(), l[0]["contextWindow"].clone(), l[0]["defaultReasoningLevel"].clone()), (json!("GPT-5.5"), json!(272000), json!("medium")));
        assert!(parse_codex_models(&json!({"models":[]})).is_empty() && parse_codex_models(&json!({"error":"x"})).is_empty());
    }
}

#[cfg(test)]
mod discovery_sim {
    //! The plan's model catalog discovered end to end: a simulated sign-in and a loopback models endpoint.
    //!
    //! The session is injected where the real one arrives - a token set saved in `AuthManager` under the `chatgpt`
    //! key, exactly what `ChatGptSignIn` writes after a successful sign-in - and the endpoint is a loopback TCP
    //! server answering like `GET https://chatgpt.com/backend-api/codex/models` with the Codex catalog shape, reached
    //! through `fetch_codex_models_at`, so the real fetch runs. Nothing here ships: there is no runtime flag, no
    //! environment switch and no build feature that can make the app pretend to be signed in.
    //!
    //! These tests are `cfg(feature = "auth")`, and nothing in this crate turns that feature on: they run because
    //! another crate in the same cargo invocation (`reev-android`) depends on this one with `features = ["auth"]`, and
    //! feature unification enables it for this test target too. If that dependency or that feature ever goes, these
    //! tests stop running and nothing fails - keep the coupling in mind when the feature set changes.
    use super::*;
    use crate::auth::StaticKey;
    use crate::client::HttpModelClient;
    use crate::transport::UreqTransport;
    use crate::types::{ApiType, ModelEndpoint, TurnRequest};
    use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------- the simulated session

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}

/// What a successful sign-in leaves behind: a token set with the account id the models endpoint keys on.
fn signed_in_session() -> TokenSet {
    TokenSet {
        provider: "chatgpt".into(),
        client_id: Some("client-1".into()),
        access_token: "at-secret".into(),
        refresh_token: Some("rt-secret".into()),
        id_token: None,
        expires_at: now() + 3600,
        scopes: ["openid", "email"].iter().map(|s| s.to_string()).collect(),
        account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct-1".into()) },
        extra: Default::default(),
    }
}

// ---------------------------------------------------------------- the simulated endpoint

/// One recorded request head.
#[derive(Clone, Debug)]
struct Seen {
    line: String,
    headers: Vec<(String, String)>,
}

impl Seen {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
}

/// A loopback server standing in for the Codex models endpoint: answers every request with `status` and `body`, and
/// records what the client sent, so a test can assert the request the real fetch made.
fn models_endpoint(status: u16, body: &'static str) -> (String, Arc<Mutex<Vec<Seen>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/backend-api/codex/models", listener.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().take(4) {
            let Ok(mut c) = stream else { continue };
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
                match c.read(&mut tmp) {
                    Ok(0) | Err(_) => break,
                    Ok(k) => buf.extend_from_slice(&tmp[..k]),
                }
            }
            let head = String::from_utf8_lossy(&buf).to_string();
            let mut lines = head.split("\r\n");
            let line = lines.next().unwrap_or_default().to_string();
            let headers = lines
                .filter_map(|l| l.split_once(':'))
                .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
                .collect();
            log.lock().unwrap().push(Seen { line, headers });
            let resp = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = c.write_all(resp.as_bytes());
        }
    });
    (url, seen)
}

/// A port nothing listens on: the fetch cannot connect, which is the `network` state.
fn refused_endpoint() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/backend-api/codex/models", listener.local_addr().unwrap());
    drop(listener);
    url
}

// ---------------------------------------------------------------- the rig

struct Rig {
    dir: Arc<ProviderDirectory>,
    rt: Arc<ProviderRuntime>,
    auth: Arc<AuthManager>,
}

fn rig(catalog: CatalogFn) -> Rig {
    let d = std::env::temp_dir().join(format!("cgs-disc-{}-{}", std::process::id(), now()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let dir = Arc::new(ProviderDirectory::from_file(d.join("p.json")));
    let auth = Arc::new(AuthManager::new(Arc::new(MemoryTokenStore::default())));
    let src = Arc::new(ChatGptAccountSource::new(auth.clone(), &dir, Target::CodexPlan).with_catalog(catalog));
    let rt = Arc::new(ProviderRuntime::new(dir.clone(), Some(src)));
    rt.start();
    Rig { dir, rt, auth }
}

/// The catalog fetch as production wires it - same query value, same timeout shape - against a loopback endpoint.
fn catalog_from(url: &str) -> CatalogFn {
    let url = format!("{url}?client_version={CODEX_CLIENT_VERSION}");
    Arc::new(move |a: &AuthManager, k: &str| fetch_codex_models_at(&url, a, k, Duration::from_secs(5)))
}

/// Signed in, with the account's catalog fetched from `url` by the real fetch path.
fn signed_in_at(url: String) -> Rig {
    let r = rig(catalog_from(&url));
    r.auth.save(PROVIDER_KEY, &signed_in_session()).unwrap();
    r.rt.refresh("test");
    r
}

fn discovery_of(r: &Rig) -> Value {
    r.dir.find_raw(PLAN_PROVIDER_ID).unwrap()["config"]["discovery"].clone()
}

fn published_ids(r: &Rig) -> Vec<String> {
    let rule = r.dir.find_raw(PLAN_PROVIDER_ID).unwrap();
    rule["config"]["builtinModelIds"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_default()
}

fn entitled(r: &Rig) -> Value {
    r.dir.find_raw(PLAN_PROVIDER_ID).unwrap()["config"]["access"]["entitled"].clone()
}

// ---------------------------------------------------------------- the catalog the endpoint answers with

/// A Codex catalog: several models, priorities out of order, one hidden entry, one entry the API does not support
/// (still listed - the reference's picker does not filter on that flag), one duplicate slug and one blank slug.
/// Exactly what the endpoint sends the Codex CLI identity.
const CATALOG: &str = r#"{"models":[
 {"slug":"gpt-5-codex","display_name":"GPT-5-Codex","priority":0,"visibility":"list","context_window":272000,"default_reasoning_level":"medium"},
 {"slug":"gpt-5.1-codex-max","display_name":"GPT-5.1-Codex-Max","priority":1,"visibility":"list","context_window":400000,"default_reasoning_level":"high"},
 {"slug":"gpt-5.1-codex","display_name":"GPT-5.1-Codex","priority":2,"visibility":"list","context_window":272000,"default_reasoning_level":"medium"},
 {"slug":"gpt-5.1","display_name":"GPT-5.1","priority":3,"visibility":"list","context_window":272000,"default_reasoning_level":"low"},
 {"slug":"codex-mini-latest","display_name":"Codex Mini","priority":4,"visibility":"list","context_window":192000},
 {"slug":"internal-canary","display_name":"Internal","priority":0,"visibility":"hidden"},
 {"slug":"gpt-5.1","display_name":"duplicate slug","priority":9},
 {"slug":"","display_name":"blank slug","priority":0},
 {"slug":"o5-preview","display_name":"O5","priority":5,"supported_in_api":false}
]}"#;

const DISCOVERED: [&str; 6] = ["gpt-5-codex", "gpt-5.1-codex-max", "gpt-5.1-codex", "gpt-5.1", "codex-mini-latest", "o5-preview"];

/// The entry from the device screenshot (Settings > Discover models, 11:57), completed with the fields the Codex
/// `ModelInfo` carries: `supported_in_api` false, which used to be enough to drop it from the list.
const HIS_BODY: &str = r#"{"models":[{"slug":"codex-auto-review","prefer_websockets":true,"support_verbosity":true,"default_verbosity":"low","apply_patch_tool_type":"freeform","web_search_tool_type":"text_and_image","input_modalities":["text","image"],"supports_image_detail_original":true,"truncation_policy":{"mode":"tokens","limit":10000},"display_name":"Codex Auto Review","visibility":"list","supported_in_api":false,"priority":0}]}"#;

#[test]
fn a_model_the_api_does_not_support_is_still_listed() {
    let body: Value = serde_json::from_str(HIS_BODY).unwrap();
    let list = parse_codex_models(&body);
    assert_eq!(list.len(), 1, "the entry is listable; the API flag is not the picker's business: {list:?}");
    assert_eq!(list[0]["id"], json!("codex-auto-review"));
}

#[test]
fn a_simulated_sign_in_discovers_the_account_catalog_and_publishes_it() {
    let (url, seen) = models_endpoint(200, CATALOG);
    let r = signed_in_at(url);

    // the request the real fetch made, with the session's own credentials
    let requests = seen.lock().unwrap().clone();
    assert!(!requests.is_empty(), "the catalog endpoint was never called");
    for req in &requests {
        assert_eq!(req.line, format!("GET /backend-api/codex/models?client_version={CODEX_CLIENT_VERSION} HTTP/1.1"), "the version this app claims, never a stale literal");
        assert_eq!(req.header("authorization"), Some("Bearer at-secret"), "the signed-in session's bearer");
        assert_eq!(req.header("chatgpt-account-id"), Some("acct-1"), "the account id the endpoint keys on");
        assert_eq!(req.header("originator"), Some("codex_cli_rs"), "the Codex CLI identity");
        assert_eq!(req.header("accept"), Some("application/json"));
    }

    // the provider is published entitled, carrying the account's own catalog in the backend's priority order
    assert_eq!(entitled(&r), json!(true));
    assert_eq!(published_ids(&r), DISCOVERED.to_vec(), "priority order, hidden/duplicate/blank entries dropped, the API-unsupported one listed");
    assert_eq!(discovery_of(&r), json!({"state": "ok"}));

    // the list a model picker reads is the discovered one, in the same order
    let listed: Vec<String> = r
        .dir
        .catalog(&r.dir.rules())
        .iter()
        .filter(|e| e["ref"]["providerId"] == PLAN_PROVIDER_ID)
        .filter_map(|e| e["ref"]["modelId"].as_str().map(String::from))
        .collect();
    assert_eq!(listed, DISCOVERED.to_vec());
    assert!(!listed.contains(&"internal-canary".to_string()));
    assert!(listed.contains(&"o5-preview".to_string()), "listed: the reference's picker never filters on supported_in_api");
}

#[test]
fn any_discovered_model_can_be_selected_and_is_the_model_the_request_sends() {
    let (url, _seen) = models_endpoint(200, CATALOG);
    let r = signed_in_at(url);

    for id in DISCOVERED {
        let found = r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": id})).unwrap();
        assert_eq!(found.model_id, id, "the picker's choice resolves to itself");
        let cfg = &found.rule["config"];
        let ep = ModelEndpoint {
            api_type: ApiType::parse(cfg["api"]["type"].as_str().unwrap()).unwrap(),
            base_url: cfg["api"]["baseUrl"].as_str().unwrap().into(),
            model_id: found.model_id.clone(),
            headers: vec![],
        };
        let client = HttpModelClient::new(ep, Arc::new(StaticKey("at-secret".into())), Arc::new(UreqTransport::new()), &r.dir.rules()).unwrap();
        // the level the picker would pre-select for this model, exactly as the composer sends it
        let entry = r.dir.catalog(&r.dir.rules()).into_iter().find(|e| e["ref"]["modelId"] == json!(id)).expect("the model is in the picker");
        let level = entry["reasoning"]["defaultLevel"].as_str().unwrap_or_default().to_string();
        assert!(!level.is_empty(), "{id} offers no reasoning level to the picker");
        let mut req = TurnRequest::new("be brief", vec![json!({"role": "user", "content": "hi"})]);
        req.reasoning_level = level.clone();
        let body = client.build_body(&req).unwrap();
        assert_eq!(body["model"], json!(id), "the selected model is the one on the wire, not a fixed id");
        assert_eq!(body["store"], json!(false), "the Codex backend requirements still apply");
        assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
    }

    // a model the account does not list is refused, never silently swapped for another
    let e = r.dir.find_selection(&json!({"providerId": PLAN_PROVIDER_ID, "modelId": "gpt-4o"})).unwrap_err();
    assert!(format!("{e}").contains("not available"), "a model outside the catalog stops the send: {e}");
}

#[test]
fn every_reachable_discovery_failure_publishes_its_own_state() {
    // (server status, body, expected discovery, what the state means)
    let cases: [(u16, &'static str, Value); 6] = [
        (403, r#"{"detail":"forbidden"}"#, json!({"state": "failed", "code": "http_403", "message": "ChatGPT refused to list its models."})),
        (404, r#"{"detail":"not found"}"#, json!({"state": "failed", "code": "http_404", "message": "ChatGPT refused to list its models."})),
        (500, r#"{"detail":"boom"}"#, json!({"state": "failed", "code": "http_500", "message": "ChatGPT refused to list its models."})),
        (200, "<html>gateway</html>", json!({"state": "failed", "code": "not_json", "message": "ChatGPT answered with something other than a model list."})),
        (200, r#"{"models":[]}"#, json!({"state": "failed", "code": "empty_catalog", "message": "ChatGPT returned no models this app can list."})),
        // Both entries non-listable by visibility, which is the only filter there is now; the API flag no longer
        // empties a catalog on its own.
        (200, r#"{"models":[{"slug":"internal","visibility":"hide"},{"slug":"x","visibility":"none"}]}"#, json!({"state": "failed", "code": "empty_catalog", "message": "ChatGPT returned no models this app can list."})),
    ];
    for (status, body, want) in cases {
        let (url, _seen) = models_endpoint(status, body);
        let r = signed_in_at(url);
        assert_eq!(discovery_of(&r), want, "HTTP {status} {body}");
        assert_eq!(entitled(&r), json!(true), "a failed discovery keeps the provider entitled so Discover still works");
        assert!(published_ids(&r).is_empty(), "a failed discovery publishes no models");
        let listed: Vec<Value> = r.dir.catalog(&r.dir.rules()).into_iter().filter(|e| e["ref"]["providerId"] == PLAN_PROVIDER_ID).collect();
        assert!(listed.is_empty(), "a failed discovery offers nothing to pick");
    }

    // the transport never connected: its own state, not an HTTP one
    let r = signed_in_at(refused_endpoint());
    assert_eq!(discovery_of(&r), json!({"state": "failed", "code": "network", "message": "Could not reach ChatGPT."}));
    assert_eq!(entitled(&r), json!(true));
    assert!(published_ids(&r).is_empty());
}

#[test]
fn a_signed_out_session_never_reaches_the_endpoint_and_is_not_entitled() {
    let (url, seen) = models_endpoint(200, CATALOG);
    // the same source and endpoint, but no token set: the app's state before a sign-in
    let r = rig(catalog_from(&url));
    r.rt.refresh("test");

    assert!(seen.lock().unwrap().is_empty(), "signed out, the catalog endpoint is never called");
    assert_eq!(entitled(&r), json!(false), "fail closed");
    assert_eq!(
        discovery_of(&r),
        json!({"state": "failed", "code": "not_signed_in", "message": "Sign in with ChatGPT to list its models."}),
        "signed out, the provider says so instead of publishing an absence"
    );
    assert!(published_ids(&r).is_empty());

    // the fetch itself names the state the shell maps when something does call it
    let e = fetch_codex_models_at(&url, &r.auth, PROVIDER_KEY, Duration::from_secs(1)).unwrap_err();
    assert!(e.contains("notSignedIn"), "{e}");
    assert_eq!(discovery_from_error(&e), json!({"state": "failed", "code": "not_signed_in", "message": "Sign in with ChatGPT to list its models."}));
}

#[test]
fn an_unrecognised_fetch_error_keeps_the_generic_line() {
    // No server can produce this: every error the fetch builds has a known code. `unknown` exists for the next
    // failure shape someone adds, so it is driven through the same publication path with an error the mapping has
    // never seen, and it must keep the generic message rather than inventing one.
    let r = rig(Arc::new(|_: &AuthManager, _: &str| Err("chatgpt.failed: the account is in a region we have not seen".into())));
    r.auth.save(PROVIDER_KEY, &signed_in_session()).unwrap();
    r.rt.refresh("test");
    assert_eq!(
        discovery_of(&r),
        json!({"state": "failed", "code": "unknown", "message": "ChatGPT could not list its models."})
    );
    assert_eq!(entitled(&r), json!(true));
    assert!(published_ids(&r).is_empty());
}

    /// A catalog entry the endpoint describes with nothing but a slug.
    const BARE: &str = r#"{"models":[{"slug":"gpt-5.1-codex","priority":1,"visibility":"list"}]}"#;

    #[test]
    fn the_account_catalog_names_and_measures_its_own_models() {
        let (url, _seen) = models_endpoint(200, CATALOG);
        let r = signed_in_at(url);
        let cat = r.dir.catalog(&r.dir.rules());
        let entry = |id: &str| {
            cat.iter()
                .find(|e| e["ref"]["providerId"] == PLAN_PROVIDER_ID && e["ref"]["modelId"] == json!(id))
                .unwrap_or_else(|| panic!("{id} is not in the picker"))
                .clone()
        };

        // the name the endpoint gave, not the id
        assert_eq!(entry("gpt-5.1-codex")["label"], json!("GPT-5.1-Codex"));
        assert_eq!(entry("gpt-5.1-codex-max")["label"], json!("GPT-5.1-Codex-Max"));
        // the window the endpoint gave, where the bundled rule says 272000 for every Codex model
        assert_eq!(entry("gpt-5.1-codex-max")["contextWindow"], json!(400000));
        assert_eq!(entry("codex-mini-latest")["contextWindow"], json!(192000));
        // the default level the endpoint gave (the rule would pick the highest declared, "high")
        assert_eq!(entry("gpt-5-codex")["reasoning"]["defaultLevel"], json!("medium"));
        // the allowed list is still the rules': the endpoint sends a default level but no list
        let codex = entry("gpt-5-codex");
        let levels: Vec<&str> = codex["reasoning"]["levels"].as_array().unwrap().iter().filter_map(|l| l["value"].as_str()).collect();
        assert_eq!(levels, ["low", "medium", "high"]);

        // and it is carried in the model rule config, in its own section
        let rule = r.dir.rules().resolve("gpt-5.1-codex-max", ApiType::OpenAiResponses, "https://chatgpt.com/backend-api/codex").unwrap();
        assert_eq!(rule.config["discovery"]["displayName"], json!("GPT-5.1-Codex-Max"));
        assert_eq!(rule.config["discovery"]["contextWindow"], json!(400000));
        assert_eq!(rule.config["discovery"]["defaultReasoningLevel"], json!("high"));
        // nothing discovery wrote touched a field the user edits
        assert_eq!(rule.config["properties"]["contextWindow"], json!(272000), "the rule's own window is untouched");
        assert!(rule.config.get("displayName").is_none(), "no top-level name: the editable name lives in the user's model config");
    }

    #[test]
    fn a_catalog_entry_with_nothing_falls_back_to_the_rules() {
        let (url, _seen) = models_endpoint(200, BARE);
        let r = signed_in_at(url);
        let e = r.dir.catalog(&r.dir.rules()).into_iter().find(|e| e["ref"]["providerId"] == PLAN_PROVIDER_ID).expect("the model is listed");
        assert_eq!(e["label"], json!("gpt-5.1-codex"), "no name from the endpoint: the id");
        assert_eq!(e["contextWindow"], json!(272000), "no window from the endpoint: the rule's");
        assert_eq!(e["reasoning"]["defaultLevel"], json!("high"), "no default from the endpoint: the rule's highest declared");
    }

#[test]
fn a_non_2xx_answer_keeps_the_response_body_in_the_error() {
    let (url, _seen) = models_endpoint(403, r#"{"error":{"message":"unsupported client_version, upgrade required"}}"#);
    let auth = AuthManager::new(Arc::new(MemoryTokenStore::default()));
    auth.save(PROVIDER_KEY, &signed_in_session()).unwrap();
    let e = fetch_codex_models_at(&format!("{url}?client_version={CODEX_CLIENT_VERSION}"), &auth, PROVIDER_KEY, Duration::from_secs(5)).unwrap_err();
    assert!(e.contains("the models endpoint answered HTTP 403"), "{e}");
    assert!(e.contains("unsupported client_version, upgrade required"), "the body the endpoint answered with: {e}");
    assert_eq!(discovery_from_error(&e)["code"], json!("http_403"), "the status is still read out of the error");
}

#[test]
fn an_empty_catalog_error_keeps_the_response_body() {
    let (url, _seen) = models_endpoint(200, r#"{"models":[]}"#);
    let auth = AuthManager::new(Arc::new(MemoryTokenStore::default()));
    auth.save(PROVIDER_KEY, &signed_in_session()).unwrap();
    let e = fetch_codex_models_at(&format!("{url}?client_version={CODEX_CLIENT_VERSION}"), &auth, PROVIDER_KEY, Duration::from_secs(5)).unwrap_err();
    assert!(e.contains("no visible models"), "{e}");
    assert!(e.contains(r#"{"models":[]}"#), "what the endpoint answered: {e}");
    assert_eq!(discovery_from_error(&e)["code"], json!("empty_catalog"));
}

/// The shape the endpoint answered a real device with (Settings > Discover models, 11:57): the entries carry the
/// Codex `ModelInfo` fields - `support_verbosity`, `truncation_policy`, `supports_image_detail_original` - and the
/// first is an internal model. `visibility` is what the picker filter reads; `hide` and `none` are the values the
/// Codex catalog uses for models it does not list.
const DEVICE_BODY: &str = r#"{"models":[
 {"slug":"codex-auto-review","prefer_websockets":true,"support_verbosity":true,"default_verbosity":"low","apply_patch_tool_type":"freeform","web_search_tool_type":"text_and_image","input_modalities":["text","image"],"supports_image_detail_original":true,"truncation_policy":{"mode":"tokens","limit":10000},"display_name":"Codex Auto Review","visibility":"hide","supported_in_api":true,"priority":0},
 {"slug":"internal-canary","display_name":"Internal","visibility":"none","supported_in_api":false,"priority":1,"truncation_policy":{"mode":"tokens","limit":10000}}
]}"#;

#[test]
fn a_catalog_with_nothing_listable_names_what_came_back_not_the_account() {
    let (url, _seen) = models_endpoint(200, DEVICE_BODY);
    let auth = AuthManager::new(Arc::new(MemoryTokenStore::default()));
    auth.save(PROVIDER_KEY, &signed_in_session()).unwrap();
    let e = fetch_codex_models_at(&format!("{url}?client_version={CODEX_CLIENT_VERSION}"), &auth, PROVIDER_KEY, Duration::from_secs(5)).unwrap_err();
    // The code the UI maps stays the same, so the screen keeps its own copy.
    assert!(e.contains("no visible models"), "{e}");
    assert_eq!(discovery_from_error(&e)["code"], json!("empty_catalog"));
    // What it must not do is claim the account has no models: the body plainly carried two.
    assert!(!e.contains("the account has"), "the account is not the thing that failed: {e}");
    // And it has to carry the facts that name the cause: how many came back, under which visibility values.
    assert!(e.contains("returned 2 entries"), "{e}");
    assert!(e.contains("visibility: hide=1, none=1"), "{e}");
    assert!(e.contains("supported_in_api=false: 1"), "{e}");
    assert!(e.contains(&format!("client_version {CODEX_CLIENT_VERSION}")), "{e}");
}

#[test]
fn the_device_catalog_shape_is_read_when_an_entry_is_listable() {
    // Same body, one entry marked listable: the parser reads the slug out of the newer field set and the
    // discovery succeeds. This is what proves the shape itself is understood and the filter is what emptied it.
    let body: Value = serde_json::from_str(&DEVICE_BODY.replace(r#""visibility":"hide""#, r#""visibility":"list""#)).unwrap();
    let list = parse_codex_models(&body);
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["id"], json!("codex-auto-review"));
}

#[test]
fn the_body_hint_is_capped_at_300_chars_and_kept_to_one_line() {
    assert_eq!(body_hint("line one\nline two"), "; body starts: line one line two");
    let h = body_hint(&"x".repeat(400));
    assert_eq!(h.len(), "; body starts: ".len() + 300, "capped at 300 chars");
    assert!(body_hint("").is_empty() && body_hint(" \n\t ").is_empty());
}
}

#[cfg(test)]
mod parse_levels_tests {
    use super::*;

    /// No captured `/models` body exists in this tree, so this pins the reader on the shape the tree's own Codex
    /// catalog parser already expects from that body (`supported_reasoning_levels`, objects with `effort`). What the
    /// test protects is that the array reaches the discovery section instead of being dropped, which is what starved
    /// the picker row of its levels.
    #[test]
    fn an_allowed_levels_array_survives_the_parse() {
        let body = json!({"models": [{"slug": "gpt-5-codex", "display_name": "GPT-5-Codex", "context_window": 272000,
            "default_reasoning_level": "medium",
            "supported_reasoning_levels": [{"effort": "low"}, {"effort": "medium"}, {"effort": "high"}]}]});
        let m = &parse_codex_models(&body)[0];
        assert_eq!(m["reasoningLevels"], json!(["low", "medium", "high"]));
        // plain strings read the same way, and a body without the field publishes no list, so the rule supplies it
        let plain = json!({"models": [{"slug": "gpt-5-codex", "supported_reasoning_levels": ["low", "high"]}]});
        assert_eq!(parse_codex_models(&plain)[0]["reasoningLevels"], json!(["low", "high"]));
        let bare = json!({"models": [{"slug": "gpt-5-codex"}]});
        assert!(parse_codex_models(&bare)[0].get("reasoningLevels").is_none());
    }
}

#[cfg(test)]
mod quota_stale_tests {
    //! The sequence that produced the false "limit reached": a read taken while a window was spent, still in the
    //! cache after that window's reset. The card is served the old numbers; the view is the thing that decides they
    //! are old enough to ask for new ones. The payload here is built by the same normalizer the fetch uses, so what
    //! is asserted is the state the card really receives.
    use super::*;

    /// Signed in, nothing read yet. The cache decisions below touch no token and no network.
    fn signed_in() -> ChatGptSignIn {
        let auth = Arc::new(AuthManager::new(Arc::new(reev_agent_auth::token::MemoryTokenStore::default())));
        ChatGptSignIn::new_codex(
            auth,
            Arc::new(CodexLegacy::default()),
            Arc::new(Http::new("reev/reev-agent-auth")),
            None,
        )
    }

    /// What the usage endpoint answered while the session window was spent: `limit_reached` true, the session window
    /// at 100% used with a reset that has since passed (2023-11-14T22:13:20Z), and a weekly window with room left.
    fn spent_body() -> Value {
        json!({
            "plan_type": "plus",
            "rate_limit": {
                "limit_reached": true,
                "primary_window": {"used_percent": 100, "reset_at": 1_700_000_000},
                "secondary_window": {"used_percent": 55, "reset_at": 1_900_000_000}
            },
            "rate_limit_reset_credits": {"available_count": 1}
        })
    }

    /// The payload as the fetch publishes it: the normalizer's shape plus the read's own time.
    fn spent_payload(fetched_at_ms: i64) -> Value {
        let mut v = normalize_quota_body(&spent_body());
        v["fetchedAt"] = json!(fetched_at_ms);
        v
    }

    #[test]
    fn a_stale_read_is_served_and_the_view_asks_for_a_new_one() {
        let s = signed_in();
        let payload = spent_payload(1_700_000_060_000);
        // The cache holds a read older than the window it is kept for: the state the card used to paint forever.
        *lock(&s.p.quota_cache) = Some((Instant::now() - QUOTA_CACHE_TTL - Duration::from_secs(1), payload.clone()));

        // What the card is served between the view and the refresh: the old numbers, unchanged.
        assert_eq!(s.cached_quota(), Some(payload.clone()), "the view still serves the read on hand");
        // And the view's own answer to "is this read too old": yes, so it kicks one refresh.
        assert!(s.quota_is_stale(), "a read older than the cache window is stale");

        // The state itself: the provider-wide flag the card used to paint is true, and the session window it
        // describes has 0% left with its reset in the past - the false "reached" the report was about.
        assert_eq!(payload["limitReached"], json!(true));
        assert_eq!(payload["quotas"]["session"]["remainingPercent"], json!(0.0));
        assert_eq!(payload["quotas"]["session"]["resetAt"], json!("2023-11-14T22:13:20Z"));
        assert_eq!(payload["quotas"]["weekly"]["remainingPercent"], json!(45.0));
        println!("served payload: {payload}");
    }

    #[test]
    fn a_fresh_read_is_served_without_asking_again() {
        let s = signed_in();
        let payload = spent_payload(crate::usage::now_ms());
        *lock(&s.p.quota_cache) = Some((Instant::now(), payload.clone()));
        assert_eq!(s.cached_quota(), Some(payload));
        assert!(!s.quota_is_stale(), "a read inside the cache window is served as is");
    }

    #[test]
    fn nothing_read_yet_is_stale_and_serves_nothing() {
        let s = signed_in();
        assert_eq!(s.cached_quota(), None);
        assert!(s.quota_is_stale(), "no read at all is the stalest state there is");
    }
}
