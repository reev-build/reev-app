//! "Sign in with ChatGPT" for the provider runtime: RPCs `provider.auth.chatgpt.{begin,complete,status,signOut}` and an
//! `AccountSource` that marks the built-in `account:chatgpt-plan` provider entitled only while `AuthManager` holds a
//! valid ChatGPT token set with the plan-usage scope (`chatgpt.tokens.use.direct`).
//!
//! The official flow's token is a bearer for the public Responses API, so the entitled rule points at
//! `https://api.openai.com/v1` with a plain `token-source` bearer (key `chatgpt`), NOT at the undocumented Codex
//! backend and without Codex-CLI identity headers. `Target::CodexLegacy` keeps the old rule for a token held under
//! `chatgpt-codex` (opt-in; OpenAI can block that client).
//!
//! Loopback sign-in runs where the browser is: the shell hosts `http://127.0.0.1:<port>/auth/callback`, calls `begin`
//! with that redirect, opens `authorizeUrl`, then posts the captured callback URL (or the pasted redirect URL) to `complete`.
use crate::directory::ProviderDirectory;
use crate::runtime::{fail_closed_account_rules, AccountSource, ProviderRuntime};
use reev_agent_auth::chatgpt::{ChatGpt, PendingAuth, Registration, PROVIDER_KEY};
use reev_agent_auth::manager::AuthManager;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const PLAN_PROVIDER_ID: &str = "account:chatgpt-plan";
pub const OFFICIAL_BASE_URL: &str = "https://api.openai.com/v1";
const PENDING_TTL: Duration = Duration::from_secs(600);
const MAX_PENDING: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target { Official, CodexLegacy }
impl Target {
    pub fn token_key(self) -> &'static str { match self { Self::Official => PROVIDER_KEY, Self::CodexLegacy => "chatgpt-codex" } }
}

/// Entitlement check: a usable (refreshable) token set that carries the plan scope.
pub fn plan_entitled(auth: &AuthManager, key: &str) -> bool {
    match auth.load_token_set(key) { Ok(t) => t.has_scope(reev_agent_auth::chatgpt::SCOPE_PLAN_USAGE) || key != PROVIDER_KEY, Err(_) => false }
}

pub struct ChatGptAccountSource { auth: Arc<AuthManager>, builtin: Vec<Value>, target: Target }
impl ChatGptAccountSource {
    pub fn new(auth: Arc<AuthManager>, dir: &ProviderDirectory, target: Target) -> Self { Self { auth, builtin: dir.builtin_account_rules(), target } }
}
impl AccountSource for ChatGptAccountSource {
    fn snapshot(&self) -> Result<Vec<Value>, String> {
        let mut rules = fail_closed_account_rules(&self.builtin);
        if plan_entitled(&self.auth, self.target.token_key()) {
            if let Some(r) = rules.iter_mut().find(|r| r["providerId"] == PLAN_PROVIDER_ID) {
                let cfg = &mut r["config"];
                match self.target {
                    Target::Official => {
                        cfg["access"] = json!({"type": "token-source", "accountType": PROVIDER_KEY, "bearer": true, "entitled": true});
                        cfg["api"] = json!({"type": "openai-responses", "baseUrl": OFFICIAL_BASE_URL});
                    }
                    Target::CodexLegacy => {
                        cfg["access"] = json!({"type": "chatgpt-account", "accountType": "chatgpt-codex", "entitled": true});
                    }
                }
            }
        }
        Ok(rules)
    }
}

pub struct ChatGptSignIn {
    auth: Arc<AuthManager>,
    chatgpt: Arc<ChatGpt>,
    runtime: Option<Arc<ProviderRuntime>>,
    pending: Mutex<HashMap<String, (PendingAuth, Instant)>>,
}
fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

impl ChatGptSignIn {
    /// Registers `chatgpt` as the refresher for the `chatgpt` key.
    pub fn new(auth: Arc<AuthManager>, chatgpt: Arc<ChatGpt>, runtime: Option<Arc<ProviderRuntime>>) -> Self {
        auth.register(PROVIDER_KEY, chatgpt.clone());
        Self { auth, chatgpt, runtime, pending: Default::default() }
    }
    fn refresh_runtime(&self, why: &str) { if let Some(r) = &self.runtime { r.refresh(why); } }

    /// `{redirectUri, reauthorize?}` -> `{authorizeUrl, state, redirectUri, expiresInSec}`. `redirectUri` must be
    /// `http://127.0.0.1:<port>/auth/callback`. With `reauthorize` and a stored token, the existing registration is reused.
    pub fn begin(&self, args: &Value) -> Result<Value, String> {
        let redirect = args["redirectUri"].as_str().filter(|s| !s.is_empty()).ok_or("redirectUri is required")?;
        let reg = if args["reauthorize"] == true {
            match self.auth.token_set(PROVIDER_KEY).map_err(|e| e.to_string())? {
                Some(t) => Registration::Existing { client_id: t.client_id.clone().ok_or("stored sign-in has no client id")?, id_token_hint: t.id_token.clone(), login_hint: t.account.email.clone() },
                None => Registration::New,
            }
        } else { Registration::New };
        let p = self.chatgpt.begin(&reg, redirect).map_err(|e| e.to_string())?;
        let mut m = lock(&self.pending);
        m.retain(|_, (_, at)| at.elapsed() < PENDING_TTL);
        if m.len() >= MAX_PENDING { return Err("too many sign-ins in progress, finish or wait for one to expire".into()); }
        let out = json!({"authorizeUrl": p.authorize_url, "state": p.state, "redirectUri": p.redirect_uri, "expiresInSec": PENDING_TTL.as_secs()});
        m.insert(p.state.clone(), (p, Instant::now()));
        Ok(out)
    }

    /// `{state, callback}` (callback = full redirected URL, query string or captured loopback request) ->
    /// `{signedIn, planUsageGranted, email?, expiresAt}`. The pending sign-in is single use. No token is ever returned.
    pub fn complete(&self, args: &Value) -> Result<Value, String> {
        let state = args["state"].as_str().filter(|s| !s.is_empty()).ok_or("state is required")?;
        let callback = args["callback"].as_str().filter(|s| !s.is_empty()).ok_or("callback is required")?;
        let (p, at) = lock(&self.pending).remove(state).ok_or("unknown or already used sign-in state")?;
        if at.elapsed() >= PENDING_TTL { return Err("sign-in expired, start again".into()); }
        let t = self.chatgpt.complete(&p, callback).map_err(|e| e.to_string())?;
        let granted = ChatGpt::plan_usage_granted(&t);
        if granted { self.auth.save(PROVIDER_KEY, &t).map_err(|e| e.to_string())?; }
        self.refresh_runtime("chatgpt-signin");
        Ok(json!({"signedIn": granted, "planUsageGranted": granted, "email": t.account.email, "expiresAt": t.expires_at,
                  "message": if granted { Value::Null } else { json!("Signed in, but ChatGPT did not grant plan usage for this account; nothing was saved.") }}))
    }

    pub fn status(&self) -> Value {
        match self.auth.token_set(PROVIDER_KEY) {
            Ok(Some(t)) => json!({"signedIn": true, "planUsageGranted": ChatGpt::plan_usage_granted(&t), "email": t.account.email, "expiresAt": t.expires_at, "pending": lock(&self.pending).len()}),
            _ => json!({"signedIn": false, "planUsageGranted": false, "email": null, "expiresAt": null, "pending": lock(&self.pending).len()}),
        }
    }
    pub fn sign_out(&self) -> Result<Value, String> {
        let remote = self.auth.sign_out(PROVIDER_KEY).map_err(|e| e.to_string())?;
        self.refresh_runtime("chatgpt-signout");
        Ok(json!({"signedIn": false, "remoteRevoked": remote}))
    }
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        match method {
            "provider.auth.chatgpt.begin" => self.begin(args),
            "provider.auth.chatgpt.complete" => self.complete(args),
            "provider.auth.chatgpt.status" => Ok(self.status()),
            "provider.auth.chatgpt.signOut" => self.sign_out(),
            _ => Err(format!("unknown method {method}")),
        }
    }
}
