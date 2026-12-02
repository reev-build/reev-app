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

struct Pending {
    provider: String,
    created: Instant,
    polling: Option<Polling>,
}

/// Transport and endpoint env for the CLI polling flow.
#[derive(Clone)]
pub struct PollingConfig {
    pub http: Arc<dyn crate::oauth_providers::HttpClient>,
    pub env: HashMap<String, String>,
}
fn now_ms() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }

pub struct OAuthService {
    creds: Arc<CredentialService>,
    adapters: Vec<Box<dyn OAuthProviderAdapter>>,
    pending: Mutex<HashMap<String, Pending>>,
    session_generation: Mutex<u64>,
    timeout: Duration,
    polling_cfg: Mutex<Option<PollingConfig>>,
    flow_gen: Mutex<u64>,
}

impl OAuthService {
    pub fn new(creds: Arc<CredentialService>, adapters: Vec<Box<dyn OAuthProviderAdapter>>) -> Self {
        Self { creds, adapters, pending: Mutex::new(HashMap::new()), session_generation: Mutex::new(0), timeout: OAUTH_TIMEOUT, polling_cfg: Mutex::new(None), flow_gen: Mutex::new(0) }
    }
    pub fn set_polling(&self, cfg: PollingConfig) { *self.polling_cfg.lock().unwrap_or_else(|e| e.into_inner()) = Some(cfg); }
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
    fn clear_corrupt(&self) -> ServiceResult<()> {
        for p in [ZAI, BIGMODEL] {
            for k in [access_key(p), refresh_key(p), user_key(p)] { self.creds.delete(&k)?; }
        }
        for k in [ACTIVE_PROVIDER_KEY, ZCODE_JWT_TOKEN_KEY] { self.creds.delete(k)?; }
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
        let Some(p) = self.get_active_provider()? else { return Ok(None) };
        if self.load_token_set(&p)?.is_none() { return Ok(None); }
        let Some(raw) = self.creds.load(&user_key(&p))? else { return Ok(None) };
        let v: Value = serde_json::from_str(&raw)?;
        Ok(Some(json!({"id": v["id"], "username": v["username"], "displayName": v["displayName"], "avatarUrl": v.get("avatarUrl").cloned()})))
    }

    pub fn start_oauth(&self, provider: &str) -> ServiceResult<Value> {
        let a = self.adapter(provider)?;
        let mut raw = [0u8; 24];
        rand::RngCore::fill_bytes(&mut rand::thread_rng(), &mut raw);
        let state: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        p.clear(); // a new flow cancels the previous one
        p.insert(state.clone(), Pending { provider: provider.into(), created: Instant::now(), polling: None });
        Ok(json!({"authorizeUrl": a.authorize_url(&state), "state": state}))
    }

    /// Validate state, exchange code, persist. `Ok(None)` for stale/cancelled callbacks (silently ignored).
    pub fn handle_callback(&self, url: &str) -> ServiceResult<Option<Value>> {
        let query = url.split_once('?').map(|x| x.1).unwrap_or("");
        let query = query.split('#').next().unwrap_or("");
        let mut state = None;
        let mut code = None;
        for kv in query.split('&') {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            let v = crate::oauth_providers::percent_decode(v);
            match k { "state" => state = Some(v), "code" => code = Some(v), "authCode" if code.is_none() => code = Some(v), _ => {} }
        }
        let Some(state) = state else { return Ok(None) };
        let provider = {
            let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
            match p.remove(&state) {
                Some(pend) if pend.created.elapsed() <= self.timeout => pend.provider,
                _ => return Ok(None),
            }
        };
        let Some(code) = code.filter(|c| !c.is_empty()) else { return Ok(None) };
        let (tokens, profile) = self.adapter(&provider)?.exchange_code_with_state(&code, &state)?;
        self.save_session(&provider, &tokens, &profile)?;
        *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        Ok(Some(json!({"provider": provider, "user": profile})))
    }

    pub fn cancel_pending(&self) { self.pending.lock().unwrap_or_else(|e| e.into_inner()).clear(); }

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
        let p = match provider { Some(p) => Some(p.to_string()), None => self.get_active_provider()? };
        if let Some(p) = p {
            for k in [access_key(&p), refresh_key(&p), user_key(&p)] { self.creds.delete(&k)?; }
            if self.get_active_provider()?.as_deref() == Some(&p) {
                self.creds.delete(ACTIVE_PROVIDER_KEY)?;
                self.creds.delete(ZCODE_JWT_TOKEN_KEY)?;
            }
            *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        }
        Ok(())
    }
    pub fn logout_all(&self) -> ServiceResult<()> {
        for a in &self.adapters { self.logout(Some(a.id()))?; }
        self.creds.delete(ACTIVE_PROVIDER_KEY)?;
        self.creds.delete(ZCODE_JWT_TOKEN_KEY)?;
        Ok(())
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

    /// CLI-flow login: `/oauth/cli/init`, then the caller polls `poll_pending_oauth`.
    pub fn start_oauth_with_polling(&self, provider: &str) -> ServiceResult<Value> {
        use crate::oauth_providers::{desktop_redirect, percent_decode, percent_encode, zcode_origin, HttpRequest};
        if provider != ZAI && provider != BIGMODEL { return self.start_oauth(provider); }
        let a = self.adapter(provider)?;
        if !a.enabled() { return Err(ServiceError::Invalid(format!("oauth provider {provider} is disabled"))); }
        let cfg = self.polling_cfg.lock().unwrap_or_else(|e| e.into_inner()).clone().ok_or_else(|| ServiceError::ui("reev.error.OAUTH_API_CLIENT_MISSING", "ApiClient 注入缺失：OAuth polling 必须通过 Providers 传入 apiClient"))?;
        let gen = { let mut g = self.flow_gen.lock().unwrap_or_else(|e| e.into_inner()); *g += 1; *g };
        self.pending.lock().unwrap_or_else(|e| e.into_inner()).clear();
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
        self.save_session(&provider, &tokens, &profile)?;
        *self.session_generation.lock().unwrap_or_else(|e| e.into_inner()) += 1;
        Ok(Some(json!({"provider": provider, "user": profile})))
    }
}
