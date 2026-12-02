//! "Sign in with ChatGPT" (official open-source token-sharing flow).
//!
//! Flow: OAuth 2.0 authorization code + PKCE(S256) + OIDC against auth.openai.com with a loopback redirect
//! (`http://127.0.0.1:<port>/auth/callback`). First sign-in registers a user-owned client with
//! `client_id=dynamic_agent_client`; the callback returns the issued `client_id`, which is reused afterwards.
//! Inference goes to the public Responses API (`https://api.openai.com/v1/responses`, store=false, stream=true)
//! with the access token as Bearer. No client secret, no API key.
use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::jwt::{self, IdentityClaims};
use crate::token::{AccountInfo, TokenSet};
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PROVIDER_KEY: &str = "chatgpt";
pub const DYNAMIC_CLIENT_ID: &str = "dynamic_agent_client";
pub const SCOPE_PLAN_USAGE: &str = "chatgpt.tokens.use.direct";
pub const SCOPES: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";

#[derive(Debug, Clone)]
pub struct ChatGptConfig {
    pub issuer: String,
    /// Also the OAuth `resource` parameter.
    pub api_base: String,
    /// Shown to the user on the consent screen. Use the real app name ("REEV"), consistently.
    pub agent_name: String,
    /// `urn:uuid:...` generated ONCE per install (hub) and persisted. See `util::new_host_id`.
    pub host_id: String,
}

impl ChatGptConfig {
    pub fn new(agent_name: &str, host_id: &str) -> Self {
        ChatGptConfig {
            issuer: "https://auth.openai.com".into(),
            api_base: "https://api.openai.com/v1".into(),
            agent_name: agent_name.into(),
            host_id: host_id.into(),
        }
    }
}

/// Which registration this sign-in uses.
#[derive(Debug, Clone)]
pub enum Registration {
    /// First time for this ChatGPT account (or "add another account").
    New,
    /// Re-authorize an existing registration. Never send agent_name_hint here.
    Existing { client_id: String, id_token_hint: Option<String>, login_hint: Option<String> },
}

/// State of one in-flight browser sign-in. Serializable so the hub can hold it between
/// "start" (returns URL to the app) and "complete" (app posts back the callback URL).
/// Contains the PKCE verifier: keep server-side, short-lived, never log.
#[derive(Clone, Serialize, Deserialize)]
pub struct PendingAuth {
    pub authorize_url: String,
    pub redirect_uri: String,
    pub state: String,
    pub nonce: String,
    pub verifier: String,
    /// Set for re-authorization; None for new registration (issued id arrives on the callback).
    pub client_id: Option<String>,
}

impl std::fmt::Debug for PendingAuth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingAuth").field("redirect_uri", &self.redirect_uri).field("client_id", &self.client_id).finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelInfo {
    pub slug: String,
    pub display_name: String,
    pub context_window: Option<u64>,
    pub reasoning_efforts: Vec<String>,
    pub input_modalities: Vec<String>,
}

pub struct ChatGpt {
    pub cfg: ChatGptConfig,
    pub http: Http,
}

impl ChatGpt {
    pub fn new(cfg: ChatGptConfig) -> Self {
        let ua = format!("{}/reev-agent-auth", cfg.agent_name);
        ChatGpt { http: Http::new(&ua), cfg }
    }

    pub fn token_url(&self) -> String {
        format!("{}/api/accounts/oauth/token", self.cfg.issuer)
    }

    /// Build the authorization URL. `redirect_uri` must be `http://127.0.0.1:<port>/auth/callback`
    /// (not `localhost`, path must be exactly `/auth/callback`; only the port may vary).
    pub fn begin(&self, reg: &Registration, redirect_uri: &str) -> Result<PendingAuth> {
        if !redirect_uri.starts_with("http://127.0.0.1:") || !redirect_uri.ends_with("/auth/callback") {
            return Err(AuthError::Protocol("redirect_uri must be http://127.0.0.1:<port>/auth/callback".into()));
        }
        let verifier = random_token();
        let challenge = b64url(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref());
        let state = random_token();
        let nonce = random_token();
        let mut p: Vec<(&str, String)> = vec![];
        let client_id = match reg {
            Registration::New => {
                p.push(("client_id", DYNAMIC_CLIENT_ID.into()));
                p.push(("agent_name_hint", self.cfg.agent_name.clone()));
                None
            }
            Registration::Existing { client_id, id_token_hint, login_hint } => {
                p.push(("client_id", client_id.clone()));
                if let Some(h) = id_token_hint {
                    p.push(("id_token_hint", h.clone()));
                }
                if let Some(h) = login_hint {
                    p.push(("login_hint", h.clone()));
                }
                Some(client_id.clone())
            }
        };
        p.push(("ext_agent_host_id", self.cfg.host_id.clone()));
        p.push(("response_type", "code".into()));
        p.push(("redirect_uri", redirect_uri.into()));
        p.push(("scope", SCOPES.into()));
        p.push(("resource", self.cfg.api_base.clone()));
        p.push(("state", state.clone()));
        p.push(("nonce", nonce.clone()));
        p.push(("code_challenge_method", "S256".into()));
        p.push(("code_challenge", challenge));
        let refs: Vec<(&str, &str)> = p.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Ok(PendingAuth {
            authorize_url: format!("{}/api/accounts/authorize?{}", self.cfg.issuer, build_query(&refs)),
            redirect_uri: redirect_uri.into(),
            state,
            nonce,
            verifier,
            client_id,
        })
    }

    /// Finish the sign-in from the callback. `callback` can be the full redirected URL, its query string,
    /// or what the loopback listener captured. Validates state, exchanges the code, verifies the ID token.
    /// If the plan-usage scope was not granted the sign-in is still returned: check `plan_usage_granted`.
    pub fn complete(&self, pending: &PendingAuth, callback: &str) -> Result<TokenSet> {
        let q = parse_query(callback);
        if let Some(err) = query_get(&q, "error") {
            let desc = query_get(&q, "error_description").unwrap_or("");
            // Do not trust the error unless state matches, but never exchange anything either way.
            return Err(AuthError::Denied(format!("{err} {desc}").trim().to_string()));
        }
        if query_get(&q, "state") != Some(pending.state.as_str()) {
            return Err(AuthError::State("state mismatch".into()));
        }
        let code = query_get(&q, "code").ok_or_else(|| AuthError::State("missing code".into()))?;
        let cb_client = query_get(&q, "client_id");
        let client_id = match (&pending.client_id, cb_client) {
            (Some(saved), Some(c)) if saved != c => {
                return Err(AuthError::State("callback client_id differs from this connection".into()))
            }
            (Some(saved), _) => saved.clone(),
            (None, Some(c)) if c != DYNAMIC_CLIENT_ID && !c.is_empty() => c.to_string(),
            _ => return Err(AuthError::State("registration did not return a client_id".into())),
        };
        let resp = self.http.json(
            "POST",
            &self.token_url(),
            &[],
            Body::Form(&[
                ("grant_type", "authorization_code"),
                ("client_id", &client_id),
                ("code", code),
                ("code_verifier", &pending.verifier),
                ("redirect_uri", &pending.redirect_uri),
                ("resource", &self.cfg.api_base),
            ]),
        )?;
        let id_token = resp
            .get("id_token")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AuthError::IdToken("no id_token returned".into()))?;
        let ident = jwt::verify_id_token(
            &self.http,
            &format!("{}/.well-known/jwks.json", self.cfg.issuer),
            id_token,
            &self.cfg.issuer,
            &client_id,
            Some(&pending.nonce),
        )?;
        let mut extra = BTreeMap::new();
        extra.insert("ext_agent_host_id".to_string(), self.cfg.host_id.clone());
        let mut t = token_set_from(&resp, &client_id, None, &ident)?;
        t.extra = extra;
        Ok(t)
    }

    pub fn plan_usage_granted(t: &TokenSet) -> bool {
        t.has_scope(SCOPE_PLAN_USAGE)
    }

    /// Refresh. The refresh token ROTATES: persist the returned set before using it.
    /// Serialize refreshes per account (see `AuthManager`).
    pub fn refresh(&self, old: &TokenSet) -> Result<TokenSet> {
        let rt = old.refresh_token.as_deref().ok_or_else(|| AuthError::SignInExpired("no refresh token".into()))?;
        let cid = old.client_id.as_deref().ok_or_else(|| AuthError::SignInExpired("no client id".into()))?;
        let r = self.http.request(
            "POST",
            &self.token_url(),
            &[],
            Body::Form(&[("grant_type", "refresh_token"), ("client_id", cid), ("refresh_token", rt), ("resource", &self.cfg.api_base)]),
        )?;
        if !(200..300).contains(&r.status) {
            return Err(classify_refresh_failure(r.status, &r.body));
        }
        let resp: serde_json::Value = serde_json::from_str(&r.body).map_err(|e| AuthError::Protocol(e.to_string()))?;
        let ident = IdentityClaims {
            subject: old.account.subject.clone().unwrap_or_default(),
            email: old.account.email.clone(),
            account_id: old.account.account_id.clone(),
        };
        let mut t = token_set_from(&resp, cid, Some(old), &ident)?;
        t.extra = old.extra.clone();
        Ok(t)
    }

    /// Revoke the refresh token (sign out). Endpoint from OIDC discovery, with the known default as fallback.
    pub fn revoke(&self, t: &TokenSet) -> Result<()> {
        let (Some(rt), Some(cid)) = (t.refresh_token.as_deref(), t.client_id.as_deref()) else { return Ok(()) };
        let url = self
            .http
            .json("GET", &format!("{}/.well-known/openid-configuration", self.cfg.issuer), &[], Body::None)
            .ok()
            .and_then(|d| d.get("revocation_endpoint").and_then(|v| v.as_str()).map(String::from))
            .unwrap_or_else(|| format!("{}/api/accounts/oauth/revoke", self.cfg.issuer));
        self.http.request_ok(
            "POST",
            &url,
            &[],
            Body::Form(&[("token", rt), ("token_type_hint", "refresh_token"), ("client_id", cid)]),
        )?;
        Ok(())
    }

    /// Models visible to this account (`visibility == "list"`, server order preserved).
    pub fn list_models(&self, access_token: &str) -> Result<Vec<ModelInfo>> {
        let auth = format!("Bearer {access_token}");
        let v = self.http.json("GET", &format!("{}/models", self.cfg.api_base), &[("Authorization", &auth)], Body::None)?;
        let arr = v.get("models").and_then(|m| m.as_array()).ok_or_else(|| AuthError::Protocol("no models array".into()))?;
        let strs = |x: Option<&serde_json::Value>, key: Option<&str>| -> Vec<String> {
            x.and_then(|a| a.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|i| match key {
                            Some(k) => i.get(k).and_then(|s| s.as_str()),
                            None => i.as_str(),
                        })
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default()
        };
        Ok(arr
            .iter()
            .filter(|m| m.get("visibility").and_then(|v| v.as_str()) == Some("list"))
            .filter_map(|m| {
                Some(ModelInfo {
                    slug: m.get("slug")?.as_str()?.to_string(),
                    display_name: m.get("display_name").and_then(|v| v.as_str()).unwrap_or_else(|| m["slug"].as_str().unwrap_or("")).to_string(),
                    context_window: m.get("context_window").and_then(|v| v.as_u64()),
                    reasoning_efforts: strs(m.get("supported_reasoning_levels"), Some("effort")),
                    input_modalities: strs(m.get("input_modalities"), None),
                })
            })
            .collect())
    }
}

fn classify_refresh_failure(status: u16, body: &str) -> AuthError {
    let code = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("error").and_then(|e| e.as_str().map(String::from).or_else(|| e.get("code").and_then(|c| c.as_str()).map(String::from))))
        .unwrap_or_default();
    const DEAD: [&str; 6] = ["invalid_grant", "invalid_refresh_token", "token_expired", "refresh_token_expired", "refresh_token_invalidated", "refresh_token_reused"];
    if DEAD.contains(&code.as_str()) {
        AuthError::SignInExpired(code)
    } else {
        // Includes invalid_client and 5xx: do not erase credentials.
        AuthError::Http { status, body: truncate(body, 300) }
    }
}

fn token_set_from(resp: &serde_json::Value, client_id: &str, old: Option<&TokenSet>, ident: &IdentityClaims) -> Result<TokenSet> {
    let s = |k: &str| resp.get(k).and_then(|v| v.as_str()).map(String::from);
    let access = s("access_token").ok_or_else(|| AuthError::Protocol("no access_token".into()))?;
    let expires_in = resp.get("expires_in").and_then(|v| v.as_u64()).unwrap_or(3600);
    let scopes: Vec<String> = match s("scope") {
        Some(sc) => sc.split_whitespace().map(String::from).collect(),
        None => old.map(|o| o.scopes.clone()).unwrap_or_default(),
    };
    let mut account = old.map(|o| o.account.clone()).unwrap_or_default();
    if !ident.subject.is_empty() {
        account = AccountInfo { email: ident.email.clone(), subject: Some(ident.subject.clone()), account_id: ident.account_id.clone() };
    }
    Ok(TokenSet {
        provider: PROVIDER_KEY.into(),
        client_id: Some(client_id.into()),
        access_token: access,
        refresh_token: s("refresh_token").or_else(|| old.and_then(|o| o.refresh_token.clone())),
        id_token: s("id_token").or_else(|| old.and_then(|o| o.id_token.clone())),
        expires_at: unix_now() + expires_in,
        scopes,
        account,
        extra: BTreeMap::new(),
    })
}
