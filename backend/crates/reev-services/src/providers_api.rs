//! providers/api/* + providers/{sourceHeaders,zaiBusinessTokenResolver,codexConfigToml}.ts and the
//! shared endpoint/source-header helpers they build on (shared/zcodeEndpoint.ts,
//! shared/zcode-source-headers.ts, ApiError from shared/api.ts).
//!
//! The undici dispatcher lifecycle of nodeApiNetwork.ts (proxy agents, dispose/generation) is host
//! transport glue and is NOT ported; the pure proxy routing decisions are. NodeApiClient's stream
//! peeking becomes body inspection because the hub `HttpClient` returns full bodies.

use crate::oauth_providers::{HttpClient, HttpRequest};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ---------- shared/zcodeEndpoint.ts ----------

pub const DEFAULT_ZCODE_ENDPOINT_ORIGIN: &str = "https://zcode.z.ai";
pub const TEST_ZCODE_ENDPOINT_ORIGIN: &str = "https://zcode.z.ai";
pub const CODING_PLAN_LOCAL_WEBVIEW_ORIGIN: &str = "http://localhost:3000";
pub const DEFAULT_BIGMODEL_API_ORIGIN: &str = "https://bigmodel.cn";
pub const TEST_BIGMODEL_API_ORIGIN: &str = "https://bigmodel.cn";
pub const DEFAULT_ZAI_OAUTH_ORIGIN: &str = "https://chat.z.ai";
pub const TEST_ZAI_OAUTH_ORIGIN: &str = "https://chat.z.ai";
pub const DEFAULT_ZAI_BUSINESS_BASE_URL: &str = "https://api.z.ai";
pub const TEST_ZAI_BUSINESS_BASE_URL: &str = "https://api.z.ai";
pub const DEFAULT_ZAI_OAUTH_CLIENT_ID: &str = "client_P8X5CMWmlaRO9gyO-KSqtg";
pub const TEST_ZAI_OAUTH_CLIENT_ID: &str = "client_P8X5CMWmlaRO9gyO-KSqtg";
pub const WEB_REMOTE_CONTROL_V4_MIN_APP_VERSION: &str = "3.4.0";

fn env_value<'a>(env: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    env.get(key).map(|v| v.trim()).filter(|v| !v.is_empty())
}

/// `resolveRuntimeZCodeEnv`: standalone runs default to production; only an explicit
/// `ZCODE_ENV=test` selects the test scope.
pub fn resolve_runtime_zcode_env(env: &HashMap<String, String>) -> &'static str {
    if env.get("ZCODE_ENV").map(|v| v.trim().to_lowercase()) == Some("test".into()) { "test" } else { "production" }
}

/// `normalizeZCodeEndpointOrigin`: http(s) only, returns the bare origin.
pub fn normalize_zcode_endpoint_origin(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err("ZCode endpoint origin is empty".into());
    }
    let parsed = url::Url::parse(trimmed).map_err(|e| e.to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("ZCode endpoint origin must use http or https".into());
    }
    Ok(origin_of(&parsed))
}

fn origin_of(u: &url::Url) -> String {
    let mut o = format!("{}://{}", u.scheme(), u.host_str().unwrap_or(""));
    if let Some(p) = u.port() {
        o.push_str(&format!(":{p}"));
    }
    o
}

pub fn resolve_zcode_endpoint_origin(env_scope: &str, env_base_origin: Option<&str>, override_origin: Option<&str>) -> Result<String, String> {
    if env_scope == "production" {
        return match env_base_origin.map(str::trim).filter(|s| !s.is_empty()) {
            Some(base) => normalize_zcode_endpoint_origin(base),
            None => Ok(DEFAULT_ZCODE_ENDPOINT_ORIGIN.into()),
        };
    }
    if let Some(o) = override_origin.map(str::trim).filter(|s| !s.is_empty()) {
        return normalize_zcode_endpoint_origin(o);
    }
    match env_base_origin.map(str::trim).filter(|s| !s.is_empty()) {
        Some(base) => normalize_zcode_endpoint_origin(base),
        None => Ok(TEST_ZCODE_ENDPOINT_ORIGIN.into()),
    }
}

pub fn resolve_runtime_zcode_endpoint_origin(env: &HashMap<String, String>, override_origin: Option<&str>) -> Result<String, String> {
    let scope = resolve_runtime_zcode_env(env);
    let scoped = env_value(env, if scope == "production" { "ZCODE_PRODUCTION_BASE_URL" } else { "ZCODE_TEST_BASE_URL" });
    let base = env_value(env, "ZCODE_BASE_URL").or_else(|| env_value(env, "ZCODE_ENDPOINT_ORIGIN")).or(scoped);
    resolve_zcode_endpoint_origin(scope, base, override_origin)
}

pub fn build_runtime_zcode_api_url(env: &HashMap<String, String>, path: &str) -> Result<String, String> {
    let normalized = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(format!("{}{}", resolve_runtime_zcode_endpoint_origin(env, None)?, normalized))
}

/// `apiEndpoints.ts`: the client-scenes endpoint for the current env.
pub fn zcode_client_scenes_url(env: &HashMap<String, String>) -> Result<String, String> {
    build_runtime_zcode_api_url(env, "/api/v1/client/scenes")
}

fn scoped<'a>(env: &'a HashMap<String, String>, scope: &str, test_key: &str, prod_key: &str) -> Option<&'a str> {
    env_value(env, if scope == "production" { prod_key } else { test_key })
}

pub fn resolve_zai_business_base_url(env: &HashMap<String, String>) -> Result<String, String> {
    let scope = resolve_runtime_zcode_env(env);
    let origin = env_value(env, "ZAI_BUSINESS_BASE_URL")
        .or_else(|| scoped(env, scope, "ZAI_TEST_BUSINESS_BASE_URL", "ZAI_PRODUCTION_BUSINESS_BASE_URL"))
        .unwrap_or(if scope == "production" { DEFAULT_ZAI_BUSINESS_BASE_URL } else { TEST_ZAI_BUSINESS_BASE_URL });
    normalize_zcode_endpoint_origin(origin)
}

/// `apiEndpoints.ts`: ZAI_API_HOST.
pub fn zai_api_host(env: &HashMap<String, String>) -> Result<String, String> {
    resolve_zai_business_base_url(env)
}

pub fn resolve_zai_oauth_origin(env: &HashMap<String, String>) -> Result<String, String> {
    let scope = resolve_runtime_zcode_env(env);
    let origin = env_value(env, "ZAI_OAUTH_ORIGIN")
        .or_else(|| scoped(env, scope, "ZAI_TEST_OAUTH_ORIGIN", "ZAI_PRODUCTION_OAUTH_ORIGIN"))
        .unwrap_or(if scope == "production" { DEFAULT_ZAI_OAUTH_ORIGIN } else { TEST_ZAI_OAUTH_ORIGIN });
    normalize_zcode_endpoint_origin(origin)
}

pub fn resolve_zai_oauth_client_id(env: &HashMap<String, String>) -> String {
    let scope = resolve_runtime_zcode_env(env);
    env_value(env, "ZAI_OAUTH_CLIENT_ID")
        .or_else(|| scoped(env, scope, "ZAI_TEST_OAUTH_CLIENT_ID", "ZAI_PRODUCTION_OAUTH_CLIENT_ID"))
        .or_else(|| env_value(env, "ZAI_OAUTH_APP_ID"))
        .unwrap_or(if scope == "production" { DEFAULT_ZAI_OAUTH_CLIENT_ID } else { TEST_ZAI_OAUTH_CLIENT_ID })
        .to_string()
}

pub fn resolve_bigmodel_api_origin(env: &HashMap<String, String>) -> Result<String, String> {
    let scope = resolve_runtime_zcode_env(env);
    let origin = env_value(env, "BIGMODEL_API_BASE_URL")
        .or_else(|| scoped(env, scope, "BIGMODEL_TEST_API_BASE_URL", "BIGMODEL_PRODUCTION_API_BASE_URL"))
        .unwrap_or(if scope == "production" { DEFAULT_BIGMODEL_API_ORIGIN } else { TEST_BIGMODEL_API_ORIGIN });
    normalize_zcode_endpoint_origin(origin)
}

pub fn build_runtime_zai_business_url(env: &HashMap<String, String>, path: &str) -> Result<String, String> {
    let normalized = if path.starts_with('/') { path.to_string() } else { format!("/{path}") };
    Ok(format!("{}{}", resolve_zai_business_base_url(env)?, normalized))
}

/// `isWebRemoteControlV4AppVersion`: strict semver, >= the floor, floor's own prereleases excluded.
pub fn is_web_remote_control_v4_app_version(app_version: Option<&str>) -> bool {
    let Some(v) = app_version else { return false };
    let re = regex::Regex::new(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-([^+]+))?(?:\+(.+))?$").unwrap();
    let normalized = v.trim().trim_start_matches(['v', 'V']);
    let Some(caps) = re.captures(normalized) else { return false };
    let ident_ok = |list: Option<regex::Match>, numeric_rule: bool| {
        list.map(|m| {
            m.as_str().split('.').all(|id| {
                !id.is_empty()
                    && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                    && (!numeric_rule || !id.chars().all(|c| c.is_ascii_digit()) || id == "0" || !id.starts_with('0'))
            })
        })
        .unwrap_or(true)
    };
    if !ident_ok(caps.get(4), true) || !ident_ok(caps.get(5), false) {
        return false;
    }
    let parts: Vec<u64> = (1..=3).map(|i| caps.get(i).unwrap().as_str().parse().unwrap()).collect();
    let floor: Vec<u64> = WEB_REMOTE_CONTROL_V4_MIN_APP_VERSION.split('.').map(|p| p.parse().unwrap()).collect();
    for i in 0..3 {
        if parts[i] != floor[i] {
            return parts[i] > floor[i];
        }
    }
    caps.get(4).is_none()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZCodeEndpointUrls {
    pub origin: String,
    pub api_base_url: String,
    pub remote_url: String,
    pub web_remote_callback_url: String,
    pub web_share_callback_url: String,
    pub relay_ws_url: String,
    pub zcode_plan_openai_base_url: String,
    pub zcode_plan_anthropic_base_url: String,
    pub zcode_plan_billing_current_url: String,
    pub zcode_plan_billing_balance_url: String,
}

pub fn build_zcode_endpoint_urls(origin: &str, app_version: Option<&str>) -> Result<ZCodeEndpointUrls, String> {
    let normalized = normalize_zcode_endpoint_origin(origin)?;
    let parsed = url::Url::parse(&normalized).map_err(|e| e.to_string())?;
    let ws_protocol = if parsed.scheme() == "https" { "wss:" } else { "ws:" };
    let ws_origin = format!("{ws_protocol}//{}", parsed.host_str().unwrap_or(""));
    let ws_origin = match parsed.port() { Some(p) => format!("{ws_origin}:{p}"), None => ws_origin };
    let remote_version = if is_web_remote_control_v4_app_version(app_version) { "v4" } else { "v3" };
    Ok(ZCodeEndpointUrls {
        origin: normalized.clone(),
        api_base_url: format!("{normalized}/api/v1"),
        remote_url: format!("{normalized}/remote/{remote_version}"),
        web_remote_callback_url: format!("{normalized}/remote/v4"),
        web_share_callback_url: format!("{normalized}/share/callback"),
        relay_ws_url: format!("{ws_origin}/api/v1/remote/ws2"),
        zcode_plan_openai_base_url: format!("{normalized}/api/v1/zcode-plan"),
        zcode_plan_anthropic_base_url: format!("{normalized}/api/v1/zcode-plan/anthropic"),
        zcode_plan_billing_current_url: format!("{normalized}/api/v1/zcode-plan/billing/current"),
        zcode_plan_billing_balance_url: format!("{normalized}/api/v1/zcode-plan/billing/balance"),
    })
}

/// `rewriteZCodeEndpointUrl`: only URLs on the default origin are rewritten; everything else
/// (including unparseable input) passes through untouched.
pub fn rewrite_zcode_endpoint_url(input: &str, endpoint_origin: &str) -> String {
    let Ok(parsed) = url::Url::parse(input) else { return input.to_string() };
    if origin_of(&parsed) != DEFAULT_ZCODE_ENDPOINT_ORIGIN {
        return input.to_string();
    }
    let Ok(target_origin) = normalize_zcode_endpoint_origin(endpoint_origin) else { return input.to_string() };
    if target_origin == DEFAULT_ZCODE_ENDPOINT_ORIGIN {
        return input.to_string();
    }
    let mut target = url::Url::parse(&target_origin).unwrap();
    target.set_path(parsed.path());
    target.set_query(parsed.query());
    target.set_fragment(parsed.fragment());
    target.to_string()
}

pub fn resolve_web_remote_control_relay_ws_url(endpoint_origin: Option<&str>, override_url: Option<&str>) -> String {
    if let Some(o) = override_url.map(str::trim).filter(|s| !s.is_empty()) {
        return o.to_string();
    }
    let origin = normalize_zcode_endpoint_origin(endpoint_origin.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(DEFAULT_ZCODE_ENDPOINT_ORIGIN))
        .unwrap_or_else(|_| DEFAULT_ZCODE_ENDPOINT_ORIGIN.into());
    let mut u = url::Url::parse(&origin).unwrap();
    let _ = u.set_scheme(if u.scheme() == "https" { "wss" } else { "ws" });
    u.set_path("/api/v1/remote/ws2");
    u.to_string()
}

fn is_loopback_hostname(hostname: &str) -> bool {
    hostname == "localhost" || hostname == "127.0.0.1" || hostname == "::1"
}

pub fn is_trusted_coding_plan_webview_origin(value: Option<&str>, e2e_store_bridge_enabled: bool) -> bool {
    let Some(v) = value else { return false };
    let Ok(origin) = normalize_zcode_endpoint_origin(v) else { return false };
    if origin == DEFAULT_ZCODE_ENDPOINT_ORIGIN || origin == TEST_ZCODE_ENDPOINT_ORIGIN || origin == CODING_PLAN_LOCAL_WEBVIEW_ORIGIN {
        return true;
    }
    if !e2e_store_bridge_enabled {
        return false;
    }
    url::Url::parse(&origin).map(|u| u.host_str().map(is_loopback_hostname).unwrap_or(false)).unwrap_or(false)
}

// ---------- shared/zcode-source-headers.ts + providers/sourceHeaders.ts ----------

/// `normalizeZCodeSourceHeaderValue`: printable ASCII only.
pub fn normalize_zcode_source_header_value(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() || !trimmed.chars().all(|c| (' '..='~').contains(&c)) {
        return None;
    }
    Some(trimmed.to_string())
}

fn normalize_os_category(platform: &str) -> &'static str {
    match platform {
        "darwin" => "macos",
        "win32" => "windows",
        _ => "linux",
    }
}

#[derive(Debug, Clone, Default)]
pub struct SourceHeaderContext {
    pub app_version: Option<String>,
    pub arch: Option<String>,
    pub client_language: Option<String>,
    pub client_timezone: Option<String>,
    pub device_mid: Option<String>,
    pub endpoint_origin: Option<String>,
    pub os_version: Option<String>,
    pub platform: Option<String>,
    pub release_channel: Option<String>,
    pub source_title: Option<String>,
}

/// `buildZCodeSourceHeadersFromContext`.
pub fn build_zcode_source_headers_from_context(ctx: &SourceHeaderContext) -> Vec<(String, String)> {
    let app_version = normalize_zcode_source_header_value(ctx.app_version.as_deref());
    let arch = normalize_zcode_source_header_value(ctx.arch.as_deref());
    let client_language = normalize_zcode_source_header_value(ctx.client_language.as_deref()).unwrap_or_else(|| "unknown".into());
    let client_timezone = normalize_zcode_source_header_value(ctx.client_timezone.as_deref()).unwrap_or_else(|| "unknown".into());
    let device_mid = normalize_zcode_source_header_value(ctx.device_mid.as_deref());
    let endpoint_origin = normalize_zcode_source_header_value(ctx.endpoint_origin.as_deref()).unwrap_or_else(|| DEFAULT_ZCODE_ENDPOINT_ORIGIN.into());
    let os_version = normalize_zcode_source_header_value(ctx.os_version.as_deref());
    let platform = normalize_zcode_source_header_value(ctx.platform.as_deref());
    let release_channel = normalize_zcode_source_header_value(ctx.release_channel.as_deref());
    let source_title = normalize_zcode_source_header_value(ctx.source_title.as_deref()).unwrap_or_else(|| "electron".into());

    let mut h: Vec<(String, String)> = vec![
        ("User-Agent".into(), format!("ZCode/{}", app_version.clone().unwrap_or_else(|| "unknown".into()))),
        ("HTTP-Referer".into(), endpoint_origin),
        ("X-Title".into(), format!("Z Code@{source_title}")),
    ];
    if let Some(v) = &app_version {
        h.push(("X-ZCode-App-Version".into(), v.clone()));
    }
    if let (Some(p), Some(a)) = (&platform, &arch) {
        h.push(("X-Platform".into(), format!("{p}-{a}")));
    }
    if let Some(r) = release_channel {
        h.push(("X-Release-Channel".into(), r));
    }
    h.push(("X-Client-Language".into(), client_language));
    h.push(("X-Client-Timezone".into(), client_timezone));
    if let Some(p) = &platform {
        h.push(("X-Os-Category".into(), normalize_os_category(p).to_string()));
    }
    if let Some(v) = os_version {
        h.push(("X-Os-Version".into(), v));
    }
    if let Some(m) = device_mid {
        h.push(("X-Device-Mid".into(), m));
    }
    h
}

/// `readExistingDeviceMid`: reuse the telemetry device id when the state file already has one;
/// never generate a new identity here. `state_file` is `<config dir>/telemetry-state.json`.
pub fn read_existing_device_mid(state_file: &std::path::Path) -> Option<String> {
    let raw = std::fs::read_to_string(state_file).ok()?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    normalize_zcode_source_header_value(parsed.get("deviceMid").and_then(Value::as_str))
}

// ---------- api/requestIdHeaders.ts ----------

pub const REQUEST_ID_HEADER_NAME: &str = "x-request-id";

fn create_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// `withRequestIdHeaderRecord`: keep a caller-provided id (case-insensitive), else mint one.
pub fn with_request_id_header_record(headers: &[(String, String)]) -> Vec<(String, String)> {
    let mut next: Vec<(String, String)> = headers.to_vec();
    if !next.iter().any(|(k, _)| k.eq_ignore_ascii_case(REQUEST_ID_HEADER_NAME)) {
        next.push((REQUEST_ID_HEADER_NAME.into(), create_uuid()));
    }
    next
}

// ---------- api/apiKeyHeaders.ts ----------

/// `normalizeApiKeyForHeader`: strip a Bearer prefix, prefer a structured `key.secret` match,
/// else cut at the first non-visible-ASCII byte (users paste keys with CJK notes attached).
pub fn normalize_api_key_for_header(value: &str) -> String {
    let trimmed = value.trim();
    let re_bearer = regex::Regex::new(r"(?i)^Bearer\s+").unwrap();
    let trimmed = re_bearer.replace(trimmed, "");
    let trimmed = trimmed.trim();
    let re_structured = regex::Regex::new(r"[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}").unwrap();
    if let Some(m) = re_structured.find(trimmed) {
        return m.as_str().to_string();
    }
    let prefix: String = trimmed.chars().take_while(|c| ('!'..='~').contains(c)).collect();
    prefix.trim().to_string()
}

// ---------- shared/api.ts ApiError + api/apiJson.ts ----------

#[derive(Debug, Clone)]
pub struct ApiError {
    pub message: String,
    pub url: String,
    pub method: String,
    pub status: Option<u16>,
    pub response_headers: Option<Vec<(String, String)>>,
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}
impl std::error::Error for ApiError {}

const DIAGNOSTIC_RESPONSE_HEADER_NAMES: [&str; 3] = ["x-request-id", "x-trace-id", "x-span-id"];

pub(crate) fn diagnostic_response_headers(headers: &[(String, String)]) -> Option<Vec<(String, String)>> {
    let out: Vec<(String, String)> = DIAGNOSTIC_RESPONSE_HEADER_NAMES
        .iter()
        .filter_map(|name| {
            headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .and_then(|(k, v)| {
                    let t = v.trim();
                    if t.is_empty() { None } else { Some((k.clone(), t.to_string())) }
                })
        })
        .collect();
    if out.is_empty() { None } else { Some(out) }
}

pub(crate) fn read_response_message(status: u16, body: &[u8]) -> String {
    let text = String::from_utf8_lossy(body);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return format!("HTTP {status}");
    }
    if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
        for key in ["error", "message", "msg", "detail"] {
            if let Some(m) = parsed.get(key).and_then(Value::as_str) {
                let m = m.trim();
                if !m.is_empty() {
                    return m.to_string();
                }
            }
        }
        return format!("HTTP {status}");
    }
    trimmed.to_string()
}

/// `readApiJson` over the hub `HttpClient`.
pub fn read_api_json(client: &dyn HttpClient, url: &str, method: &'static str, headers: Vec<(String, String)>, body: Option<String>, timeout_ms: u64) -> Result<Value, ApiError> {
    let response = client
        .send_full(HttpRequest { method, url: url.to_string(), headers, body, timeout_ms })
        .map_err(|e| ApiError { message: e, url: url.into(), method: method.into(), status: None, response_headers: None })?;
    if !(200..300).contains(&response.status) {
        return Err(ApiError {
            message: read_response_message(response.status, &response.body),
            url: url.into(),
            method: method.into(),
            status: Some(response.status),
            response_headers: diagnostic_response_headers(&response.headers),
        });
    }
    serde_json::from_slice(&response.body).map_err(|e| ApiError {
        message: e.to_string(),
        url: url.into(),
        method: method.into(),
        status: Some(response.status),
        response_headers: diagnostic_response_headers(&response.headers),
    })
}

// ---------- api/networkErrorClassifier.ts ----------

/// One node of the cause/AggregateError chain: a Node-style `code` plus its message.
#[derive(Debug, Clone, Default)]
pub struct NetworkErrorNode {
    pub code: Option<String>,
    pub message: Option<String>,
    pub cause: Option<Box<NetworkErrorNode>>,
    pub errors: Vec<NetworkErrorNode>,
}

#[derive(Debug, Clone, Default)]
pub struct NetworkErrorDetails {
    pub codes: Vec<String>,
    pub messages: Vec<String>,
}

pub fn collect_network_error_details(root: &NetworkErrorNode) -> NetworkErrorDetails {
    let mut codes = Vec::new();
    let mut messages = Vec::new();
    let mut stack: Vec<&NetworkErrorNode> = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(c) = &node.code {
            if !codes.contains(c) {
                codes.push(c.clone());
            }
        }
        if let Some(m) = &node.message {
            messages.push(m.clone());
        }
        if let Some(c) = &node.cause {
            stack.push(c);
        }
        for e in &node.errors {
            stack.push(e);
        }
    }
    NetworkErrorDetails { codes, messages }
}

const NETWORK_FAILURE_CODES: [&str; 8] = [
    "UND_ERR_CONNECT_TIMEOUT", "UND_ERR_CONNECT_ERROR", "ENOTFOUND", "ETIMEDOUT", "ENETUNREACH",
    "EHOSTUNREACH", "ECONNREFUSED", "ECONNRESET",
];
const RETRYABLE_CONNECTION_ESTABLISHMENT_CODES: [&str; 6] = [
    "UND_ERR_CONNECT_TIMEOUT", "UND_ERR_CONNECT_ERROR", "ENOTFOUND", "ENETUNREACH", "EHOSTUNREACH",
    "ECONNREFUSED",
];

pub fn get_network_error_codes(root: &NetworkErrorNode) -> Vec<String> {
    let mut codes = collect_network_error_details(root).codes;
    codes.sort();
    codes
}

pub fn is_network_failure(root: &NetworkErrorNode) -> bool {
    collect_network_error_details(root).codes.iter().any(|c| NETWORK_FAILURE_CODES.contains(&c.as_str()))
}

pub fn is_retryable_connection_establishment_error(root: &NetworkErrorNode) -> bool {
    let details = collect_network_error_details(root);
    if details.codes.iter().any(|c| RETRYABLE_CONNECTION_ESTABLISHMENT_CODES.contains(&c.as_str())) {
        return true;
    }
    // ETIMEDOUT after the request body left is not safe to retry; only Node's explicit
    // connect-phase evidence is.
    let re_connect = regex::Regex::new(r"(?i)connection attempts timed out|connect ETIMEDOUT").unwrap();
    if details.codes.iter().any(|c| c == "ETIMEDOUT") && details.messages.iter().any(|m| re_connect.is_match(m)) {
        return true;
    }
    let re_tls = regex::Regex::new(r"(?i)before secure TLS connection was established").unwrap();
    details.codes.iter().any(|c| c == "ECONNRESET") && details.messages.iter().any(|m| re_tls.is_match(m))
}

// ---------- api/nodeApiNetwork.ts (pure routing) ----------

#[derive(Debug, Clone, Default)]
pub struct HostApiNetworkOptions {
    pub http_proxy: Option<String>,
    pub no_proxy: Option<String>,
    pub ca_cert_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostProxyRoute {
    Direct { no_proxy_matched: bool },
    Proxy { proxy_url: String },
    Invalid { reason: String },
}

/// Node's tls.ca replaces rather than appends; keep the default roots alongside the custom CA.
pub fn merge_host_api_ca_certificates(custom_ca: &str, default_ca: &[String]) -> Vec<String> {
    let mut out = default_ca.to_vec();
    out.push(custom_ca.to_string());
    out
}

fn normalize_proxy_url(value: &str) -> Option<String> {
    let re_scheme = regex::Regex::new(r"^\w[\w+.-]*://").unwrap();
    let candidate = if re_scheme.is_match(value) { value.to_string() } else { format!("http://{value}") };
    let url = url::Url::parse(&candidate).ok()?;
    if url.host_str().unwrap_or("").is_empty() || !["http", "https"].contains(&url.scheme()) {
        return None;
    }
    Some(url.to_string())
}

fn matches_no_proxy(url: &url::Url, value: Option<&str>) -> bool {
    let host = url.host_str().unwrap_or("").to_lowercase();
    let port = url.port().map(|p| p.to_string()).unwrap_or_else(|| if url.scheme() == "https" { "443".into() } else { "80".into() });
    value.unwrap_or("").split([' ', '\t', ',']).any(|raw| {
        let rule = raw.trim().to_lowercase();
        if rule.is_empty() {
            return false;
        }
        if rule == "*" {
            return true;
        }
        let rule = regex::Regex::new(r"^[a-z][a-z\d+.-]*://").unwrap().replace(&rule, "").to_string();
        let (rule_host, rule_port) = match rule.rsplit_once(':') {
            Some((h, p)) if !h.contains(']') => (h.to_string(), Some(p.to_string())),
            _ => (rule.clone(), None),
        };
        let normalized_host = rule_host.trim_start_matches('*').trim_start_matches('.');
        if normalized_host.is_empty() {
            return false;
        }
        let host_matches = host == normalized_host || host.ends_with(&format!(".{normalized_host}"));
        host_matches && rule_port.as_ref().map_or(true, |p| *p == port)
    })
}

pub fn resolve_host_proxy_for_url(request_url: &str, options: &HostApiNetworkOptions) -> HostProxyRoute {
    let Ok(url) = url::Url::parse(request_url) else { return HostProxyRoute::Direct { no_proxy_matched: false } };
    if url.scheme() != "http" && url.scheme() != "https" {
        return HostProxyRoute::Direct { no_proxy_matched: false };
    }
    if matches_no_proxy(&url, options.no_proxy.as_deref()) {
        return HostProxyRoute::Direct { no_proxy_matched: true };
    }
    let Some(configured) = options.http_proxy.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return HostProxyRoute::Direct { no_proxy_matched: false };
    };
    match normalize_proxy_url(configured) {
        Some(proxy_url) => HostProxyRoute::Proxy { proxy_url },
        None => HostProxyRoute::Invalid { reason: "Configured Host proxy URL is invalid".into() },
    }
}

// ---------- providers/zaiBusinessTokenResolver.ts ----------

pub const ZAI_BUSINESS_TOKEN_REFRESH_SKEW_MS: i64 = 5 * 60 * 1000;
pub const ZAI_OAUTH_REQUIRED: &str = "zai_oauth_required";

#[derive(Debug, Clone)]
struct CachedBusinessToken {
    oauth_access_token: String,
    access_token: String,
    expires_at: i64,
}

pub struct ZaiBusinessTokenResolver {
    client: Arc<dyn HttpClient>,
    login_url: String,
    timeout_ms: u64,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    cached: Mutex<Option<CachedBusinessToken>>,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

impl ZaiBusinessTokenResolver {
    pub fn new(client: Arc<dyn HttpClient>, login_url: String, timeout_ms: u64) -> Self {
        Self { client, login_url, timeout_ms, now: Box::new(now_ms), cached: Mutex::new(None) }
    }
    pub fn with_now(mut self, now: Box<dyn Fn() -> i64 + Send + Sync>) -> Self {
        self.now = now;
        self
    }

    /// Exchange an OAuth access token for the Z.AI business token, with skew-aware caching.
    /// Every failure mode surfaces as `zai_oauth_required` (the original never leaks detail here).
    pub fn resolve(&self, oauth_access_token: &str) -> Result<String, String> {
        let token = oauth_access_token.trim();
        if token.is_empty() {
            return Err(ZAI_OAUTH_REQUIRED.into());
        }
        {
            let cached = self.cached.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(c) = cached.as_ref() {
                if c.oauth_access_token == token && c.expires_at - ZAI_BUSINESS_TOKEN_REFRESH_SKEW_MS > (self.now)() {
                    return Ok(c.access_token.clone());
                }
            }
        }
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.exchange(token)
    }

    fn exchange(&self, oauth_access_token: &str) -> Result<String, String> {
        let err = || ZAI_OAUTH_REQUIRED.to_string();
        let body = serde_json::json!({ "token": oauth_access_token }).to_string();
        let payload = read_api_json(
            &*self.client,
            &self.login_url,
            "POST",
            vec![("Content-Type".into(), "application/json".into())],
            Some(body),
            self.timeout_ms,
        )
        .map_err(|_| err())?;
        let code_ok = match payload.get("code") {
            None | Some(Value::Null) => true,
            Some(Value::Number(n)) => n.as_i64() == Some(0) || n.as_i64() == Some(200),
            Some(Value::String(s)) => s == "0" || s == "200",
            _ => false,
        };
        if !code_ok || payload.get("success") == Some(&Value::Bool(false)) {
            return Err(err());
        }
        let data = payload.get("data");
        let access = data
            .and_then(|d| d.get("access_token")).and_then(Value::as_str)
            .or_else(|| data.and_then(|d| d.get("accessToken")).and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(err)?
            .to_string();
        if let Some(expires_in) = data.and_then(|d| d.get("expires_in")).and_then(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0) {
            *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(CachedBusinessToken {
                oauth_access_token: oauth_access_token.to_string(),
                access_token: access.clone(),
                expires_at: (self.now)() + (expires_in * 1000.0) as i64,
            });
        }
        Ok(access)
    }
}

// ---------- providers/codexConfigToml.ts ----------

fn is_bare_toml_key(key: &str) -> bool {
    !key.is_empty() && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn format_toml_key(key: &str) -> String {
    if is_bare_toml_key(key) { key.to_string() } else { toml_basic_string(key) }
}

fn toml_basic_string(s: &str) -> String {
    // JSON string escaping is TOML-basic-string compatible for what we emit; DEL must be escaped.
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()).replace('\u{7f}', "\\u007f")
}

fn format_toml_inline_value(value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Err("inline table 不支持 null/undefined".into()),
        Value::String(s) => Ok(toml_basic_string(s)),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Array(items) => {
            if items.is_empty() {
                return Ok("[]".into());
            }
            let parts: Result<Vec<String>, String> = items.iter().map(format_toml_inline_value).collect();
            Ok(format!("[ {} ]", parts?.join(", ")))
        }
        Value::Object(m) => {
            if m.is_empty() {
                return Ok("{}".into());
            }
            let mut parts = Vec::new();
            for (k, v) in m {
                parts.push(format!("{} = {}", format_toml_key(k), format_toml_inline_value(v)?));
            }
            Ok(format!("{{ {} }}", parts.join(", ")))
        }
    }
}

/// Minimal smol-toml `stringify` for the shapes codex config carries: scalars and arrays at the
/// current table level, nested objects as `[dotted.table]` sections (deepest-first is not
/// required; parents before children).
pub fn stringify_toml(config: &Map<String, Value>) -> Result<String, String> {
    let mut out = String::new();
    write_toml_table(&mut out, &[], config)?;
    while out.ends_with("\n\n") {
        out.pop();
    }
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

fn write_toml_table(out: &mut String, path: &[String], table: &Map<String, Value>) -> Result<(), String> {
    let mut sub_tables: Vec<(&String, &Map<String, Value>)> = Vec::new();
    for (k, v) in table {
        match v {
            Value::Object(m) => sub_tables.push((k, m)),
            _ => {
                out.push_str(&format!("{} = {}\n", format_toml_key(k), format_toml_inline_value(v)?));
            }
        }
    }
    for (k, m) in sub_tables {
        let mut sub_path = path.to_vec();
        sub_path.push(format_toml_key(k));
        out.push('\n');
        out.push_str(&format!("[{}]\n", sub_path.join(".")));
        write_toml_table(out, &sub_path, m)?;
    }
    Ok(())
}

fn is_toml_table_header_line(line: Option<&String>) -> bool {
    line.map(|l| l.starts_with('[') && l.ends_with(']')).unwrap_or(false)
}

fn toml_table_end_index(lines: &[String], start: usize) -> usize {
    let mut end = start + 1;
    while end < lines.len() {
        if is_toml_table_header_line(lines.get(end)) {
            break;
        }
        end += 1;
    }
    end
}

fn rewrite_http_headers_as_inline_table(toml: &str, provider_id: &str, headers: &Map<String, Value>) -> String {
    let provider_segment = format_toml_key(provider_id);
    let provider_table_header = format!("[model_providers.{provider_segment}]");
    let headers_table_header = format!("[model_providers.{provider_segment}.http_headers]");
    let inline_header_line = format!("http_headers = {}", format_toml_inline_value(&Value::Object(headers.clone())).unwrap_or_default());

    let lines: Vec<String> = toml.split('\n').map(String::from).collect();
    let headers_table_index = lines.iter().position(|l| *l == headers_table_header);
    let Some(headers_table_index) = headers_table_index else { return toml.to_string() };
    let headers_table_end = toml_table_end_index(&lines, headers_table_index);

    let mut remove_start = headers_table_index;
    if remove_start > 0 && lines[remove_start - 1].is_empty() {
        remove_start -= 1;
    }
    let mut next_lines: Vec<String> = lines[..remove_start].iter().chain(lines[headers_table_end..].iter()).cloned().collect();

    let provider_header_index = next_lines.iter().position(|l| *l == provider_table_header);
    let Some(provider_header_index) = provider_header_index else {
        if next_lines.last().map(|l| !l.is_empty()).unwrap_or(false) {
            next_lines.push(String::new());
        }
        next_lines.push(provider_table_header);
        next_lines.push(inline_header_line);
        return next_lines.join("\n");
    };

    let provider_table_end = toml_table_end_index(&next_lines, provider_header_index);
    let provider_body_start = provider_header_index + 1;
    let re_inline = regex::Regex::new(r"^http_headers\s*=").unwrap();
    for i in provider_body_start..provider_table_end {
        if re_inline.is_match(&next_lines[i]) {
            next_lines[i] = inline_header_line;
            return next_lines.join("\n");
        }
    }
    let mut insert_index = provider_table_end;
    while insert_index > provider_body_start && next_lines[insert_index - 1].is_empty() {
        insert_index -= 1;
    }
    next_lines.insert(insert_index, inline_header_line);
    let provider_table_end = toml_table_end_index(&next_lines, provider_header_index);
    if provider_table_end < next_lines.len() && !next_lines[provider_table_end - 1].is_empty() {
        next_lines.insert(provider_table_end, String::new());
    }
    next_lines.join("\n")
}

/// `stripNestedQueryParamHttpHeaders`: a historical bug wrote http_headers under query_params;
/// codex only honors the provider table's http_headers.
fn strip_nested_query_param_http_headers(provider_config: &Map<String, Value>) -> (Map<String, Value>, bool) {
    let Some(Value::Object(query_params)) = provider_config.get("query_params") else {
        return (provider_config.clone(), false);
    };
    if !query_params.contains_key("http_headers") {
        return (provider_config.clone(), false);
    }
    let mut next_provider = provider_config.clone();
    let mut next_query = query_params.clone();
    next_query.remove("http_headers");
    if next_query.is_empty() {
        next_provider.remove("query_params");
    } else {
        next_provider.insert("query_params".into(), Value::Object(next_query));
    }
    (next_provider, true)
}

/// `stringifyCodexConfigToml`: serialize, then rewrite every provider http_headers table into the
/// inline form codex accepts.
pub fn stringify_codex_config_toml(config: &Map<String, Value>) -> Result<String, String> {
    let Some(Value::Object(model_providers)) = config.get("model_providers") else {
        return stringify_toml(config);
    };
    let mut has_changed = false;
    let mut normalized_providers = model_providers.clone();
    for (provider_id, provider_config) in model_providers {
        let Some(pc) = provider_config.as_object() else { continue };
        let (next, changed) = strip_nested_query_param_http_headers(pc);
        if changed {
            has_changed = true;
            normalized_providers.insert(provider_id.clone(), Value::Object(next));
        }
    }
    let config_to_serialize = if has_changed {
        let mut c = config.clone();
        c.insert("model_providers".into(), Value::Object(normalized_providers.clone()));
        c
    } else {
        config.clone()
    };
    let mut result = stringify_toml(&config_to_serialize)?;
    for (provider_id, provider_config) in &normalized_providers {
        let Some(pc) = provider_config.as_object() else { continue };
        let Some(Value::Object(headers)) = pc.get("http_headers") else { continue };
        result = rewrite_http_headers_as_inline_table(&result, provider_id, headers);
    }
    Ok(result)
}

// ---------- api/nodeApiClient.ts (hub-adapted) ----------

pub const DEFAULT_BUSINESS_UNAUTHORIZED_OBSERVATION_TIMEOUT_MS: u64 = 1000;
pub const MAX_BUSINESS_UNAUTHORIZED_OBSERVATION_BYTES: usize = 64 * 1024;

/// Business APIs wrap expired logins as HTTP 200 `{code: 401}`; SSE streams and oversized,
/// empty or malformed bodies are not evidence either way.
pub fn read_business_authentication_response(content_type: Option<&str>, body: &[u8]) -> Option<&'static str> {
    if content_type.map(|c| c.to_lowercase().starts_with("text/event-stream")).unwrap_or(false) {
        return None;
    }
    if body.len() > MAX_BUSINESS_UNAUTHORIZED_OBSERVATION_BYTES {
        return None;
    }
    if body.is_empty() {
        return Some("empty");
    }
    let text = String::from_utf8_lossy(body);
    match serde_json::from_str::<Value>(text.trim()) {
        Ok(payload) => {
            if payload.is_object() && payload.get("code") == Some(&Value::from(401)) {
                Some("unauthorized")
            } else {
                None
            }
        }
        Err(_) => None,
    }
}

pub fn is_request_for_endpoint(input: &str, endpoint_origin: &str) -> bool {
    let (Ok(u), Ok(o)) = (url::Url::parse(input), normalize_zcode_endpoint_origin(endpoint_origin)) else { return false };
    origin_of(&u) == o
}

/// `withZCodeEndpointHeaders`: source headers as the base, caller headers win; a default-origin
/// HTTP-Referer is rewritten to the active endpoint.
pub fn with_zcode_endpoint_headers(headers: &[(String, String)], endpoint_origin: &str, client_language: Option<&str>) -> Vec<(String, String)> {
    let mut next = build_zcode_source_headers_from_context(&SourceHeaderContext {
        client_language: client_language.map(String::from),
        ..Default::default()
    });
    for (k, v) in headers {
        if let Some(slot) = next.iter_mut().find(|(ek, _)| ek.eq_ignore_ascii_case(k)) {
            slot.1 = v.clone();
        } else {
            next.push((k.clone(), v.clone()));
        }
    }
    if let Some(referer) = next.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case("HTTP-Referer")) {
        if referer.1 == DEFAULT_ZCODE_ENDPOINT_ORIGIN {
            referer.1 = endpoint_origin.to_string();
        }
    }
    next
}

/// The business credential validation request for a suspected-invalid credential.
#[derive(Debug, Clone)]
pub struct BusinessCredentialValidationRequest {
    pub url: String,
    pub authorization: String,
    pub empty_body_means_invalid: bool,
}

/// `NodeApiClient` adapted to the hub's request/response `HttpClient`: endpoint header and
/// request-id injection at the egress, plus the zcode-JWT invalidation observer with its
/// single-flight identity re-validation. Aborts, streams and dispatcher lifecycle stay host-side.
pub struct HubApiClient {
    pub client: Arc<dyn HttpClient>,
    pub endpoint_origin: String,
    pub client_language: Option<String>,
    /// Decide whether a request carries the zcode JWT worth observing.
    pub is_zcode_jwt_request: Option<Box<dyn Fn(&str, &[(String, String)]) -> bool + Send + Sync>>,
    /// Decide whether a request is a business endpoint that can wrap 401 in a 200.
    pub is_business_unauthorized_request: Option<Box<dyn Fn(&str, &[(String, String)]) -> bool + Send + Sync>>,
    /// Build the identity re-validation request used to confirm before logging out.
    pub resolve_business_credential_validation_request: Option<Box<dyn Fn(&str, &[(String, String)]) -> Option<BusinessCredentialValidationRequest> + Send + Sync>>,
    pub on_zcode_jwt_invalid: Option<Box<dyn Fn(&str, &[(String, String)]) + Send + Sync>>,
    pub observation_timeout_ms: u64,
    validations: Mutex<HashMap<String, bool>>,
}

impl HubApiClient {
    pub fn new(client: Arc<dyn HttpClient>, endpoint_origin: String) -> Self {
        Self {
            client,
            endpoint_origin,
            client_language: None,
            is_zcode_jwt_request: None,
            is_business_unauthorized_request: None,
            resolve_business_credential_validation_request: None,
            on_zcode_jwt_invalid: None,
            observation_timeout_ms: DEFAULT_BUSINESS_UNAUTHORIZED_OBSERVATION_TIMEOUT_MS,
            validations: Mutex::new(HashMap::new()),
        }
    }

    /// A probe failure is never proof of invalidity: offline, timeout or an unexpected shape all
    /// keep the session.
    fn confirm_business_credential_invalid(&self, input: &str, response_status: u16, evidence: Option<&str>, check: &BusinessCredentialValidationRequest) -> bool {
        if let (Ok(request_url), Ok(identity_url)) = (url::Url::parse(input), url::Url::parse(&check.url)) {
            if origin_of(&request_url) == origin_of(&identity_url) && request_url.path() == identity_url.path() {
                return response_status == 200 && evidence == Some("empty") && check.empty_body_means_invalid;
            }
        }
        let key = serde_json::json!([check.url, check.authorization]).to_string();
        if let Some(v) = self.validations.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return *v;
        }
        let headers = with_request_id_header_record(&[
            ("Authorization".into(), check.authorization.clone()),
            ("Content-Type".into(), "application/json".into()),
        ]);
        let result = (|| -> Option<bool> {
            let identity = self
                .client
                .send_full(HttpRequest { method: "GET", url: check.url.clone(), headers, body: None, timeout_ms: self.observation_timeout_ms })
                .ok()?;
            if identity.status == 401 {
                return Some(true);
            }
            if identity.status != 200 && identity.status != 403 {
                return Some(false);
            }
            let content_type = identity.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-type")).map(|(_, v)| v.as_str());
            let result = read_business_authentication_response(content_type, &identity.body);
            Some(result == Some("unauthorized") || (identity.status == 200 && result == Some("empty") && check.empty_body_means_invalid))
        })();
        let result = result.unwrap_or(false);
        self.validations.lock().unwrap_or_else(|e| e.into_inner()).insert(key, result);
        result
    }

    pub fn request(&self, url: &str, method: &'static str, headers: Vec<(String, String)>, body: Option<String>, timeout_ms: u64) -> Result<crate::oauth_providers::FullHttpResponse, ApiError> {
        let rewritten = rewrite_zcode_endpoint_url(url, &self.endpoint_origin);
        let request_headers = with_request_id_header_record(&if is_request_for_endpoint(&rewritten, &self.endpoint_origin) {
            with_zcode_endpoint_headers(&headers, &self.endpoint_origin, self.client_language.as_deref())
        } else {
            headers
        });
        let response = self
            .client
            .send_full(HttpRequest { method, url: rewritten.clone(), headers: request_headers.clone(), body, timeout_ms })
            .map_err(|e| ApiError { message: e, url: rewritten.clone(), method: method.into(), status: None, response_headers: None })?;
        if [200, 401, 403].contains(&response.status) {
            if let (Some(is_jwt), Some(on_invalid)) = (&self.is_zcode_jwt_request, &self.on_zcode_jwt_invalid) {
                if is_jwt(&rewritten, &request_headers) {
                    let mut invalid = response.status == 401;
                    if !invalid && self.is_business_unauthorized_request.as_ref().map(|f| f(&rewritten, &request_headers)).unwrap_or(false) {
                        let content_type = response.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("content-type")).map(|(_, v)| v.as_str());
                        let evidence = read_business_authentication_response(content_type, &response.body);
                        invalid = evidence == Some("unauthorized");
                        if !invalid && (response.status == 403 || (response.status == 200 && evidence == Some("empty"))) {
                            if let Some(resolve) = &self.resolve_business_credential_validation_request {
                                if let Some(check) = resolve(&rewritten, &request_headers) {
                                    invalid = self.confirm_business_credential_invalid(&rewritten, response.status, evidence, &check);
                                }
                            }
                        }
                    }
                    if invalid {
                        on_invalid(&rewritten, &request_headers);
                    }
                }
            }
        }
        Ok(response)
    }
}
