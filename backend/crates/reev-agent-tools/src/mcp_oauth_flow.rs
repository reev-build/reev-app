//! MCP OAuth authorization-code flow coordination (hub side of shared/src/mcp.ts
//! `McpAuthorizationCodeOAuthConfig` + services/oauth/callbackAttribution.ts).
//! `begin` produces the `status.authorization` object ({type, authorizationUrl,
//! startedAt}) the runtime surfaces so the shell can open the user's browser;
//! `complete` is invoked by the hub's loopback redirect-capture route, correlates by
//! `state`, exchanges the code (PKCE S256) via mcp_remote::TokenSource, and persists
//! tokens through a TokenStore. The hub runs on-device, so the redirect URI is
//! loopback. Endpoint metadata (tokenUrl/authorizationUrl) comes from the server
//! config's `oauth` object; when absent, `begin_with` discovers them via RFC 8414
//! (`{origin}/.well-known/oauth-authorization-server[/{path}]`).
use crate::mcp_remote::{OAuthConfig, TokenSource};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::mcp_remote::b64url;

/// Token persistence for OAuth credentials (reev-hub's vault glue implements this
/// over the credential store). Keys are `mcp:oauth:<server>:access_token` and
/// `mcp:oauth:<server>:refresh_token`.
pub trait TokenStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, String>;
    fn set(&self, key: &str, value: &str) -> Result<(), String>;
    fn delete(&self, key: &str) -> Result<(), String>;
}

/// RFC 8414 authorization-server metadata: (authorization_endpoint, token_endpoint,
/// registration_endpoint). Fetched from `{origin}/.well-known/oauth-authorization-server`
/// (plus the server path, per the RFC's path-insertion rule).
pub fn discover_metadata_with(
    http: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    server_url: &str,
) -> Result<(String, String, Option<String>), String> {
    let u = url::Url::parse(server_url).map_err(|e| format!("invalid server url: {e}"))?;
    let host = u.host_str().ok_or("server url has no host")?;
    let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
    let base = format!("{}://{}{}", u.scheme(), host, port);
    let path = u.path().trim_matches('/');
    let meta_url = if path.is_empty() {
        format!("{base}/.well-known/oauth-authorization-server")
    } else {
        format!("{base}/.well-known/oauth-authorization-server/{path}")
    };
    let body = http(&meta_url)?;
    let v: Value = serde_json::from_slice(&body).map_err(|e| format!("invalid authorization-server metadata: {e}"))?;
    let g = |k: &str| v.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
    let auth = g("authorization_endpoint").ok_or("metadata has no authorization_endpoint")?;
    let token = g("token_endpoint").ok_or("metadata has no token_endpoint")?;
    Ok((auth, token, g("registration_endpoint")))
}

pub fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let resp = ureq::get(url)
        .set("Accept", "application/json")
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| format!("metadata fetch failed for {url}: {e}"))?;
    let mut reader = resp.into_reader();
    let mut r = std::io::Read::take(&mut reader, 1024 * 1024);
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut r, &mut buf).map_err(|e| e.to_string())?;
    Ok(buf)
}

pub fn access_key(server: &str) -> String {
    format!("mcp:oauth:{server}:access_token")
}
pub fn refresh_key(server: &str) -> String {
    format!("mcp:oauth:{server}:refresh_token")
}

fn rand_b64() -> String {
    let mut b = [0u8; 32];
    let ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
        .is_ok();
    if !ok {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        b = Sha256::digest(format!("{n}:{}", std::process::id()).as_bytes()).into();
    }
    b64url(&b)
}

struct Pending {
    server: String,
    tokens: Arc<TokenSource>,
    verifier: String,
    redirect_uri: String,
    store: Option<Arc<dyn TokenStore>>,
}

/// Correlates in-flight authorization-code flows by their `state` parameter.
#[derive(Default)]
pub struct OAuthFlowManager {
    pending: Mutex<HashMap<String, Pending>>,
}

impl OAuthFlowManager {
    /// Flow step 1: build the authorization URL, remember state/verifier, and return
    /// the `status.authorization` object ({type, authorizationUrl, startedAt}).
    /// A stored refresh token is preloaded so reconnects can skip the browser.
    pub fn begin(
        &self,
        server: &str,
        cfg: &Value,
        redirect_uri: &str,
        store: Option<Arc<dyn TokenStore>>,
    ) -> Result<Value, String> {
        self.begin_with(server, cfg, redirect_uri, store, &http_get)
    }

    /// `begin` with an injectable metadata fetcher (tests, non-ureq transports).
    pub fn begin_with(
        &self,
        server: &str,
        cfg: &Value,
        redirect_uri: &str,
        store: Option<Arc<dyn TokenStore>>,
        http: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Value, String> {
        let mut oc = match OAuthConfig::from_server(cfg) {
            Some(oc) => oc,
            None => {
                // Static config without endpoints yet (discovery fills them below).
                let o = cfg.get("oauth").ok_or("server config has no oauth settings")?;
                let g = |k: &str| o.get(k).and_then(Value::as_str).filter(|s| !s.is_empty()).map(String::from);
                OAuthConfig {
                    token_url: g("tokenUrl").unwrap_or_default(),
                    client_id: g("clientId").ok_or("server config has no oauth settings")?,
                    client_secret: g("clientSecret"),
                    scope: g("scope"),
                    grant: g("grantType").unwrap_or_else(|| "client_credentials".into()),
                    auth_url: g("authorizationUrl"),
                }
            }
        };
        // RFC 8414 discovery fills endpoints the static config omits (grant must be a code flow).
        if (oc.token_url.is_empty() || oc.auth_url.is_none()) && oc.grant == "authorization_code" {
            let server_url = cfg.get("url").and_then(Value::as_str).ok_or("server config has no oauth settings and no url for discovery")?;
            let (auth, token, _registration) = discover_metadata_with(http, server_url)?;
            if oc.token_url.is_empty() { oc.token_url = token; }
            if oc.auth_url.is_none() { oc.auth_url = Some(auth); }
        }
        let tokens = Arc::new(TokenSource::new(oc));
        if let Some(s) = &store {
            if let Ok(Some(r)) = s.get(&refresh_key(server)) {
                tokens.set_tokens(None, Some(r), None);
            }
        }
        let (state, verifier) = (rand_b64(), rand_b64());
        let url = tokens.authorization_url(redirect_uri, &state, &verifier)?;
        let started_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis().to_string())
            .unwrap_or_default();
        crate::lock_recover(&self.pending).insert(
            state,
            Pending { server: server.to_string(), tokens, verifier, redirect_uri: redirect_uri.to_string(), store },
        );
        Ok(json!({"type": "oauth_authorization_code", "authorizationUrl": url, "startedAt": started_at}))
    }

    /// Flow step 2 (loopback redirect): correlate by `state`, exchange the code,
    /// persist tokens, and return the parsed login attribution
    /// (channel_id / utm_source / utm_campaign, callbackAttribution.ts).
    pub fn complete(&self, params: &HashMap<String, String>) -> Result<Value, String> {
        let state = params.get("state").ok_or("missing state")?;
        let p = crate::lock_recover(&self.pending).remove(state).ok_or("unknown or expired state")?;
        if let Some(err) = params.get("error") {
            return Err(format!("authorization failed: {err}"));
        }
        let code = params.get("code").or_else(|| params.get("authCode")).ok_or("missing code")?;
        p.tokens.exchange_code(code, &p.verifier, &p.redirect_uri)?;
        if let Some(s) = &p.store {
            if let Some(t) = p.tokens.access_token() {
                let _ = s.set(&access_key(&p.server), &t);
            }
            if let Some(r) = p.tokens.refresh_token() {
                let _ = s.set(&refresh_key(&p.server), &r);
            }
        }
        let mut attribution = Map::new();
        for k in ["channel_id", "utm_source", "utm_campaign"] {
            if let Some(v) = params.get(k).map(|v| v.trim()).filter(|v| !v.is_empty()) {
                attribution.insert(k.to_string(), json!(v));
            }
        }
        Ok(json!({"ok": true, "server": p.server, "attribution": Value::Object(attribution)}))
    }

    /// Whether a flow for `server` is awaiting its loopback redirect.
    pub fn has_pending(&self, server: &str) -> bool {
        crate::lock_recover(&self.pending).values().any(|p| p.server == server)
    }

    /// Preload a stored refresh token onto a freshly built TokenSource so a reconnect
    /// skips the browser when possible.
    pub fn restore(server: &str, tokens: &TokenSource, store: &dyn TokenStore) {
        if let Ok(Some(r)) = store.get(&refresh_key(server)) {
            tokens.set_tokens(None, Some(r), None);
        }
    }
}

/// Process-wide manager shared by the MCP connect path and the hub's loopback callback, so a
/// `state` minted by `begin` resolves in `complete` regardless of which side runs it.
pub fn global() -> std::sync::Arc<OAuthFlowManager> {
    static M: std::sync::OnceLock<std::sync::Arc<OAuthFlowManager>> = std::sync::OnceLock::new();
    M.get_or_init(|| std::sync::Arc::new(OAuthFlowManager::default())).clone()
}
