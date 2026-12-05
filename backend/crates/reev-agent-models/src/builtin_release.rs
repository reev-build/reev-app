//! `downloadZCodeBuiltinRelease` (port of provider-node/src/zcode-builtin-download.ts) and the
//! `fetchZCodeBuiltinRemoteRelease` adapter. Two GETs under one 20 s budget: the client config
//! (`/api/v1/client/configs?app_version=..&platform=..`) names an https CDN URL of the built-in release, which is
//! then downloaded. No credentials, no redirects, 10 MB cap per body, and errors never carry URLs or bodies
//! (they read `ZCode Built-in <stage>: <reason>`).
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const BUDGET: Duration = Duration::from_secs(20);
pub const BODY_CAP: usize = 10_000_000;

#[derive(Debug, Clone, PartialEq)]
pub enum HttpFail { Timeout, Cancelled, Status(u16), EmptyBody, BodyTooLarge, Other }

/// One GET with `credentials: omit` and `redirect: error` semantics: a 3xx must come back as `Status(3xx)` or `Other`,
/// never be followed. The implementation must stop at `deadline`, honour `cancel`, and refuse more than `max_bytes`.
pub trait ReleaseHttp: Send + Sync {
    fn get(&self, url: &str, deadline: Instant, cancel: &AtomicBool, max_bytes: usize) -> Result<Vec<u8>, HttpFail>;
}

pub struct ReleaseOptions<'a> {
    pub endpoint_origin: &'a str,
    pub app_version: &'a str,
    pub platform: &'a str,
    pub cancel: Option<Arc<AtomicBool>>,
    pub budget: Duration,
    pub body_cap: usize,
}
impl<'a> ReleaseOptions<'a> {
    pub fn new(endpoint_origin: &'a str, app_version: &'a str, platform: &'a str) -> Self {
        Self { endpoint_origin, app_version, platform, cancel: None, budget: BUDGET, body_cap: BODY_CAP }
    }
}

fn pct(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// `new URL("/api/v1/client/configs", origin)` plus the two query parameters.
pub fn client_config_url(origin: &str, app_version: &str, platform: &str) -> Result<String, String> {
    let (scheme, rest) = origin.split_once("://").ok_or("invalid origin")?;
    if scheme != "https" && scheme != "http" { return Err("invalid origin".into()); }
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() || host.contains('@') { return Err("invalid origin".into()); }
    Ok(format!("{scheme}://{host}/api/v1/client/configs?app_version={}&platform={}", pct(app_version), pct(platform)))
}
/// https only, no user info, a plausible host.
pub fn valid_cdn_url(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("https://") else { return false };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    !auth.is_empty() && !auth.contains('@') && !u.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn reason(f: &HttpFail) -> String {
    match f {
        HttpFail::Timeout => "timeout".into(), HttpFail::Cancelled => "cancelled".into(),
        HttpFail::Status(s) => format!("HTTP {s}"), HttpFail::EmptyBody => "empty body".into(),
        HttpFail::BodyTooLarge => "body limit exceeded".into(), HttpFail::Other => "invalid response".into(),
    }
}
fn err(stage: &str, r: impl AsRef<str>) -> String { format!("ZCode Built-in {stage}: {}", r.as_ref()) }

/// Decoder hook so the services adapter can substitute its own; the default is [`decode_zcode_builtin_release`].
pub type DecodeRelease = dyn Fn(Value) -> Result<Value, String> + Send + Sync;

pub const RELEASE_SCHEMA_VERSION: u64 = 1;
pub const RETIRED_ZAPI_PROVIDER_ID: &str = "builtin:zapi";
const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

fn schema(path: &str, code: &str) -> String { format!("invalid schema at {path} ({code})") }
fn strict_keys(o: &serde_json::Map<String, Value>, allowed: &[&str], path: &str) -> Result<(), String> {
    if o.keys().any(|k| !allowed.contains(&k.as_str())) { return Err(schema(path, "unrecognized_keys")); }
    Ok(())
}
/// Port of `decodeZCodeBuiltinRelease`: strict envelope (schemaVersion 1, revision 0..=2^53-1, config with exactly
/// providerConfigRules and modelConfigRules), then the provider rules, then the retired-ZAPI veto (the whole release
/// is refused so the source falls back to a compatible candidate), and only then the model rules. Returns the
/// canonical release `{schemaVersion, revision, config}`; callers treat it as immutable.
/// Provider and model rules are validated by `rule_schema` (strict keys, uniqueness, pattern compilation).
pub fn decode_zcode_builtin_release(input: Value) -> Result<Value, String> {
    let root = input.as_object().ok_or_else(|| schema("root", "invalid_type"))?;
    strict_keys(root, &["schemaVersion", "revision", "config"], "root")?;
    if root.get("schemaVersion").and_then(Value::as_u64) != Some(RELEASE_SCHEMA_VERSION) { return Err(schema("schemaVersion", "invalid_literal")); }
    let rev = root.get("revision").ok_or_else(|| schema("revision", "invalid_type"))?;
    let revision = rev.as_u64().ok_or_else(|| schema("revision", if rev.is_number() { "too_small" } else { "invalid_type" }))?;
    if revision > MAX_SAFE_INTEGER { return Err(schema("revision", "too_big")); }
    let config = root.get("config").and_then(Value::as_object).ok_or_else(|| schema("config", "invalid_type"))?;
    strict_keys(config, &["providerConfigRules", "modelConfigRules"], "config")?;
    let pcr = config.get("providerConfigRules").ok_or_else(|| schema("config.providerConfigRules", "invalid_type"))?;
    let mcr = config.get("modelConfigRules").ok_or_else(|| schema("config.modelConfigRules", "invalid_type"))?;
    if !pcr.is_object() { return Err(schema("config.providerConfigRules", "invalid_type")); }
    let (providers, _templates) = crate::rule_schema::builtin_provider_rules(pcr, "config.providerConfigRules")?;
    if providers.iter().any(|p| p == RETIRED_ZAPI_PROVIDER_ID) {
        return Err(format!("Built-in release contains a retired provider: {RETIRED_ZAPI_PROVIDER_ID}"));
    }
    crate::rule_schema::builtin_model_rules(mcr, "config.modelConfigRules")?;
    Ok(serde_json::json!({
        "schemaVersion": RELEASE_SCHEMA_VERSION, "revision": revision,
        "config": {"providerConfigRules": {"templateRules": pcr.get("templateRules").cloned().unwrap_or(Value::Array(vec![])), "providerRules": pcr["providerRules"].clone()}, "modelConfigRules": mcr.clone()}
    }))
}
/// `serializeZCodeBuiltinRelease(encode(release))`.
pub fn serialize_zcode_builtin_release(release: &Value) -> String { release.to_string() }

/// `Ok(None)` when the client config names no built-in release.
pub fn download_release(http: &dyn ReleaseHttp, o: &ReleaseOptions, decode: &DecodeRelease) -> Result<Option<Value>, String> {
    let never = Arc::new(AtomicBool::new(false));
    let cancel: &AtomicBool = o.cancel.as_deref().unwrap_or(&never);
    let deadline = Instant::now() + o.budget;
    let fetch = |stage: &str, url: &str| -> Result<Value, String> {
        if cancel.load(Ordering::SeqCst) { return Err(err(stage, "cancelled")); }
        if Instant::now() >= deadline { return Err(err(stage, "timeout")); }
        let body = http.get(url, deadline, cancel, o.body_cap).map_err(|f| err(stage, reason(&f)))?;
        if body.is_empty() { return Err(err(stage, "empty body")); }
        serde_json::from_slice(&body).map_err(|_| err(stage, "invalid response"))
    };
    let url = client_config_url(o.endpoint_origin, o.app_version, o.platform).map_err(|_| err("client-config", "invalid response"))?;
    let cfg = fetch("client-config", &url)?;
    // clientConfigSchema: code literal 0, data.configs object, builtin_provider_config_json an https url without credentials
    if cfg["code"] != 0 { return Err(err("client-config", "invalid schema at code (invalid_literal)")); }
    let configs = &cfg["data"]["configs"];
    if !configs.is_object() {
        let path = if cfg["data"].is_object() { "data.configs" } else { "data" };
        return Err(err("client-config", format!("invalid schema at {path} (invalid_type)")));
    }
    let download = match &configs["builtin_provider_config_json"] {
        Value::Null => return Ok(None),
        Value::String(u) if valid_cdn_url(u) => u.clone(),
        Value::String(_) => return Err(err("client-config", "invalid schema at data.configs.builtin_provider_config_json (invalid_string)")),
        _ => return Err(err("client-config", "invalid schema at data.configs.builtin_provider_config_json (invalid_type)")),
    };
    let release = fetch("cdn", &download)?;
    decode(release).map(Some).map_err(|e| err("cdn", e))
}

/// Services adapter: the hub supplies only the network (`HttpClient`), URL, budget and validation stay here.
pub fn fetch_remote_release(http: &dyn ReleaseHttp, endpoint_origin: &str, app_version: &str, platform: &str, cancel: Option<Arc<AtomicBool>>, decode: &DecodeRelease) -> Result<Option<Value>, String> {
    let mut o = ReleaseOptions::new(endpoint_origin, app_version, platform);
    o.cancel = cancel;
    download_release(http, &o, decode)
}

/// ureq transport: fresh agent per call (no cookies, no auth headers), redirects off, deadline-bound reads.
#[cfg(feature = "net")]
pub struct UreqRelease;
#[cfg(feature = "net")]
impl ReleaseHttp for UreqRelease {
    fn get(&self, url: &str, deadline: Instant, cancel: &AtomicBool, max_bytes: usize) -> Result<Vec<u8>, HttpFail> {
        use std::io::Read;
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() { return Err(HttpFail::Timeout); }
        let agent = ureq::AgentBuilder::new().redirects(0).timeout(left).user_agent("reev-agent/0.1").build();
        let resp = match agent.get(url).call() {
            Ok(r) => r,
            Err(ureq::Error::Status(s, _)) => return Err(HttpFail::Status(s)),
            Err(ureq::Error::Transport(t)) => return Err(if t.to_string().to_lowercase().contains("timed out") { HttpFail::Timeout } else { HttpFail::Other }),
        };
        if !(200..300).contains(&resp.status()) { return Err(HttpFail::Status(resp.status())); } // 3xx is never followed
        let mut r = resp.into_reader();
        let (mut out, mut buf) = (Vec::new(), [0u8; 16 * 1024]);
        loop {
            if cancel.load(Ordering::SeqCst) { return Err(HttpFail::Cancelled); }
            if Instant::now() >= deadline { return Err(HttpFail::Timeout); }
            match r.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => { out.extend_from_slice(&buf[..n]); if out.len() > max_bytes { return Err(HttpFail::BodyTooLarge); } }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => return Err(HttpFail::Timeout),
                Err(_) => return Err(HttpFail::Other),
            }
        }
        if out.is_empty() { return Err(HttpFail::EmptyBody); }
        Ok(out)
    }
}
