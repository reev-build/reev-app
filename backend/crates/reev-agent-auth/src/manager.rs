//! Token lifecycle: load from the store, refresh near expiry (serialized, rotating refresh tokens saved
//! before use), and expose a fresh bearer per request. This is the piece reev-agent-models calls from
//! `OAuthService.load_token_set`.
use crate::chatgpt::ChatGpt;
use crate::codex_legacy::CodexLegacy;
use crate::device::DeviceFlow;
use crate::error::{AuthError, Result};
use crate::http::Http;
use crate::token::{TokenSet, TokenStore};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub trait Refresher: Send + Sync {
    fn refresh(&self, old: &TokenSet) -> Result<TokenSet>;
    fn revoke(&self, _t: &TokenSet) -> Result<()> {
        Ok(())
    }
}

impl Refresher for ChatGpt {
    fn refresh(&self, old: &TokenSet) -> Result<TokenSet> {
        ChatGpt::refresh(self, old)
    }
    fn revoke(&self, t: &TokenSet) -> Result<()> {
        ChatGpt::revoke(self, t)
    }
}

pub struct CodexRefresher(pub CodexLegacy, pub Http);
impl Refresher for CodexRefresher {
    fn refresh(&self, old: &TokenSet) -> Result<TokenSet> {
        self.0.refresh(&self.1, old)
    }
}

pub struct DeviceRefresher(pub DeviceFlow, pub Http);
impl Refresher for DeviceRefresher {
    fn refresh(&self, old: &TokenSet) -> Result<TokenSet> {
        self.0.refresh(&self.1, old)
    }
}

pub struct AuthManager {
    store: Arc<dyn TokenStore>,
    refreshers: Mutex<HashMap<String, Arc<dyn Refresher>>>,
    /// One refresh at a time: refresh tokens rotate, two racing refreshes would invalidate each other.
    refresh_lock: Mutex<()>,
    /// Fired after every token write and every delete, with the provider key. Nothing else can tell the settings
    /// view that a sign-in finished in the browser: that write happens in the auth engine, not through an RPC, so
    /// the RPC fan-out never sees it and the account row stays as it was until the app restarts.
    changes: Mutex<Vec<Arc<dyn Fn(&str) + Send + Sync>>>,
    pub skew_secs: u64,
}

impl AuthManager {
    pub fn new(store: Arc<dyn TokenStore>) -> Self {
        AuthManager {
            store,
            refreshers: Mutex::new(HashMap::new()),
            refresh_lock: Mutex::new(()),
            changes: Mutex::new(Vec::new()),
            skew_secs: 120,
        }
    }

    /// Called after every token write or delete, with the provider key. Listeners run outside every lock this
    /// type holds, so a listener may read tokens back.
    pub fn on_change(&self, f: Arc<dyn Fn(&str) + Send + Sync>) {
        self.changes.lock().unwrap_or_else(|e| e.into_inner()).push(f);
    }

    fn changed(&self, key: &str) {
        let listeners: Vec<_> = self.changes.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for f in listeners {
            f(key);
        }
    }

    /// `provider_key` is `TokenSet.provider` ("chatgpt", "github-copilot", ...).
    pub fn register(&self, provider_key: &str, r: Arc<dyn Refresher>) {
        self.refreshers.lock().unwrap().insert(provider_key.to_string(), r);
    }

    pub fn save(&self, key: &str, t: &TokenSet) -> Result<()> {
        self.store.save(key, t)?;
        self.changed(key);
        Ok(())
    }

    pub fn token_set(&self, key: &str) -> Result<Option<TokenSet>> {
        self.store.load(key)
    }

    /// Valid token set for `key`, refreshing first if it expires within `skew_secs`.
    pub fn load_token_set(&self, key: &str) -> Result<TokenSet> {
        let t = self.store.load(key)?.ok_or_else(|| AuthError::NotSignedIn(key.into()))?;
        if !t.is_expired(self.skew_secs) {
            return Ok(t);
        }
        let _g = self.refresh_lock.lock().unwrap();
        // Someone else may have refreshed while we waited.
        let t = self.store.load(key)?.ok_or_else(|| AuthError::NotSignedIn(key.into()))?;
        if !t.is_expired(self.skew_secs) {
            return Ok(t);
        }
        let r = self
            .refreshers
            .lock()
            .unwrap()
            .get(&t.provider)
            .cloned()
            .ok_or_else(|| AuthError::SignInExpired("token expired and provider cannot refresh".into()))?;
        let new = r.refresh(&t)?;
        self.store.save(key, &new)?; // persist the rotated refresh token BEFORE handing out the access token
        self.changed(key);
        Ok(new)
    }

    /// Force a renewal now, whatever the clock says: a 401/403 on a token that still looks valid locally means the
    /// provider revoked or rotated it, and only a real refresh fixes that. Same lock and same
    /// persist-before-hand-out order as `load_token_set`, so a rotated refresh token is stored before its access
    /// token is used.
    pub fn refresh_now(&self, key: &str) -> Result<TokenSet> {
        let _g = self.refresh_lock.lock().unwrap();
        let t = self.store.load(key)?.ok_or_else(|| AuthError::NotSignedIn(key.into()))?;
        let r = self
            .refreshers
            .lock()
            .unwrap()
            .get(&t.provider)
            .cloned()
            .ok_or_else(|| AuthError::SignInExpired(format!("{} cannot refresh", t.provider)))?;
        let new = r.refresh(&t)?;
        self.store.save(key, &new)?;
        self.changed(key);
        Ok(new)
    }

    pub fn access_token(&self, key: &str) -> Result<String> {
        Ok(self.load_token_set(key)?.access_token)
    }

    /// Sign out: best-effort remote revoke, always clear local tokens. Returns whether remote revoke was confirmed.
    pub fn sign_out(&self, key: &str) -> Result<bool> {
        let Some(t) = self.store.load(key)? else { return Ok(true) };
        let ok = self
            .refreshers
            .lock()
            .unwrap()
            .get(&t.provider)
            .cloned()
            .map(|r| r.revoke(&t).is_ok())
            .unwrap_or(true);
        self.store.delete(key)?;
        self.changed(key);
        Ok(ok)
    }
}
