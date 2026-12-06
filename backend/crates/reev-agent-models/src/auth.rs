//! Auth headers: API keys and OAuth tokens held by the settings/credential services.
use crate::types::*;
use serde_json::Value;
use std::sync::Arc;

pub trait AuthSource: Send + Sync {
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError>;
    /// Called once after a 401/403, and never more than once per turn. Says what happened, because the three
    /// outcomes lead somewhere different: a renewal means the request is worth one more try, a refusal is a real
    /// loss of entitlement, and an unreachable refresh endpoint is neither and must not sign anyone out.
    fn renew(&self) -> Renewal { Renewal::None }
}

/// What came back from trying to renew a credential after a 401/403.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renewal {
    /// New credentials are in place: send the request once more.
    Renewed,
    /// The provider answered and refused. The sign-in really is gone.
    Refused,
    /// We never got an answer - the refresh endpoint was unreachable, or the token store failed. Not an
    /// entitlement failure: the account stays signed in.
    Unreachable,
    /// There is nothing to renew (a plain API key, a credential that cannot refresh).
    None,
}

fn nonblank(k: &str) -> Result<(), ModelError> {
    if k.trim().is_empty() { Err(ModelError::Config("API key is empty".into())) } else { Ok(()) }
}
fn standard(api: ApiType, token: &str, bearer_only: bool) -> Vec<(String, String)> {
    let mut h = vec![];
    match api {
        ApiType::AnthropicMessages => {
            if !bearer_only { h.push(("x-api-key".into(), token.into())); }
            h.push(("authorization".into(), format!("Bearer {token}")));
            h.push(("anthropic-version".into(), crate::anthropic::ANTHROPIC_VERSION.into()));
        }
        ApiType::GoogleLive => h.push(("x-goog-api-key".into(), token.into())),
        _ => h.push(("authorization".into(), format!("Bearer {token}"))),
    }
    h
}

/// Plain API key (`access.type` = `api-key` / `zhipu-coding-plan-api-key`).
pub struct StaticKey(pub String);
impl AuthSource for StaticKey {
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError> {
        nonblank(&self.0)?;
        Ok(standard(api, self.0.trim(), false))
    }
}

/// Source of OAuth access tokens. Implemented for `OAuthService` and for the whole `Services` registry, so the host
/// can pass `Arc<Services>` (no change to reev-services needed) or an `Arc<OAuthService>`.
pub trait TokenSource: Send + Sync {
    fn access_token(&self, provider: &str) -> Result<Option<String>, String>;
    fn refresh(&self, provider: &str) -> bool;
    /// Renew now and say why it failed. The default cannot tell a refusal from an unreachable endpoint; a source
    /// that can tell overrides it.
    fn renew(&self, provider: &str) -> Renewal { if self.refresh(provider) { Renewal::Renewed } else { Renewal::Refused } }
    /// Extra identity headers for the session (e.g. `chatgpt-account-id`), if the auth backend knows them.
    fn extra_headers(&self, _provider: &str) -> Vec<(String, String)> { vec![] }
}
/// The renewal dispatch for a host that owns two token sources: the side that holds the credential decides. Kept here,
/// next to the trait, so the three-way answer can be tested without a live registry - the trait default can only say
/// Renewed or Refused, and that is what signs an account out when a token endpoint has a bad minute.
pub fn renew_dispatch(ours: bool, auth: &dyn TokenSource, services: &dyn TokenSource, provider: &str) -> Renewal {
    if ours { auth.renew(provider) } else { services.renew(provider) }
}

impl TokenSource for reev_services::oauth::OAuthService {
    fn access_token(&self, provider: &str) -> Result<Option<String>, String> {
        self.load_token_set(provider).map(|o| o.map(|t| t.access_token)).map_err(|e| e.to_string())
    }
    fn refresh(&self, provider: &str) -> bool { self.refresh_token(Some(provider)).is_ok() }
    /// `ServiceError::Network` is the refresh endpoint never answering (transport, non-2xx, unparseable body); every
    /// other error is the provider refusing the refresh token itself.
    fn renew(&self, provider: &str) -> Renewal {
        match self.refresh_token(Some(provider)) {
            Ok(()) => Renewal::Renewed,
            Err(reev_services::error::ServiceError::Network(_)) => Renewal::Unreachable,
            Err(_) => Renewal::Refused,
        }
    }
}
impl TokenSource for reev_services::rpc::Services {
    fn access_token(&self, provider: &str) -> Result<Option<String>, String> { self.oauth.access_token(provider) }
    fn refresh(&self, provider: &str) -> bool { self.oauth.refresh(provider) }
    fn renew(&self, provider: &str) -> Renewal { self.oauth.renew(provider) }
}

/// `access.type` = `zhipu-account`: bearer access token from the OAuth session store, refreshed on 401.
pub struct OAuthAuth {
    /// `chatgpt-account`: adds the Codex-backend headers (originator, OpenAI-Beta, chatgpt-account-id).
    pub codex: bool,
    pub service: Arc<dyn TokenSource>,
    pub provider: String,
}
impl AuthSource for OAuthAuth {
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError> {
        let tok = self.service.access_token(&self.provider).map_err(|e| ModelError::Config(format!("oauth: {e}")))?
            .ok_or_else(|| ModelError::Auth { status: 401, message: format!("not signed in to {}", self.provider) })?;
        nonblank(&tok)?;
        let mut h = standard(api, tok.trim(), true);
        if self.codex {
            h.push(("originator".into(), "codex_cli_rs".into()));
            h.push(("OpenAI-Beta".into(), "responses=experimental".into()));
            let mut extra = self.service.extra_headers(&self.provider);
            if !extra.iter().any(|(k, _)| k.eq_ignore_ascii_case("chatgpt-account-id")) {
                if let Some(id) = chatgpt_account_id(tok.trim()) { extra.push(("chatgpt-account-id".into(), id)); }
            }
            h.extend(extra);
        }
        Ok(h)
    }
    fn renew(&self) -> Renewal { self.service.renew(&self.provider) }
}

/// `access.type` = `token-source`: any credential held by the host's token source under `accountType` (an OAuth
/// session key like `github-copilot`, or `secret:<name>` for a vault API key). `bearer` sends `Authorization: Bearer`
/// everywhere; otherwise Anthropic-protocol providers get `x-api-key`.
pub struct TokenSourceAuth { pub service: Arc<dyn TokenSource>, pub key: String, pub bearer: bool, pub refreshable: bool }
impl AuthSource for TokenSourceAuth {
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError> {
        if self.key == "none" { return Ok(vec![]); } // keyless local endpoints
        let tok = self.service.access_token(&self.key).map_err(|e| ModelError::Config(format!("credential: {e}")))?
            .ok_or_else(|| ModelError::Auth { status: 401, message: format!("no credential for {} (sign in or save the API key)", self.key) })?;
        nonblank(&tok)?;
        Ok(standard(api, tok.trim(), self.bearer))
    }
    fn renew(&self) -> Renewal { if self.refreshable { self.service.renew(&self.key) } else { Renewal::None } }
}

/// `chatgpt_account_id` claim of a ChatGPT OAuth access token (JWT; payload is not verified, only read).
pub fn chatgpt_account_id(jwt: &str) -> Option<String> {
    use base64::Engine;
    let payload = jwt.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    v["https://api.openai.com/auth"]["chatgpt_account_id"].as_str().map(String::from)
}

/// Build the endpoint + auth for a provider rule (`{providerId, config:{api:{type,baseUrl,headers}, access:{type,apiKey,accountType}}}`)
/// as stored by `ProviderConfigService`. API keys are read from the rule itself (the settings service keeps them there).
pub fn from_provider_rule(rule: &Value, model_id: &str, oauth: Option<Arc<dyn TokenSource>>) -> Result<(ModelEndpoint, Arc<dyn AuthSource>), ModelError> {
    let cfg = &rule["config"];
    let api_type = cfg["api"]["type"].as_str().and_then(ApiType::parse)
        .ok_or_else(|| ModelError::Config(format!("unsupported or missing api.type: {}", cfg["api"]["type"])))?;
    let base_url = cfg["api"]["baseUrl"].as_str().filter(|s| !s.trim().is_empty())
        .ok_or_else(|| ModelError::Config("provider has no api.baseUrl".into()))?.to_string();
    let headers = cfg["api"]["headers"].as_object().map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect()).unwrap_or_default();
    let auth: Arc<dyn AuthSource> = match cfg["access"]["type"].as_str() {
        Some("chatgpt-account") => {
            let acct = cfg["access"]["accountType"].as_str().unwrap_or("chatgpt").to_string();
            Arc::new(OAuthAuth { codex: true, service: oauth.ok_or_else(|| ModelError::Config("chatgpt-account provider needs the OAuth/token source".into()))?, provider: acct })
        }
        Some("zhipu-account") => {
            let acct = cfg["access"]["accountType"].as_str().unwrap_or("zai").to_string();
            Arc::new(OAuthAuth { codex: false, service: oauth.ok_or_else(|| ModelError::Config("zhipu-account provider needs the OAuth service".into()))?, provider: acct })
        }
        Some("token-source") => {
            let key = cfg["access"]["accountType"].as_str().filter(|k| !k.is_empty()).ok_or_else(|| ModelError::Config("token-source needs access.accountType".into()))?.to_string();
            let service = oauth.ok_or_else(|| ModelError::Config("token-source provider needs the token source".into()))?;
            if cfg["access"]["codex"] == true {
                Arc::new(OAuthAuth { codex: true, service, provider: key })
            } else {
                Arc::new(TokenSourceAuth { service, refreshable: !key.starts_with("secret:"), bearer: cfg["access"]["bearer"].as_bool().unwrap_or(true), key })
            }
        }
        Some("api-key") | Some("zhipu-coding-plan-api-key") => Arc::new(StaticKey(cfg["access"]["apiKey"].as_str().unwrap_or("").to_string())),
        other => return Err(ModelError::Config(format!("unsupported access type {other:?}; the accepted set is {}", crate::directory::ACCESS_TYPES.join(", ")))),
    };
    let mut headers: Vec<(String, String)> = headers;
    // Google Live: opt in to AUDIO + transcription for every turn (default off: TEXT first, automatic fallback).
    if api_type == ApiType::GoogleLive && cfg["api"]["audioTranscription"] == true { headers.push((crate::live::FORCE_TRANSCRIBE_HEADER.into(), "1".into())); }
    Ok((ModelEndpoint { api_type, base_url, model_id: model_id.into(), headers }, auth))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[allow(dead_code)]
    fn coercions(s: Arc<reev_services::rpc::Services>, o: Arc<reev_services::oauth::OAuthService>) -> (Arc<dyn TokenSource>, Arc<dyn TokenSource>) { (s, o) }
    #[test]
    fn jwt_account_id_and_codex_headers() {
        use base64::Engine;
        let e = base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let jwt = format!("{}.{}.sig", e.encode("{}"), e.encode(r#"{"https://api.openai.com/auth":{"chatgpt_account_id":"acct-1"}}"#));
        assert_eq!(chatgpt_account_id(&jwt).as_deref(), Some("acct-1"));
        struct T(String);
        impl TokenSource for T { fn access_token(&self, _: &str) -> Result<Option<String>, String> { Ok(Some(self.0.clone())) } fn refresh(&self, _: &str) -> bool { false } }
        let a = OAuthAuth { codex: true, service: Arc::new(T(jwt)), provider: "chatgpt".into() };
        let h = a.headers(ApiType::OpenAiResponses).unwrap();
        assert!(h.contains(&("chatgpt-account-id".to_string(), "acct-1".to_string())));
        assert!(h.contains(&("OpenAI-Beta".to_string(), "responses=experimental".to_string())));
        assert!(h.iter().any(|(k, v)| k == "authorization" && v.starts_with("Bearer ")));
    }
    #[test]
    fn headers_per_api() {
        let h = StaticKey("k".into()).headers(ApiType::AnthropicMessages).unwrap();
        assert!(h.contains(&("x-api-key".into(), "k".into())) && h.iter().any(|(k, _)| k == "anthropic-version"));
        let h = StaticKey("k".into()).headers(ApiType::OpenAiChat).unwrap();
        assert_eq!(h, vec![("authorization".to_string(), "Bearer k".to_string())]);
        assert!(StaticKey(" ".into()).headers(ApiType::OpenAiChat).is_err());
    }
    #[test]
    fn rule_to_endpoint() {
        let r = json!({"providerId":"p","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://api.z.ai/api/paas/v4","headers":{"X-A":"1"}},"access":{"type":"api-key","apiKey":"sk"}}});
        let (e, a) = from_provider_rule(&r, "GLM-5.3", None).unwrap();
        assert_eq!(e.api_type, ApiType::OpenAiChat);
        assert_eq!(e.headers, vec![("X-A".to_string(), "1".to_string())]);
        assert!(a.headers(e.api_type).is_ok());
        let acct = json!({"config":{"api":{"type":"anthropic-messages","baseUrl":"https://x"},"access":{"type":"zhipu-account","accountType":"zai"}}});
        assert!(from_provider_rule(&acct, "m", None).is_err());
    }
}

/// Per-request credentials from `modelSelection.requestAuth` (`{apiKey?, apiKeyId?, accountScope?, headers?}`).
/// Lives only for the one request: never stored, never logged. `apiKey` replaces the provider's stored credential
/// (the stored source is not consulted, so no token refresh happens); `headers` are added on top and win on name clashes.
pub struct RequestAuth { key: Option<String>, headers: Vec<(String, String)>, base: Arc<dyn AuthSource> }
impl RequestAuth {
    /// Reads and removes `requestAuth` from the selection so it can never reach a log, the directory lookup or the wire.
    pub fn take(selection: &mut Value) -> Option<Value> { selection.as_object_mut().and_then(|m| m.remove("requestAuth")).filter(Value::is_object) }
    pub fn new(spec: &Value, base: Arc<dyn AuthSource>) -> Result<Self, ModelError> {
        let key = match spec.get("apiKey") {
            None | Some(Value::Null) => None,
            Some(Value::String(k)) if !k.trim().is_empty() => Some(k.trim().to_string()),
            _ => return Err(ModelError::Config("requestAuth.apiKey must be a non-empty string".into())),
        };
        let mut headers = vec![];
        if let Some(h) = spec.get("headers").filter(|h| !h.is_null()) {
            for (k, v) in h.as_object().ok_or_else(|| ModelError::Config("requestAuth.headers must be an object".into()))? {
                let v = v.as_str().ok_or_else(|| ModelError::Config("requestAuth.headers values must be strings".into()))?;
                if k.is_empty() || k.contains(|c: char| c.is_whitespace() || c == ':' ) || v.contains(['\r', '\n']) { return Err(ModelError::Config("requestAuth.headers has an invalid header".into())); }
                headers.push((k.clone(), v.to_string()));
            }
        }
        Ok(Self { key, headers, base })
    }
    /// Every secret string in this auth, for redacting error text.
    pub fn secrets(&self) -> Vec<String> {
        let mut s: Vec<String> = self.key.iter().cloned().collect();
        s.extend(self.headers.iter().map(|(_, v)| v.clone()));
        s.retain(|x| x.len() >= 6);
        s
    }
}
impl AuthSource for RequestAuth {
    /// The request's own key never refreshes; without one, the stored credential does, as it would have without
    /// the request auth.
    fn renew(&self) -> Renewal { if self.key.is_some() { Renewal::None } else { self.base.renew() } }
    fn headers(&self, api: ApiType) -> Result<Vec<(String, String)>, ModelError> {
        let mut h = match &self.key { Some(k) => StaticKey(k.clone()).headers(api)?, None => self.base.headers(api)? };
        for (k, v) in &self.headers {
            h.retain(|(x, _)| !x.eq_ignore_ascii_case(k));
            h.push((k.clone(), v.clone()));
        }
        Ok(h)
    }
}
/// Replace every secret in `text` with `***`.
pub fn redact_secrets(text: &str, secrets: &[String]) -> String {
    let mut t = text.to_string();
    for s in secrets { if !s.is_empty() { t = t.replace(s.as_str(), "***"); } }
    t
}
/// Same error with secrets masked in its text (kind, status and retry-after are kept).
pub fn redact_error(e: ModelError, secrets: &[String]) -> ModelError {
    let r = |m: String| redact_secrets(&m, secrets);
    match e {
        ModelError::Auth { status, message } => ModelError::Auth { status, message: r(message) },
        ModelError::RateLimited { message, retry_after } => ModelError::RateLimited { message: r(message), retry_after },
        ModelError::ContextOverflow(m) => ModelError::ContextOverflow(r(m)),
        ModelError::Unavailable { status, message, retry_after } => ModelError::Unavailable { status, message: r(message), retry_after },
        ModelError::BadRequest { status, message } => ModelError::BadRequest { status, message: r(message) },
        ModelError::Gate { code, message } => ModelError::Gate { code, message: r(message) },
        ModelError::Network(m) => ModelError::Network(r(m)),
        ModelError::Stream(m) => ModelError::Stream(r(m)),
        ModelError::Config(m) => ModelError::Config(r(m)),
        ModelError::InvalidOption { code, message } => ModelError::InvalidOption { code, message: r(message) },
        ModelError::RenewalUnreachable { message } => ModelError::RenewalUnreachable { message: r(message) },
        ModelError::Cancelled => ModelError::Cancelled,
    }
}

#[cfg(test)]
mod access_type_agreement {
    use super::from_provider_rule;
    use crate::directory::ACCESS_TYPES;
    use serde_json::json;

    /// One list, two consumers: every `access.type` a rule may carry (directory::ACCESS_TYPES) has to
    /// be handled by `from_provider_rule`. A type added to the list and not to the match fails here,
    /// naming the string, instead of producing a provider that validates and then dies at call time.
    #[test]
    fn every_accepted_access_type_is_handled_by_the_auth_builder() {
        for t in ACCESS_TYPES {
            let rule = json!({"providerId": "p", "config": {"api": {"type": "openai-chat-completions", "baseUrl": "https://api.example.com/v1"},
                "access": {"type": t, "apiKey": "k", "accountType": "acct"}}});
            let err = match from_provider_rule(&rule, "m", None) {
                Ok(_) => continue,
                Err(e) => e.to_string(),
            };
            assert!(!err.contains("unsupported access type"), "access.type {t:?} is in ACCESS_TYPES but the auth builder does not handle it: {err}");
        }
    }
}
