//! Project access token client + account credential services.
//! Ports of shared/src/project-access-token{,-client,-response}.ts, model-provider/accountProjectTokenClient.ts,
//! accountProviderCredentialService.ts, accountProviderApiKeyResolver.ts (resolveProviderMaterial),
//! accountProviderTeamPlanRequestKey.ts (resolveAccountTeamPlanRuntimeMaterial) and
//! accountProviderConnectionResolver.ts (resolveCurrentAccountAccess).
//! Synchronous: one resolve at a time per client (the original's pending-promise single flight).
use crate::account_auth::{AccountAccess, Family, ProjectAccessTokenMaterial, ProviderAccountAccess};
use crate::credential::CredentialService;
use crate::oauth_providers::{scoped_origin, HttpClient, HttpRequest, ZCODE_VERSION};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const SECOND_MS: i64 = 1_000;
const REFRESH_LEAD_MS: i64 = 120 * SECOND_MS;
const REFRESH_JITTER_MS: f64 = 60_000.0;
const REFRESH_RETRY_BACKOFF_MS: i64 = 5 * SECOND_MS;
const REQUEST_TIMEOUT_MS: u64 = 15_000;
const CODING_PLAN_SCENE: i64 = 1;
const DEFAULT_ORG: &str = "默认机构";
const DEFAULT_PROJECT: &str = "默认项目";

pub const ERR_SCOPE: &str = "project_token_scope_invalidated";
pub const ERR_INVALID: &str = "project_token_invalid_response";
pub const ERR_DISABLED: &str = "project_token_disabled";
pub const ERR_UNAVAILABLE: &str = "project_token_project_unavailable";
pub const ERR_FAILED: &str = "project_token_request_failed";
pub const ERR_LOGIN: &str = "project_token_login_required";

/// Internal error: a fixed code, a confirmed transient failure, or anything else (-> request_failed).
#[derive(Debug)]
enum E { Code(&'static str), Transient, Other }
type R<T> = Result<T, E>;

pub fn sha256_hex(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }

/// JS `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { o.push(b as char) } else { o.push_str(&format!("%{b:02X}")) }
    }
    o
}

/// Cached key-location storage (credential service in production).
pub trait LocationStore: Send + Sync {
    fn load(&self, key: &str) -> ServiceResult<Option<String>>;
    fn save(&self, key: &str, value: &str) -> ServiceResult<()>;
    fn delete(&self, key: &str) -> ServiceResult<()>;
    fn recover_unreadable(&self, key: &str) -> ServiceResult<Option<String>>;
}
impl LocationStore for CredentialService {
    fn load(&self, key: &str) -> ServiceResult<Option<String>> { CredentialService::load(self, key) }
    fn save(&self, key: &str, v: &str) -> ServiceResult<()> { CredentialService::save(self, key, v) }
    fn delete(&self, key: &str) -> ServiceResult<()> { CredentialService::delete(self, key) }
    fn recover_unreadable(&self, key: &str) -> ServiceResult<Option<String>> { CredentialService::recover_unreadable(self, key) }
}

#[derive(Debug, Clone, Default)]
pub struct ProjectTokenInput {
    pub rejected_fingerprint: Option<String>,
    pub origin: String,
    pub family: String,
    pub login_token: String,
    pub account_id: String,
    /// `personalProjectSelection === "default"` (CLI default project: team projects are not excluded).
    pub personal_default_selection: bool,
    pub team: Option<(String, String)>,
}

#[derive(Debug, Clone)]
struct KeyLocation { organization_id: String, project_id: String, api_key_id: String }

struct CacheEntry { fingerprint: Option<String>, value: Option<(String, i64)>, refresh_at: i64 }

struct Session {
    token: String,
    generation: String,
    alive: AtomicBool,
    locations: Mutex<HashMap<String, KeyLocation>>,
    cache: Mutex<HashMap<String, CacheEntry>>,
}

pub struct ProjectTokenClient {
    http: Arc<dyn HttpClient>,
    store: Option<Arc<dyn LocationStore>>,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
    random: Box<dyn Fn() -> f64 + Send + Sync>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    generation: AtomicU64,
    resolve_lock: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

fn is_success_code(v: Option<&Value>) -> bool {
    match v { Some(Value::Number(n)) => matches!(n.as_i64(), Some(200) | Some(0)), Some(Value::String(s)) => s == "200" || s == "0", _ => false }
}
fn read_data(raw: &Value) -> R<Value> {
    if !is_success_code(raw.get("code")) { return Err(E::Code(ERR_INVALID)); }
    Ok(raw.get("data").cloned().unwrap_or(Value::Null))
}
fn nullish_str(v: Option<&Value>) -> R<Option<String>> {
    match v { None | Some(Value::Null) => Ok(None), Some(Value::String(s)) => Ok(Some(s.clone())), _ => Err(E::Code(ERR_INVALID)) }
}

struct Project { id: String, name: Option<String>, ptype: String }
struct Org { id: String, name: Option<String>, projects: Vec<Project> }

fn parse_customer(data: &Value) -> R<Vec<Org>> {
    let o = data.as_object().ok_or(E::Code(ERR_INVALID))?;
    let orgs = match o.get("organizations") { None => vec![], Some(Value::Array(a)) => a.clone(), _ => return Err(E::Code(ERR_INVALID)) };
    orgs.iter().map(|org| {
        let m = org.as_object().ok_or(E::Code(ERR_INVALID))?;
        let id = m.get("organizationId").and_then(Value::as_str).ok_or(E::Code(ERR_INVALID))?.to_string();
        let name = nullish_str(m.get("organizationName"))?;
        let projects = match m.get("projects") { None => vec![], Some(Value::Array(a)) => a.clone(), _ => return Err(E::Code(ERR_INVALID)) };
        let projects = projects.iter().map(|p| {
            let pm = p.as_object().ok_or(E::Code(ERR_INVALID))?;
            let pt = match pm.get("projectType") { None | Some(Value::Null) => String::new(), Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => return Err(E::Code(ERR_INVALID)) };
            Ok(Project { id: pm.get("projectId").and_then(Value::as_str).ok_or(E::Code(ERR_INVALID))?.to_string(), name: nullish_str(pm.get("projectName"))?, ptype: pt })
        }).collect::<R<Vec<_>>>()?;
        Ok(Org { id, name, projects })
    }).collect()
}

struct Key { api_key: String, name: Option<String>, key_type: Option<i64> }
fn parse_key(v: &Value) -> Option<Key> {
    let o = v.as_object()?;
    let api_key = o.get("apiKey")?.as_str()?.trim().to_string();
    if api_key.is_empty() { return None; }
    let name = match o.get("name") { None | Some(Value::Null) => None, Some(Value::String(s)) => Some(s.clone()), _ => return None };
    let key_type = match o.get("keyType") { None | Some(Value::Null) => None, Some(Value::Number(n)) => Some(n.as_i64().unwrap_or(i64::MIN)), _ => return None };
    Some(Key { api_key, name, key_type })
}

fn key_list_url(origin: &str, org: &str, project: &str) -> String {
    format!("{origin}/api/biz/v1/organization/{}/projects/{}/api_keys", encode_uri_component(org), encode_uri_component(project))
}

fn origin_of(u: &str) -> ServiceResult<String> {
    let (scheme, rest) = u.split_once("://").ok_or_else(|| ServiceError::Invalid(format!("Invalid URL: {u}")))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty() { return Err(ServiceError::Invalid(format!("Invalid URL: {u}"))); }
    Ok(format!("{}://{}", scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

impl ProjectTokenClient {
    pub fn new(http: Arc<dyn HttpClient>, store: Option<Arc<dyn LocationStore>>) -> Self {
        fn now() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0) }
        fn rnd() -> f64 { (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0) % 1_000_000) as f64 / 1_000_000.0 }
        Self { http, store, now: Box::new(now), random: Box::new(rnd), sessions: Mutex::new(HashMap::new()), generation: AtomicU64::new(0), resolve_lock: Mutex::new(()) }
    }
    pub fn with_clock(mut self, now: Box<dyn Fn() -> i64 + Send + Sync>, random: Box<dyn Fn() -> f64 + Send + Sync>) -> Self { self.now = now; self.random = random; self }

    /// Drops every session and cache; in-flight resolves fail with `project_token_scope_invalidated`.
    pub fn clear(&self) {
        let mut s = lock(&self.sessions);
        for sess in s.values() { sess.alive.store(false, Ordering::SeqCst); lock(&sess.cache).clear(); }
        s.clear();
    }

    fn request(&self, sess: &Session, url: String, method: &'static str, headers: Vec<(String, String)>, body: Option<String>) -> R<Value> {
        if !sess.alive.load(Ordering::SeqCst) { return Err(E::Code(ERR_SCOPE)); }
        let res = self.http.send(HttpRequest { method, url, headers, body, timeout_ms: REQUEST_TIMEOUT_MS });
        if !sess.alive.load(Ordering::SeqCst) { return Err(E::Code(ERR_SCOPE)); }
        let r = res.map_err(|_| E::Transient)?; // transport failure / timeout
        if r.status == 404 { return Ok(json!({"code": 404})); }
        if r.status == 429 || (500..600).contains(&r.status) { return Err(E::Transient); }
        if !(200..300).contains(&r.status) { return Err(E::Other); }
        serde_json::from_str(&r.body).map_err(|_| E::Other)
    }

    pub fn resolve(&self, input: &ProjectTokenInput) -> ServiceResult<ProjectAccessTokenMaterial> {
        let origin = origin_of(&input.origin)?;
        let t = input.login_token.trim();
        let login = if t.len() > 7 && t[..7].eq_ignore_ascii_case("bearer ") { t[7..].trim_start().to_string() } else { t.to_string() };
        if login.is_empty() || input.account_id.trim().is_empty() { return Err(ServiceError::Invalid(ERR_LOGIN.into())); }
        let _g = lock(&self.resolve_lock);
        let session_key = json!([origin, input.family]).to_string();
        let sess = {
            let mut m = lock(&self.sessions);
            match m.get(&session_key) {
                Some(s) if s.token == login => s.clone(),
                old => {
                    if let Some(o) = old { o.alive.store(false, Ordering::SeqCst); lock(&o.cache).clear(); }
                    let s = Arc::new(Session { token: login.clone(), generation: (self.generation.fetch_add(1, Ordering::SeqCst) + 1).to_string(), alive: AtomicBool::new(true), locations: Mutex::new(HashMap::new()), cache: Mutex::new(HashMap::new()) });
                    m.insert(session_key.clone(), s.clone());
                    s
                }
            }
        };
        self.resolve_inner(&sess, &origin, &login, input).map_err(|e| ServiceError::Invalid(match e {
            E::Code(c) => c.to_string(),
            _ => ERR_FAILED.to_string(),
        }))
    }

    fn assert_current(&self, sess: &Arc<Session>) -> R<()> {
        if sess.alive.load(Ordering::SeqCst) { Ok(()) } else { Err(E::Code(ERR_SCOPE)) }
    }

    fn resolve_inner(&self, sess: &Arc<Session>, origin: &str, login: &str, input: &ProjectTokenInput) -> R<ProjectAccessTokenMaterial> {
        let team_v = input.team.as_ref().map(|(o, p)| json!({"organizationId": o, "projectId": p})).unwrap_or(Value::Null);
        let selection = if input.team.is_some() { Value::Null } else { json!(if input.personal_default_selection { "default" } else { "non-team" }) };
        let location_key = json!([input.account_id, team_v, selection]).to_string();
        let storage_key = format!("project-key-location:v1:{}", encode_uri_component(&json!([origin, input.family, input.account_id, team_v, CODING_PLAN_SCENE, selection]).to_string()));
        let bearer = vec![("Authorization".to_string(), format!("Bearer {login}")), ("Content-Type".to_string(), "application/json".to_string())];

        let cached = lock(&sess.locations).get(&location_key).cloned();
        let location = match cached {
            Some(l) => l,
            None => {
                let loc = self.load_or_resolve_location(sess, origin, login, input, &storage_key)?;
                self.assert_current(sess)?;
                lock(&sess.locations).insert(location_key.clone(), loc.clone());
                loc
            }
        };
        self.assert_current(sess)?;
        let scope_key = json!([origin, input.family, input.account_id, location.organization_id, location.project_id, location.api_key_id, CODING_PLAN_SCENE, sess.generation]).to_string();
        let issue = || -> R<Value> {
            let raw = self.request(sess, format!("{}/{}/access_tokens", key_list_url(origin, &location.organization_id, &location.project_id), encode_uri_component(&location.api_key_id)), "POST", bearer.clone(),
                Some(json!({"clientType": "zcode", "clientVersion": ZCODE_VERSION}).to_string()))?;
            if raw.get("code").and_then(Value::as_i64) == Some(404) {
                lock(&sess.locations).remove(&location_key);
                if let Some(s) = &self.store { s.delete(&storage_key).map_err(|_| E::Other)?; }
            }
            Ok(raw)
        };
        let value = self.cache_resolve(sess, &scope_key, issue, input.rejected_fingerprint.as_deref())?;
        self.assert_current(sess)?;
        let (token, _) = value.ok_or(E::Code(ERR_DISABLED))?;
        Ok(ProjectAccessTokenMaterial { token, api_key_id: location.api_key_id, organization_id: location.organization_id, project_id: location.project_id })
    }

    fn load_or_resolve_location(&self, sess: &Arc<Session>, origin: &str, login: &str, input: &ProjectTokenInput, storage_key: &str) -> R<KeyLocation> {
        let saved = match &self.store {
            None => None,
            Some(s) => match s.load(storage_key) {
                Ok(v) => v,
                Err(ServiceError::Decrypt(_)) => { self.assert_current(sess)?; s.recover_unreadable(storage_key).map_err(|_| E::Other)? }
                Err(_) => return Err(E::Other),
            },
        };
        self.assert_current(sess)?;
        if let Some(saved) = saved {
            if let Ok(v) = serde_json::from_str::<Value>(&saved) {
                let g = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
                if let (Some(o), Some(p), Some(k)) = (g("organizationId"), g("projectId"), g("apiKeyId")) {
                    if input.team.as_ref().map(|(to, tp)| *to == o && *tp == p).unwrap_or(true) {
                        return Ok(KeyLocation { organization_id: o, project_id: p, api_key_id: k });
                    }
                }
            }
        }
        let result = self.resolve_location(sess, origin, login, input)?;
        self.assert_current(sess)?;
        if let Some(s) = &self.store {
            s.save(storage_key, &json!({"organizationId": result.organization_id, "projectId": result.project_id, "apiKeyId": result.api_key_id}).to_string()).map_err(|_| E::Other)?;
        }
        self.assert_current(sess)?;
        Ok(result)
    }

    fn resolve_location(&self, sess: &Arc<Session>, origin: &str, login: &str, input: &ProjectTokenInput) -> R<KeyLocation> {
        let ct = ("Content-Type".to_string(), "application/json".to_string());
        // customerInfo requires the bare business token.
        let headers = vec![("Authorization".to_string(), login.to_string()), ct.clone()];
        let customer = read_data(&self.request(sess, format!("{origin}/api/biz/customer/getCustomerInfo"), "GET", headers.clone(), None)?)?;
        let orgs = parse_customer(&customer)?;
        let (org_id, project_id) = if let Some((to, tp)) = &input.team {
            if !orgs.iter().any(|o| o.id.trim() == to.trim() && o.projects.iter().any(|p| p.id.trim() == tp.trim())) { return Err(E::Code(ERR_UNAVAILABLE)); }
            (to.clone(), tp.clone())
        } else {
            let personal: Vec<(&Org, Vec<&Project>)> = orgs.iter().map(|o| (o, o.projects.iter().filter(|p| input.personal_default_selection || p.ptype.trim() != "2").collect::<Vec<_>>()))
                .filter(|(o, ps)| input.personal_default_selection || (!o.id.is_empty() && !ps.is_empty())).collect();
            let sel = personal.iter().find(|(o, _)| o.name.as_deref().map(|n| n.contains(DEFAULT_ORG)).unwrap_or(false)).or(personal.first());
            let (org, projects) = sel.ok_or(E::Code(ERR_UNAVAILABLE))?;
            let project = projects.iter().find(|p| p.name.as_deref().map(|n| n.contains(DEFAULT_PROJECT)).unwrap_or(false)).or(projects.first()).ok_or(E::Code(ERR_UNAVAILABLE))?;
            if org.id.is_empty() || project.id.is_empty() { return Err(E::Code(ERR_UNAVAILABLE)); }
            (org.id.clone(), project.id.clone())
        };
        let url = key_list_url(origin, &org_id, &project_id);
        let name = if input.team.is_some() { "zcode-team-api-key" } else { "zcode-api-key" };
        let key_headers = if input.team.is_some() {
            vec![("Authorization".to_string(), login.to_string()), ct, ("bigmodel-organization".into(), org_id.clone()), ("bigmodel-project".into(), project_id.clone())]
        } else {
            vec![("Authorization".to_string(), if input.family == "zai" { format!("Bearer {login}") } else { login.to_string() }), ct]
        };
        let list = read_data(&self.request(sess, url.clone(), "GET", key_headers.clone(), None)?)?;
        let list = list.as_array().ok_or(E::Code(ERR_INVALID))?;
        let candidate = list.iter().find(|e| {
            if e.get("name").and_then(Value::as_str) != Some(name) { return false; }
            if input.team.is_none() { return true; }
            parse_key(e).map(|k| k.key_type == Some(2)).unwrap_or(false)
        });
        let raw_key = match candidate {
            Some(c) => c.clone(),
            None => {
                let mut body = Map::new();
                body.insert("name".into(), json!(name));
                if input.team.is_some() { body.insert("keyType".into(), json!(2)); }
                body.insert("usageScene".into(), json!(CODING_PLAN_SCENE));
                read_data(&self.request(sess, url, "POST", key_headers, Some(Value::Object(body).to_string()))?)?
            }
        };
        let key = parse_key(&raw_key).ok_or(E::Code(ERR_INVALID))?;
        if input.team.is_some() && (key.name.as_deref() != Some(name) || key.key_type != Some(2)) { return Err(E::Code(ERR_INVALID)); }
        Ok(KeyLocation { organization_id: org_id, project_id, api_key_id: key.api_key })
    }

    /// ProjectAccessTokenCache.resolve. `Ok(None)` = token issuing disabled.
    fn cache_resolve(&self, sess: &Arc<Session>, key: &str, issue: impl FnOnce() -> R<Value>, rejected: Option<&str>) -> R<Option<(String, i64)>> {
        let now = &self.now;
        {
            let mut c = lock(&sess.cache);
            if let (Some(rj), Some(e)) = (rejected, c.get_mut(key)) {
                if e.fingerprint.as_deref() == Some(rj) { e.value = None; e.refresh_at = 0; }
            }
            if let Some(e) = c.get(key) {
                if let Some(v) = &e.value { if now() < e.refresh_at.min(v.1) { return Ok(Some(v.clone())); } }
            }
            c.entry(key.to_string()).or_insert(CacheEntry { fingerprint: None, value: None, refresh_at: 0 });
        }
        let started = now();
        let outcome = (|| -> R<Option<(String, i64)>> {
            self.assert_current(sess)?;
            let raw = issue()?;
            self.assert_current(sess)?;
            let data = parse_token_response(&raw).ok_or(E::Code(ERR_INVALID))?;
            let Some((token, expires_in, expires_at)) = data else { lock(&sess.cache).remove(key); return Ok(None) };
            let expires = (expires_at * SECOND_MS as f64).min(started as f64 + expires_in * SECOND_MS as f64);
            if !expires.is_finite() || expires <= now() as f64 { return Err(E::Code(ERR_INVALID)); }
            let expires = expires as i64;
            let jitter = (self.random)().clamp(0.0, 1.0) * REFRESH_JITTER_MS;
            let fp = sha256_hex(&token);
            self.assert_current(sess)?;
            let mut c = lock(&sess.cache);
            let e = c.entry(key.to_string()).or_insert(CacheEntry { fingerprint: None, value: None, refresh_at: 0 });
            e.fingerprint = Some(fp);
            e.value = Some((token.clone(), expires));
            e.refresh_at = expires - REFRESH_LEAD_MS - jitter as i64;
            Ok(Some((token, expires)))
        })();
        match outcome {
            Ok(v) => Ok(v),
            Err(err) => {
                if !sess.alive.load(Ordering::SeqCst) { return Err(E::Code(ERR_SCOPE)); }
                let mut c = lock(&sess.cache);
                if let (E::Transient, Some(e)) = (&err, c.get_mut(key)) {
                    if let Some(v) = e.value.clone() {
                        if now() < v.1 { e.refresh_at = (now() + REFRESH_RETRY_BACKOFF_MS).min(v.1); return Ok(Some(v)); }
                    }
                }
                c.remove(key);
                Err(err)
            }
        }
    }
}

/// zod `responseSchema` (with the `enable: true` preprocess). `Some(None)` = disabled.
fn parse_token_response(raw: &Value) -> Option<Option<(String, f64, f64)>> {
    if !is_success_code(raw.get("code")) { return None; }
    let d = raw.get("data")?.as_object()?;
    match d.get("enable") {
        Some(Value::Bool(false)) => Some(None),
        None | Some(Value::Bool(true)) => {
            let token = d.get("accessToken")?.as_str()?.trim().to_string();
            if token.is_empty() || d.get("tokenType")?.as_str()? != "Bearer" { return None; }
            let ei = d.get("expiresIn")?.as_f64().filter(|f| f.is_finite() && *f > 0.0)?;
            let ea = d.get("expiresAt")?.as_f64().filter(|f| f.is_finite() && *f > 0.0)?;
            Some(Some((token, ei, ea)))
        }
        _ => None,
    }
}

// ---- origins ----
pub fn bigmodel_api_origin(env: &HashMap<String, String>) -> String {
    scoped_origin(env, "BIGMODEL_API_BASE_URL", "BIGMODEL_TEST_API_BASE_URL", "BIGMODEL_PRODUCTION_API_BASE_URL", "https://bigmodel.cn").unwrap_or("https://bigmodel.cn".into())
}
pub fn zai_business_origin(env: &HashMap<String, String>) -> String {
    scoped_origin(env, "ZAI_BUSINESS_BASE_URL", "ZAI_TEST_BUSINESS_BASE_URL", "ZAI_PRODUCTION_BUSINESS_BASE_URL", "https://api.z.ai").unwrap_or("https://api.z.ai".into())
}
fn family_origin(f: &Family, env: &HashMap<String, String>) -> String { if *f == Family::Zai { zai_business_origin(env) } else { bigmodel_api_origin(env) } }

// ---- account credential service (individual plan) ----
pub struct IndividualPlanInput<'a> { pub family: &'a Family, pub account_identity: &'a str, pub rejected_fingerprint: Option<&'a str> }

/// `createAccountProviderCredentialService(...).loadCodingPlanMaterial` over a login-token loader.
pub fn load_coding_plan_material(
    client: &ProjectTokenClient, env: &HashMap<String, String>,
    load_access_token: &dyn Fn(&Family) -> ServiceResult<Option<String>>, input: &IndividualPlanInput,
) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
    let login = load_access_token(input.family)?.map(|t| t.trim().to_string()).unwrap_or_default();
    if login.is_empty() { return Ok(None); }
    let m = client.resolve(&ProjectTokenInput {
        rejected_fingerprint: input.rejected_fingerprint.map(String::from), origin: family_origin(input.family, env), family: input.family.as_str().into(),
        login_token: login.clone(), account_id: input.account_identity.into(), ..Default::default()
    })?;
    if load_access_token(input.family)?.map(|t| t.trim().to_string()).unwrap_or_default() != login {
        return Err(ServiceError::Invalid(ERR_SCOPE.into()));
    }
    Ok(Some(m))
}

pub const ZCODE_JWT_TOKEN_KEY: &str = "zcodejwttoken";

/// `resolveAccountTeamPlanRuntimeMaterial`
pub fn resolve_team_plan_material(
    client: &ProjectTokenClient, env: &HashMap<String, String>, credentials: &CredentialService,
    access: &AccountAccess, account_identity: &str, rejected_fingerprint: Option<&str>,
) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
    let AccountAccess::TeamCodingPlan { family, organization_id, project_id, .. } = access else { return Ok(None) };
    let key = format!("oauth:{}:access_token", family.oauth_provider_id());
    let load = |k: &str| credentials.load(k).map(|v| v.map(|s| s.trim().to_string()).unwrap_or_default());
    let token = load(&key)?;
    if token.is_empty() { return Ok(None); }
    let jwt = load(ZCODE_JWT_TOKEN_KEY)?;
    if *family == Family::BigModel && !jwt.is_empty() && token == jwt { return Ok(None); } // stale zcode JWT saved as login token
    let result = client.resolve(&ProjectTokenInput {
        origin: family_origin(family, env), family: family.as_str().into(), login_token: token.clone(),
        account_id: if account_identity.is_empty() { family.as_str().into() } else { account_identity.into() },
        rejected_fingerprint: rejected_fingerprint.map(String::from), team: Some((organization_id.clone(), project_id.clone())), ..Default::default()
    })?;
    if load(&key)? != token { client.clear(); return Err(ServiceError::Invalid(ERR_SCOPE.into())); }
    Ok(Some(result))
}

/// `resolveCurrentAccountAccess`: project the Active Model's static access onto the current connection.
/// `settings` is the full Settings object; `identity(family)` is the stored user profile id.
pub fn resolve_current_account_access(
    access: &ProviderAccountAccess, settings: &Value, identity: &dyn Fn(&Family) -> ServiceResult<Option<String>>,
) -> ServiceResult<Option<AccountAccess>> {
    let family = access.account_type.clone();
    if settings.get("providerFamilyDomain").and_then(Value::as_str) != Some(family.as_str()) { return Ok(None); }
    let has_identity = |f: &Family| -> ServiceResult<bool> { Ok(identity(f)?.map(|s| !s.trim().is_empty()).unwrap_or(false)) };
    if access.mode == "start-plan" {
        return Ok(if has_identity(&family)? { Some(AccountAccess::StartPlan { family }) } else { None });
    }
    let Some(sel) = settings.get("providerFamilyConnectionSelections").and_then(|s| s.get(family.as_str())).filter(|s| s.is_object()) else { return Ok(None) };
    let kind = sel.get("kind").and_then(Value::as_str).unwrap_or("");
    if access.mode == "off-peak" || access.mode == "highspeed" {
        if kind != "individual-coding-plan" && kind != "team-coding-plan" { return Ok(None); }
    } else if kind != access.mode { return Ok(None); }
    if !has_identity(&family)? { return Ok(None); }
    if kind == "team-coding-plan" {
        let g = |k: &str| sel.get(k).and_then(Value::as_str).map(String::from);
        return Ok(match (g("productId"), g("organizationId"), g("projectId")) {
            (Some(p), Some(o), Some(j)) => Some(AccountAccess::TeamCodingPlan { family, product_id: p, organization_id: o, project_id: j }),
            _ => None,
        });
    }
    Ok(Some(AccountAccess::IndividualCodingPlan { family }))
}
