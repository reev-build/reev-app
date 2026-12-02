//! Real Z.AI and BigModel OAuth adapters, ported from oauth/providers/{zai,bigmodel}ProviderAdapter.ts
//! and their config files. HTTP goes through the `HttpClient` trait so the hub injects the transport
//! (rustls client on Android) and tests inject a mock.
use crate::oauth::{OAuthProviderAdapter, TokenSet, BIGMODEL, ZAI};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

pub const REDIRECT_CALLBACK: &str = "zcode://oauth/callback";
pub const ZCODE_VERSION: &str = "3.4.0";
const SKEW_MS: i64 = 5 * 60 * 1000;

pub struct HttpRequest {
    pub method: &'static str,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub timeout_ms: u64,
}
pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}
/// Binary-safe response that also exposes headers (bot providers need x-tt-logid and file downloads).
pub struct FullHttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
pub trait HttpClient: Send + Sync {
    fn send(&self, req: HttpRequest) -> Result<HttpResponse, String>;
    /// Default bridges to `send` (no headers, UTF-8 bytes); transports should override for binary/header fidelity.
    fn send_full(&self, req: HttpRequest) -> Result<FullHttpResponse, String> {
        self.send(req).map(|r| FullHttpResponse { status: r.status, headers: vec![], body: r.body.into_bytes() })
    }
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => { out.push(b' '); i += 1; }
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match h { Some(v) => { out.push(v); i += 3; } None => { out.push(b'%'); i += 1; } }
            }
            c => { out.push(c); i += 1; }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn percent_encode(s: &str) -> String {
    let mut o = String::new();
    for &c in s.as_bytes() {
        if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'*') { o.push(c as char) }
        else if c == b' ' { o.push('+') }
        else { o.push_str(&format!("%{c:02X}")) }
    }
    o
}

pub fn query(pairs: &[(&str, &str)]) -> String {
    pairs.iter().map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v))).collect::<Vec<_>>().join("&")
}

fn env_val(env: &HashMap<String, String>, k: &str) -> Option<String> {
    env.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}
fn env_bool(env: &HashMap<String, String>, k: &str, d: bool) -> bool {
    env_val(env, k).map(|r| r != "0" && !r.eq_ignore_ascii_case("false")).unwrap_or(d)
}
fn origin(v: &str) -> Result<String, String> {
    let t = v.trim();
    let (scheme, rest) = t.split_once("://").ok_or("endpoint origin must use http or https")?;
    if scheme != "http" && scheme != "https" { return Err("endpoint origin must use http or https".into()); }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() { return Err("ZCode endpoint origin is empty".into()); }
    Ok(format!("{scheme}://{host}"))
}
fn is_prod(env: &HashMap<String, String>) -> bool {
    env.get("ZCODE_ENV").map(|v| v.trim().to_lowercase()) != Some("test".into())
}

#[derive(Debug, Clone)]
pub struct ProviderConfig {
    pub id: &'static str,
    pub display_name: &'static str,
    pub enabled: bool,
    pub authorize_url: String,
    pub token_url: String,
    pub userinfo_url: String,
    pub business_login_url: Option<String>,
    pub app_id: String,
    pub redirect_uri: String,
}

pub fn zcode_origin(env: &HashMap<String, String>) -> Result<String, String> {
    let scoped = env_val(env, if is_prod(env) { "ZCODE_PRODUCTION_BASE_URL" } else { "ZCODE_TEST_BASE_URL" });
    origin(&env_val(env, "ZCODE_BASE_URL").or(env_val(env, "ZCODE_ENDPOINT_ORIGIN")).or(scoped).unwrap_or("https://zcode.z.ai".into()))
}
pub fn desktop_redirect(env: &HashMap<String, String>) -> Result<String, String> {
    Ok(format!("{}/app/oauth/login?{}", zcode_origin(env)?, query(&[("redirect", REDIRECT_CALLBACK), ("app_version", ZCODE_VERSION)])))
}
pub(crate) fn scoped_origin(env: &HashMap<String, String>, plain: &str, test: &str, prod: &str, default: &str) -> Result<String, String> {
    origin(&env_val(env, plain).or(env_val(env, if is_prod(env) { prod } else { test })).unwrap_or(default.into()))
}

pub fn bigmodel_config(env: &HashMap<String, String>) -> Result<ProviderConfig, String> {
    let base = scoped_origin(env, "BIGMODEL_API_BASE_URL", "BIGMODEL_TEST_API_BASE_URL", "BIGMODEL_PRODUCTION_API_BASE_URL", "https://bigmodel.cn")?;
    Ok(ProviderConfig {
        id: BIGMODEL, display_name: "BigModel",
        enabled: env_bool(env, "BIGMODEL_OAUTH_ENABLED", true),
        authorize_url: env_val(env, "BIGMODEL_OAUTH_AUTHORIZE_URL").unwrap_or(format!("{base}/login")),
        token_url: env_val(env, "BIGMODEL_OAUTH_TOKEN_URL").unwrap_or(format!("{}/api/v1/oauth/token", zcode_origin(env)?)),
        userinfo_url: env_val(env, "BIGMODEL_OAUTH_USERINFO_URL").unwrap_or(format!("{base}/api/biz/customer/getCustomerInfo")),
        business_login_url: None,
        app_id: env_val(env, "BIGMODEL_OAUTH_APP_ID").unwrap_or("zcode".into()),
        redirect_uri: desktop_redirect(env)?,
    })
}

pub fn zai_config(env: &HashMap<String, String>) -> Result<ProviderConfig, String> {
    let oauth = scoped_origin(env, "ZAI_OAUTH_ORIGIN", "ZAI_TEST_OAUTH_ORIGIN", "ZAI_PRODUCTION_OAUTH_ORIGIN", "https://chat.z.ai")?;
    let biz = scoped_origin(env, "ZAI_BUSINESS_BASE_URL", "ZAI_TEST_BUSINESS_BASE_URL", "ZAI_PRODUCTION_BUSINESS_BASE_URL", "https://api.z.ai")?;
    let client = env_val(env, "ZAI_OAUTH_CLIENT_ID")
        .or(env_val(env, if is_prod(env) { "ZAI_PRODUCTION_OAUTH_CLIENT_ID" } else { "ZAI_TEST_OAUTH_CLIENT_ID" }))
        .or(env_val(env, "ZAI_OAUTH_APP_ID"))
        .unwrap_or("client_P8X5CMWmlaRO9gyO-KSqtg".into());
    Ok(ProviderConfig {
        id: ZAI, display_name: "Z.ai",
        enabled: env_bool(env, "ZAI_OAUTH_ENABLED", true),
        authorize_url: env_val(env, "ZAI_OAUTH_AUTHORIZE_URL").unwrap_or(format!("{oauth}/api/oauth/authorize")),
        token_url: env_val(env, "ZAI_OAUTH_TOKEN_URL").unwrap_or(format!("{}/api/v1/oauth/token", zcode_origin(env)?)),
        userinfo_url: env_val(env, "ZAI_OAUTH_USERINFO_URL").unwrap_or(format!("{oauth}/api/oauth/userinfo")),
        business_login_url: Some(env_val(env, "ZAI_BUSINESS_LOGIN_URL").unwrap_or(format!("{biz}/api/auth/z/login"))),
        app_id: client,
        redirect_uri: desktop_redirect(env)?,
    })
}

pub(crate) fn http_json(http: &dyn HttpClient, req: HttpRequest) -> ServiceResult<Value> {
    let (method, url) = (req.method, req.url.clone());
    let r = http.send(req).map_err(ServiceError::Network)?;
    if !(200..300).contains(&r.status) {
        let t = r.body.trim();
        let msg = match serde_json::from_str::<Value>(t) {
            Ok(v) => ["error", "message", "msg", "detail"].iter().find_map(|k| v.get(*k).and_then(Value::as_str)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
            Err(_) => None,
        }.unwrap_or_else(|| if t.is_empty() { format!("HTTP {}", r.status) } else { t.to_string() });
        let _ = (method, url);
        return Err(ServiceError::Network(msg));
    }
    serde_json::from_str(&r.body).map_err(|e| ServiceError::Network(format!("invalid JSON response: {e}")))
}

fn s<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    let mut c = v;
    for k in path { c = c.get(*k)?; }
    c.as_str()
}
fn trimmed(v: &Value, path: &[&str]) -> Option<String> {
    s(v, path).map(|x| x.trim().to_string())
}
fn first_nonempty(c: &[Option<String>]) -> String {
    // `??` semantics in the original: first present value wins, even if empty
    c.iter().flatten().next().cloned().unwrap_or_default()
}

fn unknown_profile() -> Value { json!({"id": "unknown", "username": "user", "displayName": "User"}) }

struct Cached { oauth: String, access: String, expires_at: i64 }

/// `/api/auth/z/login` exchange with the 5-minute refresh skew cache.
struct ZaiBusinessTokenResolver { http: Arc<dyn HttpClient>, login_url: String, cache: Mutex<Option<Cached>> }
impl ZaiBusinessTokenResolver {
    fn resolve(&self, oauth: &str) -> ServiceResult<String> {
        let tok = oauth.trim();
        let required = || ServiceError::Invalid("zai_oauth_required".into());
        if tok.is_empty() { return Err(required()); }
        {
            let c = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = c.as_ref() { if c.oauth == tok && c.expires_at - SKEW_MS > now_ms() { return Ok(c.access.clone()); } }
        }
        *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let p = http_json(self.http.as_ref(), HttpRequest {
            method: "POST", url: self.login_url.clone(), timeout_ms: 10_000,
            headers: vec![("Content-Type".into(), "application/json".into())],
            body: Some(json!({"token": tok}).to_string()),
        }).map_err(|_| required())?;
        let ok = match p.get("code") {
            None | Some(Value::Null) => true,
            Some(Value::Number(n)) => n.as_i64().map(|n| n == 0 || n == 200).unwrap_or(false),
            Some(Value::String(c)) => c == "0" || c == "200",
            _ => false,
        };
        if !ok || p.get("success") == Some(&Value::Bool(false)) { return Err(required()); }
        let access = first_nonempty(&[trimmed(&p, &["data", "access_token"]), trimmed(&p, &["data", "accessToken"])]);
        if access.is_empty() { return Err(required()); }
        if let Some(e) = p.pointer("/data/expires_in").and_then(Value::as_f64).filter(|e| *e != 0.0 && e.is_finite()) {
            *self.cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cached { oauth: tok.into(), access: access.clone(), expires_at: now_ms() + (e * 1000.0) as i64 });
        }
        Ok(access)
    }
}

fn parse_callback(url: &str, first: &str, second: &str) -> ServiceResult<(String, String)> {
    let q = url.split_once('?').map(|x| x.1).unwrap_or("").split('#').next().unwrap_or("");
    let get = |k: &str| q.split('&').find_map(|kv| { let (a, b) = kv.split_once('=').unwrap_or((kv, "")); (a == k).then(|| percent_decode(b)) });
    let code = get(first).or_else(|| get(second));
    let state = get("state");
    match (code, state) {
        (Some(c), Some(s)) if !c.is_empty() && !s.is_empty() => Ok((c, s)),
        _ => Err(ServiceError::ui("reev.error.OAUTH_CALLBACK_PARAMS_MISSING", format!("OAuth 回调缺少 {first}/{second} 或 state 参数"))),
    }
}

fn token_request(http: &dyn HttpClient, cfg: &ProviderConfig, code: &str, state: &str) -> ServiceResult<Value> {
    http_json(http, HttpRequest {
        method: "POST", url: cfg.token_url.clone(), timeout_ms: 30_000,
        headers: vec![("Content-Type".into(), "application/json".into())],
        body: Some(json!({"provider": cfg.id, "code": code, "redirect_uri": cfg.redirect_uri, "state": state}).to_string()),
    })
}

pub struct ZaiAdapter {
    cfg: ProviderConfig,
    http: Arc<dyn HttpClient>,
    biz: ZaiBusinessTokenResolver,
}
impl ZaiAdapter {
    pub fn new(cfg: ProviderConfig, http: Arc<dyn HttpClient>) -> Self {
        let login = cfg.business_login_url.clone().unwrap_or("https://api.z.ai/api/auth/z/login".into());
        Self { biz: ZaiBusinessTokenResolver { http: http.clone(), login_url: login, cache: Mutex::new(None) }, cfg, http }
    }
    /// Callback parsing as in the original (`code` first, `authCode` fallback).
    pub fn parse_callback_params(&self, url: &str) -> ServiceResult<(String, String)> { parse_callback(url, "code", "authCode") }
    /// polling `ready.access_token` is a Z.AI OAuth token; convert to the business token.
    pub fn normalize_polled(&self, mut t: TokenSet) -> ServiceResult<TokenSet> { t.access_token = self.biz.resolve(&t.access_token)?; Ok(t) }

    fn backend_profile(user: &Value) -> Option<Value> {
        let g = |k: &str| user.get(k).and_then(Value::as_str);
        let meaningful = ["user_id", "email", "name", "avatar"].iter().any(|k| g(k).map(|v| !v.trim().is_empty()).unwrap_or(false));
        if !meaningful { return None; }
        let id = g("user_id").unwrap_or("unknown").to_string();
        let username = g("name").map(str::trim).filter(|v| !v.is_empty()).map(String::from).or(g("email").filter(|v| !v.is_empty()).map(String::from)).unwrap_or(id.clone());
        let mut p = json!({"id": id, "username": username, "displayName": username, "rawProfile": user});
        if let Some(a) = g("avatar").and_then(normalize_avatar) { p["avatarUrl"] = json!(a); }
        Some(p)
    }
}

fn mime_of(d: &[u8]) -> &'static str {
    if d.len() >= 8 && d[..4] == [0x89, 0x50, 0x4e, 0x47] { "image/png" }
    else if d.len() >= 3 && d[..3] == [0xff, 0xd8, 0xff] { "image/jpeg" }
    else if d.len() >= 6 && &d[..3] == b"GIF" { "image/gif" }
    else if d.len() >= 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" { "image/webp" }
    else { "image/png" }
}
fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let t = s.trim_end_matches('=');
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in t.bytes() {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None } as u32;
        acc = (acc << 6) | v; bits += 6;
        if bits >= 8 { bits -= 8; out.push((acc >> bits) as u8); acc &= (1 << bits) - 1; }
    }
    Some(out)
}
/// Returns the avatar to display: URL / data URL unchanged, raw base64 image wrapped as a data URL, anything else as is.
pub fn normalize_avatar(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() { return None; }
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("data:image/") && lower.contains(";base64,")) || lower.starts_with("http://") || lower.starts_with("https://") { return Some(t.into()); }
    let n: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let body = n.trim_end_matches('=');
    let valid = n.len() >= 16 && body.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/') && n.len() - body.len() <= 2;
    if valid { if let Some(d) = b64_decode(&n) { if !d.is_empty() { return Some(format!("data:{};base64,{}", mime_of(&d), n)); } } }
    Some(t.into())
}

impl OAuthProviderAdapter for ZaiAdapter {
    fn id(&self) -> &str { ZAI }
    fn label(&self) -> &str { self.cfg.display_name }
    fn enabled(&self) -> bool { self.cfg.enabled }
    fn authorize_url(&self, state: &str) -> String {
        format!("{}?{}", self.cfg.authorize_url, query(&[("redirect_uri", &self.cfg.redirect_uri), ("response_type", "code"), ("client_id", &self.cfg.app_id), ("state", state)]))
    }
    fn exchange_code(&self, code: &str) -> ServiceResult<(TokenSet, Value)> { self.exchange_code_with_state(code, "") }
    fn exchange_code_with_state(&self, code: &str, state: &str) -> ServiceResult<(TokenSet, Value)> {
        let p = token_request(self.http.as_ref(), &self.cfg, code, state)?;
        match p.get("code").and_then(Value::as_i64) {
            Some(0) => {}
            _ => return Err(ServiceError::ui("reev.error.ZAI_BACKEND_EXCHANGE_FAILED", trimmed(&p, &["msg"]).filter(|m| !m.is_empty()).unwrap_or_else(|| "ZAI 后端 token 交换失败".into()))),
        }
        let jwt = s(&p, &["data", "token"]).filter(|t| !t.is_empty()).ok_or_else(|| ServiceError::ui("reev.error.TOKEN_EXCHANGE_MISSING_TOKEN", "Token 交换失败：响应缺少 data.token"))?.to_string();
        let zai = s(&p, &["data", "zai", "access_token"]).filter(|t| !t.is_empty()).ok_or_else(|| ServiceError::ui("reev.error.TOKEN_EXCHANGE_MISSING_ZAI_ACCESS_TOKEN", "Token 交换失败：响应缺少 data.zai.access_token"))?;
        let access = self.biz.resolve(zai)?;
        let profile = p.pointer("/data/user").filter(|u| u.is_object()).and_then(Self::backend_profile);
        let tokens = TokenSet { access_token: access, refresh_token: None, zcode_jwt_token: Some(jwt) };
        let profile = match profile {
            Some(pr) => pr,
            None => self.fetch_user_info(&tokens)?,
        };
        Ok((tokens, profile))
    }
    fn normalize_polled(&self, t: TokenSet) -> ServiceResult<TokenSet> { ZaiAdapter::normalize_polled(self, t) }
    fn refresh(&self, _refresh_token: &str) -> ServiceResult<TokenSet> {
        Err(ServiceError::ui("reev.error.OAUTH_REFRESH_UNSUPPORTED", format!("{} OAuth 暂未提供 refresh token 交换接口，请重新登录", self.cfg.display_name)))
    }
}
impl ZaiAdapter {
    pub fn fetch_user_info(&self, t: &TokenSet) -> ServiceResult<Value> {
        let p = http_json(self.http.as_ref(), HttpRequest {
            method: "GET", url: self.cfg.userinfo_url.clone(), timeout_ms: 60_000,
            headers: vec![("Authorization".into(), format!("Bearer {}", t.access_token)), ("Content-Type".into(), "application/json".into())],
            body: None,
        })?;
        let u = p.get("data").filter(|d| !d.is_null()).unwrap_or(&p);
        let g = |k: &str| u.get(k).and_then(Value::as_str).map(String::from);
        let id = g("sub").or(g("id")).unwrap_or("unknown".into());
        let username = g("name").or(g("preferred_username")).or(g("email")).unwrap_or(id.clone());
        let mut out = json!({"id": id, "username": username, "displayName": username});
        if let Some(pic) = g("picture") { out["avatarUrl"] = json!(pic); }
        Ok(out)
    }
}

pub struct BigModelAdapter { cfg: ProviderConfig, http: Arc<dyn HttpClient> }
impl BigModelAdapter {
    pub fn new(cfg: ProviderConfig, http: Arc<dyn HttpClient>) -> Self { Self { cfg, http } }
    /// `authCode` first, `code` fallback.
    pub fn parse_callback_params(&self, url: &str) -> ServiceResult<(String, String)> { parse_callback(url, "authCode", "code") }
    /// polling already returns the business token.
    pub fn normalize_polled(&self, t: TokenSet) -> ServiceResult<TokenSet> { Ok(t) }
    /// legacy `auth_token` / `refresh_token` credentials from before the OAuth store existed.
    pub fn load_legacy(&self, load: &dyn Fn(&str) -> Option<String>) -> Option<TokenSet> {
        let a = load("auth_token").filter(|v| !v.is_empty())?;
        Some(TokenSet { access_token: a, refresh_token: load("refresh_token").filter(|v| !v.is_empty()), zcode_jwt_token: None })
    }
    pub fn fetch_user_info(&self, t: &TokenSet) -> ServiceResult<Value> {
        if t.zcode_jwt_token.as_deref() == Some(t.access_token.as_str()) { return Ok(unknown_profile()); }
        let p = http_json(self.http.as_ref(), HttpRequest {
            method: "GET", url: self.cfg.userinfo_url.clone(), timeout_ms: 60_000,
            // BigModel wants the bare token, no Bearer prefix
            headers: vec![("Authorization".into(), t.access_token.clone()), ("Content-Type".into(), "application/json".into())],
            body: None,
        })?;
        let Some(c) = p.get("data").filter(|d| d.is_object()) else { return Ok(unknown_profile()) };
        let name = |k: &str| c.get(k).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
        let username = name("customerName").or(name("nickName")).unwrap_or("user".into());
        let mut out = json!({
            "id": c.get("customerNumber").and_then(Value::as_str).unwrap_or("unknown"),
            "username": username, "displayName": username,
        });
        if let Some(a) = c.get("avatar").and_then(Value::as_str) { out["avatarUrl"] = json!(a); }
        Ok(out)
    }
}
impl OAuthProviderAdapter for BigModelAdapter {
    fn id(&self) -> &str { BIGMODEL }
    fn label(&self) -> &str { self.cfg.display_name }
    fn enabled(&self) -> bool { self.cfg.enabled }
    fn authorize_url(&self, state: &str) -> String {
        format!("{}?{}", self.cfg.authorize_url, query(&[("redirect", &self.cfg.redirect_uri), ("appId", &self.cfg.app_id), ("state", state)]))
    }
    fn exchange_code(&self, code: &str) -> ServiceResult<(TokenSet, Value)> { self.exchange_code_with_state(code, "") }
    fn exchange_code_with_state(&self, code: &str, state: &str) -> ServiceResult<(TokenSet, Value)> {
        let p = token_request(self.http.as_ref(), &self.cfg, code, state)?;
        if let Some(c) = p.get("code").and_then(Value::as_i64).filter(|c| *c != 0) {
            return Err(ServiceError::ui("reev.error.BIGMODEL_EXCHANGE_FAILED", trimmed(&p, &["msg"]).filter(|m| !m.is_empty()).unwrap_or_else(|| format!("BigModel zcode token 交换失败（code: {c}）"))));
        }
        let jwt = trimmed(&p, &["data", "token"]).filter(|t| !t.is_empty()).ok_or_else(|| ServiceError::ui("reev.error.BIGMODEL_EXCHANGE_MISSING_TOKEN", "BigModel zcode token 交换失败：响应缺少 data.token"))?;
        let access = first_nonempty(&[
            trimmed(&p, &["data", "bigmodel", "access_token"]), trimmed(&p, &["data", "bigmodel", "accessToken"]),
            trimmed(&p, &["data", "access_token"]), trimmed(&p, &["data", "accessToken"]),
        ]);
        if access.is_empty() { return Err(ServiceError::ui("reev.error.BIGMODEL_EXCHANGE_MISSING_ACCESS_TOKEN", "BigModel zcode token 交换失败：响应缺少 data.bigmodel.access_token")); }
        let refresh = first_nonempty(&[trimmed(&p, &["data", "bigmodel", "refresh_token"]), trimmed(&p, &["data", "bigmodel", "refreshToken"])]);
        let tokens = TokenSet { access_token: access, refresh_token: Some(refresh).filter(|r| !r.is_empty()), zcode_jwt_token: Some(jwt) };
        let profile = self.fetch_user_info(&tokens)?;
        Ok((tokens, profile))
    }
    fn refresh(&self, _refresh_token: &str) -> ServiceResult<TokenSet> {
        Err(ServiceError::ui("reev.error.OAUTH_REFRESH_UNSUPPORTED", format!("{} OAuth 暂未提供 refresh token 交换接口，请重新登录", self.cfg.display_name)))
    }
}

/// Both real adapters (BigModel order 0, Z.ai order 1) built from an env map.
pub fn default_adapters(env: &HashMap<String, String>, http: Arc<dyn HttpClient>) -> Result<Vec<Box<dyn OAuthProviderAdapter>>, String> {
    Ok(vec![
        Box::new(BigModelAdapter::new(bigmodel_config(env)?, http.clone())),
        Box::new(ZaiAdapter::new(zai_config(env)?, http)),
    ])
}
