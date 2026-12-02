//! Account request-auth resolver (port of model-provider/accountProviderRequestAuthService.ts and
//! accountRequestAuthService.ts) plus the `UsageAuth` implementation used by usage-stats
//! (BigModelUsageQuotaProvider.resolveAuthorization, coding-plan branch).
use crate::oauth_providers::scoped_origin;
use crate::usage_stats::{is_coding_plan_provider_id, AuthRequest, ResolvedAuth, TeamContext, UsageAuth};
use crate::{ServiceError, ServiceResult};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Family { Zai, BigModel }
impl Family {
    pub fn as_str(&self) -> &'static str { match self { Family::Zai => "zai", Family::BigModel => "bigmodel" } }
    fn parse(v: &str) -> Option<Family> { match v { "zai" => Some(Family::Zai), "bigmodel" => Some(Family::BigModel), _ => None } }
    /// OAuthProviderId used to load the login token set.
    pub fn oauth_provider_id(&self) -> &'static str { self.as_str() }
}

/// `ZCodeAccountAccess` (zhipu-account, discriminated on planKind).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountAccess {
    StartPlan { family: Family },
    IndividualCodingPlan { family: Family },
    TeamCodingPlan { family: Family, product_id: String, organization_id: String, project_id: String },
}
impl AccountAccess {
    pub fn family(&self) -> &Family { match self { Self::StartPlan { family } | Self::IndividualCodingPlan { family } | Self::TeamCodingPlan { family, .. } => family } }
    pub fn plan_kind(&self) -> &'static str { match self { Self::StartPlan { .. } => "start-plan", Self::IndividualCodingPlan { .. } => "individual-coding-plan", Self::TeamCodingPlan { .. } => "team-coding-plan" } }
    /// Strict parse (zod `.strict()` semantics: unknown keys rejected).
    pub fn from_value(v: &Value) -> Option<AccountAccess> {
        let o = v.as_object()?;
        if o.get("type")?.as_str()? != "zhipu-account" { return None; }
        let family = Family::parse(o.get("family")?.as_str()?)?;
        let s = |k: &str| o.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
        let allowed: &[&str] = match o.get("planKind")?.as_str()? {
            "start-plan" | "individual-coding-plan" => &["type", "family", "planKind"],
            "team-coding-plan" => &["type", "family", "planKind", "productId", "organizationId", "projectId"],
            _ => return None,
        };
        if o.keys().any(|k| !allowed.contains(&k.as_str())) { return None; }
        match o["planKind"].as_str()? {
            "start-plan" => Some(Self::StartPlan { family }),
            "individual-coding-plan" => Some(Self::IndividualCodingPlan { family }),
            _ => Some(Self::TeamCodingPlan { family, product_id: s("productId")?, organization_id: s("organizationId")?, project_id: s("projectId")? }),
        }
    }
}

/// `ZCodeProviderAccountAccess`: static family/mode pinned by the Active Model.
#[derive(Debug, Clone)]
pub struct ProviderAccountAccess { pub account_type: Family, pub mode: String, pub entitled: bool }
impl ProviderAccountAccess {
    pub fn from_value(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        if o.get("type")?.as_str()? != "zhipu-account" { return None; }
        let mode = o.get("mode")?.as_str()?;
        if !["start-plan", "individual-coding-plan", "team-coding-plan", "off-peak", "highspeed"].contains(&mode) { return None; }
        if o.keys().any(|k| !["type", "accountType", "mode", "entitled"].contains(&k.as_str())) { return None; }
        Some(Self { account_type: Family::parse(o.get("accountType")?.as_str()?)?, mode: mode.into(), entitled: o.get("entitled")?.as_bool()? })
    }
}

/// Either form of access carried by a request.
#[derive(Debug, Clone)]
pub enum AccessInput { Provider(ProviderAccountAccess), Account(AccountAccess) }
impl AccessInput {
    /// `"mode" in access` decides which form (as in the original).
    pub fn from_value(v: &Value) -> Option<Self> {
        if v.get("mode").is_some() { ProviderAccountAccess::from_value(v).map(Self::Provider) } else { AccountAccess::from_value(v).map(Self::Account) }
    }
}

#[derive(Debug, Clone, Default)]
pub struct OAuthTokenSet { pub access_token: Option<String>, pub zcode_jwt_token: Option<String> }

/// `ProjectAccessTokenMaterial`
#[derive(Debug, Clone)]
pub struct ProjectAccessTokenMaterial { pub token: String, pub api_key_id: String, pub organization_id: String, pub project_id: String }

#[derive(Debug, Clone, Default)]
pub struct AccountRequestAuthMaterial { pub api_key: Option<String>, pub api_key_id: Option<String>, pub account_scope: Option<String> }

pub struct AccountRequestAuthInput {
    pub provider_id: String,
    pub model_id: Option<String>,
    pub account_access: AccessInput,
    pub expected_account_scope: Option<String>,
    pub rejected_project_token_fingerprint: Option<String>,
    /// "model-request" | "off-peak" | "usage"
    pub reason: String,
}

/// Host-supplied account connection (the four option callbacks of the original service).
pub trait AccountAuthBackend: Send + Sync {
    fn resolve_current_account_access(&self, access: &ProviderAccountAccess) -> ServiceResult<Option<AccountAccess>>;
    fn load_oauth_token_set(&self, provider_id: &str) -> ServiceResult<Option<OAuthTokenSet>>;
    fn load_individual_plan_material(&self, provider_id: &str, family: &Family, rejected_fp: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>>;
    fn resolve_team_plan_material(&self, access: &AccountAccess, rejected_fp: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>>;
}

pub const SCOPE_INVALIDATED: &str = "project_token_scope_invalidated";
pub fn credential_unavailable(provider_id: &str) -> ServiceError {
    ServiceError::Invalid(format!("Account request credential is unavailable: {provider_id}"))
}
fn require_api_key(v: Option<&str>, provider_id: &str) -> ServiceResult<String> {
    let n = v.map(str::trim).unwrap_or("");
    if n.is_empty() { Err(credential_unavailable(provider_id)) } else { Ok(n.to_string()) }
}
fn nz(v: &Option<String>) -> Option<&str> { v.as_deref().map(str::trim).filter(|s| !s.is_empty()) }

pub struct AccountRequestAuthService { backend: Arc<dyn AccountAuthBackend> }

impl AccountRequestAuthService {
    pub fn new(backend: Arc<dyn AccountAuthBackend>) -> Self { Self { backend } }

    pub fn resolve_access_current(&self, access: &ProviderAccountAccess) -> ServiceResult<Option<AccountAccess>> {
        self.backend.resolve_current_account_access(access)
    }
    fn resolve_access(&self, a: &AccessInput) -> ServiceResult<Option<AccountAccess>> {
        match a { AccessInput::Provider(p) => self.backend.resolve_current_account_access(p), AccessInput::Account(x) => Ok(Some(x.clone())) }
    }

    pub fn assert_current(&self, provider_id: &str, access: &AccessInput) -> ServiceResult<()> {
        if self.resolve_access(access)?.is_none() { return Err(credential_unavailable(provider_id)); }
        Ok(())
    }

    fn scope(&self, a: &AccountAccess) -> ServiceResult<String> {
        let login = self.backend.load_oauth_token_set(a.family().oauth_provider_id())?;
        let access_token = login.as_ref().and_then(|l| nz(&l.access_token)).map(str::to_string)
            .ok_or_else(|| credential_unavailable(a.family().as_str()))?;
        let team = match a { AccountAccess::TeamCodingPlan { organization_id, project_id, product_id, .. } => serde_json::json!([organization_id, project_id, product_id]), _ => Value::Null };
        let jwt = login.as_ref().and_then(|l| nz(&l.zcode_jwt_token)).map(|s| Value::String(s.into())).unwrap_or(Value::Null);
        // JSON.stringify of the same array, so hashes match the Node implementation.
        let s = serde_json::to_string(&serde_json::json!([a.family().as_str(), a.plan_kind(), team, access_token, jwt])).unwrap();
        Ok(Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn resolve_current(&self, input: &AccountRequestAuthInput) -> ServiceResult<AccountRequestAuthMaterial> {
        let provider_id = input.provider_id.trim();
        let access = self.resolve_access(&input.account_access)?.ok_or_else(|| credential_unavailable(provider_id))?;
        if let AccountAccess::StartPlan { family } = &access {
            let ts = self.backend.load_oauth_token_set(family.oauth_provider_id())?;
            return Ok(AccountRequestAuthMaterial { api_key: Some(require_api_key(ts.as_ref().and_then(|t| t.zcode_jwt_token.as_deref()), provider_id)?), ..Default::default() });
        }
        let scoped = input.reason != "usage" || input.expected_account_scope.is_some();
        if input.rejected_project_token_fingerprint.is_some() && input.expected_account_scope.is_none() {
            return Err(ServiceError::Invalid(SCOPE_INVALIDATED.into()));
        }
        let account_scope = if scoped { Some(self.scope(&access)?) } else { None };
        if let Some(exp) = &input.expected_account_scope { if Some(exp) != account_scope.as_ref() { return Err(ServiceError::Invalid(SCOPE_INVALIDATED.into())); } }
        let rejected = input.rejected_project_token_fingerprint.as_deref();
        let material = match &access {
            AccountAccess::IndividualCodingPlan { family } => self.backend.load_individual_plan_material(provider_id, family, rejected)?,
            _ => self.backend.resolve_team_plan_material(&access, rejected)?,
        };
        if scoped {
            // re-check identity after the token exchange IO
            let latest = self.resolve_access(&input.account_access)?;
            match latest { Some(l) if Some(self.scope(&l)?) == account_scope => {} _ => return Err(ServiceError::Invalid(SCOPE_INVALIDATED.into())) }
        }
        Ok(AccountRequestAuthMaterial {
            api_key: Some(require_api_key(material.as_ref().map(|m| m.token.as_str()), provider_id)?),
            api_key_id: material.map(|m| m.api_key_id),
            account_scope: account_scope.filter(|s| !s.is_empty()),
        })
    }
}

// ---- usage quota authorization ----
fn env_val<'a>(env: &'a HashMap<String, String>, k: &str) -> Option<&'a str> { env.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) }
pub fn is_zai_coding_plan_provider_id(id: &str) -> bool { id.starts_with("account:zai-") }
pub fn account_provider_label(id: &str) -> &'static str {
    if id == "account:zai-individual-coding-plan" || id == "account:zai-start-plan" { "Z.ai - Coding Plan" } else { "BigModel - Coding Plan" }
}
pub fn bigmodel_quota_url(env: &HashMap<String, String>) -> String {
    let base = scoped_origin(env, "BIGMODEL_API_BASE_URL", "BIGMODEL_TEST_API_BASE_URL", "BIGMODEL_PRODUCTION_API_BASE_URL", "https://bigmodel.cn").unwrap_or("https://bigmodel.cn".into());
    format!("{base}/api/monitor/usage/quota/limit")
}
pub fn zai_quota_url(env: &HashMap<String, String>) -> String {
    let base = scoped_origin(env, "ZAI_BUSINESS_BASE_URL", "ZAI_TEST_BUSINESS_BASE_URL", "ZAI_PRODUCTION_BUSINESS_BASE_URL", "https://api.z.ai").unwrap_or("https://api.z.ai".into());
    format!("{base}/api/monitor/usage/quota/limit")
}
pub fn account_provider_quota_url(id: &str, env: &HashMap<String, String>) -> String {
    if is_zai_coding_plan_provider_id(id) { zai_quota_url(env) } else { bigmodel_quota_url(env) }
}

/// Fallback for non coding-plan providers (host-supplied API-key provider lookup).
pub type ApiAuthFallback = Box<dyn Fn(Option<&str>, bool) -> ServiceResult<Option<ResolvedAuth>> + Send + Sync>;

/// `UsageAuth` over the account request-auth service.
pub struct AccountUsageAuth {
    svc: AccountRequestAuthService,
    env: HashMap<String, String>,
    fallback: Option<ApiAuthFallback>,
}
impl AccountUsageAuth {
    pub fn new(svc: AccountRequestAuthService, env: HashMap<String, String>) -> Self { Self { svc, env, fallback: None } }
    pub fn with_fallback(mut self, f: ApiAuthFallback) -> Self { self.fallback = Some(f); self }
    pub fn service(&self) -> &AccountRequestAuthService { &self.svc }

    /// Start-plan usage authorization (`resolveStartPlanAuthorization`): Bearer-prefixed, errors become None.
    pub fn resolve_start_plan_authorization(&self, provider_id: &str, access: Option<&AccountAccess>) -> Option<(String, String, String)> {
        let a = access.filter(|a| a.plan_kind() == "start-plan")?;
        let auth = self.svc.resolve_current(&AccountRequestAuthInput {
            provider_id: provider_id.into(), model_id: None, account_access: AccessInput::Account(a.clone()),
            expected_account_scope: None, rejected_project_token_fingerprint: None, reason: "usage".into(),
        }).ok()?;
        let key = auth.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty())?.to_string();
        let authorization = if key.len() > 7 && key[..7].eq_ignore_ascii_case("bearer ") || key.to_ascii_lowercase().starts_with("bearer\t") { key } else { format!("Bearer {key}") };
        Some((authorization, provider_id.into(), account_provider_label(provider_id).into()))
    }
}

impl UsageAuth for AccountUsageAuth {
    fn resolve(&self, req: &AuthRequest) -> ServiceResult<Option<ResolvedAuth>> {
        let provider_id = req.preferred_provider_id.unwrap_or("").trim();
        let access = match req.account_access {
            None => None,
            Some(v) => match AccessInput::from_value(v) {
                Some(AccessInput::Account(a)) => Some(a),
                Some(AccessInput::Provider(p)) => self.svc.resolve_access_current(&p)?,
                None => None,
            },
        };
        if !provider_id.is_empty() && is_coding_plan_provider_id(provider_id) {
            let Some(access) = access else { return Ok(None) };
            let auth = self.svc.resolve_current(&AccountRequestAuthInput {
                provider_id: provider_id.into(), model_id: None, account_access: AccessInput::Account(access.clone()),
                expected_account_scope: None, rejected_project_token_fingerprint: None, reason: "usage".into(),
            })?;
            let authorization = auth.api_key.as_deref().map(str::trim).unwrap_or("").to_string();
            if authorization.is_empty() { return Ok(None); }
            let quota_url = env_val(&self.env, "ZCODE_BIGMODEL_USAGE_QUOTA_URL").or_else(|| env_val(&self.env, "BIGMODEL_USAGE_QUOTA_URL")).map(String::from)
                .unwrap_or_else(|| account_provider_quota_url(provider_id, &self.env));
            let team = match &access { AccountAccess::TeamCodingPlan { organization_id, project_id, family, .. } => Some(TeamContext { organization_id: organization_id.clone(), project_id: project_id.clone(), family: family.as_str().into() }), _ => None };
            return Ok(Some(ResolvedAuth { authorization, quota_url, team, provider_id: provider_id.into(), provider_name: account_provider_label(provider_id).into() }));
        }
        match &self.fallback {
            Some(f) => Ok(f(if provider_id.is_empty() { None } else { Some(provider_id) }, req.require_preferred_provider)?.map(|mut r| { r.team = None; r })),
            None => Ok(None),
        }
    }
}
