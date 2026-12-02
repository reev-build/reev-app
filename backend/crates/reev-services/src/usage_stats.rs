//! usage-stats service over the BigModel/Z.AI monitor APIs (port of usageStatsService.ts and the
//! non-entitlement part of bigmodelUsageQuotaProvider.ts). Credentials come from an injected `UsageAuth`
//! (the account request-auth service lives elsewhere), transport from `HttpClient`.
use crate::oauth_providers::{http_json, HttpClient, HttpRequest};
use crate::usage_monitor::{build_coding_plan_usage_snapshot_from_monitor, build_usage_stats_snapshot_from_monitor, CodingPlanParams};
use crate::usage_quota::{add_days_to_date_key, date_key, normalize_limits, resolve_coding_plan_usage_time_range, resolve_usage_time_range};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const REQUEST_TIMEOUT_MS: u64 = 30_000;
const TPS_CACHE: Duration = Duration::from_secs(5 * 60);
const CODING_PLAN_IDS: [&str; 6] = [
    "account:zai-individual-coding-plan", "account:zai-team-coding-plan", "account:zai-start-plan",
    "account:bigmodel-individual-coding-plan", "account:bigmodel-team-coding-plan", "account:bigmodel-start-plan",
];

pub fn is_coding_plan_provider_id(id: &str) -> bool { CODING_PLAN_IDS.contains(&id) }
fn is_zai_provider_id(id: &str) -> bool { id.starts_with("account:zai-") }

#[derive(Debug, Clone)]
pub struct TeamContext { pub organization_id: String, pub project_id: String, pub family: String }

#[derive(Debug, Clone)]
pub struct ResolvedAuth {
    pub authorization: String,
    pub quota_url: String,
    pub team: Option<TeamContext>,
    pub provider_id: String,
    pub provider_name: String,
}
impl ResolvedAuth {
    fn provider(&self) -> Value { json!({"id": self.provider_id, "name": self.provider_name}) }
}

pub struct AuthRequest<'a> {
    pub preferred_provider_id: Option<&'a str>,
    pub account_access: Option<&'a Value>,
    pub require_preferred_provider: bool,
}

/// Resolves the API key / quota URL for a usage request (accountRequestAuthService + resolveApiAuthorization).
pub trait UsageAuth: Send + Sync {
    fn resolve(&self, req: &AuthRequest) -> ServiceResult<Option<ResolvedAuth>>;
}

pub struct Clock {
    pub now_ms: Box<dyn Fn() -> i64 + Send + Sync>,
    /// current date key (YYYY-MM-DD) in an IANA timezone; hosts with a tz database override this.
    pub today_key: Box<dyn Fn(Option<&str>) -> String + Send + Sync>,
    pub utc_offset_secs: i64,
}
impl Default for Clock {
    fn default() -> Self {
        fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
        Clock { now_ms: Box::new(now), today_key: Box::new(|_| date_key(now().div_euclid(86_400_000))), utc_offset_secs: 0 }
    }
}

// ---- tiny URL helpers (path rewrite + query set, URLSearchParams-style re-encoding) ----
struct Url { base: String, path: String, params: Vec<(String, String)> }
impl Url {
    fn parse(u: &str) -> ServiceResult<Url> {
        let (scheme, rest) = u.split_once("://").ok_or_else(|| ServiceError::Invalid(format!("invalid url {u}")))?;
        let rest = rest.split('#').next().unwrap_or("");
        let (pathq, host) = match rest.find(['/', '?']) { Some(i) => (&rest[i..], &rest[..i]), None => ("", rest) };
        let (path, q) = pathq.split_once('?').unwrap_or((pathq, ""));
        let params = q.split('&').filter(|s| !s.is_empty()).map(|kv| { let (k, v) = kv.split_once('=').unwrap_or((kv, "")); (crate::oauth_providers::percent_decode(k), crate::oauth_providers::percent_decode(v)) }).collect();
        Ok(Url { base: format!("{scheme}://{host}"), path: if path.is_empty() { "/".into() } else { path.into() }, params })
    }
    fn set(&mut self, k: &str, v: &str) {
        match self.params.iter().position(|(a, _)| a == k) {
            Some(i) => { self.params[i].1 = v.into(); let mut seen = false; self.params.retain(|(a, _)| if a == k { let keep = !seen; seen = true; keep } else { true }); }
            None => self.params.push((k.into(), v.into())),
        }
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let q = if self.params.is_empty() { String::new() } else { format!("?{}", self.params.iter().map(|(k, v)| format!("{}={}", crate::oauth_providers::percent_encode(k), crate::oauth_providers::percent_encode(v))).collect::<Vec<_>>().join("&")) };
        write!(f, "{}{}{}", self.base, self.path, q)
    }
}

pub fn build_usage_monitor_url(r: &ResolvedAuth, endpoint: &str, start: &str, end: &str) -> ServiceResult<String> {
    let mut u = Url::parse(&r.quota_url)?;
    if u.path.ends_with("/quota/limit") { u.path = format!("{}/{endpoint}", &u.path[..u.path.len() - "/quota/limit".len()]); }
    if r.team.is_some() { u.set("type", "2"); }
    u.set("startTime", start);
    u.set("endTime", end);
    Ok(u.to_string())
}
pub fn build_credit_usage_url(r: &ResolvedAuth, endpoint: &str, start: &str, end: &str, usage_type: Option<&str>) -> ServiceResult<String> {
    let mut u = Url::parse(&r.quota_url)?;
    if u.path.ends_with("/usage/quota/limit") { u.path = format!("{}/credit-usage/{endpoint}", &u.path[..u.path.len() - "/usage/quota/limit".len()]); }
    u.set("type", if r.team.is_some() { "3" } else { "1" });
    u.set("startTime", start);
    u.set("endTime", end);
    if let Some(t) = usage_type { u.set("usageType", t); }
    Ok(u.to_string())
}
pub fn build_model_performance_url(r: &ResolvedAuth, start: &str, end: &str) -> ServiceResult<String> {
    let mut u = Url::parse(&r.quota_url)?;
    if u.path.ends_with("/quota/limit") { u.path = format!("{}/model-performance-day", &u.path[..u.path.len() - "/quota/limit".len()]); }
    u.set("startTime", start);
    u.set("endTime", end);
    Ok(u.to_string())
}
fn quota_limit_url(r: &ResolvedAuth) -> ServiceResult<String> {
    match &r.team { None => Ok(r.quota_url.clone()), Some(_) => { let mut u = Url::parse(&r.quota_url)?; u.set("type", "2"); Ok(u.to_string()) } }
}
fn headers(r: &ResolvedAuth) -> Vec<(String, String)> {
    let mut h = vec![("authorization".to_string(), r.authorization.clone())];
    if let Some(t) = &r.team { h.push(("bigmodel-organization".into(), t.organization_id.clone())); h.push(("bigmodel-project".into(), t.project_id.clone())); }
    h
}

// ---- envelopes ----
fn envelope_message(p: &Value) -> String {
    ["msg", "message"].iter().find_map(|k| p.get(*k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())).unwrap_or("").to_string()
}
pub fn is_successful_envelope(p: &Value) -> bool {
    p.get("success") != Some(&Value::Bool(false))
        && match p.get("code") { None | Some(Value::Null) => true, Some(c) => matches!(c.as_i64(), Some(0) | Some(200)) }
}
fn explicit_success(p: &Value) -> bool { p.get("success") == Some(&Value::Bool(true)) || matches!(p.get("code").and_then(Value::as_i64), Some(0) | Some(200)) }
/// `readSuccessfulBigModelMonitorData`
pub fn read_monitor_data(p: &Value, fallback: &str, allow_missing: bool) -> ServiceResult<Value> {
    let err = || ServiceError::Network(Some(envelope_message(p)).filter(|m| !m.is_empty()).unwrap_or(fallback.to_string()));
    if !is_successful_envelope(p) { return Err(err()); }
    if let Some(d) = p.get("data").filter(|d| !d.is_null() && **d != Value::Bool(false)) { return Ok(d.clone()); }
    if allow_missing && explicit_success(p) { return Ok(json!({})); }
    Err(err())
}

pub struct UsageStatsService {
    http: Arc<dyn HttpClient>,
    auth: Arc<dyn UsageAuth>,
    env: HashMap<String, String>,
    clock: Clock,
    tps_cache: Mutex<HashMap<String, (Instant, Option<f64>)>>,
}

impl UsageStatsService {
    pub fn new(http: Arc<dyn HttpClient>, auth: Arc<dyn UsageAuth>, env: HashMap<String, String>) -> Self {
        Self { http, auth, env, clock: Clock::default(), tps_cache: Mutex::new(HashMap::new()) }
    }
    pub fn with_clock(mut self, c: Clock) -> Self { self.clock = c; self }

    fn env_val(&self, k: &str) -> Option<String> { self.env.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) }

    fn resolve(&self, preferred: Option<&str>, access: Option<&Value>, require: bool, allow_env: Option<bool>) -> ServiceResult<Option<ResolvedAuth>> {
        if allow_env != Some(false) && !require {
            if let Some(key) = self.env_val("ZCODE_BIGMODEL_USAGE_API_KEY").or_else(|| self.env_val("BIGMODEL_USAGE_API_KEY")) {
                let quota = self.env_val("ZCODE_BIGMODEL_USAGE_QUOTA_URL").or_else(|| self.env_val("BIGMODEL_USAGE_QUOTA_URL"))
                    .unwrap_or_else(|| format!("{}/api/monitor/usage/quota/limit", self.env_val("BIGMODEL_API_BASE_URL").unwrap_or("https://bigmodel.cn".into())));
                return Ok(Some(ResolvedAuth { authorization: key, quota_url: quota, team: None, provider_id: "env:bigmodel-usage".into(), provider_name: "BigModel".into() }));
            }
        }
        self.auth.resolve(&AuthRequest { preferred_provider_id: preferred.map(str::trim).filter(|p| !p.is_empty()), account_access: access, require_preferred_provider: require })
    }

    fn get(&self, url: String, r: &ResolvedAuth) -> ServiceResult<Value> {
        http_json(self.http.as_ref(), HttpRequest { method: "GET", url, headers: headers(r), body: None, timeout_ms: REQUEST_TIMEOUT_MS })
    }

    fn api_key_error(provider: Option<&str>) -> ServiceError {
        ServiceError::Invalid(if provider.map(is_zai_provider_id).unwrap_or(false) { "zai_coding_plan_api_key_required" } else { "bigmodel_coding_plan_api_key_required" }.into())
    }

    /// `getSnapshot` (usage stats over the monitor API).
    pub fn get_snapshot(&self, request: &Value) -> ServiceResult<Value> {
        let preferred = request.get("preferredProviderId").and_then(Value::as_str);
        let r = self.resolve(preferred, request.get("accountAccess"), request.get("requirePreferredProvider") == Some(&json!(true)), request.get("allowEnvApiKey").and_then(Value::as_bool))?
            .ok_or_else(|| ServiceError::Invalid("no_bigmodel_api_key".into()))?;
        let (start, end) = resolve_usage_time_range(request.get("range").and_then(Value::as_str), (self.clock.now_ms)(), self.clock.utc_offset_secs);
        let (mu, tu) = (build_usage_monitor_url(&r, "model-usage", &start, &end)?, build_usage_monitor_url(&r, "tool-usage", &start, &end)?);
        let (mp, tp) = std::thread::scope(|s| { let a = s.spawn(|| self.get(mu, &r)); let b = s.spawn(|| self.get(tu, &r)); (a.join(), b.join()) });
        let (mp, tp) = (mp.map_err(|_| ServiceError::Network("request panicked".into()))??, tp.map_err(|_| ServiceError::Network("request panicked".into()))??);
        let model = read_monitor_data(&mp, "BigModel model usage failed", false)?;
        let tool = read_monitor_data(&tp, "BigModel tool usage failed", true)?;
        let mut snap = build_usage_stats_snapshot_from_monitor(request, &model, &tool, (self.clock.now_ms)());
        snap["sourceProvider"] = r.provider();
        Ok(snap)
    }

    /// optional data planes: transport failures degrade to an empty payload, business failures still raise.
    fn best_effort(&self, res: ServiceResult<Value>, fallback: &str) -> ServiceResult<Value> {
        match res { Err(_) => Ok(json!({})), Ok(p) => read_monitor_data(&p, fallback, true) }
    }

    pub fn get_coding_plan_usage_snapshot(&self, request: &Value) -> ServiceResult<Value> {
        let preferred = request.get("preferredProviderId").and_then(Value::as_str);
        if !preferred.map(is_coding_plan_provider_id).unwrap_or(false) { return Err(ServiceError::Invalid("no_bigmodel_api_key".into())); }
        let tz = request.get("timeZone").and_then(Value::as_str);
        let r = self.resolve(preferred, request.get("accountAccess"), true, Some(false))?.ok_or_else(|| Self::api_key_error(preferred))?;
        let today = (self.clock.today_key)(tz);
        let range = resolve_coding_plan_usage_time_range(request, &today)?;
        let (st, et) = (range["startTime"].as_str().unwrap().to_string(), range["endTime"].as_str().unwrap().to_string());
        let activity_url = build_credit_usage_url(&r, "activity", &format!("{} 00:00:00", add_days_to_date_key(&today, -365)), &format!("{today} 23:59:59"), None)?;
        let model_url = build_credit_usage_url(&r, "usage-detail", &st, &et, Some("MODEL"))?;
        let tool_url = build_credit_usage_url(&r, "usage-detail", &st, &et, Some("MCP"))?;
        let perf_url = build_model_performance_url(&r, &format!("{} 00:00:00", add_days_to_date_key(&today, -6)), &format!("{today} 23:59:59"))?;
        let quota_url = quota_limit_url(&r)?;
        let rr = &r;
        let (quota, act, md, td, health) = std::thread::scope(|s| {
            let h: Vec<_> = [quota_url, activity_url, model_url, tool_url, perf_url].into_iter().map(|u| s.spawn(move || self.get(u, rr))).collect();
            h.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(ServiceError::Network("request panicked".into())))).collect::<Vec<_>>()
        }).into_iter().collect::<Vec<_>>().try_into().map(|v: [ServiceResult<Value>; 5]| { let [a, b, c, d, e] = v; (a, b, c, d, e) }).map_err(|_| ServiceError::Network("join".into()))?;
        let quota = quota?; // transport failure of quota fails the whole request
        let activity = self.best_effort(act, "BigModel activity usage failed")?;
        let model_detail = self.best_effort(md, "BigModel model usage detail failed")?;
        let tool_detail = self.best_effort(td, "BigModel tool usage detail failed")?;
        let health = self.best_effort(health, "BigModel model performance failed")?;
        let quota_snap = if is_successful_envelope(&quota) { quota.get("data").filter(|d| d.is_object()).map(|d| json!({
            "level": d.get("level").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()), "limits": normalize_limits(d.get("limits")),
        })) } else { None };
        let x: Vec<String> = range["xTime"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(String::from)).collect();
        Ok(build_coding_plan_usage_snapshot_from_monitor(&CodingPlanParams {
            request, provider: &r.provider(), quota: quota_snap.as_ref(), granularity: range["granularity"].as_str().unwrap(), x_time: &x,
            activity: Some(&activity), model_detail: Some(&model_detail), tool_detail: Some(&tool_detail), health: Some(&health),
            start_date_key: range["startDateKey"].as_str().unwrap(), end_date_key: range["endDateKey"].as_str().unwrap(),
            model_data: None, tool_data: None, now_ms: (self.clock.now_ms)(),
        }))
    }

    pub fn get_coding_plan_regular_tps(&self, request: &Value) -> ServiceResult<Option<f64>> {
        let preferred = request.get("preferredProviderId").and_then(Value::as_str);
        if !preferred.map(is_coding_plan_provider_id).unwrap_or(false) { return Err(ServiceError::Invalid("no_bigmodel_api_key".into())); }
        let key = json!([request.get("preferredProviderId"), request.get("accountAccess"), request.get("timeZone").unwrap_or(&Value::Null)]).to_string();
        if let Some((at, v)) = self.tps_cache.lock().unwrap_or_else(|e| e.into_inner()).get(&key) { if at.elapsed() < TPS_CACHE { return Ok(*v); } }
        let r = self.resolve(preferred, request.get("accountAccess"), true, Some(false))?.ok_or_else(|| Self::api_key_error(preferred))?;
        let today = (self.clock.today_key)(request.get("timeZone").and_then(Value::as_str));
        let url = build_model_performance_url(&r, &format!("{} 00:00:00", add_days_to_date_key(&today, -6)), &format!("{today} 23:59:59"))?;
        let p = self.get(url, &r)?;
        let data = read_monitor_data(&p, "BigModel model performance failed", true)?;
        let v = data.get("proMaxDecodeSpeed").and_then(Value::as_array).and_then(|a| a.iter().rev().filter_map(|x| x.as_f64()).find(|f| f.is_finite() && *f > 0.0));
        self.tps_cache.lock().unwrap_or_else(|e| e.into_inner()).insert(key, (Instant::now(), v));
        Ok(v)
    }

    pub fn call(&self, method: &str, args: &[Value]) -> ServiceResult<Value> {
        let a0 = args.first().cloned().unwrap_or_else(|| json!({}));
        match method {
            "getSnapshot" => self.get_snapshot(&a0),
            "getCodingPlanUsageSnapshot" => self.get_coding_plan_usage_snapshot(&a0),
            "getCodingPlanRegularTps" => Ok(self.get_coding_plan_regular_tps(&a0)?.map(crate::usage_monitor::n).unwrap_or(Value::Null)),
            m => Err(ServiceError::UnknownMethod(format!("usage-stats.{m}"))),
        }
    }
}


/// Default auth: no stored account credentials (only the env API-key shortcut works).
pub struct NoUsageAuth;
impl UsageAuth for NoUsageAuth {
    fn resolve(&self, _: &AuthRequest) -> ServiceResult<Option<ResolvedAuth>> { Ok(None) }
}

// ---------- usage-stats/providers/bigmodelSubscriptionProvider.ts ----------

/// `fetchBigModelSubscriptionSummary`: rewrites quotaUrl to `/api/biz/subscription/list` and
/// reads the current subscription summary, team or personal. Any unexpected failure degrades to
/// `unknown` (the whole TS body is one try/catch).
///
/// Deviation: `local_offset_secs` is explicit because the subscription picker's date parsing
/// needs a timezone offset (TS uses runtime-local time).
pub fn fetch_bigmodel_subscription_summary(
    client: &dyn HttpClient,
    authorization: &str,
    quota_url: &str,
    team_context: Option<&TeamContext>,
    business_token: Option<&str>,
    timeout_ms: u64,
    local_offset_secs: i64,
) -> crate::coding_plan_availability::Entitlement {
    use crate::coding_plan_availability::{fetch_personal_coding_plan_entitlement, fetch_team_coding_plan_entitlement, Entitlement};
    let Ok(mut url) = url::Url::parse(quota_url) else {
        return Entitlement::Unknown;
    };
    url.set_path("/api/biz/subscription/list");
    url.set_query(None);
    if let Some(team) = team_context {
        let Some(token) = business_token.map(str::trim).filter(|t| !t.is_empty()) else {
            return Entitlement::Unknown;
        };
        let auth = if team.family == "zai" { format!("Bearer {token}") } else { token.to_string() };
        return match fetch_team_coding_plan_entitlement(
            client,
            &auth,
            &url.origin().ascii_serialization(),
            &team.organization_id,
            &team.project_id,
            timeout_ms,
        ) {
            Err(_) => Entitlement::Unknown,
            Ok(Entitlement::Available { subscription: detail }) => {
                let s = |k: &str| detail.get(k).and_then(Value::as_str);
                Entitlement::Available {
                    subscription: json!({
                        "productId": s("productId").unwrap_or(""),
                        "productName": s("productName").unwrap_or(""),
                        "billingCycle": s("subscribePeriod").map(str::to_lowercase),
                        "expireTime": s("subscribeEndTime"),
                        "renewTime": Value::Null,
                    }),
                }
            }
            Ok(other) => other,
        };
    }
    match fetch_personal_coding_plan_entitlement(client, authorization, url.as_str(), timeout_ms) {
        Err(_) => Entitlement::Unknown,
        Ok(Entitlement::Available { subscription }) => {
            match crate::usage_quota::pick_current_subscription_from_list(Some(&json!([subscription])), local_offset_secs) {
                Some(summary) => Entitlement::Available { subscription: summary },
                None => Entitlement::Unknown,
            }
        }
        Ok(other) => other,
    }
}
