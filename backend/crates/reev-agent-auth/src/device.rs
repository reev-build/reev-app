//! RFC 8628 device authorization grant (headless / no-redirect sign-in) plus presets for providers that use it.
use crate::error::{AuthError, Result};
use crate::http::{Body, Http};
use crate::token::{AccountInfo, TokenSet};
use crate::util::*;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct DeviceFlow {
    pub provider_key: String,
    pub device_url: String,
    pub token_url: String,
    pub client_id: String,
    pub scope: String,
    /// Qwen requires PKCE on the device flow.
    pub pkce: bool,
    /// Send the device-code request as JSON instead of a form (GitHub accepts both; form is default).
    pub extra_device_params: Vec<(String, String)>,
}

#[derive(Clone)]
pub struct DeviceCode {
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: Option<String>,
    pub interval_secs: u64,
    pub expires_at: u64,
    device_code: String,
    verifier: Option<String>,
}

impl std::fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceCode").field("user_code", &self.user_code).field("verification_uri", &self.verification_uri).finish()
    }
}

impl DeviceFlow {
    pub fn github_copilot() -> Self {
        DeviceFlow {
            provider_key: "github-copilot".into(),
            device_url: "https://github.com/login/device/code".into(),
            token_url: "https://github.com/login/oauth/access_token".into(),
            client_id: "Ov23li8tweQw6odWQebz".into(), // OpenCode's registered OAuth app; REEV should register its own
            scope: "read:user".into(),
            pkce: false,
            extra_device_params: vec![],
        }
    }
    pub fn qwen() -> Self {
        DeviceFlow {
            provider_key: "qwen".into(),
            device_url: "https://chat.qwen.ai/api/v1/oauth2/device/code".into(),
            token_url: "https://chat.qwen.ai/api/v1/oauth2/token".into(),
            client_id: "f0304373b74a44d2b584a3fb70ca9e56".into(), // Qwen Code's public client
            scope: "openid profile email model.completion".into(),
            pkce: true,
            extra_device_params: vec![],
        }
    }
    pub fn xai() -> Self {
        DeviceFlow {
            provider_key: "xai".into(),
            device_url: "https://auth.x.ai/oauth2/device/code".into(),
            token_url: "https://auth.x.ai/oauth2/token".into(),
            client_id: "b1a00492-073a-47ea-816f-4c329264a828".into(), // Grok CLI public client
            scope: "openid profile email offline_access grok-cli:access api:access".into(),
            pkce: false,
            extra_device_params: vec![("referrer".into(), "reev".into())],
        }
    }

    pub fn start(&self, http: &Http) -> Result<DeviceCode> {
        let (verifier, challenge) = if self.pkce {
            let v = random_token();
            let c = b64url(ring::digest::digest(&ring::digest::SHA256, v.as_bytes()).as_ref());
            (Some(v), Some(c))
        } else {
            (None, None)
        };
        let mut form: Vec<(&str, &str)> = vec![("client_id", &self.client_id), ("scope", &self.scope)];
        if let Some(c) = &challenge {
            form.push(("code_challenge", c));
            form.push(("code_challenge_method", "S256"));
        }
        for (k, v) in &self.extra_device_params {
            form.push((k, v));
        }
        let v = http.json("POST", &self.device_url, &[("Accept", "application/json")], Body::Form(&form))?;
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        Ok(DeviceCode {
            user_code: s("user_code").ok_or_else(|| AuthError::Protocol("no user_code".into()))?,
            verification_uri: s("verification_uri").or_else(|| s("verification_url")).ok_or_else(|| AuthError::Protocol("no verification_uri".into()))?,
            verification_uri_complete: s("verification_uri_complete"),
            interval_secs: v.get("interval").and_then(|x| x.as_u64()).unwrap_or(5).max(1),
            expires_at: unix_now() + v.get("expires_in").and_then(|x| x.as_u64()).unwrap_or(900),
            device_code: s("device_code").ok_or_else(|| AuthError::Protocol("no device_code".into()))?,
            verifier,
        })
    }

    /// One poll. `Err(Pending)` / `Err(SlowDown)` mean keep waiting (SlowDown: add 5s).
    pub fn poll(&self, http: &Http, dc: &DeviceCode) -> Result<TokenSet> {
        let mut form: Vec<(&str, &str)> = vec![
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", &self.client_id),
            ("device_code", &dc.device_code),
        ];
        if let Some(v) = &dc.verifier {
            form.push(("code_verifier", v));
        }
        let r = http.request("POST", &self.token_url, &[("Accept", "application/json")], Body::Form(&form))?;
        let v: serde_json::Value = serde_json::from_str(&r.body).map_err(|_| AuthError::Http { status: r.status, body: truncate(&r.body, 200) })?;
        if let Some(e) = v.get("error").and_then(|e| e.as_str()) {
            return Err(match e {
                "authorization_pending" => AuthError::Pending,
                "slow_down" => AuthError::SlowDown,
                "expired_token" => AuthError::DeviceExpired,
                "access_denied" => AuthError::Denied("user declined".into()),
                other => AuthError::Protocol(other.to_string()),
            });
        }
        self.tokens_from(&v, None)
    }

    pub fn wait(&self, http: &Http, dc: &DeviceCode, sleep: &dyn Fn(Duration)) -> Result<TokenSet> {
        let mut interval = dc.interval_secs;
        loop {
            if unix_now() >= dc.expires_at {
                return Err(AuthError::DeviceExpired);
            }
            sleep(Duration::from_secs(interval));
            match self.poll(http, dc) {
                Err(AuthError::Pending) => {}
                Err(AuthError::SlowDown) => interval += 5,
                other => return other,
            }
        }
    }

    pub fn refresh(&self, http: &Http, old: &TokenSet) -> Result<TokenSet> {
        let Some(rt) = old.refresh_token.as_deref() else { return Err(AuthError::SignInExpired("no refresh token".into())) };
        let r = http.request(
            "POST",
            &self.token_url,
            &[("Accept", "application/json")],
            Body::Form(&[("grant_type", "refresh_token"), ("refresh_token", rt), ("client_id", &self.client_id)]),
        )?;
        let v: serde_json::Value = serde_json::from_str(&r.body).unwrap_or_default();
        if !(200..300).contains(&r.status) || v.get("error").is_some() {
            return match v.get("error").and_then(|e| e.as_str()) {
                Some("invalid_grant") | Some("invalid_request") => Err(AuthError::SignInExpired("refresh rejected".into())),
                _ => Err(AuthError::Http { status: r.status, body: truncate(&r.body, 200) }),
            };
        }
        self.tokens_from(&v, Some(old))
    }

    fn tokens_from(&self, v: &serde_json::Value, old: Option<&TokenSet>) -> Result<TokenSet> {
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let mut extra: BTreeMap<String, String> = old.map(|o| o.extra.clone()).unwrap_or_default();
        if let Some(r) = s("resource_url") {
            extra.insert("resource_url".into(), r);
        }
        Ok(TokenSet {
            provider: self.provider_key.clone(),
            client_id: Some(self.client_id.clone()),
            access_token: s("access_token").ok_or_else(|| AuthError::Protocol("no access_token".into()))?,
            refresh_token: s("refresh_token").or_else(|| old.and_then(|o| o.refresh_token.clone())),
            id_token: s("id_token"),
            expires_at: v.get("expires_in").and_then(|x| x.as_u64()).map(|e| unix_now() + e).unwrap_or(0),
            scopes: s("scope").map(|x| x.split([' ', ',']).filter(|p| !p.is_empty()).map(String::from).collect()).unwrap_or_default(),
            account: old.map(|o| o.account.clone()).unwrap_or(AccountInfo::default()),
            extra,
        })
    }
}
