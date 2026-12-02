//! OAuth session store (credential keys identical to the original OAuthCredentialRepo) and the
//! pending-state lifecycle (state generation, 5 min timeout, callback validation, session generation).
//! Network exchange is behind `OAuthProviderAdapter` so it can be mocked and replaced.
use crate::credential::CredentialService;
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ACTIVE_PROVIDER_KEY: &str = "oauth:active_provider";
const LOGIN_ATTRIBUTION_KEY: &str = "oauth:login_attribution";
const ZCODE_JWT_TOKEN_KEY: &str = "zcodejwttoken";
pub const OAUTH_TIMEOUT: Duration = Duration::from_secs(5 * 60);
pub const ZAI: &str = "zai";
pub const BIGMODEL: &str = "bigmodel";

fn access_key(p: &str) -> String { format!("oauth:{p}:access_token") }
fn refresh_key(p: &str) -> String { format!("oauth:{p}:refresh_token") }
fn user_key(p: &str) -> String { format!("oauth:{p}:user_info") }

#[derive(Debug, Clone, PartialEq)]
pub struct TokenSet {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub zcode_jwt_token: Option<String>,
}

pub trait OAuthProviderAdapter: Send + Sync {
    fn id(&self) -> &str;
    fn label(&self) -> &str;
    fn enabled(&self) -> bool { true }
    fn authorize_url(&self, state: &str) -> String;
    /// Exchange an authorization code. Returns tokens and the user profile JSON
    /// (`{id, username, displayName, avatarUrl?}`).
    fn exchange_code(&self, code: &str) -> ServiceResult<(TokenSet, Value)>;
    /// Same as `exchange_code` but with the flow `state` (the real providers send it to the token route).
    fn exchange_code_with_state(&self, code: &str, _state: &str) -> ServiceResult<(TokenSet, Value)> { self.exchange_code(code) }
    fn refresh(&self, refresh_token: &str) -> ServiceResult<TokenSet>;
    /// Normalize a token set returned by the CLI polling flow (Z.AI converts to the business token).
    fn normalize_polled(&self, t: TokenSet) -> ServiceResult<TokenSet> { Ok(t) }
}

#[derive(Clone)]
struct Polling { expires_at: i64, next_poll_at: i64, interval_ms: i64, token: String, url: String }

#[derive(PartialEq, Clone, Copy)]
enum Phase {
    AwaitingAttributionOrCode,
    AwaitingCodeAfterAttribution,
}

struct Pending {
    provider: String,
    created: Instant,
    phase: Phase,
    polling: Option<Polling>,
}

/// Dedup window for a late deep-link callback arriving after the polling flow completed
/// (TS recentlyCompletedPollingState + COMPLETED_POLLING_STATE_GRACE_MS).
struct CompletedPolling {
    state: String,
    generation: u64,
    expires_at: i64,
    provider: String,
}
const COMPLETED_GRACE_MS: i64 = 30_000;

/// Transport and endpoint env for the CLI polling flow.
#[derive(Clone)]
pub struct PollingConfig {
    pub http: Arc<dyn crate::oauth_providers::HttpClient>,
    pub env: HashMap<String, String>,
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum JwtExpiration { Expired, Valid, Unknown }
/// TS resolveJwtExpiration (exp only, 30s clock skew, no signature check).
pub fn jwt_expiration(token: &str, now_ms: i64) -> JwtExpiration {
    use base64::Engine;
    let Some(seg) = token.split('.').nth(1).filter(|s| !s.is_empty()) else { return JwtExpiration::Unknown };
    let std: String = seg.chars().map(|c| match c { '-' => '+', '_' => '/', c => c }).filter(|c| *c != '=').collect();
    let cfg = base64::engine::GeneralPurposeConfig::new().with_decode_allow_trailing_bits(true).with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent);
    let engine = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, cfg);
    let Ok(bytes) = engine.decode(std.as_bytes()) else { return JwtExpiration::Unknown };
    let Ok(v) = serde_json::from_slice::<Value>(&bytes) else { return JwtExpiration::Unknown };
    let Some(exp) = v.get("exp").and_then(|e| e.as_f64()).filter(|e| e.is_finite() && *e > 0.0) else { return JwtExpiration::Unknown };
    if (now_ms as f64) + 30_000.0 >= exp * 1000.0 { JwtExpiration::Expired } else { JwtExpiration::Valid }
}
fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }

pub struct OAuthService {
    creds: Arc<CredentialService>,
    adapters: Vec<Box<dyn OAuthProviderAdapter>>,
    pending: Mutex<HashMap<String, Pending>>,
    completed: Mutex<Option<CompletedPolling>>,
    session_generation: Mutex<u64>,
    timeout: Duration,
    polling_cfg: Mutex<Option<PollingConfig>>,
    flow_gen: Mutex<u64>,
    /// Provider whose init request is in flight (TS oauthFlowStartProvider).
    flow_start_provider: Mutex<Option<String>>,
    /// Serializes every session mutation (TS runSessionMutation queue).
    queue: Mutex<()>,
    listeners: Mutex<Vec<SessionListener>>,
    on_provider_logout: Mutex<Option<ProviderLogoutFn>>,
    env: Mutex<HashMap<String, String>>,
}

/// `onDidChangeSession` payload: "signed-in" | "signed-out".
pub type SessionListener = Arc<dyn Fn(&str) + Send + Sync>;
/// `onProviderLogout(provider, accountIdentity)`.
pub type ProviderLogoutFn = Arc<dyn Fn(&str, Option<&str>) -> ServiceResult<()> + Send + Sync>;

impl OAuthService {
    pub fn new(creds: Arc<CredentialService>, adapters: Vec<Box<dyn OAuthProviderAdapter>>) -> Self {
        Self { creds, adapters, pending: Mutex::new(HashMap::new()), completed: Mutex::new(None), session_generation: Mutex::new(0), timeout: OAUTH_TIMEOUT, polling_cfg: Mutex::new(None), flow_gen: Mutex::new(0), flow_start_provider: Mutex::new(None), queue: Mutex::new(()), listeners: Mutex::new(Vec::new()), on_provider_logout: Mutex::new(None), env: Mutex::new(HashMap::new()) }
    }
    pub fn set_polling(&self, cfg: PollingConfig) { *self.polling_cfg.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg); }
    pub fn set_env(&self, env: HashMap<String, String>) { *self.env.lock().unwrap_or_else(|e| e.into_inner()) = env; }
    pub fn on_did_change_session(&self, l: SessionListener) { self.listeners.lock().unwrap_or_else(|e| e.into_inner()).push(l); }
    pub fn set_provider_logout(&self, f: ProviderLogoutFn) { *self.on_provider_logout.lock().unwrap_or_else(|e| e.into_inner()) = Some(f); }
    fn fire(&self, state: &str) {
        let ls: Vec<SessionListener> = self.listeners.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for l in ls { l(state); }
    }
    fn notify_provider_logout(&self, provider: &str, identity: Option<&str>) -> ServiceResult<()> {
        let f = self.on_provider_logout.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match f { Some(f) => f(provider, identity), None => Ok(()) }
    }
    /// Persist under the session queue; fires "signed-in" only after the credentials are written.
    fn persist_session(&self, provider: &str, t: &TokenSet, profile: &Value) -> ServiceResult<()> {
        let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        self.save_session(provider, t, profile)?;
        drop(_q);
        self.fire("signed-in");
        Ok(())
    }
    fn profile_id(&self, provider: &str) -> Option<String> {
        let raw = self.creds.load(&user_key(provider)).ok().flatten()?;
        serde_json::from_str::<Value>(&raw).ok()?.get("id").and_then(|v| v.as_str()).map(|s| s.to_string())
    }
    fn clear_provider(&self, p: &str) -> ServiceResult<()> {
        for k in [access_key(p), refresh_key(p), user_key(p)] { self.creds.delete(&k)?; }
        if p == ZAI || p == BIGMODEL { self.creds.delete(ZCODE_JWT_TOKEN_KEY)?; }
        Ok(())
    }
    /// TS logoutActiveSession. `is_current` is re-checked inside the session queue, so a 401 for an
    /// old credential never clears a session committed meanwhile.
    fn logout_active_session(&self, is_current: Option<&dyn Fn() -> bool>) -> ServiceResult<bool> {
        let (active, identity) = {
            let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = is_current { if !c() { return Ok(false); } }
            let active = self.get_active_provider()?;
            let identity = active.as_deref().and_then(|p| self.profile_id(p));
            *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            if let Some(a) = &active { self.clear_provider(a)?; }
            self.creds.delete(ACTIVE_PROVIDER_KEY)?;
            self.fire("signed-out");
            (active, identity)
        };
        if let Some(a) = active {
            self.cancel_pending_for(Some(&a));
            if let Err(e) = self.notify_provider_logout(&a, identity.as_deref()) {
                if is_current.is_none() { return Err(e); }
            }
        }
        Ok(true)
    }
    /// Host 401 entry (TS logoutIfCurrentCredentialRequest). `authorization` is the raw header value.
    pub fn logout_if_current_credential_request(&self, url: &str, authorization: Option<&str>) -> ServiceResult<bool> {
        let env = self.env.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let creds = self.creds.clone();
        let check = move || crate::oauth_unauthorized::is_current_oauth_credential_request(url, authorization, &creds, &env);
        self.logout_active_session(Some(&check))
    }
    pub fn with_timeout(mut self, t: Duration) -> Self { self.timeout = t; self }

    fn adapter(&self, id: &str) -> ServiceResult<&dyn OAuthProviderAdapter> {
        self.adapters.iter().find(|a| a.id() == id).map(|a| a.as_ref()).ok_or_else(|| ServiceError::NotFound(format!("unknown oauth provider {id}")))
    }

    pub fn get_providers(&self) -> Value {
        Value::Array(self.adapters.iter().filter(|a| a.enabled()).map(|a| json!({"id": a.id(), "label": a.label()})).collect())
    }
    pub fn get_active_provider(&self) -> ServiceResult<Option<String>> {
        match self.creds.load(ACTIVE_PROVIDER_KEY) {
            Err(ServiceError::Decrypt(_)) => { self.clear_corrupt()?; Ok(None) }
            r => r,
        }
    }
    /// A decrypt failure equals a forced logout of every known provider (TS clearCorruptOAuthSession):
    /// clear the OAuth namespaces, fire "signed-out", then notify derived-provider cleanup.
    /// Cleanup failures never block recovery.
    fn clear_corrupt(&self) -> ServiceResult<()> {
        for p in [ZAI, BIGMODEL] {
            for k in [access_key(p), refresh_key(p), user_key(p)] { self.creds.delete(&k)?; }
        }
        for k in [ACTIVE_PROVIDER_KEY, ZCODE_JWT_TOKEN_KEY] { self.creds.delete(k)?; }
        self.fire("signed-out");
        for p in [BIGMODEL, ZAI] { let _ = self.notify_provider_logout(p, None); }
        Ok(())
    }
    pub fn load_token_set(&self, provider: &str) -> ServiceResult<Option<TokenSet>> {
        let r = (|| -> ServiceResult<Option<TokenSet>> {
            let Some(access) = self.creds.load(&access_key(provider))? else { return Ok(None) };
            let refresh = self.creds.load(&refresh_key(provider))?.filter(|s| !s.is_empty());
            let jwt = if provider == ZAI || provider == BIGMODEL { self.creds.load(ZCODE_JWT_TOKEN_KEY)?.filter(|s| !s.is_empty()) } else { None };
            Ok(Some(TokenSet { access_token: access, refresh_token: refresh, zcode_jwt_token: jwt }))
        })();
        match r { Err(ServiceError::Decrypt(_)) => { self.clear_corrupt()?; Ok(None) } r => r }
    }
    fn save_session(&self, provider: &str, t: &TokenSet, profile: &Value) -> ServiceResult<()> {
        // Z.AI and BigModel are mutually exclusive identities: clear the other one first
        // (before saving, so the shared zcodejwttoken is not wiped afterwards).
        for a in &self.adapters {
            if a.id() != provider { for k in [access_key(a.id()), refresh_key(a.id()), user_key(a.id())] { self.creds.delete(&k)?; } }
        }
        self.creds.save(ACTIVE_PROVIDER_KEY, provider)?;
        self.creds.save(&access_key(provider), &t.access_token)?;
        match &t.refresh_token { Some(r) => self.creds.save(&refresh_key(provider), r)?, None => self.creds.delete(&refresh_key(provider))? }
        if let Some(j) = &t.zcode_jwt_token { self.creds.save(ZCODE_JWT_TOKEN_KEY, j)?; }
        self.creds.save(&user_key(provider), &profile.to_string())
    }
    /// Cached display state: user info of the active provider, no remote validation.
    pub fn restore_cached_session(&self) -> ServiceResult<Option<Value>> {
        let r = self.restore_cached_session_state()?;
        Ok(if r["status"] == "authenticated" { Some(r["userInfo"].clone()) } else { None })
    }

    /// TS restoreCachedSessionState: `{status: "signed-out"}`, `{status: "authenticated", userInfo}` or
    /// `{status: "reauthentication-required", reason: "jwt-expired"}`. Local checks only, no network.
    /// (The legacy BigModel profile migration is dropped: this is a new app with no legacy installs.)
    pub fn restore_cached_session_state(&self) -> ServiceResult<Value> {
        let signed_out = || json!({"status": "signed-out"});
        let generation = self.session_generation();
        let Some(active) = self.get_active_provider()? else { return Ok(signed_out()) };
        let enabled = self.adapters.iter().any(|a| a.id() == active && a.enabled());
        if !enabled {
            self.creds.delete(ACTIVE_PROVIDER_KEY)?;
            return Ok(signed_out());
        }
        let profile: Value = match self.creds.load(&user_key(&active)) {
            Err(ServiceError::Decrypt(_)) => { self.clear_corrupt()?; return Ok(signed_out()) }
            Err(e) => return Err(e),
            Ok(None) => return Ok(signed_out()),
            Ok(Some(raw)) if raw.is_empty() => return Ok(signed_out()),
            Ok(Some(raw)) => match serde_json::from_str::<Value>(&raw) {
                Ok(v) if v.get("id").is_some_and(|i| i.is_string()) => v,
                _ => return Ok(signed_out()),
            },
        };
        let load_trim = |k: &str| -> ServiceResult<String> { Ok(self.creds.load(k)?.map(|v| v.trim().to_string()).unwrap_or_default()) };
        let akey = access_key(&active);
        let keys = [ZCODE_JWT_TOKEN_KEY.to_string(), akey];
        let mut tokens: Vec<(String, String)> = Vec::new();
        for k in keys {
            match load_trim(&k) {
                Ok(v) => tokens.push((k, v)),
                Err(ServiceError::Decrypt(_)) => {
                    // decrypt failure: clear only if no newer login was committed meanwhile
                    let cleared = {
                        let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                        if self.session_generation() != generation { false } else {
                            let cur_ok = self.creds.load(&access_key(&active)).ok().flatten().is_some() && self.creds.load(ZCODE_JWT_TOKEN_KEY).is_ok();
                            if cur_ok { false } else {
                                *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                                true
                            }
                        }
                    };
                    if cleared { self.clear_corrupt()?; return Ok(signed_out()); }
                    return self.restore_cached_session_state();
                }
                Err(e) => return Err(e),
            }
        }
        let now = now_ms();
        if let Some((key, val)) = tokens.iter().find(|(_, v)| !v.is_empty() && jwt_expiration(v, now) == JwtExpiration::Expired) {
            if !self.invalidate_expired_cached_session(generation, &active, &profile, val, key)? {
                return self.restore_cached_session_state();
            }
            return Ok(json!({"status": "reauthentication-required", "reason": "jwt-expired"}));
        }
        if active == ZAI && tokens[0].1.is_empty() { return Ok(signed_out()); }
        let mut ui = serde_json::Map::new();
        ui.insert("id".into(), profile["id"].clone());
        ui.insert("username".into(), profile.get("username").cloned().unwrap_or(Value::Null));
        ui.insert("displayName".into(), profile.get("displayName").cloned().unwrap_or(Value::Null));
        if let Some(av) = profile.get("avatarUrl").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) { ui.insert("avatarUrl".into(), json!(av)); }
        Ok(json!({"status": "authenticated", "userInfo": Value::Object(ui)}))
    }

    /// Only a session still identical to the startup snapshot (generation, provider, profile, JWT) is cleared.
    fn invalidate_expired_cached_session(&self, expected_gen: u64, provider: &str, profile: &Value, jwt: &str, key: &str) -> ServiceResult<bool> {
        {
            let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            let cur_provider = self.get_active_provider()?;
            let cur_profile: Option<Value> = self.creds.load(&user_key(provider))?.and_then(|r| serde_json::from_str(&r).ok());
            let cur_jwt = self.creds.load(key)?.map(|v| v.trim().to_string()).unwrap_or_default();
            if self.session_generation() != expected_gen || cur_provider.as_deref() != Some(provider) || cur_profile.as_ref() != Some(profile) || cur_jwt != jwt {
                return Ok(false);
            }
            *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            self.clear_provider(provider)?;
            self.creds.delete(ACTIVE_PROVIDER_KEY)?;
            self.fire("signed-out");
        }
        self.cancel_pending_for(Some(provider));
        // JWT is expired: the primary auth fact is already invalid, derived cleanup failure is ignored
        let id = profile.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());
        let _ = self.notify_provider_logout(provider, id.as_deref());
        Ok(true)
    }

    pub fn start_oauth(&self, provider: &str) -> ServiceResult<Value> {
        let a = self.adapter(provider)?;
        let mut raw = [0u8; 24];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut raw);
        let state: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        p.clear(); // a new flow cancels the previous one
        p.insert(state.clone(), Pending { provider: provider.into(), created: Instant::now(), phase: Phase::AwaitingAttributionOrCode, polling: None });
        Ok(json!({"authorizeUrl": a.authorize_url(&state), "state": state}))
    }

    /// Validate state, persist attribution / exchange code, persist session.
    /// Mirrors the TS phase machine: attribution-only callbacks are accepted once per state,
    /// stale/unknown states are rejected, and a late callback for a just-completed polling
    /// flow dedups to `{"kind":"duplicate"}` inside the 30s grace window.
    pub fn handle_callback(&self, url: &str) -> ServiceResult<Option<Value>> {
        let query = url.split_once('?').map(|x| x.1).unwrap_or("");
        let query = query.split('#').next().unwrap_or("");
        let mut state = None;
        let mut code = None;
        let mut attr = serde_json::Map::new();
        for kv in query.split('&') {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            let v = crate::oauth_providers::percent_decode(v);
            match k {
                "state" => state = Some(v),
                "code" => code = Some(v),
                "authCode" if code.is_none() => code = Some(v),
                "channel_id" | "utm_source" | "utm_campaign" => {
                    let t = v.trim();
                    if !t.is_empty() {
                        attr.insert(k.to_string(), json!(t));
                    }
                }
                _ => {}
            }
        }
        let attribution = if attr.is_empty() { None } else { Some(Value::Object(attr)) };
        let mismatch = || ServiceError::ui("reev.error.OAUTH_STATE_MISMATCH", "OAuth state 不匹配或已过期");
        let state_trimmed = state.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let (provider, has_polling) = {
            let p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            match state_trimmed.and_then(|st| p.get(st)) {
                Some(pend) => {
                    if pend.created.elapsed() > self.timeout
                        || pend.polling.as_ref().is_some_and(|pl| now_ms() >= pl.expires_at)
                    {
                        drop(p);
                        self.pending.lock().unwrap_or_else(|e| e.into_inner()).clear();
                        return Err(ServiceError::ui("reev.error.OAUTH_FLOW_EXPIRED", "OAuth flow 已过期"));
                    }
                    (pend.provider.clone(), pend.polling.is_some())
                }
                None => {
                    // No pending flow: a late callback for a polling flow that just completed
                    // dedups (and still preserves its attribution); anything else is rejected.
                    let completed = self.completed.lock().unwrap_or_else(|e| e.into_inner());
                    let dup = state_trimmed.and_then(|st| {
                        completed.as_ref().filter(|c| {
                            c.state == st && c.generation == *self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()) && now_ms() < c.expires_at
                        })
                    });
                    return match dup {
                        Some(c) => {
                            if let Some(a) = &attribution {
                                self.save_login_attribution(a)?;
                            }
                            Ok(Some(json!({"kind": "duplicate", "provider": c.provider})))
                        }
                        None => Err(mismatch()),
                    };
                }
            }
        };
        let _ = has_polling;
        // Attribution-only callback: an intermediate step before the final code callback.
        if attribution.is_some() && code.as_deref().is_none_or(str::is_empty) {
            {
                let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                let pend = p.get_mut(state_trimmed.unwrap_or_default()).ok_or_else(mismatch)?;
                if pend.phase == Phase::AwaitingCodeAfterAttribution {
                    return Err(ServiceError::ui("reev.error.OAUTH_ATTRIBUTION_HANDLED", "OAuth 归因回调已处理"));
                }
                pend.phase = Phase::AwaitingCodeAfterAttribution;
            }
            if let Err(e) = self.save_login_attribution(attribution.as_ref().unwrap_or(&Value::Null)) {
                let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(pend) = p.get_mut(state_trimmed.unwrap_or_default()) {
                    pend.phase = Phase::AwaitingAttributionOrCode;
                }
                return Err(e);
            }
            return Ok(Some(json!({"kind": "attribution", "provider": provider, "attribution": attribution})));
        }
        let Some(code) = code.filter(|c| !c.is_empty()) else { return Err(mismatch()) };
        if let Some(a) = &attribution {
            self.save_login_attribution(a)?;
        }
        let (tokens, profile) = self.adapter(&provider)?.exchange_code_with_state(&code, state_trimmed.unwrap_or_default())?;
        // The flow may have been cancelled or replaced while we were exchanging.
        let st = state_trimmed.unwrap_or_default().to_string();
        if self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&st).is_none() {
            return Ok(None);
        }
        self.persist_session(&provider, &tokens, &profile)?;
        *self.completed.lock().unwrap_or_else(|e| e.into_inner()) = Some(CompletedPolling {
            state: st,
            generation: *self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()),
            expires_at: now_ms() + COMPLETED_GRACE_MS,
            provider: provider.clone(),
        });
        Ok(Some(json!({"provider": provider, "user": profile})))
    }

    pub fn cancel_pending(&self) { self.cancel_pending_for(None) }
    /// TS cancelPending(provider?): a provider-scoped cancel leaves another provider's flow alone.
    pub fn cancel_pending_for(&self, provider: Option<&str>) {
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let mut sp = self.flow_start_provider.lock().unwrap_or_else(|e| e.into_inner());
        if p.is_empty() {
            // another provider's in-flight init response must survive this cancel
            if let (Some(pr), Some(start)) = (provider, sp.as_deref()) { if start != pr { return; } }
        } else if let Some(pr) = provider {
            if !p.values().any(|x| x.provider == pr) { return; }
        }
        match provider { Some(pr) if !p.is_empty() => p.retain(|_, x| x.provider != pr), _ => p.clear() }
        *sp = None;
        drop(sp);
        drop(p);
        *self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()) += 1;
    }

    pub fn refresh_token(&self, provider: Option<&str>) -> ServiceResult<()> {
        let p = match provider { Some(p) => p.to_string(), None => self.get_active_provider()?.ok_or_else(|| ServiceError::ui("reev.error.OAUTH_NO_ACTIVE_PROVIDER", "当前没有可用的登录 provider"))? };
        let cur = self.load_token_set(&p)?.ok_or_else(|| ServiceError::ui("reev.error.NOT_SIGNED_IN", "not signed in"))?;
        let rt = cur.refresh_token.ok_or_else(|| ServiceError::ui("reev.error.OAUTH_NO_REFRESH_TOKEN", "当前账号缺少 refresh_token，请重新登录"))?;
        let next = self.adapter(&p)?.refresh(&rt)?;
        self.creds.save(&access_key(&p), &next.access_token)?;
        if let Some(r) = &next.refresh_token { self.creds.save(&refresh_key(&p), r)?; }
        if let Some(j) = &next.zcode_jwt_token { self.creds.save(ZCODE_JWT_TOKEN_KEY, j)?; }
        Ok(())
    }

    pub fn logout(&self, provider: Option<&str>) -> ServiceResult<()> {
        let Some(p) = provider else { self.logout_active_session(None)?; return Ok(()) };
        let identity = {
            let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            if self.get_active_provider()?.as_deref() != Some(p) { None } else {
                let id = self.profile_id(p);
                *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                self.clear_provider(p)?;
                self.creds.delete(ACTIVE_PROVIDER_KEY)?;
                self.fire("signed-out");
                Some(id)
            }
        };
        if let Some(id) = identity { self.notify_provider_logout(p, id.as_deref())?; }
        self.cancel_pending_for(Some(p));
        Ok(())
    }
    pub fn logout_all(&self) -> ServiceResult<()> {
        let ids: Vec<String> = self.adapters.iter().map(|a| a.id().to_string()).collect();
        let identities: Vec<Option<String>> = {
            let _q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            let identities = ids.iter().map(|p| self.profile_id(p)).collect();
            *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            for p in &ids { self.clear_provider(p)?; }
            self.creds.delete(ACTIVE_PROVIDER_KEY)?;
            self.fire("signed-out");
            identities
        };
        self.cancel_pending_for(None);
        let mut first: Option<ServiceError> = None;
        for (p, id) in ids.iter().zip(identities.iter()) {
            if let Err(e) = self.notify_provider_logout(p, id.as_deref()) { first.get_or_insert(e); }
        }
        match first { Some(e) => Err(e), None => Ok(()) }
    }
    pub fn session_generation(&self) -> u64 { *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn save_login_attribution(&self, attr: &Value) -> ServiceResult<()> {
        let mut m = serde_json::Map::new();
        if let Some(o) = attr.as_object() {
            for (k, v) in o {
                if ["channel_id", "utm_source", "utm_campaign"].contains(&k.as_str()) {
                    if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) { m.insert(k.clone(), json!(s)); }
                }
            }
        }
        if m.is_empty() { return Ok(()); }
        self.creds.save(LOGIN_ATTRIBUTION_KEY, &Value::Object(m).to_string())
    }

    /// Stored login attribution (trimmed, known keys only). Reads the temporary
    /// `{params, expiresAt}` record written by an earlier branch revision; a corrupt or
    /// emptied record is deleted and reads as absent.
    pub fn load_attribution(&self) -> Option<Value> {
        let raw = self.creds.load(LOGIN_ATTRIBUTION_KEY).ok()??;
        let parsed: Value = match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(_) => {
                let _ = self.creds.delete(LOGIN_ATTRIBUTION_KEY);
                return None;
            }
        };
        let o = parsed.as_object()?;
        let params = o.get("params").and_then(Value::as_object).unwrap_or(o);
        let mut m = serde_json::Map::new();
        for (k, v) in params {
            if ["channel_id", "utm_source", "utm_campaign"].contains(&k.as_str()) {
                if let Some(s) = v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                    m.insert(k.clone(), json!(s));
                }
            }
        }
        if m.is_empty() {
            let _ = self.creds.delete(LOGIN_ATTRIBUTION_KEY);
            None
        } else {
            Some(Value::Object(m))
        }
    }

    /// CLI-flow login: `/oauth/cli/init`, then the caller polls `poll_pending_oauth`.
    pub fn start_oauth_with_polling(&self, provider: &str) -> ServiceResult<Value> {
        use crate::oauth_providers::{desktop_redirect, percent_decode, percent_encode, zcode_origin, HttpRequest};
        if provider != ZAI && provider != BIGMODEL { return self.start_oauth(provider); }
        let a = self.adapter(provider)?;
        if !a.enabled() { return Err(ServiceError::Invalid(format!("oauth provider {provider} is disabled"))); }
        let cfg = self.polling_cfg.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or_else(|| ServiceError::ui("reev.error.OAUTH_API_CLIENT_MISSING", "ApiClient 注入缺失：OAuth polling 必须通过 Providers 传入 apiClient"))?;
        let gen = { let mut g = self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()); *g += 1; *g };
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).clear();
        *self.flow_start_provider.lock().unwrap_or_else(|e| e.into_inner()) = Some(provider.to_string());
        let mut raw = [0u8; 32];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut raw);
        let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let origin = zcode_origin(&cfg.env).map_err(ServiceError::Invalid)?;
        let resp = cfg.http.send(HttpRequest {
            method: "POST", url: format!("{origin}/api/v1/oauth/cli/init"), timeout_ms: 30_000,
            headers: vec![("Authorization".into(), format!("Bearer {token}")), ("Content-Type".into(), "application/json".into())],
            body: Some(json!({"provider": provider}).to_string()),
        }).map_err(ServiceError::Network)?;
        if !(200..300).contains(&resp.status) { return Err(ServiceError::Network(format!("HTTP {}", resp.status))); }
        if *self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()) != gen { return Err(ServiceError::ui("reev.error.OAUTH_FLOW_SUPERSEDED", "OAuth flow 已被新的登录请求替换")); }
        *self.flow_start_provider.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let env: Value = serde_json::from_str(&resp.body).map_err(|e| ServiceError::Network(format!("invalid JSON response: {e}")))?;
        let invalid = || ServiceError::ui("reev.error.OAUTH_INIT_INVALID", env.get("msg").and_then(Value::as_str).map(str::trim).filter(|m| !m.is_empty()).unwrap_or("OAuth flow 初始化响应无效").to_string());
        let data = env.get("data").filter(|d| d.is_object());
        let nz = |k: &str| data.and_then(|d| d.get(k)).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty());
        let num = |k: &str| data.and_then(|d| d.get(k)).and_then(Value::as_f64).filter(|v| v.is_finite());
        if env.get("code").and_then(Value::as_i64) != Some(0) { return Err(invalid()); }
        let (Some(flow_id), Some(auth), Some(exp), Some(iv)) = (nz("flow_id"), nz("authorize_url"), num("expires_at"), num("poll_interval_sec")) else { return Err(invalid()) };
        let (expires_at, interval_ms) = ((exp * 1000.0) as i64, (iv * 1000.0) as i64);
        let bad = || ServiceError::Invalid("invalid OAuth flow init response".into());
        if !auth.starts_with("https://") { return Err(bad()); }
        let (base, q) = auth.split_once('?').map(|(b, q)| (b.to_string(), q.split('#').next().unwrap_or("").to_string())).unwrap_or((auth.split('#').next().unwrap_or("").to_string(), String::new()));
        let mut pairs: Vec<(String, String)> = q.split('&').filter(|kv| !kv.is_empty()).map(|kv| { let (k, v) = kv.split_once('=').unwrap_or((kv, "")); (percent_decode(k), percent_decode(v)) }).collect();
        let key = if provider == BIGMODEL { "redirect" } else { "redirect_uri" };
        let redirect = desktop_redirect(&cfg.env).map_err(ServiceError::Invalid)?;
        match pairs.iter().position(|(k, _)| k == key) {
            Some(i) => { pairs[i].1 = redirect; let mut seen = false; pairs.retain(|(k, _)| if k == key { let keep = !seen; seen = true; keep } else { true }); }
            None => pairs.push((key.into(), redirect)),
        }
        let state = pairs.iter().find(|(k, _)| k == "state").map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty()).ok_or_else(bad)?;
        let now = now_ms();
        let remaining = expires_at - now;
        if remaining <= 0 || interval_ms < 1000 || interval_ms >= remaining { return Err(bad()); }
        let authorize_url = format!("{base}?{}", pairs.iter().map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v))).collect::<Vec<_>>().join("&"));
        let timeout = self.timeout.min(Duration::from_millis(remaining as u64));
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).insert(state.clone(), Pending {
            provider: provider.into(), created: Instant::now() + (self.timeout - timeout),
            phase: Phase::AwaitingAttributionOrCode,
            polling: Some(Polling { expires_at, next_poll_at: now, interval_ms, token, url: format!("{origin}/api/v1/oauth/cli/poll/{}", percent_encode(flow_id).replace('+', "%20")) }),
        });
        Ok(json!({"provider": provider, "authorizeUrl": authorize_url, "state": state}))
    }

    /// One poll step. `Ok(None)` = nothing to do yet (pending, too early, transient error, flow replaced).
    pub fn poll_pending_oauth(&self) -> ServiceResult<Option<Value>> {
        use crate::oauth_providers::HttpRequest;
        let Some(cfg) = self.polling_cfg.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return Ok(None) };
        let (state, provider, polling) = {
            let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            let Some((st, pend)) = p.iter_mut().find(|(_, v)| v.polling.is_some()) else { return Ok(None) };
            let st = st.clone();
            let pl = pend.polling.as_mut().unwrap();
            let now = now_ms();
            if now >= pl.expires_at || pend.created.elapsed() > self.timeout { p.clear(); return Err(ServiceError::ui("reev.error.OAUTH_FLOW_EXPIRED", "OAuth flow 已过期")); }
            if now < pl.next_poll_at { return Ok(None); }
            pl.next_poll_at = now + pl.interval_ms;
            let (provider, polling) = (pend.provider.clone(), pl.clone());
            (st, provider, polling)
        };
        let still = |me: &Self| me.pending.lock().unwrap_or_else(|e| e.into_inner()).contains_key(&state);
        let resp = cfg.http.send(HttpRequest {
            method: "GET", url: polling.url.clone(), timeout_ms: 30_000,
            headers: vec![("Authorization".into(), format!("Bearer {}", polling.token))], body: None,
        });
        if !still(self) { return Ok(None); }
        let fail = |me: &Self, e: ServiceError| { me.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&state); Err(e) };
        let resp = match resp {
            Err(_) => return Ok(None), // offline: retry on the next interval
            Ok(r) if (400..500).contains(&r.status) && r.status != 408 && r.status != 429 => {
                let msg = serde_json::from_str::<Value>(&r.body).ok().and_then(|v| ["error", "message", "msg", "detail"].iter().find_map(|k| v.get(*k).and_then(Value::as_str).map(String::from))).filter(|m| !m.trim().is_empty()).unwrap_or(format!("HTTP {}", r.status));
                return fail(self, ServiceError::Network(msg));
            }
            Ok(r) if !(200..300).contains(&r.status) => return Ok(None),
            Ok(r) => r,
        };
        let env: Value = match serde_json::from_str(&resp.body) { Ok(v) => v, Err(_) => return Ok(None) };
        let data = env.get("data").filter(|d| d.is_object());
        let t = |v: Option<&Value>| v.and_then(Value::as_str).map(str::trim).filter(|x| !x.is_empty()).map(String::from);
        if env.get("code").and_then(Value::as_i64) == Some(0) && t(data.and_then(|d| d.get("status"))).as_deref() == Some("pending") { return Ok(None); }
        let invalid = |msg: &str| ServiceError::Invalid(msg.into());
        let built = (|| -> ServiceResult<(TokenSet, Value)> {
            let Some(d) = data.filter(|_| env.get("code").and_then(Value::as_i64) == Some(0)) else {
                return Err(invalid(&t(env.get("msg")).unwrap_or("invalid OAuth flow query response".into())));
            };
            match t(d.get("status")).as_deref() {
                Some("failed") => return Err(invalid("OAuth flow authorization failed")),
                Some("ready") => {}
                _ => return Err(invalid("invalid OAuth flow query response")),
            }
            let user = d.get("user").filter(|u| u.is_object());
            let sub = |k: &str| d.get(k).filter(|u| u.is_object());
            let access = if provider == ZAI { t(sub("zai").and_then(|z| z.get("access_token"))) } else { t(sub("bigmodel").and_then(|z| z.get("access_token"))).or(t(sub("bigmodel").and_then(|z| z.get("accessToken")))) };
            let jwt = t(d.get("token"));
            let uid = t(user.and_then(|u| u.get("user_id")));
            let (Some(jwt), Some(access), Some(uid)) = (jwt, access, uid) else { return Err(invalid("invalid OAuth flow query response")) };
            let username = t(user.and_then(|u| u.get("name"))).or(t(user.and_then(|u| u.get("email")))).unwrap_or(uid.clone());
            let mut profile = json!({"id": uid, "username": username, "displayName": username, "rawProfile": user});
            if let Some(av) = t(user.and_then(|u| u.get("avatar"))) { profile["avatarUrl"] = json!(av); }
            let refresh = if provider == BIGMODEL { t(sub("bigmodel").and_then(|z| z.get("refresh_token"))).or(t(sub("bigmodel").and_then(|z| z.get("refreshToken")))) } else { None };
            let ts = self.adapter(&provider)?.normalize_polled(TokenSet { access_token: access, refresh_token: refresh, zcode_jwt_token: Some(jwt) })?;
            Ok((ts, profile))
        })();
        let (tokens, profile) = match built { Ok(x) => x, Err(e) => return fail(self, e) };
        // the flow may have been cancelled or replaced while we were on the network
        if self.pending.lock().unwrap_or_else(|e| e.into_inner()).remove(&state).is_none() { return Ok(None); }
        self.persist_session(&provider, &tokens, &profile)?;
        *self.completed.lock().unwrap_or_else(|e| e.into_inner()) = Some(CompletedPolling {
            state, generation: *self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()),
            expires_at: now_ms() + COMPLETED_GRACE_MS, provider: provider.clone(),
        });
        Ok(Some(json!({"provider": provider, "user": profile})))
    }
}
