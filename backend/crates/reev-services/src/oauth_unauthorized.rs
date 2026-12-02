//! Port of oauthUnauthorizedRequest.ts: classifies a failed (401) request as belonging to the
//! current OAuth credential, and builds the host-private identity validation request.
use crate::credential::CredentialService;
use crate::oauth::{BIGMODEL, ZAI};
use crate::oauth_providers::{bigmodel_config, scoped_origin, zai_config};
use std::collections::HashMap;
use url::Url;

const BUSINESS_PREFIXES: [&str; 2] = ["/api/biz/", "/api/pay/"];

fn http_url(s: &str) -> Option<Url> {
    let u = Url::parse(s).ok()?;
    (u.scheme() == "http" || u.scheme() == "https").then_some(u)
}
fn load(c: &CredentialService, k: &str) -> Option<String> { c.load(k).ok().flatten() }

fn business_url(env: &HashMap<String, String>, provider: &str, path: &str) -> Option<String> {
    let base = if provider == BIGMODEL {
        scoped_origin(env, "BIGMODEL_API_BASE_URL", "BIGMODEL_TEST_API_BASE_URL", "BIGMODEL_PRODUCTION_API_BASE_URL", "https://bigmodel.cn").ok()?
    } else {
        scoped_origin(env, "ZAI_BUSINESS_BASE_URL", "ZAI_TEST_BUSINESS_BASE_URL", "ZAI_PRODUCTION_BUSINESS_BASE_URL", "https://api.z.ai").ok()?
    };
    Some(format!("{base}{path}"))
}

/// TS isOAuthBusinessRequest for an already-resolved provider.
pub fn is_oauth_business_request(url: &str, provider: Option<&str>, env: &HashMap<String, String>) -> bool {
    let Some(provider) = provider.filter(|p| *p == BIGMODEL || *p == ZAI) else { return false };
    let Some(req) = http_url(url) else { return false };
    for prefix in BUSINESS_PREFIXES {
        if let Some(exp) = business_url(env, provider, prefix).as_deref().and_then(http_url) {
            if req.origin() == exp.origin() && req.path().starts_with(exp.path()) { return true; }
        }
    }
    let userinfo = if provider == BIGMODEL { bigmodel_config(env).ok().map(|c| c.userinfo_url) } else { zai_config(env).ok().map(|c| c.userinfo_url) };
    match userinfo.as_deref().and_then(http_url) {
        Some(u) => req.origin() == u.origin() && req.path() == u.path(),
        None => false,
    }
}

pub fn is_current_oauth_business_credential_request(url: &str, authorization: Option<&str>, creds: &CredentialService, env: &HashMap<String, String>) -> bool {
    let auth = authorization.map(|a| a.trim()).unwrap_or("");
    if auth.is_empty() { return false; }
    let provider = load(creds, "oauth:active_provider");
    if !is_oauth_business_request(url, provider.as_deref(), env) { return false; }
    let p = provider.clone().unwrap_or_default();
    let token = load(creds, &format!("oauth:{p}:access_token")).map(|t| t.trim().to_string()).unwrap_or_default();
    if token.is_empty() || (auth != token && auth != format!("Bearer {token}")) { return false; }
    // the active provider may have been switched while reading the disk
    load(creds, "oauth:active_provider") == provider
}

/// TS isCurrentOAuthCredentialRequest: candidate check only; the service re-verifies in its queue.
pub fn is_current_oauth_credential_request(url: &str, authorization: Option<&str>, creds: &CredentialService, env: &HashMap<String, String>) -> bool {
    let auth = authorization.map(|a| a.trim()).unwrap_or("");
    if auth.is_empty() { return false; }
    let jwt = load(creds, "zcodejwttoken").map(|t| t.trim().to_string()).unwrap_or_default();
    if !jwt.is_empty() && auth == format!("Bearer {jwt}") { return true; }
    is_current_oauth_business_credential_request(url, authorization, creds, env)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessCredentialValidationRequest {
    pub url: String,
    pub authorization: String,
    pub empty_body_means_invalid: bool,
}

/// Host-private, read-only identity check material (never goes to RPC, config or logs).
pub fn resolve_oauth_business_credential_validation_request(url: &str, authorization: Option<&str>, creds: &CredentialService, env: &HashMap<String, String>) -> Option<BusinessCredentialValidationRequest> {
    let provider = load(creds, "oauth:active_provider")?;
    if provider != BIGMODEL && provider != ZAI { return None; }
    if !is_current_oauth_business_credential_request(url, authorization, creds, env) { return None; }
    if load(creds, "oauth:active_provider").as_deref() != Some(provider.as_str()) { return None; }
    let target = http_url(&business_url(env, &provider, "/api/biz/customer/getCustomerInfo")?)?;
    let raw = authorization?.trim();
    // strip a leading /^Bearer\s+/i
    let token = if raw.len() > 6 && raw[..6].eq_ignore_ascii_case("bearer") && raw[6..].starts_with(char::is_whitespace) { raw[6..].trim_start() } else { raw };
    Some(BusinessCredentialValidationRequest { url: target.to_string(), authorization: token.to_string(), empty_body_means_invalid: provider == BIGMODEL })
}

// ---------- oauthProviderLogout.ts ----------

/// TS createOAuthProviderLogoutHandler: deletes the account's individual coding plan API key and
/// refreshes account providers with reason `oauth-logout:<provider>`.
pub fn create_oauth_provider_logout_handler(
    creds: std::sync::Arc<CredentialService>,
    refresh_account_providers: Option<std::sync::Arc<dyn Fn(&str) -> crate::ServiceResult<()> + Send + Sync>>,
) -> crate::oauth::ProviderLogoutFn {
    std::sync::Arc::new(move |provider: &str, identity: Option<&str>| {
        let coding_plan = match provider {
            ZAI => "account:zai-individual-coding-plan",
            BIGMODEL => "account:bigmodel-individual-coding-plan",
            _ => return Ok(()),
        };
        if let Some(id) = identity.filter(|i| !i.trim().is_empty()) {
            let key = crate::model_provider::account_provider_credential_key(&crate::model_provider::AccountProviderCredentialScope::IndividualCodingPlan {
                provider_id: coding_plan.to_string(), account_identity: id.to_string(),
            }).map_err(crate::ServiceError::Invalid)?;
            creds.delete(&key)?;
        }
        match &refresh_account_providers { Some(f) => f(&format!("oauth-logout:{provider}")), None => Ok(()) }
    })
}
