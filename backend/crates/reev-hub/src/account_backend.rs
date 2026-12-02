//! `AccountAuthBackend` over the settings services (Z.AI / BigModel login tokens, stored user profile id,
//! provider-family connection selections) and the project-access-token client.
//! Ported from services/src/node.ts (accountRequestAuthService wiring).
use reev_services::account_auth::{AccountAccess, AccountAuthBackend, Family, OAuthTokenSet, ProjectAccessTokenMaterial, ProviderAccountAccess};
use reev_services::oauth_providers::HttpClient;
use reev_services::project_token::{self, IndividualPlanInput, LocationStore, ProjectTokenClient};
use reev_services::rpc::Services;
use reev_services::ServiceResult;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub struct OAuthStoreBackend {
    services: Arc<Services>,
    client: Arc<ProjectTokenClient>,
    env: HashMap<String, String>,
}

impl OAuthStoreBackend {
    pub fn new(services: Arc<Services>) -> Self {
        Self::with_http(services, Arc::new(reev_services::http_ureq::UreqClient::default()), std::env::vars().collect())
    }
    pub fn with_http(services: Arc<Services>, http: Arc<dyn HttpClient>, env: HashMap<String, String>) -> Self {
        let store: Arc<dyn LocationStore> = services.credentials.clone();
        Self { client: Arc::new(ProjectTokenClient::new(http, Some(store))), services, env }
    }
    /// Call on logout / account switch (`invalidateProjectTokens`).
    pub fn invalidate_project_tokens(&self) { self.client.clear(); }
    pub fn project_client(&self) -> Arc<ProjectTokenClient> { self.client.clone() }

    /// Stored OAuth user profile id (`oauthCredentialRepo.loadUserProfile(...).id`).
    fn account_identity(&self, family: &Family) -> ServiceResult<Option<String>> {
        let raw = self.services.credentials.load(&format!("oauth:{}:user_info", family.oauth_provider_id()))?;
        Ok(raw.and_then(|r| serde_json::from_str::<Value>(&r).ok()).and_then(|v| v.get("id").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(String::from)))
    }
}

impl AccountAuthBackend for OAuthStoreBackend {
    fn resolve_current_account_access(&self, access: &ProviderAccountAccess) -> ServiceResult<Option<AccountAccess>> {
        let settings = self.services.settings.get()?;
        project_token::resolve_current_account_access(access, &settings, &|f| self.account_identity(f))
    }
    fn load_oauth_token_set(&self, provider_id: &str) -> ServiceResult<Option<OAuthTokenSet>> {
        Ok(self.services.oauth.load_token_set(provider_id)?.map(|t| OAuthTokenSet {
            access_token: Some(t.access_token),
            zcode_jwt_token: t.zcode_jwt_token,
        }))
    }
    fn load_individual_plan_material(&self, _provider_id: &str, family: &Family, rejected_fp: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
        let Some(identity) = self.account_identity(family)? else { return Ok(None) };
        project_token::load_coding_plan_material(
            &self.client, &self.env,
            &|f| Ok(self.services.oauth.load_token_set(f.oauth_provider_id())?.map(|t| t.access_token)),
            &IndividualPlanInput { family, account_identity: &identity, rejected_fingerprint: rejected_fp },
        )
    }
    fn resolve_team_plan_material(&self, access: &AccountAccess, rejected_fp: Option<&str>) -> ServiceResult<Option<ProjectAccessTokenMaterial>> {
        let Some(identity) = self.account_identity(access.family())? else { return Ok(None) };
        project_token::resolve_team_plan_material(&self.client, &self.env, &self.services.credentials, access, &identity, rejected_fp)
    }
}
