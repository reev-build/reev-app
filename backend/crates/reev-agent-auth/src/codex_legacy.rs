//! The Codex-CLI style flow ("legacy"): public Codex client id, `chatgpt.com/backend-api/codex` backend.
//! This is what OpenCode/Pi/others did before the official Sign-in-with-ChatGPT program. It is an
//! undocumented, unregistered client: OpenAI can change or block it at any time. Kept as a fallback only.
use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::jwt;
use crate::token::{AccountInfo, TokenSet};
use crate::util::*;
use std::collections::BTreeMap;
use std::time::Duration;

pub const PROVIDER_KEY: &str = "chatgpt-codex";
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
        let r = http.request(
            "POST",
            &format!("{}/oauth/token", self.issuer),
            &[],
            Body::Form(&[("grant_type", "refresh_token"), ("refresh_token", rt), ("client_id", &self.client_id)]),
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
        Ok(TokenSet {
            provider: PROVIDER_KEY.into(),
            client_id: Some(self.client_id.clone()),
            expires_at: unix_now() + v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(3600),
            refresh_token: s("refresh_token").or_else(|| old.and_then(|o| o.refresh_token.clone())),
            id_token: id,
            access_token: access,
            scopes: vec![],
            account: AccountInfo { email: old.and_then(|o| o.account.email.clone()), subject: None, account_id },
            extra: BTreeMap::new(),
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
