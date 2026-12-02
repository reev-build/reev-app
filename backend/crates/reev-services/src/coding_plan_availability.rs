//! Coding Plan availability. Ports:
//! - model-provider/codingPlanProviderAvailability.ts
//! - model-provider/zaiStartPlanBilling.ts
//! - model-provider/bigmodelStartPlanZcodeJwt.ts
//! - bigmodel/codingPlanEntitlement.ts
//! - createZaiLoginAuthHeaders / createBigModelLoginAuthHeaders from
//!   coding-plan-subscription/bigmodelCodingPlanSubscriptionProvider.ts
//!
//! Sync port: the original is async; host IO is injected (`&dyn HttpClient`,
//! `&dyn CredentialLoader`). Deviation: `fetchZaiStartPlanBalanceEnvelope`'s WeakMap
//! in-flight promise dedup becomes `StartPlanBalanceCache`, a Mutex-held cache that
//! retains each result (success or failure) for 1s from request start; concurrent
//! callers block on the first request and share its outcome, matching the original's
//! dedup window. `Promise.all` fan-out in the connection resolver lane runs
//! sequentially (documented there too).

use crate::account_auth::Family;
use crate::bots_repo::normalize_official_glm_model_id;
use crate::credential::CredentialService;
use crate::oauth_providers::{HttpClient, HttpRequest, ZCODE_VERSION};
use crate::providers_api::{
    build_runtime_zai_business_url, build_runtime_zcode_api_url, diagnostic_response_headers,
    read_api_json, read_response_message, resolve_bigmodel_api_origin, ApiError,
};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const REQUEST_TIMEOUT_MS: u64 = 15_000;
pub const ZCODE_JWT_TOKEN_KEY: &str = "zcodejwttoken";
const ACTIVE_PROVIDER_KEY: &str = "oauth:active_provider";
const BIGMODEL_SUBSCRIPTION_LIST_PATH: &str = "/api/biz/subscription/list";
const CUSTOMER_INFO_PATH: &str = "/api/biz/customer/getCustomerInfo";
const TEAM_SUBSCRIBE_DETAIL_PATH: &str = "/api/biz/team/subscribe/product/querySubscribeDetail";

// ---------- credential loading (vault SecretResolver boundary) ----------

pub trait CredentialLoader {
    fn load_credential(&self, key: &str) -> Option<String>;
}
impl CredentialLoader for CredentialService {
    fn load_credential(&self, key: &str) -> Option<String> {
        self.load(key).ok().flatten()
    }
}
impl<F: Fn(&str) -> Option<String>> CredentialLoader for F {
    fn load_credential(&self, key: &str) -> Option<String> {
        self(key)
    }
}

// ---------- result types ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnavailableReason {
    NotAuthenticated,
    NotConnected,
    AuthFailed,
    NotEntitled,
}
impl UnavailableReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotAuthenticated => "coding_plan_not_authenticated",
            Self::NotConnected => "coding_plan_not_connected",
            Self::AuthFailed => "coding_plan_auth_failed",
            Self::NotEntitled => "coding_plan_not_entitled",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Availability {
    Available { models: Option<Vec<String>> },
    Pending { effective_at: f64, models: Vec<String> },
    Unavailable { reason: UnavailableReason },
    Unknown,
}
impl Availability {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Available { .. } => "available",
            Self::Pending { .. } => "pending",
            Self::Unavailable { .. } => "unavailable",
            Self::Unknown => "unknown",
        }
    }
    fn unavailable(reason: UnavailableReason) -> Self {
        Self::Unavailable { reason }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanKind {
    StartPlan,
    IndividualCodingPlan,
    TeamCodingPlan,
}
impl PlanKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::StartPlan => "start-plan",
            Self::IndividualCodingPlan => "individual-coding-plan",
            Self::TeamCodingPlan => "team-coding-plan",
        }
    }
    pub fn parse(v: &str) -> Option<Self> {
        match v {
            "start-plan" => Some(Self::StartPlan),
            "individual-coding-plan" => Some(Self::IndividualCodingPlan),
            "team-coding-plan" => Some(Self::TeamCodingPlan),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AvailabilityProvider {
    pub provider_id: String,
    pub family: Family,
    pub plan_kind: PlanKind,
    pub api_key: Option<String>,
}

pub struct AvailabilityContext<'a> {
    pub api_client: Option<&'a dyn HttpClient>,
    pub credentials: Option<&'a dyn CredentialLoader>,
    /// `ProviderFamilyConnectionSelectionSettings` as JSON.
    pub selections: Option<&'a Value>,
    pub env: &'a HashMap<String, String>,
    pub balance_cache: Option<&'a StartPlanBalanceCache>,
}

// ---------- login auth headers (bigmodelCodingPlanSubscriptionProvider.ts) ----------

/// `createZaiLoginAuthHeaders`: the persisted access_token is already a business JWT;
/// no Bearer prefix, no model API key.
pub fn create_zai_login_auth_headers(token: &str) -> Vec<(String, String)> {
    vec![
        ("Authorization".into(), token.to_string()),
        ("Content-Type".into(), "application/json".into()),
    ]
}
/// `createBigModelLoginAuthHeaders`: login-session business APIs take the raw accessToken.
pub fn create_bigmodel_login_auth_headers(token: &str) -> Vec<(String, String)> {
    vec![
        ("Authorization".into(), token.to_string()),
        ("Content-Type".into(), "application/json".into()),
    ]
}

// ---------- shared envelope helpers ----------

/// `isSuccessfulBusinessEnvelope`: omitted success code is not a business failure.
pub fn is_successful_business_envelope(payload: &Value) -> bool {
    let success_ok = payload.get("success").and_then(Value::as_bool) != Some(false);
    let code_ok = match payload.get("code").and_then(Value::as_i64) {
        None => true,
        Some(c) => c == 0 || c == 200,
    };
    success_ok && code_ok
}

fn classify_availability_error(error: &ApiError) -> Availability {
    match error.status {
        Some(401) | Some(403) => Availability::unavailable(UnavailableReason::AuthFailed),
        _ => Availability::Unknown,
    }
}

/// TS `Number(value)` for the fields the original coerces.
fn js_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                Some(0.0) // Number("") === 0
            } else {
                t.parse::<f64>().ok()
            }
        }
        Value::Null => Some(0.0), // Number(null) === 0
        _ => None,
    }
}

fn now_seconds() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

// ---------- bigmodel/codingPlanEntitlement.ts ----------

#[derive(Debug, Clone, PartialEq)]
pub enum Entitlement {
    Available { subscription: Value },
    Unavailable { reason: Option<&'static str> },
    Unknown,
}

fn is_coding_plan_product(value: &Value) -> bool {
    let Some(o) = value.as_object() else { return false };
    ["productId", "productName"].iter().any(|k| {
        o.get(*k)
            .and_then(Value::as_str)
            .map(|s| s.to_lowercase().contains("coding"))
            .unwrap_or(false)
    })
}

/// Personal schema: `status: string` and `inCurrentPeriod: boolean` are required
/// (zod non-strict: extra keys pass, missing required keys fail).
fn parse_personal_subscription(item: &Value) -> Option<&Value> {
    let o = item.as_object()?;
    o.get("status")?.as_str()?;
    o.get("inCurrentPeriod")?.as_bool()?;
    Some(item)
}

pub fn is_active_personal_coding_plan(subscription: &Value) -> bool {
    is_coding_plan_product(subscription)
        && subscription.get("status").and_then(Value::as_str) == Some("VALID")
        && subscription.get("inCurrentPeriod").and_then(Value::as_bool) == Some(true)
}

/// `readSuccessfulData`: availability's optional-code contract; an omitted code is not failure.
fn read_successful_data(payload: &Value) -> Option<&Value> {
    if !payload.is_object() || !is_successful_business_envelope(payload) {
        return None;
    }
    payload.get("data")
}

pub fn fetch_personal_coding_plan_entitlement(
    client: &dyn HttpClient,
    authorization: &str,
    url: &str,
    timeout_ms: u64,
) -> Result<Entitlement, ApiError> {
    if authorization.trim().is_empty() {
        return Ok(Entitlement::Unknown);
    }
    let payload = read_api_json(
        client,
        url,
        "GET",
        vec![("Authorization".into(), authorization.to_string())],
        None,
        timeout_ms,
    )?;
    let Some(list) = read_successful_data(&payload).and_then(Value::as_array) else {
        return Ok(Entitlement::Unknown);
    };
    let mut malformed_coding_entry = false;
    // The list mixes heterogeneous products: only adopted Coding entries are strictly
    // validated; unrelated entries must not mask a valid entitlement.
    for item in list {
        if let Some(parsed) = parse_personal_subscription(item) {
            if is_active_personal_coding_plan(parsed) {
                return Ok(Entitlement::Available { subscription: parsed.clone() });
            }
        } else if is_coding_plan_product(item) {
            malformed_coding_entry = true;
        }
    }
    Ok(if malformed_coding_entry {
        Entitlement::Unknown
    } else {
        Entitlement::Unavailable { reason: None }
    })
}

pub fn fetch_team_coding_plan_entitlement(
    client: &dyn HttpClient,
    authorization: &str,
    host: &str,
    organization_id: &str,
    project_id: &str,
    timeout_ms: u64,
) -> Result<Entitlement, ApiError> {
    if authorization.trim().is_empty() {
        return Ok(Entitlement::Unknown);
    }
    let url = format!("{}{}", host.trim_end_matches('/'), TEAM_SUBSCRIBE_DETAIL_PATH);
    let payload = read_api_json(
        client,
        &url,
        "GET",
        vec![
            ("Authorization".into(), authorization.to_string()),
            ("bigmodel-organization".into(), organization_id.to_string()),
            ("bigmodel-project".into(), project_id.to_string()),
        ],
        None,
        timeout_ms,
    )?;
    // Team schema: hasSubscription is required; status/memberGrantStatus/product fields nullish.
    let Some(data) = read_successful_data(&payload).filter(|d| d.is_object()) else {
        return Ok(Entitlement::Unknown);
    };
    let Some(has_subscription) = data.get("hasSubscription").and_then(Value::as_bool) else {
        return Ok(Entitlement::Unknown);
    };
    if !has_subscription {
        return Ok(Entitlement::Unavailable { reason: None });
    }
    let status = data.get("status").and_then(Value::as_str);
    let grant = data.get("memberGrantStatus").and_then(Value::as_str);
    // Expired plans still return hasSubscription=true; a subscription record is not validity.
    if status == Some("EXPIRED") {
        return Ok(Entitlement::Unavailable { reason: Some("expired") });
    }
    if status == Some("EFFECTIVE") && grant == Some("UNASSIGNED") {
        return Ok(Entitlement::Unavailable { reason: Some("unassigned") });
    }
    // Unverified new enums stay unknown; never read them as no-entitlement.
    if status != Some("EFFECTIVE") || grant != Some("VALID") {
        return Ok(Entitlement::Unknown);
    }
    Ok(Entitlement::Available { subscription: data.clone() })
}

// ---------- model-provider/bigmodelStartPlanZcodeJwt.ts ----------

/// `resolveBigModelStartPlanZcodeJwt`: the zcode JWT must be persisted during the BigModel
/// OAuth callback; balance/runtime queries only consume the saved JWT or the provider copy.
pub fn resolve_bigmodel_start_plan_zcode_jwt(
    credentials: Option<&dyn CredentialLoader>,
    provider_api_key: Option<&str>,
    trust_cached_zcode_jwt: bool,
) -> String {
    let load = |key: &str| {
        credentials
            .and_then(|c| c.load_credential(key))
            .map(|v| v.trim().to_string())
            .unwrap_or_default()
    };
    let active_provider = load(ACTIVE_PROVIDER_KEY);
    if trust_cached_zcode_jwt || active_provider == "bigmodel" {
        let credential_jwt = load(ZCODE_JWT_TOKEN_KEY);
        if !credential_jwt.is_empty() {
            return credential_jwt;
        }
    }
    provider_api_key.map(str::trim).unwrap_or_default().to_string()
}

// ---------- model-provider/zaiStartPlanBilling.ts ----------

/// `buildZaiStartPlanBalanceUrl`: the balance API gates capabilities on the real app_version.
pub fn build_zai_start_plan_balance_url(env: &HashMap<String, String>) -> Result<String, String> {
    let base = build_runtime_zcode_api_url(env, "/api/v1/zcode-plan/billing/balance")?;
    let mut url = url::Url::parse(&base).map_err(|e| e.to_string())?;
    url.query_pairs_mut().append_pair("app_version", ZCODE_VERSION);
    Ok(url.to_string())
}

/// One-shot balance fetch (no cache): the request half of `fetchZaiStartPlanBalanceEnvelope`.
fn request_balance_envelope(
    client: &dyn HttpClient,
    url: &str,
    authorization: &str,
) -> Result<Value, ApiError> {
    let response = client
        .send_full(HttpRequest {
            method: "GET",
            url: url.to_string(),
            headers: vec![("Authorization".into(), authorization.to_string())],
            body: None,
            timeout_ms: REQUEST_TIMEOUT_MS,
        })
        .map_err(|e| ApiError {
            message: e,
            url: url.into(),
            method: "GET".into(),
            status: None,
            response_headers: None,
        })?;
    if !(200..300).contains(&response.status) {
        return Err(ApiError {
            message: read_response_message(response.status, &response.body),
            url: url.into(),
            method: "GET".into(),
            status: Some(response.status),
            response_headers: diagnostic_response_headers(&response.headers),
        });
    }
    // HTTP Date pairs with this response so stale JSON cannot extend expired entitlements.
    let response_time = response
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("date"))
        .and_then(|(_, v)| parse_http_date(v));
    let payload: Value = serde_json::from_slice(&response.body).map_err(|e| ApiError {
        message: e.to_string(),
        url: url.into(),
        method: "GET".into(),
        status: Some(response.status),
        response_headers: diagnostic_response_headers(&response.headers),
    })?;
    Ok(normalize_start_plan_expiry(payload, response_time))
}

/// Minimal HTTP-date parse (RFC 1123 GMT); TS used Date.parse.
fn parse_http_date(value: &str) -> Option<f64> {
    let v = value.trim();
    // e.g. "Wed, 02 Dec 2026 02:00:00 GMT"
    let parts: Vec<&str> = v.split_whitespace().collect();
    if parts.len() != 6 || parts[3].len() != 4 {
        return None;
    }
    let day: u32 = parts[1].parse().ok()?;
    let month = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|m| parts[2].starts_with(m))
    .map(|i| i as u32 + 1)?;
    let year: i32 = parts[3].parse().ok()?;
    let hms: Vec<&str> = parts[4].split(':').collect();
    if hms.len() != 3 {
        return None;
    }
    let (h, m, s): (u32, u32, u32) =
        (hms[0].parse().ok()?, hms[1].parse().ok()?, hms[2].parse().ok()?);
    // days since epoch (civil calendar, Howard Hinnant's algorithm)
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some((days * 86400 + h as i64 * 3600 + m as i64 * 60 + s as i64) as f64)
}

#[derive(Clone)]
struct CachedBalance {
    payload: Result<Value, (String, Option<u16>)>,
}

/// `fetchZaiStartPlanBalanceEnvelope` as a sync 1s-window cache (see module doc).
#[derive(Default)]
pub struct StartPlanBalanceCache {
    inner: Mutex<HashMap<String, (Instant, CachedBalance)>>,
}
impl StartPlanBalanceCache {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn fetch(
        &self,
        client: &dyn HttpClient,
        env: &HashMap<String, String>,
        authorization: &str,
        invalidate: bool,
    ) -> Result<Value, ApiError> {
        let url = build_zai_start_plan_balance_url(env)
            .map_err(|e| ApiError {
                message: e.clone(),
                url: String::new(),
                method: "GET".into(),
                status: None,
                response_headers: None,
            })?;
        let key = json!({ "authorization": authorization.trim(), "url": url }).to_string();
        let mut guard = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if invalidate {
            guard.remove(&key);
        }
        if let Some((started, cached)) = guard.get(&key) {
            if started.elapsed().as_millis() < 1000 {
                return match &cached.payload {
                    Ok(v) => Ok(v.clone()),
                    Err((message, status)) => Err(ApiError {
                        message: message.clone(),
                        url: url.clone(),
                        method: "GET".into(),
                        status: *status,
                        response_headers: None,
                    }),
                };
            }
            guard.remove(&key);
        }
        let started = Instant::now();
        let result = request_balance_envelope(client, &url, authorization);
        let cached = CachedBalance {
            payload: result.clone().map_err(|e| (e.message.clone(), e.status)),
        };
        guard.insert(key, (started, cached));
        result
    }
}

/// `resolveZaiStartPlanBalanceModelIds`: capabilities `model:*` first, show_name fallback,
/// official-id normalization, case-insensitive dedup.
pub fn resolve_zai_start_plan_balance_model_ids(payload: &Value) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut model_ids = Vec::new();
    let balances = payload
        .get("data")
        .and_then(|d| d.get("balances"))
        .and_then(Value::as_array);
    for balance in balances.cloned().unwrap_or_default() {
        let from_capabilities: Vec<String> = balance
            .get("capabilities")
            .and_then(Value::as_array)
            .map(|caps| {
                caps.iter()
                    .filter_map(Value::as_str)
                    .map(str::trim)
                    .filter(|c| c.to_lowercase().starts_with("model:"))
                    .map(|c| c["model:".len()..].trim().to_string())
                    .filter(|c| !c.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let candidates = if from_capabilities.is_empty() {
            vec![balance.get("show_name").and_then(Value::as_str).unwrap_or("").to_string()]
        } else {
            from_capabilities
        };
        for candidate in candidates {
            let model_id = normalize_official_glm_model_id(candidate.trim());
            let key = model_id.to_lowercase();
            if model_id.is_empty() || !seen.insert(key) {
                continue;
            }
            model_ids.push(model_id);
        }
    }
    model_ids
}

/// `normalizeStartPlanExpiry`: mark active plans whose ends_at already passed (against the
/// response Date header, then server_time, then local now) as expired, and drop balances
/// owned solely by expired plans.
fn normalize_start_plan_expiry(mut payload: Value, response_time: Option<f64>) -> Value {
    let Some(data) = payload.get("data").cloned() else { return payload };
    let server_time = data.get("server_time").and_then(Value::as_f64);
    let now = match response_time {
        Some(t) => t,
        None => match server_time {
            Some(t) if t.is_finite() && t >= 0.0 => t,
            _ => now_seconds(),
        },
    };
    let plans: Vec<Value> = data
        .get("plans")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut plan| {
            let end = plan.get("ends_at").and_then(js_number);
            let active = plan
                .get("status")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_lowercase() == "active")
                .unwrap_or(false);
            if active {
                if let Some(end) = end {
                    if end.is_finite() && end > 0.0 && end <= now {
                        plan["status"] = json!("expired");
                    }
                }
            }
            plan
        })
        .collect();
    let balances = data.get("balances").and_then(Value::as_array).cloned().map(|bs| {
        bs.into_iter()
            .filter(|balance| {
                let owners: Vec<&Value> = plans
                    .iter()
                    .filter(|plan| {
                        match (
                            balance.get("user_plan_id").and_then(Value::as_str),
                            plan.get("user_plan_id").and_then(Value::as_str),
                        ) {
                            (Some(b), Some(p)) => p == b,
                            _ => plan.get("plan_id") == balance.get("plan_id"),
                        }
                    })
                    .collect();
                // Ownerless buckets keep their diagnostics; never drop a sibling instance's balance.
                owners.is_empty()
                    || owners.iter().any(|plan| {
                        plan.get("status")
                            .and_then(Value::as_str)
                            .map(|s| s.trim().to_lowercase() != "expired")
                            .unwrap_or(true)
                    })
            })
            .collect::<Vec<Value>>()
    });
    let mut data = data;
    data["plans"] = json!(plans);
    if let Some(b) = balances {
        data["balances"] = json!(b);
    }
    payload["data"] = data;
    payload
}

// ---------- codingPlanProviderAvailability.ts ----------

fn load_trimmed(credentials: Option<&dyn CredentialLoader>, key: &str) -> String {
    credentials
        .and_then(|c| c.load_credential(key))
        .map(|v| v.trim().to_string())
        .unwrap_or_default()
}

/// Strip a leading `Bearer ` (case-insensitive, any inner whitespace), as the original regex.
fn strip_bearer_prefix(value: &str) -> String {
    // TS: value.trim().replace(/^Bearer\s+/i, "").trim() — requires whitespace after "Bearer".
    let t = value.trim();
    if t.len() > "bearer".len()
        && t[..6].eq_ignore_ascii_case("bearer")
        && t.as_bytes()[6].is_ascii_whitespace()
    {
        t[6..].trim().to_string()
    } else {
        t.to_string()
    }
}

pub fn validate_coding_plan_provider_availability(
    provider: &AvailabilityProvider,
    ctx: &AvailabilityContext,
) -> ServiceResult<Availability> {
    if ctx.api_client.is_none() {
        return Ok(Availability::Unknown);
    }
    if provider.plan_kind == PlanKind::StartPlan {
        return validate_start_plan_availability(provider, ctx);
    }
    if provider.plan_kind != PlanKind::IndividualCodingPlan {
        return Ok(Availability::Unknown);
    }
    let url = if provider.family == Family::Zai {
        // ZAI test tokens can only hit the configured ZAI Business origin.
        build_runtime_zai_business_url(ctx.env, "/api/biz/subscription/list")
            .map_err(ServiceError::Invalid)?
    } else {
        format!(
            "{}{}",
            resolve_bigmodel_api_origin(ctx.env).map_err(ServiceError::Invalid)?,
            BIGMODEL_SUBSCRIPTION_LIST_PATH
        )
    };
    Ok(validate_subscription_list_availability(provider, ctx, &url))
}

pub fn validate_zai_account_provider_availability(
    providers: &[AvailabilityProvider],
    ctx: &AvailabilityContext,
) -> ServiceResult<HashMap<String, Availability>> {
    validate_family_account_providers(Family::Zai, providers, ctx)
}
pub fn validate_bigmodel_account_provider_availability(
    providers: &[AvailabilityProvider],
    ctx: &AvailabilityContext,
) -> ServiceResult<HashMap<String, Availability>> {
    validate_family_account_providers(Family::BigModel, providers, ctx)
}

fn validate_family_account_providers(
    family: Family,
    providers: &[AvailabilityProvider],
    ctx: &AvailabilityContext,
) -> ServiceResult<HashMap<String, Availability>> {
    let find = |kind: PlanKind| {
        providers
            .iter()
            .find(|p| p.family == family && p.plan_kind == kind)
    };
    let (start, individual, team) = (
        find(PlanKind::StartPlan),
        find(PlanKind::IndividualCodingPlan),
        find(PlanKind::TeamCodingPlan),
    );
    let mut result = HashMap::new();
    for p in [start, individual, team].into_iter().flatten() {
        result.insert(p.provider_id.clone(), Availability::unavailable(UnavailableReason::NotConnected));
    }
    // Start Plan is an independent entitlement: query it even while the connection
    // is still individual/team, or a claimed/pending Start Plan reads as "not connected".
    if let Some(p) = start {
        result.insert(p.provider_id.clone(), validate_start_plan_availability(p, ctx)?);
    }
    if let Some(p) = individual {
        result.insert(p.provider_id.clone(), validate_coding_plan_provider_availability(p, ctx)?);
    }
    let selection_is_team = ctx
        .selections
        .and_then(|s| s.get(family.as_str()))
        .and_then(|s| s.get("kind"))
        .and_then(Value::as_str)
        == Some("team-coding-plan");
    if let Some(p) = team {
        let value = if selection_is_team {
            validate_selected_team_plan_availability(family, ctx)?
        } else {
            Availability::Unknown
        };
        result.insert(p.provider_id.clone(), value);
    }
    Ok(result)
}

fn validate_selected_team_plan_availability(
    family: Family,
    ctx: &AvailabilityContext,
) -> ServiceResult<Availability> {
    let Some(client) = ctx.api_client else { return Ok(Availability::Unknown) };
    let selection = ctx
        .selections
        .and_then(|s| s.get(family.as_str()))
        .filter(|s| s.get("kind").and_then(Value::as_str) == Some("team-coding-plan"));
    let Some(selection) = selection else { return Ok(Availability::Unknown) };
    let Some(project_id) = selection.get("projectId").and_then(Value::as_str) else {
        return Ok(Availability::Unknown);
    };
    let selected_org = selection.get("organizationId").and_then(Value::as_str);
    let token = load_trimmed(ctx.credentials, &format!("oauth:{}:access_token", family.oauth_provider_id()));
    if token.is_empty() {
        return Ok(Availability::unavailable(UnavailableReason::NotConnected));
    }
    let zcode_jwt = load_trimmed(ctx.credentials, ZCODE_JWT_TOKEN_KEY);
    // Old BigModel versions may have written the zcode JWT into the oauth access token;
    // Z.ai's business JWT is a legitimate Bearer token and skips this stale-token defense.
    if family == Family::BigModel && !zcode_jwt.is_empty() && token == zcode_jwt {
        return Ok(Availability::unavailable(UnavailableReason::NotConnected));
    }
    let host = if family == Family::Zai {
        build_runtime_zai_business_url(ctx.env, "").map_err(ServiceError::Invalid)?
    } else {
        resolve_bigmodel_api_origin(ctx.env).map_err(ServiceError::Invalid)?
    };
    let headers = if family == Family::Zai {
        create_zai_login_auth_headers(&token)
    } else {
        create_bigmodel_login_auth_headers(&token)
    };
    let payload = match read_api_json(client, &format!("{host}{CUSTOMER_INFO_PATH}"), "GET", headers, None, REQUEST_TIMEOUT_MS) {
        Ok(p) => p,
        Err(e) => return Ok(classify_availability_error(&e)),
    };
    if !is_successful_business_envelope(&payload) {
        return Ok(Availability::Unknown);
    }
    let Some(organizations) = payload
        .get("data")
        .and_then(|d| d.get("organizations"))
        .and_then(Value::as_array)
    else {
        return Ok(Availability::Unknown);
    };
    let Some((organization_id, project_id)) =
        resolve_team_project_context(organizations, selected_org, project_id)
    else {
        return Ok(Availability::unavailable(UnavailableReason::NotEntitled));
    };
    let authorization = if family == Family::Zai {
        format!("Bearer {token}")
    } else {
        token.clone()
    };
    match fetch_team_coding_plan_entitlement(
        client,
        &authorization,
        &host,
        &organization_id,
        &project_id,
        REQUEST_TIMEOUT_MS,
    ) {
        Ok(Entitlement::Unavailable { .. }) => {
            Ok(Availability::unavailable(UnavailableReason::NotEntitled))
        }
        Ok(Entitlement::Available { .. }) => Ok(Availability::Available { models: None }),
        Ok(Entitlement::Unknown) => Ok(Availability::Unknown),
        Err(e) => Ok(classify_availability_error(&e)),
    }
}

/// `resolveBigModelTeamProjectContext`: the selected Team identity must exist in
/// customerInfo as a projectType=2 project.
fn resolve_team_project_context(
    organizations: &[Value],
    selected_org: Option<&str>,
    selected_project: &str,
) -> Option<(String, String)> {
    for organization in organizations {
        let organization_id = organization
            .get("organizationId")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if let Some(sel) = selected_org {
            if organization_id != sel {
                continue;
            }
        }
        for project in organization
            .get("projects")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            let matches_id = project
                .get("projectId")
                .and_then(Value::as_str)
                .map(str::trim)
                == Some(selected_project);
            // TS: String(project.projectType ?? "").trim() === "2"
            let is_team = match project.get("projectType") {
                Some(Value::String(s)) => s.trim() == "2",
                Some(other) => other.to_string().trim() == "2",
                None => false,
            };
            if matches_id && is_team && !organization_id.is_empty() {
                return Some((organization_id.to_string(), selected_project.to_string()));
            }
        }
    }
    None
}

fn validate_subscription_list_availability(
    provider: &AvailabilityProvider,
    ctx: &AvailabilityContext,
    url: &str,
) -> Availability {
    // Account credentials are already three-part PATs; legacy manual-key normalization
    // would cut the signature at id.secret.
    let authorization = strip_bearer_prefix(provider.api_key.as_deref().unwrap_or(""));
    // A not-yet-ready request token only means entitlement is unknown; missing
    // credentials cannot prove "not subscribed".
    if authorization.is_empty() {
        return Availability::Unknown;
    }
    let client = ctx.api_client.expect("checked by caller");
    match fetch_personal_coding_plan_entitlement(client, &authorization, url, REQUEST_TIMEOUT_MS) {
        Ok(Entitlement::Unavailable { .. }) => {
            Availability::unavailable(UnavailableReason::NotEntitled)
        }
        Ok(Entitlement::Available { .. }) => Availability::Available { models: None },
        Ok(Entitlement::Unknown) => Availability::Unknown,
        Err(e) => classify_availability_error(&e),
    }
}

fn validate_start_plan_availability(
    provider: &AvailabilityProvider,
    ctx: &AvailabilityContext,
) -> ServiceResult<Availability> {
    let authorization = resolve_start_plan_authorization(provider, ctx);
    if authorization.is_empty() {
        return Ok(Availability::unavailable(UnavailableReason::NotAuthenticated));
    }
    let client = ctx.api_client.expect("checked by caller");
    // billing/current is deprecated; balance data.plans is the authoritative source, and
    // availability requests balance only once per window to avoid duplicate cold-start calls.
    let payload = match ctx.balance_cache {
        Some(cache) => cache.fetch(client, ctx.env, &authorization, false),
        None => {
            let url = build_zai_start_plan_balance_url(ctx.env).map_err(ServiceError::Invalid)?;
            request_balance_envelope(client, &url, &authorization)
        }
    };
    match payload {
        Ok(p) => Ok(resolve_start_plan_balance_availability(&p)),
        Err(e) => Ok(classify_availability_error(&e)),
    }
}

fn resolve_start_plan_authorization(
    provider: &AvailabilityProvider,
    ctx: &AvailabilityContext,
) -> String {
    if provider.family == Family::BigModel {
        let jwt = resolve_bigmodel_start_plan_zcode_jwt(
            ctx.credentials,
            provider.api_key.as_deref(),
            false,
        );
        return if jwt.is_empty() { String::new() } else { format!("Bearer {jwt}") };
    }
    let credential_jwt = load_trimmed(ctx.credentials, ZCODE_JWT_TOKEN_KEY);
    let provider_jwt = strip_bearer_prefix(provider.api_key.as_deref().unwrap_or(""));
    let chosen = if !credential_jwt.is_empty() { credential_jwt } else { provider_jwt };
    if chosen.is_empty() {
        String::new()
    } else {
        format!("Bearer {chosen}")
    }
}

fn resolve_start_plan_balance_availability(payload: &Value) -> Availability {
    if !is_successful_business_envelope(payload) {
        return Availability::unavailable(UnavailableReason::AuthFailed);
    }
    if !has_active_start_plan(payload) {
        return Availability::unavailable(UnavailableReason::NotEntitled);
    }
    let models = resolve_zai_start_plan_balance_model_ids(payload);
    let server_time = payload.get("data").and_then(|d| d.get("server_time")).and_then(Value::as_f64);
    let now_seconds = match server_time {
        Some(t) if t.is_finite() && t >= 0.0 => t,
        _ => now_seconds(),
    };
    let effective_times: Vec<Option<f64>> = payload
        .get("data")
        .and_then(|d| d.get("plans"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter(|plan| {
            plan.get("status")
                .and_then(Value::as_str)
                .map(|s| s.to_lowercase() == "active")
                .unwrap_or(false)
        })
        .flat_map(|plan| {
            let entitlements = plan.get("entitlements").and_then(Value::as_array);
            match entitlements {
                Some(list) if !list.is_empty() => list
                    .iter()
                    .map(|e| e.get("effective_at").cloned().unwrap_or(Value::Null))
                    .collect::<Vec<Value>>(),
                _ => vec![plan.get("starts_at").cloned().unwrap_or(Value::Null)],
            }
        })
        .filter(|v| !(v.is_null() || v.as_str() == Some("")))
        .map(|v| js_number(&v))
        .collect::<Vec<Option<f64>>>();
    // Only mark pending when every entitlement is clearly in the future; missing times
    // never fabricate a date, and the balance whitelist still decides the models.
    // TS keeps NaN in effectiveTimes and `.every` fails on it; a NaN entry vetoes pending.
    if models.is_empty()
        && !effective_times.is_empty()
        && effective_times
            .iter()
            .all(|v| matches!(v, Some(x) if x.is_finite() && *x > now_seconds))
    {
        let min = effective_times
            .iter()
            .filter_map(|v| *v)
            .fold(f64::INFINITY, f64::min);
        return Availability::Pending { effective_at: min, models: vec![] };
    }
    if !models.is_empty() {
        Availability::Available { models: Some(models) }
    } else {
        Availability::Available { models: None }
    }
}

/// `hasActiveStartPlan`: billing/balance really returns `plan_id=zcode-v3-start-plan` /
/// `name=ZCode V3 Start Plan`; matching only `name === "start plan"` would misreport an
/// activated Start Plan as coding_plan_not_entitled.
pub fn has_active_start_plan(payload: &Value) -> bool {
    payload
        .get("data")
        .and_then(|d| d.get("plans"))
        .and_then(Value::as_array)
        .map(|plans| {
            plans.iter().any(|plan| {
                let status = plan
                    .get("status")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_lowercase())
                    .unwrap_or_default();
                let plan_id = plan
                    .get("plan_id")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_lowercase())
                    .unwrap_or_default();
                let name = plan
                    .get("name")
                    .and_then(Value::as_str)
                    .map(|s| s.trim().to_lowercase())
                    .unwrap_or_default();
                let identity_matches = if plan_id.is_empty() && name.is_empty() {
                    true
                } else {
                    is_zai_start_plan_identity(&plan_id) || is_zai_start_plan_identity(&name)
                };
                status == "active" && identity_matches
            })
        })
        .unwrap_or(false)
}

fn is_zai_start_plan_identity(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    value.contains("start-plan") || value.contains("start plan")
}

// ---------- createCodingPlanFamilyAvailabilityResolver ----------

/// `createCodingPlanFamilyAvailabilityResolver`: wires the stable plan queries into the
/// Family Availability port the connection resolver consumes.
pub struct CodingPlanFamilyAvailabilityResolver<'a> {
    pub api_client: &'a dyn HttpClient,
    pub credentials: Option<&'a dyn CredentialLoader>,
    pub env: &'a HashMap<String, String>,
    pub balance_cache: Option<&'a StartPlanBalanceCache>,
}
impl CodingPlanFamilyAvailabilityResolver<'_> {
    pub fn resolve(
        &self,
        family: &Family,
        providers: &[AvailabilityProvider],
        selections: &Value,
    ) -> ServiceResult<HashMap<String, Availability>> {
        let ctx = AvailabilityContext {
            api_client: Some(self.api_client),
            credentials: self.credentials,
            selections: Some(selections),
            env: self.env,
            balance_cache: self.balance_cache,
        };
        match family {
            Family::Zai => validate_zai_account_provider_availability(providers, &ctx),
            Family::BigModel => validate_bigmodel_account_provider_availability(providers, &ctx),
        }
    }
}
