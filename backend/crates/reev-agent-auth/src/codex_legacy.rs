//! The Codex-CLI style flow ("legacy"): public Codex client id, `chatgpt.com/backend-api/codex` backend.
//! This is what OpenCode/Pi/others did before the official Sign-in-with-ChatGPT program. It is an
//! undocumented, unregistered client: OpenAI can change or block it at any time. Kept as a fallback only.
use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::jwt;
use crate::token::{AccountInfo, TokenSet};
use crate::util::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const PROVIDER_KEY: &str = "chatgpt-codex";

/// Browser sign-in shape, matching the Codex CLI and 9router exactly: fixed public client id, loopback
/// redirect on port 1455, identity scopes only, simplified-flow flags. No `resource`, no `ext_agent_host_id`,
/// no `agent_name_hint`, no dynamic client registration.
pub const CODEX_SCOPES: &str = "openid profile email offline_access";
pub const CODEX_PORT: u16 = 1455;
pub const CODEX_REDIRECT: &str = "http://localhost:1455/auth/callback";

/// In-flight browser sign-in (authorization code + PKCE). The verifier never leaves the hub.
#[derive(Clone, Serialize, Deserialize)]
pub struct CodexPending {
    pub authorize_url: String,
    pub redirect_uri: String,
    pub state: String,
    verifier: String,
}

impl std::fmt::Debug for CodexPending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodexPending").field("redirect_uri", &self.redirect_uri).finish()
    }
}
pub const CODEX_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";

#[derive(Debug, Clone)]
pub struct CodexLegacy {
    pub issuer: String,
    pub client_id: String,
    pub backend_base: String,
}

impl Default for CodexLegacy {
    fn default() -> Self {
        CodexLegacy {
            issuer: "https://auth.openai.com".into(),
            client_id: CODEX_CLIENT_ID.into(),
            backend_base: "https://chatgpt.com/backend-api/codex".into(),
        }
    }
}

#[derive(Clone)]
pub struct CodexDeviceCode {
    pub user_code: String,
    pub verification_url: String,
    pub interval_secs: u64,
    device_auth_id: String,
}

impl CodexLegacy {
    /// Build the authorization URL the way the Codex CLI / 9router does:
    /// `https://auth.openai.com/oauth/authorize?response_type=code&client_id=app_EMO...&redirect_uri=...&
    /// scope=openid profile email offline_access&code_challenge=...&code_challenge_method=S256&
    /// id_token_add_organizations=true&codex_cli_simplified_flow=true&originator=codex_cli_rs&state=...`.
    /// `redirect_uri` must be `http://localhost:<port>/auth/callback` or `http://127.0.0.1:<port>/auth/callback`
    /// (the Codex client allows the loopback aliases; port 1455 is its registered default).
    pub fn begin_browser(&self, redirect_uri: &str) -> Result<CodexPending> {
        let loopback = (redirect_uri.starts_with("http://localhost:") || redirect_uri.starts_with("http://127.0.0.1:"))
            && redirect_uri.ends_with("/auth/callback");
        if !loopback {
            return Err(AuthError::Protocol("redirect_uri must be http://localhost:<port>/auth/callback (127.0.0.1 also allowed)".into()));
        }
        let verifier = random_token();
        let challenge = b64url(ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes()).as_ref());
        let state = random_token();
        let p = [
            ("response_type", "code"),
            ("client_id", self.client_id.as_str()),
            ("redirect_uri", redirect_uri),
            ("scope", CODEX_SCOPES),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("id_token_add_organizations", "true"),
            ("codex_cli_simplified_flow", "true"),
            ("originator", "codex_cli_rs"),
            ("state", state.as_str()),
        ];
        Ok(CodexPending {
            authorize_url: format!("{}/oauth/authorize?{}", self.issuer, build_query(&p)),
            redirect_uri: redirect_uri.into(),
            state,
            verifier,
        })
    }

    /// Finish a browser sign-in from the loopback callback (full URL, query string or captured request target).
    /// Token exchange matches 9router: form POST to `{issuer}/oauth/token` with grant_type, client_id, code,
    /// redirect_uri, code_verifier.
    pub fn complete_browser(&self, http: &Http, pending: &CodexPending, callback: &str) -> Result<TokenSet> {
        let q = parse_query(callback);
        if let Some(err) = query_get(&q, "error") {
            let desc = query_get(&q, "error_description").unwrap_or("");
            return Err(AuthError::Denied(format!("{err} {desc}").trim().to_string()));
        }
        if query_get(&q, "state") != Some(pending.state.as_str()) {
            return Err(AuthError::State("state mismatch".into()));
        }
        let code = query_get(&q, "code").ok_or_else(|| AuthError::State("missing code".into()))?;
        let t = http.json(
            "POST",
            &format!("{}/oauth/token", self.issuer),
            &[],
            Body::Form(&[
                ("grant_type", "authorization_code"),
                ("client_id", &self.client_id),
                ("code", code),
                ("redirect_uri", &pending.redirect_uri),
                ("code_verifier", &pending.verifier),
            ]),
        )?;
        self.tokens(&t, None)
    }

    pub fn start(&self, http: &Http) -> Result<CodexDeviceCode> {
        let v = http.json(
            "POST",
            &format!("{}/api/accounts/deviceauth/usercode", self.issuer),
            &[],
            Body::Json(&serde_json::json!({ "client_id": self.client_id })),
        )?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let interval = v.get("interval").and_then(|i| i.as_u64().or_else(|| i.as_str().and_then(|x| x.parse().ok()))).unwrap_or(5);
        Ok(CodexDeviceCode {
            user_code: s("user_code").ok_or_else(|| AuthError::Protocol("no user_code".into()))?,
            device_auth_id: s("device_auth_id").ok_or_else(|| AuthError::Protocol("no device_auth_id".into()))?,
            verification_url: format!("{}/codex/device", self.issuer),
            interval_secs: interval.max(1),
        })
    }

    pub fn poll(&self, http: &Http, dc: &CodexDeviceCode) -> Result<TokenSet> {
        let r = http.request(
            "POST",
            &format!("{}/api/accounts/deviceauth/token", self.issuer),
            &[],
            Body::Json(&serde_json::json!({ "device_auth_id": dc.device_auth_id, "user_code": dc.user_code })),
        )?;
        match r.status {
            403 | 404 => return Err(AuthError::Pending),
            200 => {}
            s => return Err(AuthError::Http { status: s, body: truncate(&r.body, 200) }),
        }
        let v: serde_json::Value = serde_json::from_str(&r.body).map_err(|e| AuthError::Protocol(e.to_string()))?;
        let code = v.get("authorization_code").and_then(|x| x.as_str()).ok_or_else(|| AuthError::Protocol("no authorization_code".into()))?;
        let ver = v.get("code_verifier").and_then(|x| x.as_str()).ok_or_else(|| AuthError::Protocol("no code_verifier".into()))?;
        let redirect = format!("{}/deviceauth/callback", self.issuer);
        let t = http.json(
            "POST",
            &format!("{}/oauth/token", self.issuer),
            &[],
            Body::Form(&[("grant_type", "authorization_code"), ("code", code), ("redirect_uri", &redirect), ("client_id", &self.client_id), ("code_verifier", ver)]),
        )?;
        self.tokens(&t, None)
    }

    pub fn wait(&self, http: &Http, dc: &CodexDeviceCode, sleep: &dyn Fn(Duration), max_polls: u32) -> Result<TokenSet> {
        for _ in 0..max_polls {
            sleep(Duration::from_secs(dc.interval_secs));
            match self.poll(http, dc) {
                Err(AuthError::Pending) => continue,
                other => return other,
            }
        }
        Err(AuthError::DeviceExpired)
    }

    pub fn refresh(&self, http: &Http, old: &TokenSet) -> Result<TokenSet> {
        let rt = old.refresh_token.as_deref().ok_or_else(|| AuthError::SignInExpired("no refresh token".into()))?;
        // 9router sends the identity scope set on refresh as well.
        let r = http.request(
            "POST",
            &format!("{}/oauth/token", self.issuer),
            &[],
            Body::Form(&[("grant_type", "refresh_token"), ("refresh_token", rt), ("client_id", &self.client_id), ("scope", CODEX_SCOPES)]),
        )?;
        if !(200..300).contains(&r.status) {
            return if r.body.contains("invalid_grant") || r.body.contains("refresh_token_reused") || r.status == 401 {
                Err(AuthError::SignInExpired("refresh rejected".into()))
            } else {
                Err(AuthError::Http { status: r.status, body: truncate(&r.body, 200) })
            };
        }
        let v: serde_json::Value = serde_json::from_str(&r.body).map_err(|e| AuthError::Protocol(e.to_string()))?;
        self.tokens(&v, Some(old))
    }

    fn tokens(&self, v: &serde_json::Value, old: Option<&TokenSet>) -> Result<TokenSet> {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let access = s("access_token").ok_or_else(|| AuthError::Protocol("no access_token".into()))?;
        let id = s("id_token").or_else(|| old.and_then(|o| o.id_token.clone()));
        let account_id = id.as_deref().and_then(jwt::account_id_from).or_else(|| jwt::account_id_from(&access)).or_else(|| old.and_then(|o| o.account.account_id.clone()));
        // 9router's extractCodexAccountInfo: email + chatgpt_account_id/chatgpt_plan_type from the id token claims.
        let claims = id.as_deref().and_then(|t| jwt::decode_payload(t).ok());
        let claim_str = |k: &str| claims.as_ref().and_then(|c| c.get(k)).and_then(|v| v.as_str()).map(String::from);
        let email = claim_str("email").or_else(|| old.and_then(|o| o.account.email.clone()));
        let subject = claim_str("sub").or_else(|| old.and_then(|o| o.account.subject.clone()));
        let mut extra = old.map(|o| o.extra.clone()).unwrap_or_default();
        if let Some(plan) = claims
            .as_ref()
            .and_then(|c| c.pointer("/https:~1~1api.openai.com~1auth/chatgpt_plan_type"))
            .and_then(|v| v.as_str())
            .map(String::from)
            .or_else(|| claim_str("plan_type"))
        {
            extra.insert("chatgpt_plan_type".into(), plan);
        }
        let scopes = s("scope").map(|sc| sc.split_whitespace().map(String::from).collect()).unwrap_or_else(|| old.map(|o| o.scopes.clone()).unwrap_or_default());
        Ok(TokenSet {
            provider: PROVIDER_KEY.into(),
            client_id: Some(self.client_id.clone()),
            expires_at: unix_now() + v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600),
            refresh_token: s("refresh_token").or_else(|| old.and_then(|o| o.refresh_token.clone())),
            id_token: id,
            access_token: access,
            scopes,
            account: AccountInfo { email, subject, account_id },
            extra,
        })
    }

    /// Headers the Codex backend expects in addition to `Authorization: Bearer`.
    pub fn headers(&self, t: &TokenSet, originator: &str) -> Vec<(String, String)> {
        let mut h = vec![("originator".to_string(), originator.to_string())];
        if let Some(a) = &t.account.account_id {
            h.push(("chatgpt-account-id".into(), a.clone()));
        }
        h
    }
}

/// `AuthManager` refresher for Codex-CLI flow tokens. The public Codex client has no revocation endpoint
/// (9router clears locally on sign-out), so `revoke` is the trait's no-op default.
pub struct CodexRefresher {
    pub legacy: CodexLegacy,
    pub http: Http,
}

impl crate::manager::Refresher for CodexRefresher {
    fn refresh(&self, old: &TokenSet) -> Result<TokenSet> {
        self.legacy.refresh(&self.http, old)
    }
}
