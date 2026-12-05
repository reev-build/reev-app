//! coding-plan-subscription service (port of coding-plan-subscription/*.ts and bigmodel/teamPlanApiKey.ts):
//! BigModel (Alipay) and Z.ai (Stripe/PayPal) billing proxy, enterprise (team) orders, the 1h client-config
//! snapshot (static products, discount, start-plan preview, force update, off-peak and dynamic-workflow gray
//! config) and manual plan claim. Credentials come from the credential store, transport from `HttpClient`.
//! Remote failures use the original message as the error code (`bigmodel_oauth_required`, ...).
use crate::credential::CredentialService;
use crate::oauth_providers::{http_json, query, zcode_origin, HttpClient, HttpRequest, ZCODE_VERSION};
use crate::project_token::{bigmodel_api_origin, encode_uri_component, zai_business_origin};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const COMMANDS: &[&str] = &[
    "batchPreview", "getStaticProducts", "getStaticTeamProducts", "getStartPlanPreview", "getManualClaimPlanPreviews",
    "claimManualPlan", "getOffPeakClientConfig", "getDynamicWorkflowClientConfig", "getModelContextBudgetStrategy",
    "getBillingDiscount", "getRequestVerificationConfig", "getForceUpdateConfig", "productInfo", "preview", "createSign",
    "updateSign", "checkPayment", "checkPendingOrders", "queryStripeCards", "bindStripeCard", "unbindStripeCard", "payStripe",
    "checkPaypalSupport", "createPaypalSetupToken", "subscribePaypal", "getEnterprisePricing", "getEnterpriseBalance",
    "calculateEnterpriseOrder", "createEnterpriseOrder", "getEnterprisePendingOrders", "cancelEnterpriseOrder",
    "continueEnterpriseOrderPayment", "checkEnterpriseOrderStatus",
];

const BIZ: &str = "/api/biz";
const ZAI_PAY: &str = "/api/pay";
const TIMEOUT_MS: u64 = 15_000;
const CONFIG_TTL: Duration = Duration::from_secs(3600);
const JWT_KEY: &str = "zcodejwttoken";
const BIGMODEL_PLAN: &str = "account:bigmodel-individual-coding-plan";
pub const SYSTEM_BUSY: &str = "coding_plan_system_busy";
const ZAI_OVERSEAS: &str = "coding_plan_zai_overseas_payment_required";
const MODES: [&str; 3] = ["disabled", "onDemand", "alwaysOn"];

fn js_trim(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}').to_string()
}
fn err<T>(m: &str) -> ServiceResult<T> {
    Err(ServiceError::Project(m.to_string()))
}
fn is_zai_id(id: &str) -> bool {
    matches!(id, "account:zai-individual-coding-plan" | "account:zai-team-coding-plan" | "account:zai-start-plan")
}
fn tstr(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).map(js_trim).unwrap_or_default()
}
fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|f| f.is_finite())
}
fn num(v: Option<&Value>) -> Value {
    finite(v).map(|f| json!(f)).unwrap_or(json!(0))
}
fn unrenderable(m: &str) -> bool {
    let n = m.trim().to_lowercase();
    if n.is_empty() {
        return false;
    }
    let tag = ["html", "head", "body", "script", "style", "title", "meta"].iter().any(|t| {
        n.match_indices('<').any(|(i, _)| {
            let rest = n[i + 1..].trim_start();
            rest.starts_with(t) && !rest[t.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
        })
    });
    n.starts_with("<!doctype") || tag || n.contains("errors.aliyun.com") || n.contains("request has been blocked")
        || n.contains("unexpected token '<'") || n.contains("unexpected end of json input") || n.contains("invalid json response")
}
fn provider_name(id: &str) -> &'static str {
    if is_zai_id(id) { "Z.ai" } else { "BigModel" }
}
fn remote_msg(msg: Option<&str>, id: &str, code: Option<i64>) -> String {
    let m = msg.map(str::trim).filter(|s| !s.is_empty());
    if m.is_some_and(unrenderable) {
        return SYSTEM_BUSY.into();
    }
    match m {
        Some(m) => m.to_string(),
        None => format!("{} request failed{}", provider_name(id), code.filter(|c| *c != 0).map(|c| format!(": {c}")).unwrap_or_default()),
    }
}
fn unwrap_envelope(p: &Value, id: &str) -> ServiceResult<Value> {
    let code = p.get("code").and_then(Value::as_i64);
    if p.get("code").is_some_and(|c| !c.is_null()) && code != Some(200) {
        return err(&remote_msg(p.get("msg").and_then(Value::as_str), id, code));
    }
    if p.get("success") == Some(&Value::Bool(false)) {
        return err(&remote_msg(p.get("msg").and_then(Value::as_str), id, None));
    }
    match p.get("data") {
        None | Some(Value::Null) => {
            let m = tstr(p.get("msg"));
            err(&if m.is_empty() { format!("{} response missing data", provider_name(id)) } else { m })
        }
        Some(d) => Ok(d.clone()),
    }
}
fn drop_null_undefined(m: Map<String, Value>) -> Value {
    Value::Object(m)
}
fn req_obj(a: &[Value]) -> ServiceResult<&Map<String, Value>> {
    a.first().and_then(Value::as_object).ok_or_else(|| ServiceError::Invalid("request must be an object".into()))
}
fn opt_obj(a: &[Value]) -> Map<String, Value> {
    a.first().and_then(Value::as_object).cloned().unwrap_or_default()
}
fn req_str(r: &Map<String, Value>, k: &str) -> ServiceResult<String> {
    match r.get(k).and_then(Value::as_str) {
        Some(s) => Ok(s.to_string()),
        None => Err(ServiceError::Invalid(format!("{k} must be a string"))),
    }
}
fn present(r: &Map<String, Value>, m: &mut Map<String, Value>, k: &str) {
    if let Some(v) = r.get(k) {
        m.insert(k.into(), v.clone());
    }
}
fn or_null(r: &Map<String, Value>, k: &str) -> Value {
    r.get(k).cloned().unwrap_or(Value::Null)
}
fn or_default(r: &Map<String, Value>, k: &str, d: Value) -> Value {
    match r.get(k) { None | Some(Value::Null) => d, Some(v) => v.clone() }
}
fn provider_of(r: &Map<String, Value>) -> Option<String> {
    r.get("providerId").and_then(Value::as_str).map(String::from)
}

struct Endpoint { provider_id: String, host: String, headers: Vec<(String, String)> }

#[derive(Clone, Copy, PartialEq)]
enum Family { BigModel, Zai }

pub struct CodingPlanSubscriptionService {
    http: Arc<dyn HttpClient>,
    creds: Arc<CredentialService>,
    env: HashMap<String, String>,
    snapshot: Mutex<Option<(Value, Instant)>>,
    off_peak_view: Option<Box<dyn Fn() -> Value + Send + Sync>>,
    workflow_user_mode: Option<Box<dyn Fn() -> Value + Send + Sync>>,
}

impl CodingPlanSubscriptionService {
    pub fn new(http: Arc<dyn HttpClient>, creds: Arc<CredentialService>, env: HashMap<String, String>) -> Self {
        Self { http, creds, env, snapshot: Mutex::new(None), off_peak_view: None, workflow_user_mode: None }
    }
    pub fn with_off_peak_model_view(mut self, f: Box<dyn Fn() -> Value + Send + Sync>) -> Self { self.off_peak_view = Some(f); self }
    pub fn with_workflow_user_mode(mut self, f: Box<dyn Fn() -> Value + Send + Sync>) -> Self { self.workflow_user_mode = Some(f); self }

    // ---- transport ----
    fn send(&self, method: &'static str, url: String, headers: Vec<(String, String)>, body: Option<String>) -> ServiceResult<Value> {
        match http_json(self.http.as_ref(), HttpRequest { method, url, headers, body, timeout_ms: TIMEOUT_MS }) {
            Err(ServiceError::Network(m)) if unrenderable(&m) => err(SYSTEM_BUSY),
            o => o,
        }
    }
    fn load(&self, key: &str) -> ServiceResult<Option<String>> {
        Ok(self.creds.load(key)?.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
    }
    fn bigmodel_token(&self) -> ServiceResult<String> {
        let Some(t) = self.load("oauth:bigmodel:access_token")? else { return err("bigmodel_oauth_required") };
        if self.load(JWT_KEY)?.as_deref() == Some(t.as_str()) {
            return err("bigmodel_oauth_required");
        }
        Ok(t)
    }
    fn zai_token(&self) -> ServiceResult<String> {
        match self.load("oauth:zai:access_token")? { Some(t) => Ok(t), None => err("zai_oauth_required") }
    }
    fn auth_headers(token: &str) -> Vec<(String, String)> {
        vec![("Authorization".into(), token.into()), ("Content-Type".into(), "application/json".into())]
    }
    fn endpoint(&self, provider: Option<&str>) -> ServiceResult<Endpoint> {
        let id = provider.unwrap_or(BIGMODEL_PLAN).to_string();
        if is_zai_id(&id) {
            return Ok(Endpoint { host: zai_business_origin(&self.env), headers: Self::auth_headers(&self.zai_token()?), provider_id: id });
        }
        Ok(Endpoint { host: bigmodel_api_origin(&self.env), headers: Self::auth_headers(&self.bigmodel_token()?), provider_id: id })
    }
    fn family_host(&self, f: Family) -> String { if f == Family::Zai { zai_business_origin(&self.env) } else { bigmodel_api_origin(&self.env) } }
    fn family_token(&self, f: Family) -> ServiceResult<String> { if f == Family::Zai { self.zai_token() } else { self.bigmodel_token() } }
    fn family_id(f: Family) -> &'static str { if f == Family::Zai { "account:zai-individual-coding-plan" } else { BIGMODEL_PLAN } }

    fn post(&self, provider: Option<&str>, path: &str, body: Map<String, Value>) -> ServiceResult<Value> {
        let e = self.endpoint(provider)?;
        let p = self.send("POST", format!("{}{BIZ}{path}", e.host), e.headers, Some(drop_null_undefined(body).to_string()))?;
        unwrap_envelope(&p, &e.provider_id)
    }
    fn get(&self, provider: Option<&str>, path_and_query: &str) -> ServiceResult<Value> {
        let e = self.endpoint(provider)?;
        let p = self.send("GET", format!("{}{path_and_query}", e.host), e.headers, None)?;
        unwrap_envelope(&p, &e.provider_id)
    }
    fn zai_pay(&self, provider: Option<&str>, method: &'static str, path: &str, body: Option<Map<String, Value>>) -> ServiceResult<Value> {
        let e = self.endpoint(provider)?;
        if !is_zai_id(&e.provider_id) {
            return err(ZAI_OVERSEAS);
        }
        let p = self.send(method, format!("{}{ZAI_PAY}{path}", e.host), e.headers, body.map(|b| Value::Object(b).to_string()))?;
        unwrap_envelope(&p, &e.provider_id)
    }

    // ---- client config snapshot ----
    fn client_configs(&self, force: bool) -> ServiceResult<Value> {
        let mut g = self.snapshot.lock().unwrap_or_else(|e| e.into_inner());
        if force {
            *g = None;
        }
        if let Some((v, at)) = g.as_ref() {
            if at.elapsed() < CONFIG_TTL {
                return Ok(v.clone());
            }
        }
        let origin = zcode_origin(&self.env).map_err(ServiceError::Invalid)?;
        let url = format!("{origin}/api/v1/client/configs?{}", query(&[("app_version", ZCODE_VERSION), ("platform", &platform_key())]));
        let v = self.send("GET", url, vec![], None)?;
        *g = Some((v.clone(), Instant::now()));
        Ok(v)
    }
    fn check_config(p: &Value) -> ServiceResult<()> {
        if p.get("code").is_some_and(|c| !c.is_null() && c.as_i64() != Some(0)) {
            let m = tstr(p.get("msg"));
            return err(&if m.is_empty() { "ZCode client config request failed".into() } else { m });
        }
        Ok(())
    }
    fn configs(p: &Value) -> Option<&Value> {
        p.get("data").and_then(|d| d.get("configs")).filter(|c| !c.is_null())
    }
    fn static_products(p: &Value, key: &str, team: bool) -> ServiceResult<Value> {
        Self::check_config(p)?;
        let missing = if team { "ZCode client config missing Coding Plan team products" } else { "ZCode client config missing Coding Plan products" };
        let Some(prod) = Self::configs(p).and_then(|c| c.get(key)).and_then(Value::as_object) else { return err(missing) };
        if team {
            for v in prod.values() {
                if !v.as_array().is_some_and(|a| a.iter().all(is_team_product)) {
                    return err("ZCode client config has invalid Coding Plan team products");
                }
            }
        }
        let mut out = prod.clone();
        for (legacy, current) in [("builtin:bigmodel-coding-plan", BIGMODEL_PLAN), ("builtin:zai-coding-plan", "account:zai-individual-coding-plan")] {
            if let Some(v) = prod.get(legacy) {
                out.insert(current.into(), v.clone());
            }
            out.remove(legacy);
        }
        Ok(Value::Object(out))
    }

    // ---- enterprise team projects ----
    fn ensure_team_key(&self, auth: &str, host: &str, org: &str, project: &str) -> ServiceResult<(bool, Option<String>, Option<String>)> {
        // (has usable api key, list msg, create msg)
        let url = format!("{host}/api/biz/v1/organization/{}/projects/{}/api_keys", encode_uri_component(org), encode_uri_component(project));
        let headers = || {
            let mut h = Self::auth_headers(auth);
            h.push(("bigmodel-organization".into(), org.into()));
            h.push(("bigmodel-project".into(), project.into()));
            h
        };
        let ok_env = |p: &Value| {
            if p.get("success") == Some(&Value::Bool(false)) { return false; }
            match p.get("code").and_then(Value::as_i64) {
                Some(c) => c == 0 || c == 200,
                None => p.get("success") == Some(&Value::Bool(true)) || p.get("data").is_some(),
            }
        };
        let usable = |k: &Value| k.get("name").and_then(Value::as_str) == Some("zcode-team-api-key") && k.get("keyType").and_then(Value::as_i64) == Some(2) && !tstr(k.get("apiKey")).is_empty();
        let list = http_json(self.http.as_ref(), HttpRequest { method: "GET", url: url.clone(), headers: headers(), body: None, timeout_ms: TIMEOUT_MS })?;
        let keys: Vec<Value> = if ok_env(&list) { list.get("data").and_then(Value::as_array).cloned().unwrap_or_default() } else { vec![] };
        let list_msg = Some(tstr(list.get("msg"))).filter(|s| !s.is_empty());
        if keys.iter().any(usable) {
            return Ok((true, list_msg, None));
        }
        let body = json!({"name": "zcode-team-api-key", "keyType": 2, "usageScene": 1}).to_string();
        let create = http_json(self.http.as_ref(), HttpRequest { method: "POST", url, headers: headers(), body: Some(body), timeout_ms: TIMEOUT_MS })?;
        let data = if ok_env(&create) { create.get("data").cloned().filter(|d| !d.is_null()) } else { None };
        let created = data.as_ref().is_some_and(usable);
        Ok((created, list_msg, Some(tstr(create.get("msg"))).filter(|s| !s.is_empty())))
    }

    fn prewarm(&self, f: Family, resp: &Value, token: &str) -> HashMap<String, Value> {
        let host = self.family_host(f);
        let mut contexts: Vec<(String, String)> = vec![];
        for p in resp.get("productList").and_then(Value::as_array).into_iter().flatten() {
            if p.get("subscribed") != Some(&Value::Bool(true)) { continue; }
            let tp = p.get("teamProjects").and_then(Value::as_array).filter(|a| !a.is_empty());
            let list: Vec<(String, String)> = match tp {
                Some(a) => a.iter().map(|x| (tstr(x.get("organizationId")), tstr(x.get("projectId")))).collect(),
                None => vec![(tstr(p.get("organizationId")), tstr(p.get("projectId")))],
            };
            for (o, pr) in list {
                if !o.is_empty() && !pr.is_empty() && !contexts.contains(&(o.clone(), pr.clone())) { contexts.push((o, pr)); }
            }
        }
        let mut out = HashMap::new();
        for (o, p) in contexts {
            let status = match self.ensure_team_key(token, &host, &o, &p) {
                Ok((true, _, _)) => json!({"status": "available"}),
                Ok((false, list_msg, create_msg)) => json!({
                    "status": "unavailable",
                    "reason": if create_msg.as_deref().is_some_and(|m| m.contains("暂无有效的团队套餐授权记录")) { "no_valid_team_plan_authorization" } else { "request_failed" },
                    "message": create_msg.or(list_msg),
                }),
                Err(e) => json!({"status": "unavailable", "reason": "request_failed", "message": e.to_string()}),
            };
            out.insert(format!("{o}:{p}"), status);
        }
        out
    }
    fn status_fields(s: &Value) -> Map<String, Value> {
        let un = s.get("status").and_then(Value::as_str) == Some("unavailable");
        let mut m = Map::new();
        m.insert("apiKeyStatus".into(), s["status"].clone());
        m.insert("apiKeyUnavailableReason".into(), if un { s.get("reason").cloned().unwrap_or(Value::Null) } else { Value::Null });
        m.insert("apiKeyUnavailableMessage".into(), if un { s.get("message").cloned().unwrap_or(Value::Null) } else { Value::Null });
        m
    }
    fn apply_statuses(resp: &Value, st: &HashMap<String, Value>) -> Value {
        if st.is_empty() { return resp.clone(); }
        let lookup = |o: &str, p: &str| -> Option<&Value> {
            let (o, p) = (js_trim(o), js_trim(p));
            if o.is_empty() || p.is_empty() { None } else { st.get(&format!("{o}:{p}")) }
        };
        let mut out = resp.clone();
        let products: Vec<Value> = resp.get("productList").and_then(Value::as_array).into_iter().flatten().map(|p| {
            let mut m = p.as_object().cloned().unwrap_or_default();
            if let Some(tp) = p.get("teamProjects").and_then(Value::as_array) {
                let v: Vec<Value> = tp.iter().map(|x| {
                    let mut xm = x.as_object().cloned().unwrap_or_default();
                    if let Some(s) = lookup(&tstr(x.get("organizationId")), &tstr(x.get("projectId"))) { xm.extend(Self::status_fields(s)); }
                    Value::Object(xm)
                }).collect();
                m.insert("teamProjects".into(), Value::Array(v));
            }
            if let Some(s) = lookup(&tstr(p.get("organizationId")), &tstr(p.get("projectId"))) { m.extend(Self::status_fields(s)); }
            Value::Object(m)
        }).collect();
        out["productList"] = Value::Array(products);
        out
    }
    fn enrich_pricing(&self, f: Family, resp: Value) -> ServiceResult<Value> {
        let products = resp.get("productList").and_then(Value::as_array).cloned().unwrap_or_default();
        if products.is_empty() { return Ok(resp); }
        let subscribed = |p: &Value| p.get("subscribed") == Some(&Value::Bool(true));
        let has_sub = products.iter().any(subscribed);
        let missing_ctx = products.iter().any(|p| subscribed(p) && (tstr(p.get("projectId")).is_empty() || tstr(p.get("organizationId")).is_empty()));
        if has_sub && !missing_ctx {
            let st = self.prewarm(f, &resp, &self.family_token(f)?);
            return Ok(Self::apply_statuses(&resp, &st));
        }
        let token = self.family_token(f)?;
        let host = self.family_host(f);
        let info = self.send("GET", format!("{host}{BIZ}/customer/getCustomerInfo"), Self::auth_headers(&token), None)?;
        let mut team: Vec<Value> = vec![];
        for o in info.get("data").and_then(|d| d.get("organizations")).and_then(Value::as_array).into_iter().flatten() {
            let oid = tstr(o.get("organizationId"));
            if oid.is_empty() { continue; }
            for p in o.get("projects").and_then(Value::as_array).into_iter().flatten() {
                let pid = tstr(p.get("projectId"));
                let ty = match p.get("projectType") { Some(Value::String(s)) => s.trim().to_string(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
                if pid.is_empty() || ty != "2" { continue; }
                team.push(json!({"organizationId": oid, "organizationName": o.get("organizationName").cloned().unwrap_or(Value::Null), "projectId": pid, "projectName": p.get("projectName").cloned().unwrap_or(Value::Null)}));
            }
        }
        if team.is_empty() { return Ok(resp); }
        let fallback = if has_sub { None } else {
            let score = |p: &Value| -> i32 {
                (if p.get("tier").and_then(Value::as_str) == Some("PRO") { 100 } else { 0 })
                    + (if p.get("subscribeMode").and_then(Value::as_str) == Some("ONE_TIME") { 20 } else { 0 })
                    + (if p.get("subscribePeriod").and_then(Value::as_str) == Some("MONTHLY") { 10 } else { 0 })
            };
            let mut best: Option<(&Value, i32)> = None;
            for p in &products { let s = score(p); if best.is_none_or(|(_, b)| s > b) { best = Some((p, s)); } }
            best.and_then(|(p, _)| p.get("productId").cloned())
        };
        let enriched: Vec<Value> = products.iter().map(|p| {
            let take = subscribed(p) || fallback.as_ref().is_some_and(|f| p.get("productId") == Some(f));
            if !take { return p.clone(); }
            let (oid, pid) = (tstr(p.get("organizationId")), tstr(p.get("projectId")));
            let matched: Vec<Value> = team.iter().filter(|t| (oid.is_empty() || tstr(t.get("organizationId")) == oid) && (pid.is_empty() || tstr(t.get("projectId")) == pid)).cloned().collect();
            if matched.is_empty() { return p.clone(); }
            let mut m = p.as_object().cloned().unwrap_or_default();
            for k in ["organizationId", "organizationName", "projectId", "projectName"] {
                if let Some(v) = matched[0].get(k).filter(|v| !v.is_null()) { m.insert(k.into(), v.clone()); }
            }
            m.insert("teamProjects".into(), Value::Array(matched));
            m.insert("subscribed".into(), Value::Bool(true));
            Value::Object(m)
        }).collect();
        let mut out = resp.clone();
        out["productList"] = Value::Array(enriched);
        let st = self.prewarm(f, &out, &token);
        Ok(Self::apply_statuses(&out, &st))
    }

    // ---- manual claim ----
    fn manual_preview(&self) -> ServiceResult<Value> {
        let token = self.load(JWT_KEY)?;
        let origin = zcode_origin(&self.env).map_err(ServiceError::Invalid)?;
        let url = format!("{origin}/api/v1/zcode-plan/billing/preview?{}", query(&[("app_version", ZCODE_VERSION), ("platform", &platform_key())]));
        let h = token.map(|t| vec![("Authorization".to_string(), format!("Bearer {t}"))]).unwrap_or_default();
        let p = self.send("GET", url, h, None)?;
        if p.get("code").is_some_and(|c| !c.is_null() && c.as_i64() != Some(0)) {
            let m = tstr(p.get("msg"));
            return err(&if m.is_empty() { "manual_claim_preview_failed".into() } else { m });
        }
        let Some(data) = p.get("data").filter(|d| !d.is_null()) else {
            let m = tstr(p.get("msg"));
            return err(&if m.is_empty() { "manual_claim_preview_missing_data".into() } else { m });
        };
        let plans: Vec<Value> = data.get("plans").and_then(Value::as_array).into_iter().flatten().filter_map(|pl| {
            let id = tstr(pl.get("plan_id"));
            if id.is_empty() { return None; }
            let ents: Vec<Value> = pl.get("entitlements").and_then(Value::as_array).into_iter().flatten().filter_map(|e| {
                let eid = tstr(e.get("entitlement_id"));
                if eid.is_empty() { return None; }
                let mut m = Map::new();
                m.insert("entitlementId".into(), json!(eid));
                m.insert("showName".into(), json!(tstr(e.get("show_name"))));
                m.insert("meter".into(), json!(tstr(e.get("meter"))));
                m.insert("unitType".into(), json!(tstr(e.get("unit_type"))));
                m.insert("capabilities".into(), e.get("capabilities").filter(|c| !c.is_null()).cloned().unwrap_or(json!([])));
                m.insert("grantUnits".into(), num(e.get("grant_units")));
                m.insert("period".into(), json!(tstr(e.get("period"))));
                m.insert("priority".into(), num(e.get("priority")));
                if let Some(f) = finite(e.get("effective_at")) { m.insert("effectiveAt".into(), json!(f)); }
                Some(Value::Object(m))
            }).collect();
            let name = tstr(pl.get("name"));
            Some(json!({"planId": id, "name": if name.is_empty() { id.clone() } else { name }, "description": tstr(pl.get("description")), "priority": num(pl.get("priority")), "entitlements": ents}))
        }).collect();
        let mut out = json!({"plans": plans});
        if let Some(t) = finite(data.get("server_time")).filter(|t| *t >= 0.0) { out["serverTime"] = json!(t * 1000.0); }
        Ok(out)
    }
    fn claim_manual(&self, r: &Map<String, Value>) -> ServiceResult<Value> {
        let plan_id = req_str(r, "planId")?;
        let Some(token) = self.load(JWT_KEY)? else { return Ok(json!({"success": false, "code": 401, "message": ""})) };
        let origin = zcode_origin(&self.env).map_err(ServiceError::Invalid)?;
        let headers = vec![
            ("Authorization".to_string(), format!("Bearer {token}")),
            ("Content-Type".into(), "application/json".into()),
            ("X-ZCode-App-Version".into(), ZCODE_VERSION.into()),
            ("X-Platform".into(), platform_key()),
        ];
        let p = self.send("POST", format!("{origin}/api/v1/zcode-plan/billing/claim"), headers, Some(json!({"plan_id": plan_id}).to_string()))?;
        let code: i64 = match p.get("code") {
            Some(Value::Number(n)) => n.as_i64().unwrap_or(-1),
            Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s.parse().unwrap_or(-1),
            _ => -1,
        };
        let data = p.get("data").filter(|d| !d.is_null());
        let server_time = finite(data.and_then(|d| d.get("server_time"))).filter(|t| *t >= 0.0).map(|t| t * 1000.0);
        let plan = data.and_then(|d| d.get("plan")).filter(|d| !d.is_null());
        let (Some(plan), true) = (plan, code == 0) else {
            let mut o = json!({"success": false, "code": code, "message": data.and_then(|d| d.get("message")).and_then(Value::as_str).unwrap_or("")});
            if let Some(t) = server_time { o["serverTime"] = json!(t); }
            if let Some(e) = finite(plan.and_then(|p| p.get("ends_at"))) { o["failureEndsAt"] = json!(e); }
            return Ok(o);
        };
        let ents: Vec<Value> = plan.get("entitlements").and_then(Value::as_array).into_iter().flatten().filter_map(|e| {
            let eid = tstr(e.get("entitlement_id"));
            if eid.is_empty() { return None; }
            let mut m = json!({"entitlementId": eid, "showName": tstr(e.get("show_name"))});
            if let Some(f) = finite(e.get("effective_at")) { m["effectiveAt"] = json!(f); }
            Some(m)
        }).collect();
        let pid = tstr(plan.get("plan_id"));
        let mut pl = json!({"userPlanId": tstr(plan.get("user_plan_id")), "planId": if pid.is_empty() { plan_id } else { pid }, "status": tstr(plan.get("status")), "entitlements": ents});
        if let Some(f) = finite(plan.get("starts_at")) { pl["startsAt"] = json!(f); }
        if let Some(f) = finite(plan.get("ends_at")) { pl["endsAt"] = json!(f); }
        let mut o = json!({"success": true, "code": code, "message": tstr(p.get("msg")), "plan": pl});
        if let Some(t) = server_time { o["serverTime"] = json!(t); }
        Ok(o)
    }

    // ---- dispatch ----
    pub fn call(&self, cmd: &str, a: &[Value]) -> ServiceResult<Value> {
        let force = || opt_obj(a).get("forceRefresh") == Some(&Value::Bool(true));
        match cmd {
            "batchPreview" => {
                let r = opt_obj(a);
                let mut b = Map::new();
                present(&r, &mut b, "invitationCode");
                self.post(provider_of(&r).as_deref(), "/pay/batch-preview", b)
            }
            "getStaticProducts" => Self::static_products(&self.client_configs(false)?, "codingPlanStaticProducts", false),
            "getStaticTeamProducts" => Self::static_products(&self.client_configs(false)?, "codingPlanStaticTeamProducts", true),
            "getStartPlanPreview" => {
                let p = self.client_configs(false)?;
                Self::check_config(&p)?;
                let Some(pv) = Self::configs(&p).and_then(|c| c.get("startPlanPreview")).filter(|v| !v.is_null() && v.as_bool() != Some(false)) else { return Ok(Value::Null) };
                let (Some(id), Some(name), Some(ents)) = (pv.get("planId").and_then(Value::as_str), pv.get("name").and_then(Value::as_str), pv.get("entitlements").and_then(Value::as_array)) else { return err("ZCode client config invalid Start Plan preview") };
                let ok = |e: &Value| e.get("grantUnits").is_some_and(Value::is_number) && ["meter", "period", "showName", "unitType"].iter().all(|k| e.get(*k).is_some_and(Value::is_string));
                Ok(json!({"planId": id, "name": name, "entitlements": ents.iter().filter(|e| ok(e)).collect::<Vec<_>>()}))
            }
            "getManualClaimPlanPreviews" => self.manual_preview(),
            "claimManualPlan" => self.claim_manual(req_obj(a)?),
            "getOffPeakClientConfig" => {
                let p = self.client_configs(force())?;
                let view = self.off_peak_view.as_ref().map(|f| f()).unwrap_or_else(|| json!({"revision": 0, "providers": []}));
                let has_models = view.get("providers").and_then(Value::as_array).is_some_and(|ps| ps.iter().any(|p| p.get("models").and_then(Value::as_array).is_some_and(|m| !m.is_empty())));
                if self.env.get("ZCODE_OFFPEAK_MOCK").map(String::as_str) == Some("1") {
                    return Ok(json!({"enabled": has_models, "modelSelectionView": view, "codingPlanActive": self.env.get("ZCODE_OFFPEAK_MOCK_NO_PLAN").map(String::as_str) != Some("1")}));
                }
                let on = Self::configs(&p).and_then(|c| c.get("offPeak")).and_then(|o| o.get("enable_offpeak_task")) == Some(&Value::Bool(true));
                Ok(json!({"enabled": on && has_models, "modelSelectionView": view}))
            }
            "getDynamicWorkflowClientConfig" => {
                let env_mode = self.env.get("ZCODE_DYNAMIC_WORKFLOW_MODE").map(|s| s.trim().to_string()).filter(|s| MODES.contains(&s.as_str()));
                let offer = if let Some(m) = env_mode {
                    offer_cfg(&m, "override")
                } else {
                    match self.client_configs(force()) {
                        Ok(p) => match Self::configs(&p).and_then(|c| c.get("dynamicWorkflow")).and_then(|d| d.get("mode")).and_then(Value::as_str).map(str::trim).filter(|m| MODES.contains(m)) {
                            Some(m) => offer_cfg(m, "remote"),
                            None => offer_cfg("disabled", "default"),
                        },
                        Err(_) => offer_cfg("disabled", "default"),
                    }
                };
                Ok(match &self.workflow_user_mode { Some(f) => apply_user_mode(&offer, &f()), None => offer })
            }
            "getModelContextBudgetStrategy" => Ok(json!("preflight-v1")),
            "getBillingDiscount" => {
                let p = self.client_configs(false)?;
                Self::check_config(&p)?;
                Ok(Self::configs(&p).and_then(|c| c.get("codingPlanBillingDiscount")).cloned().unwrap_or(Value::Null))
            }
            "getRequestVerificationConfig" => { self.client_configs(false)?; Ok(Value::Null) }
            "getForceUpdateConfig" => {
                let p = self.client_configs(false)?;
                Self::check_config(&p)?;
                let v = tstr(Self::configs(&p).and_then(|c| c.get("forceUpdate")).and_then(|f| f.get("minimalVersion")));
                Ok(if v.is_empty() { Value::Null } else { json!({"minimalVersion": v}) })
            }
            "preview" => {
                let r = req_obj(a)?;
                let pid = provider_of(r);
                let path = if pid.as_deref().is_some_and(is_zai_id) { "/pay/zai-preview" } else { "/pay/preview" };
                let mut b = Map::new();
                present(r, &mut b, "productId");
                present(r, &mut b, "invitationCode");
                b.insert("imRef".into(), or_null(r, "imRef"));
                b.insert("ticket".into(), or_null(r, "ticket"));
                b.insert("randstr".into(), or_null(r, "randstr"));
                b.insert("salesChannel".into(), or_default(r, "salesChannel", json!("zcode")));
                self.post(pid.as_deref(), path, b)
            }
            "productInfo" => {
                let r = req_obj(a)?;
                let pid = provider_of(r);
                self.get(pid.as_deref(), &format!("{BIZ}/product/info?{}", query(&[("productId", &req_str(r, "productId")?)])))
            }
            "createSign" | "updateSign" => {
                let r = req_obj(a)?;
                let pid = provider_of(r);
                if pid.as_deref().is_some_and(is_zai_id) { return err(ZAI_OVERSEAS); }
                let mut b = Map::new();
                present(r, &mut b, "bizId");
                b.insert("payType".into(), or_default(r, "payType", json!("ALI")));
                if cmd == "createSign" {
                    present(r, &mut b, "invitationCode");
                    b.insert("renew".into(), or_null(r, "renew"));
                    b.insert("isDelay".into(), or_default(r, "isDelay", json!(0)));
                    b.insert("effectiveTime".into(), or_null(r, "effectiveTime"));
                }
                self.post(pid.as_deref(), if cmd == "createSign" { "/pay/create-sign" } else { "/pay/product/update/sign" }, b)
            }
            "checkPayment" => {
                let r = req_obj(a)?;
                let status = self.get(provider_of(r).as_deref(), &format!("{BIZ}/pay/check?{}", query(&[("bizId", &req_str(r, "bizId")?)])))?;
                Ok(json!({"status": status}))
            }
            "checkPendingOrders" => self.get(provider_of(&opt_obj(a)).as_deref(), &format!("{BIZ}/pay/check-pending-orders")),
            "queryStripeCards" => self.zai_pay(provider_of(&opt_obj(a)).as_deref(), "GET", "/stripe/query", None),
            "bindStripeCard" => {
                let r = req_obj(a)?;
                let mut b = Map::new();
                for k in ["paymentMethodId", "returnUrl", "trackingContext"] { present(r, &mut b, k); }
                self.zai_pay(provider_of(r).as_deref(), "POST", "/stripe/bind", Some(b))
            }
            "unbindStripeCard" => {
                let r = req_obj(a)?;
                let mut b = Map::new();
                present(r, &mut b, "paymentMethodId");
                self.zai_pay(provider_of(r).as_deref(), "POST", "/stripe/unbind", Some(b))
            }
            "payStripe" => {
                let r = req_obj(a)?;
                let mut b = Map::new();
                for k in ["productId", "paymentMethodId"] { present(r, &mut b, k); }
                b.insert("isSubscribe".into(), or_default(r, "isSubscribe", json!(true)));
                for k in ["returnUrl", "channelCode", "estimatePayAmount", "invitationCode", "bizId"] { present(r, &mut b, k); }
                b.insert("renew".into(), or_default(r, "renew", json!(false)));
                self.zai_pay(provider_of(r).as_deref(), "POST", "/stripe/pay", Some(b))
            }
            "checkPaypalSupport" => self.zai_pay(provider_of(&opt_obj(a)).as_deref(), "GET", "/paypal/isSupport", None),
            "createPaypalSetupToken" => {
                let r = req_obj(a)?;
                let mut b = Map::new();
                for k in ["returnUrl", "cancelUrl"] { present(r, &mut b, k); }
                self.zai_pay(provider_of(r).as_deref(), "POST", "/paypal/setupToken", Some(b))
            }
            "subscribePaypal" => {
                let r = req_obj(a)?;
                let mut b = Map::new();
                for k in ["productId", "productDesc", "setupTokenId", "amount"] { present(r, &mut b, k); }
                b.insert("isSubscribe".into(), or_default(r, "isSubscribe", json!(true)));
                for k in ["estimatePayAmount", "invitationCode", "bizId", "channelCode"] { present(r, &mut b, k); }
                self.zai_pay(provider_of(r).as_deref(), "POST", "/paypal/subscribe", Some(b))
            }
            "getEnterprisePricing" => {
                let r = opt_obj(a);
                let f = if r.get("family").and_then(Value::as_str) == Some("zai") { Family::Zai } else { Family::BigModel };
                let id = Self::family_id(f);
                if r.get("authenticated") == Some(&Value::Bool(false)) {
                    let p = self.send("GET", format!("{}{BIZ}/campaign/partner/enterprise/pricing", self.family_host(f)), vec![], None)?;
                    return unwrap_envelope(&p, id);
                }
                let host = self.family_host(f);
                let e = self.endpoint(Some(id))?;
                let p = self.send("GET", format!("{host}{BIZ}/subscription/enterprise/v2/pricing"), e.headers, None)?;
                let resp = unwrap_envelope(&p, id)?;
                self.enrich_pricing(f, resp)
            }
            "getEnterpriseBalance" => self.get(Some(BIGMODEL_PLAN), &format!("{BIZ}/subscription/enterprise/v2/balance")),
            "calculateEnterpriseOrder" => self.post(Some(BIGMODEL_PLAN), "/subscription/enterprise/v2/order/calculate", req_obj(a)?.clone()),
            "createEnterpriseOrder" => self.post(Some(BIGMODEL_PLAN), "/subscription/enterprise/v2/order", req_obj(a)?.clone()),
            "getEnterprisePendingOrders" => self.get(Some(BIGMODEL_PLAN), &format!("{BIZ}/subscription/enterprise/v2/orders/pending")),
            "cancelEnterpriseOrder" | "continueEnterpriseOrderPayment" => {
                let no = encode_uri_component(&req_str(req_obj(a)?, "orderNo")?);
                let suffix = if cmd == "cancelEnterpriseOrder" { "cancel" } else { "pay" };
                self.post(Some(BIGMODEL_PLAN), &format!("/subscription/enterprise/v2/order/{no}/{suffix}"), Map::new())
            }
            "checkEnterpriseOrderStatus" => {
                let no = encode_uri_component(&req_str(req_obj(a)?, "orderNo")?);
                self.get(Some(BIGMODEL_PLAN), &format!("{BIZ}/subscription/enterprise/v2/order/{no}/status"))
            }
            m => Err(ServiceError::UnknownMethod(format!("coding-plan-subscription.{m}"))),
        }
    }
}

/// `{os}-{arch}` for the client-configs query; also used by the live ruleset feed in the app.
pub fn platform_key() -> String {
    let arch = match std::env::consts::ARCH { "x86_64" => "x64", "aarch64" => "arm64", "x86" => "ia32", o => o };
    format!("{}-{arch}", std::env::consts::OS)
}
fn offer_cfg(mode: &str, source: &str) -> Value {
    json!({"mode": mode, "enabled": mode != "disabled", "source": source, "offeredMode": mode})
}
fn apply_user_mode(cfg: &Value, user: &Value) -> Value {
    let offered = cfg.get("offeredMode").and_then(Value::as_str).unwrap_or("disabled");
    let mut o = offer_cfg(offered, cfg.get("source").and_then(Value::as_str).unwrap_or("default"));
    if let Some(c) = user.as_str().map(str::trim).filter(|m| MODES.contains(m)) {
        o["mode"] = json!(c);
        o["enabled"] = json!(c != "disabled");
        o["userMode"] = json!(c);
    }
    o
}
fn is_team_product(v: &Value) -> bool {
    let ne = |k: &str| !tstr(v.get(k)).is_empty();
    let is = |k: &str, set: &[&str]| v.get(k).and_then(Value::as_str).is_some_and(|s| set.contains(&s));
    let copy_ok = |k: &str| match v.get(k) {
        None => true,
        Some(Value::Array(a)) => a.iter().all(|i| match i {
            Value::String(s) => !s.trim().is_empty(),
            Value::Object(o) => !tstr(o.get("text")).is_empty() && o.get("tooltip").is_none_or(Value::is_string),
            _ => false,
        }),
        _ => false,
    };
    v.is_object() && ne("productId") && ne("productName") && is("tier", &["LITE", "PRO", "MAX"]) && is("subscribeMode", &["CONTINUOUS", "ONE_TIME"])
        && is("subscribePeriod", &["MONTHLY", "QUARTERLY", "YEARLY"]) && ne("purchaseMethodName") && v.get("priceCurrency").and_then(Value::as_str) == Some("CNY")
        && copy_ok("equity") && copy_ok("description")
}
