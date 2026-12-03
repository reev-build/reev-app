//! Runtime provider registry with hot reload. Readers take an `Arc<Snapshot>` (lock-free after the clone) and
//! never see a half-applied change; writers validate, persist, swap, then notify listeners (the model layer's
//! `ProviderDirectory` reload hook). Changes made by the agent go through a policy: anything that could send
//! the user's prompts or credentials to a new place needs the user's approval.
use crate::catalog::{atomic_write, fetch_live_models, merge_models, CatalogStore, ModelEntry};
use crate::error::{AuthError, Result};
use crate::http::Http;
use crate::manager::AuthManager;
use crate::providers::Protocol;
use crate::util::{random_token, unix_now};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AuthSpec {
    None,
    /// API key kept in the vault/secret store under `secret_ref`; never stored in this config.
    ApiKey { secret_ref: String, #[serde(default = "d_header")] header: String, #[serde(default = "d_scheme")] scheme: String },
    /// Subscription sign-in; tokens live in `AuthManager` under `token_key`.
    #[serde(alias = "oauth")]
    OAuth { token_key: String },
}
fn d_header() -> String { "Authorization".into() }
fn d_scheme() -> String { "Bearer".into() }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Builtin,
    User,
    Agent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ModelSource {
    #[serde(default)]
    pub static_models: Vec<ModelEntry>,
    /// `GET` here lists the models the account can use (authenticated with the provider's auth).
    #[serde(default)]
    pub live_url: Option<String>,
    /// Provider id inside the remote catalog (models.dev).
    #[serde(default)]
    pub catalog_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub protocol: Protocol,
    pub base_url: String,
    pub auth: AuthSpec,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub models: ModelSource,
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(default)]
    pub default_model: Option<String>,
    pub origin: Origin,
    #[serde(default)]
    pub notes: String,
}
fn d_true() -> bool { true }

#[derive(Debug, Clone)]
pub struct ProviderState {
    pub config: ProviderConfig,
    pub models: Vec<ModelEntry>,
    pub models_refreshed_at: u64,
    pub last_error: Option<String>,
}

#[derive(Debug, Default)]
pub struct Snapshot {
    pub revision: u64,
    pub providers: BTreeMap<String, ProviderState>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Actor {
    /// The signed-in user via the app UI.
    User,
    /// The agent through the provider tool.
    Agent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Change {
    Add { config: ProviderConfig },
    /// JSON merge-patch on the config (`null` removes an optional field / header).
    Update { id: String, patch: Value },
    Remove { id: String },
    SetEnabled { id: String, enabled: bool },
}

#[derive(Debug, Clone, Serialize)]
pub struct PendingChange {
    pub change_id: String,
    pub change: Change,
    pub reason: String,
    pub created_at: u64,
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // Done carries the applied record; applies are low-frequency
pub enum Applied {
    Done { revision: u64 },
    NeedsApproval(PendingChange),
}

type Listener = Box<dyn Fn(&Snapshot) + Send + Sync>;

pub struct ProviderRegistry {
    path: PathBuf,
    state: RwLock<Arc<Snapshot>>,
    pub catalog: Arc<CatalogStore>,
    pub http: Http,
    auth: Arc<AuthManager>,
    secrets: Arc<dyn SecretResolver>,
    listeners: Mutex<Vec<Listener>>,
    pending: Mutex<BTreeMap<String, PendingChange>>,
    write_lock: Mutex<()>,
    /// Set when the first snapshot quarantined a corrupt providers file (see `open`).
    quarantine: Mutex<Option<String>>,
}

/// Resolves `secret_ref` names to API keys (the hub's vault). Must never log values.
pub trait SecretResolver: Send + Sync {
    fn secret(&self, name: &str) -> Option<String>;
}

#[derive(Serialize, Deserialize, Default)]
struct Persisted {
    version: u32,
    providers: Vec<ProviderConfig>,
    /// last known model lists, so the app starts with a usable list offline
    models: BTreeMap<String, Vec<ModelEntry>>,
}

/// Lenient per-entry decode (open-time fail-open): `Some((persisted, dropped-entry notes))`
/// when the file is JSON with an object shape; `None` when it is not even that (whole-file
/// quarantine). Entries that fail to decode are dropped with a note each, the rest are kept.
fn parse_persisted_lenient(raw: &str) -> Option<(Persisted, Vec<String>)> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let obj = v.as_object()?;
    let version = obj.get("version").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let mut dropped: Vec<String> = vec![];
    let mut providers: Vec<ProviderConfig> = vec![];
    match obj.get("providers") {
        None => {}
        Some(serde_json::Value::Array(a)) => {
            for (i, e) in a.iter().enumerate() {
                match serde_json::from_value::<ProviderConfig>(e.clone()) {
                    Ok(c) => providers.push(c),
                    Err(err) => {
                        let id = e.get("id").and_then(|x| x.as_str()).map(str::to_string).unwrap_or_else(|| format!("entry #{}", i + 1));
                        dropped.push(format!("{id}: {err}"));
                    }
                }
            }
        }
        Some(_) => return None,
    }
    let models = match obj.get("models") {
        None => BTreeMap::new(),
        Some(m) => match serde_json::from_value::<BTreeMap<String, Vec<ModelEntry>>>(m.clone()) {
            Ok(mm) => mm,
            Err(err) => {
                dropped.push(format!("models: {err}"));
                BTreeMap::new()
            }
        },
    };
    if dropped.is_empty() {
        return None; // strict parse failed but nothing identifiable to drop: whole-file quarantine
    }
    Some((Persisted { version, providers, models }, dropped))
}

pub fn builtin_presets() -> Vec<ProviderConfig> {
    let mk = |id: &str, name: &str, proto: Protocol, base: &str, auth: AuthSpec, models: ModelSource| ProviderConfig {
        id: id.into(), name: name.into(), protocol: proto, base_url: base.into(), auth, headers: BTreeMap::new(), models,
        enabled: false, default_model: None, origin: Origin::Builtin, notes: String::new(),
    };
    vec![
        mk("chatgpt", "ChatGPT (Sign in with ChatGPT)", Protocol::OpenAiResponses, "https://api.openai.com/v1",
            AuthSpec::OAuth { token_key: "chatgpt".into() },
            ModelSource { static_models: vec![], live_url: Some("https://api.openai.com/v1/models".into()), catalog_id: None }),
        mk("chatgpt-codex", "ChatGPT (Codex client, legacy)", Protocol::OpenAiResponses, "https://chatgpt.com/backend-api/codex",
            AuthSpec::OAuth { token_key: "chatgpt-codex".into() },
            ModelSource { static_models: vec![], live_url: None, catalog_id: Some("openai".into()) }),
        // OpenCode Zen: pay-as-you-go gateway. /zen/v1/models is public and says which protocol each model needs.
        mk("opencode-zen", "OpenCode Zen", Protocol::OpenAiChat, "https://opencode.ai/zen/v1",
            AuthSpec::ApiKey { secret_ref: "opencode-zen".into(), header: d_header(), scheme: d_scheme() },
            ModelSource { static_models: vec![], live_url: Some("https://opencode.ai/zen/v1/models".into()), catalog_id: Some("opencode".into()) }),
        mk("opencode-go", "OpenCode Go", Protocol::OpenAiChat, "https://opencode.ai/inference/go/openai/v1",
            AuthSpec::ApiKey { secret_ref: "opencode-go".into(), header: d_header(), scheme: d_scheme() },
            ModelSource { static_models: vec![], live_url: None, catalog_id: Some("opencode-go".into()) }),
        mk("github-copilot", "GitHub Copilot", Protocol::OpenAiChat, "https://api.githubcopilot.com",
            AuthSpec::OAuth { token_key: "github-copilot".into() },
            ModelSource { static_models: vec![], live_url: Some("https://api.githubcopilot.com/models".into()), catalog_id: Some("github-copilot".into()) }),
        mk("zai-coding-plan", "Z.AI Coding Plan", Protocol::OpenAiChat, "https://api.z.ai/api/coding/paas/v4",
            AuthSpec::ApiKey { secret_ref: "zai-coding-plan".into(), header: d_header(), scheme: d_scheme() },
            ModelSource { static_models: vec![], live_url: None, catalog_id: Some("zai-coding-plan".into()) }),
    ]
}

impl ProviderRegistry {
    pub fn open(path: impl Into<PathBuf>, catalog: Arc<CatalogStore>, auth: Arc<AuthManager>, secrets: Arc<dyn SecretResolver>) -> Result<Self> {
        let r = ProviderRegistry {
            path: path.into(), state: RwLock::new(Arc::new(Snapshot::default())), catalog, http: Http::default(), auth, secrets,
            listeners: Mutex::new(vec![]), pending: Mutex::new(BTreeMap::new()), write_lock: Mutex::new(()),
            quarantine: Mutex::new(None),
        };
        // Fail-open first snapshot (quarantine pattern, quarantine.rs), per entry where possible:
        // a file that no longer parses is quarantined whole to providers.json.bak and the hub
        // starts on builtin presets; a file that parses but carries entries that fail to decode
        // loses ONLY those entries (the original is quarantined to .bak, the sanitized file is
        // written back so the note fires once, not every start). `reload` keeps the strict read,
        // so a transient bad write later keeps the last good snapshot instead of resetting.
        let (p, note) = match r.read_raw()? {
            None => (Persisted::default(), None),
            Some(raw) => match serde_json::from_str::<Persisted>(&raw) {
                Ok(p) => (p, None),
                Err(strict_err) => match parse_persisted_lenient(&raw) {
                    Some((p, dropped)) => {
                        let bak = r.path.with_file_name("providers.json.bak");
                        let moved = std::fs::rename(&r.path, &bak).is_ok();
                        if moved {
                            let _ = atomic_write(&r.path, serde_json::to_string_pretty(&p).unwrap_or_default().as_bytes());
                        }
                        let where_ = if moved { bak.display().to_string() } else { r.path.display().to_string() };
                        (p, Some(format!(
                            "providers file: {} entr{} dropped, the rest kept ({strict_err}); original quarantined to {where_}. Dropped: {}",
                            dropped.len(), if dropped.len() == 1 { "y" } else { "ies" }, dropped.join("; ")
                        )))
                    }
                    None => {
                        let bak = r.path.with_file_name("providers.json.bak");
                        let moved = std::fs::rename(&r.path, &bak).is_ok();
                        let note = if moved {
                            format!("providers file: corrupt state file quarantined to {} (parse error: {strict_err}); running on defaults. The original is preserved at that path for manual recovery.", bak.display())
                        } else {
                            format!("providers file: corrupt state file at {} (parse error: {strict_err}); quarantine rename failed, running on defaults.", r.path.display())
                        };
                        (Persisted::default(), Some(note))
                    }
                },
            },
        };
        *r.quarantine.lock().unwrap_or_else(|e| e.into_inner()) = note;
        let snap = r.build_snapshot_from(p, 0)?;
        *r.state.write().unwrap() = Arc::new(snap);
        Ok(r)
    }

    /// The quarantine note when the first snapshot moved a corrupt providers file aside
    /// (exactly what was quarantined and where it went), for the hub log. Once per registry.
    pub fn take_quarantine_note(&self) -> Option<String> {
        self.quarantine.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        self.state.read().unwrap().clone()
    }

    /// Register a hook that runs after every swap (e.g. rebuild the model layer's ProviderDirectory).
    pub fn on_change(&self, f: impl Fn(&Snapshot) + Send + Sync + 'static) {
        self.listeners.lock().unwrap().push(Box::new(f));
    }

    /// Append a start/recovery note (quarantine slot, drained by the hub into the log).
    fn note(&self, n: String) {
        let mut g = self.quarantine.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_mut() {
            Some(x) => { x.push('\n'); x.push_str(&n); }
            None => *g = Some(n),
        }
    }

    fn read_raw(&self) -> Result<Option<String>> {
        match std::fs::read_to_string(&self.path) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AuthError::Storage(e.to_string())),
        }
    }

    fn read_persisted(&self) -> Result<Persisted> {
        match std::fs::read_to_string(&self.path) {
            Ok(s) => serde_json::from_str(&s).map_err(|e| AuthError::Storage(format!("providers file: {e}"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Persisted::default()),
            Err(e) => Err(AuthError::Storage(e.to_string())),
        }
    }

    fn build_snapshot(&self, revision: u64) -> Result<Snapshot> {
        let p = self.read_persisted()?;
        self.build_snapshot_from(p, revision)
    }

    fn build_snapshot_from(&self, p: Persisted, revision: u64) -> Result<Snapshot> {
        let mut cfgs: BTreeMap<String, ProviderConfig> = builtin_presets().into_iter().map(|c| (c.id.clone(), c)).collect();
        for c in p.providers {
            // A config that fails validation costs that one provider, visibly, never the app.
            if let Err(e) = validate_config(&c, Actor::User) {
                self.note(format!("providers file: provider '{}' was disabled ({e}); fix or remove its entry in {}", c.id, self.path.display()));
                continue;
            }
            cfgs.insert(c.id.clone(), c);
        }
        let cat = self.catalog.get();
        let providers = cfgs
            .into_iter()
            .map(|(id, config)| {
                let models = p.models.get(&id).cloned().unwrap_or_else(|| baseline_models(&config, &cat.models_of(config.models.catalog_id.as_deref().unwrap_or(""))));
                (id, ProviderState { config, models, models_refreshed_at: 0, last_error: None })
            })
            .collect();
        Ok(Snapshot { revision, providers })
    }

    /// Re-read the file and rebuild (e.g. after the user edited it by hand). Keeps the old snapshot on error.
    pub fn reload(&self) -> Result<u64> {
        let _g = self.write_lock.lock().unwrap();
        let cur = self.snapshot();
        let mut next = self.build_snapshot(cur.revision + 1)?;
        for (id, st) in next.providers.iter_mut() {
            if let Some(old) = cur.providers.get(id) {
                if old.models_refreshed_at > 0 && old.config.models == st.config.models {
                    st.models = old.models.clone();
                    st.models_refreshed_at = old.models_refreshed_at;
                }
            }
        }
        self.install(next)
    }

    fn install(&self, next: Snapshot) -> Result<u64> {
        let rev = next.revision;
        let next = Arc::new(next);
        self.persist(&next)?;
        *self.state.write().unwrap() = next.clone();
        for l in self.listeners.lock().unwrap().iter() {
            l(&next);
        }
        Ok(rev)
    }

    fn persist(&self, s: &Snapshot) -> Result<()> {
        let p = Persisted {
            version: 1,
            providers: s.providers.values().map(|p| p.config.clone()).collect(),
            models: s.providers.iter().map(|(k, v)| (k.clone(), v.models.clone())).collect(),
        };
        atomic_write(&self.path, &serde_json::to_vec_pretty(&p).map_err(|e| AuthError::Storage(e.to_string()))?)
    }

    // ---- changes -------------------------------------------------------------------------------------------

    pub fn apply(&self, change: Change, actor: Actor) -> Result<Applied> {
        let cur = self.snapshot();
        let normalized = self.compute(&cur, &change, actor)?; // validates; error before anything is touched
        if actor == Actor::Agent {
            if let Some(reason) = sensitivity(&cur, &change) {
                let pc = PendingChange { change_id: random_token()[..16].to_string(), change, reason, created_at: unix_now() };
                self.pending.lock().unwrap().insert(pc.change_id.clone(), pc.clone());
                return Ok(Applied::NeedsApproval(pc));
            }
        }
        let origin = if actor == Actor::Agent { Origin::Agent } else { Origin::User };
        self.commit(normalized, actor, origin)
    }

    fn commit(&self, change: Change, actor: Actor, origin: Origin) -> Result<Applied> {
        let _g = self.write_lock.lock().unwrap();
        let cur = self.snapshot(); // re-read under the lock
        let mut next = Snapshot { revision: cur.revision + 1, providers: cur.providers.clone() };
        match change {
            Change::Add { mut config } => {
                if next.providers.contains_key(&config.id) {
                    return Err(AuthError::Protocol(format!("provider '{}' already exists", config.id)));
                }
                config.origin = origin;
                validate_config(&config, actor)?;
                let cat = self.catalog.get();
                let models = baseline_models(&config, &cat.models_of(config.models.catalog_id.as_deref().unwrap_or("")));
                next.providers.insert(config.id.clone(), ProviderState { config, models, models_refreshed_at: 0, last_error: None });
            }
            Change::Update { id, patch } => {
                let st = next.providers.get(&id).ok_or_else(|| AuthError::Protocol(format!("unknown provider '{id}'")))?.clone();
                let mut v = serde_json::to_value(&st.config).unwrap();
                merge_patch(&mut v, &patch);
                let mut cfg: ProviderConfig = serde_json::from_value(v).map_err(|e| AuthError::Protocol(format!("bad patch: {e}")))?;
                cfg.id = st.config.id.clone(); // id and origin are immutable
                cfg.origin = st.config.origin;
                validate_config(&cfg, actor)?;
                let models = if cfg.models != st.config.models { baseline_models(&cfg, &self.catalog.get().models_of(cfg.models.catalog_id.as_deref().unwrap_or(""))) } else { st.models.clone() };
                next.providers.insert(id, ProviderState { config: cfg, models, models_refreshed_at: st.models_refreshed_at, last_error: None });
            }
            Change::Remove { id } => {
                let st = next.providers.get(&id).ok_or_else(|| AuthError::Protocol(format!("unknown provider '{id}'")))?;
                if st.config.origin == Origin::Builtin {
                    // built-ins are disabled, not deleted: they come back from code on next start
                    let mut s2 = st.clone();
                    s2.config.enabled = false;
                    next.providers.insert(id, s2);
                } else {
                    next.providers.remove(&id);
                }
            }
            Change::SetEnabled { id, enabled } => {
                let st = next.providers.get_mut(&id).ok_or_else(|| AuthError::Protocol(format!("unknown provider '{id}'")))?;
                st.config.enabled = enabled;
            }
        }
        let rev = self.install(next)?;
        Ok(Applied::Done { revision: rev })
    }

    /// Validate and normalize without applying.
    fn compute(&self, cur: &Snapshot, change: &Change, actor: Actor) -> Result<Change> {
        match change {
            Change::Add { config } => {
                validate_config(config, actor)?;
                if cur.providers.contains_key(&config.id) {
                    return Err(AuthError::Protocol(format!("provider '{}' already exists", config.id)));
                }
            }
            Change::Update { id, .. } | Change::Remove { id } | Change::SetEnabled { id, .. } => {
                if !cur.providers.contains_key(id) {
                    return Err(AuthError::Protocol(format!("unknown provider '{id}'")));
                }
            }
        }
        Ok(change.clone())
    }

    pub fn has_secret(&self, cfg: &ProviderConfig) -> bool {
        match &cfg.auth {
            AuthSpec::ApiKey { secret_ref, .. } => self.secrets.secret(secret_ref).is_some(),
            AuthSpec::OAuth { token_key } => self.auth.token_set(token_key).ok().flatten().is_some(),
            AuthSpec::None => true,
        }
    }

    pub fn pending(&self) -> Vec<PendingChange> {
        self.pending.lock().unwrap().values().cloned().collect()
    }

    /// UI only: the user approved a change the agent proposed. Applied with the user's authority but the agent's origin tag.
    pub fn approve(&self, change_id: &str) -> Result<Applied> {
        let pc = self.pending.lock().unwrap().remove(change_id).ok_or_else(|| AuthError::Protocol("no such pending change".into()))?;
        // the user authorizes it, but the provider keeps the agent origin tag; local URLs stay allowed only if the user typed them
        self.commit(pc.change, Actor::User, Origin::Agent)
    }
    pub fn reject(&self, change_id: &str) -> bool {
        self.pending.lock().unwrap().remove(change_id).is_some()
    }

    // ---- model refresh -----------------------------------------------------------------------------------

    fn auth_header(&self, cfg: &ProviderConfig) -> Result<Option<(String, String)>> {
        match &cfg.auth {
            AuthSpec::None => Ok(None),
            AuthSpec::ApiKey { secret_ref, header, scheme } => match self.secrets.secret(secret_ref) {
                Some(k) => Ok(Some((header.clone(), if scheme.is_empty() { k } else { format!("{scheme} {k}") }))),
                None => Ok(None), // public endpoints (e.g. Zen /models) still work without a key
            },
            AuthSpec::OAuth { token_key } => Ok(Some(("Authorization".into(), format!("Bearer {}", self.auth.access_token(token_key)?)))),
        }
    }

    /// Refresh one provider's model list: live endpoint if configured, merged with catalog metadata; on failure the
    /// previous list stays and `last_error` records why.
    pub fn refresh_models(&self, id: &str) -> Result<usize> {
        let cur = self.snapshot();
        let st = cur.providers.get(id).ok_or_else(|| AuthError::Protocol(format!("unknown provider '{id}'")))?;
        let cfg = st.config.clone();
        let cat_models = self.catalog.get().models_of(cfg.models.catalog_id.as_deref().unwrap_or(""));
        let result = match &cfg.models.live_url {
            Some(url) => {
                let hdr = self.auth_header(&cfg);
                hdr.and_then(|h| {
                    let hr = h.as_ref().map(|(a, b)| (a.as_str(), b.as_str()));
                    fetch_live_models(&self.http, url, hr)
                })
                .map(|live| merge_models(live, &cat_models))
            }
            None => Ok(baseline_models(&cfg, &cat_models)),
        };
        let _g = self.write_lock.lock().unwrap();
        let cur = self.snapshot();
        let mut next = Snapshot { revision: cur.revision + 1, providers: cur.providers.clone() };
        let Some(stm) = next.providers.get_mut(id) else { return Ok(0) }; // removed meanwhile
        if stm.config != cfg {
            return Ok(0); // edited meanwhile: don't clobber, the next refresh will pick it up
        }
        let out = match result {
            Ok(m) => {
                let n = m.len();
                stm.models = m;
                stm.models_refreshed_at = unix_now();
                stm.last_error = None;
                Ok(n)
            }
            Err(e) => {
                stm.last_error = Some(e.to_string());
                Err(e)
            }
        };
        self.install(next)?;
        out
    }

    /// Refresh the catalog, then every enabled provider. Returns (provider id, result).
    pub fn refresh_all(&self, force_catalog: bool) -> Vec<(String, Result<usize>)> {
        let _ = self.catalog.refresh(&self.http, force_catalog);
        let ids: Vec<String> = self.snapshot().providers.values().filter(|p| p.config.enabled).map(|p| p.config.id.clone()).collect();
        ids.into_iter().map(|id| { let r = self.refresh_models(&id); (id, r) }).collect()
    }

    /// Background refresher (std thread, no async runtime). Drop/`stop()` the handle to end it.
    pub fn spawn_refresher(self: &Arc<Self>, every: std::time::Duration) -> RefresherHandle {
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (r, s) = (self.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut waited = std::time::Duration::ZERO;
            while !s.load(std::sync::atomic::Ordering::Relaxed) {
                if waited >= every || waited.is_zero() {
                    let _ = r.refresh_all(false);
                    waited = std::time::Duration::from_millis(1);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                waited += std::time::Duration::from_millis(100);
                if waited >= every { waited = every; }
            }
        });
        RefresherHandle(stop)
    }

    /// What the model layer needs for a request: endpoint, protocol for this model, and a fresh auth header.
    pub fn resolve(&self, provider_id: &str, model: &str) -> Result<ResolvedRoute> {
        let snap = self.snapshot();
        let st = snap.providers.get(provider_id).ok_or_else(|| AuthError::Protocol(format!("unknown provider '{provider_id}'")))?;
        if !st.config.enabled {
            return Err(AuthError::Protocol(format!("provider '{provider_id}' is disabled")));
        }
        let m = st.models.iter().find(|m| m.id == model);
        let protocol = m.and_then(|m| m.protocol).unwrap_or(st.config.protocol);
        let base = st.config.base_url.trim_end_matches('/');
        let url = match protocol {
            Protocol::OpenAiChat => format!("{base}/chat/completions"),
            Protocol::OpenAiResponses => format!("{base}/responses"),
            Protocol::AnthropicMessages => format!("{base}/messages"),
        };
        let mut headers: Vec<(String, String)> = st.config.headers.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        if let Some(h) = self.auth_header(&st.config)? {
            headers.push(h);
        }
        Ok(ResolvedRoute { url, protocol, headers, model: model.to_string() })
    }
}

pub struct RefresherHandle(Arc<std::sync::atomic::AtomicBool>);
impl RefresherHandle {
    pub fn stop(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
impl Drop for RefresherHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

#[derive(Clone)]
pub struct ResolvedRoute {
    pub url: String,
    pub protocol: Protocol,
    /// Contains the credential. Do not log.
    pub headers: Vec<(String, String)>,
    pub model: String,
}
impl std::fmt::Debug for ResolvedRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResolvedRoute").field("url", &self.url).field("protocol", &self.protocol).field("model", &self.model).finish()
    }
}

fn baseline_models(cfg: &ProviderConfig, catalog_models: &[ModelEntry]) -> Vec<ModelEntry> {
    if !cfg.models.static_models.is_empty() {
        return cfg.models.static_models.clone();
    }
    catalog_models.to_vec()
}

/// Why this agent-proposed change needs the user's approval, or None if it can apply directly.
pub fn sensitivity(cur: &Snapshot, change: &Change) -> Option<String> {
    match change {
        Change::Add { .. } => Some("adds a new endpoint that would receive your prompts".into()),
        Change::Remove { id } => {
            let st = cur.providers.get(id)?;
            if st.config.origin != Origin::Agent || st.config.auth != AuthSpec::None {
                Some("removes a provider you may have signed in to".into())
            } else {
                None
            }
        }
        Change::SetEnabled { .. } => None,
        Change::Update { patch, .. } => {
            let o = patch.as_object()?;
            let risky = ["base_url", "auth", "headers", "protocol", "id", "origin"];
            let mut hit: Vec<&str> = risky.iter().copied().filter(|k| o.contains_key(*k)).collect();
            if let Some(m) = o.get("models").and_then(|m| m.as_object()) {
                if m.contains_key("live_url") {
                    hit.push("models.live_url");
                }
            }
            if hit.is_empty() { None } else { Some(format!("changes where requests and credentials go ({})", hit.join(", "))) }
        }
    }
}

fn merge_patch(target: &mut Value, patch: &Value) {
    if let Value::Object(p) = patch {
        if !target.is_object() {
            *target = json!({});
        }
        let t = target.as_object_mut().unwrap();
        for (k, v) in p {
            if v.is_null() {
                t.remove(k);
            } else {
                merge_patch(t.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
    } else {
        *target = patch.clone();
    }
}

const FORBIDDEN_HEADERS: &[&str] = &["authorization", "cookie", "proxy-authorization", "host", "content-length", "x-api-key", "api-key", "set-cookie"];

pub fn validate_config(c: &ProviderConfig, actor: Actor) -> Result<()> {
    let bad = |m: &str| Err(AuthError::Protocol(format!("invalid provider config: {m}")));
    if c.id.is_empty() || c.id.len() > 48 || !c.id.chars().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == '-' || x == '_') || !c.id.chars().next().unwrap().is_ascii_alphanumeric() {
        return bad("id must be 1-48 chars of a-z 0-9 - _");
    }
    if c.name.is_empty() || c.name.len() > 80 {
        return bad("name length");
    }
    check_url(&c.base_url, actor).map_err(|m| AuthError::Protocol(format!("invalid provider config: base_url {m}")))?;
    if let Some(u) = &c.models.live_url {
        check_url(u, actor).map_err(|m| AuthError::Protocol(format!("invalid provider config: live_url {m}")))?;
    }
    for (k, v) in &c.headers {
        if FORBIDDEN_HEADERS.contains(&k.to_ascii_lowercase().as_str()) {
            return bad("credential headers are set through `auth`, not `headers`");
        }
        if k.is_empty() || !k.chars().all(|x| x.is_ascii_alphanumeric() || x == '-') || v.contains(['\r', '\n']) || v.len() > 512 {
            return bad("header name/value");
        }
    }
    match &c.auth {
        AuthSpec::ApiKey { secret_ref, header, scheme } => {
            let ok = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|x| x.is_ascii_alphanumeric() || x == '-' || x == '_' || x == '.');
            if !ok(secret_ref) || !ok(header) || scheme.len() > 16 || scheme.contains(['\r', '\n']) {
                return bad("auth fields");
            }
        }
        AuthSpec::OAuth { token_key } if token_key.is_empty() || token_key.len() > 64 => return bad("token_key"),
        _ => {}
    }
    Ok(())
}

fn check_url(u: &str, actor: Actor) -> std::result::Result<(), String> {
    let (scheme, rest) = u.split_once("://").ok_or("must be an absolute URL")?;
    if rest.contains('@') && rest.split('/').next().unwrap_or("").contains('@') {
        return Err("must not contain credentials".into());
    }
    let hostport = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = if hostport.starts_with('[') { hostport.split(']').next().unwrap_or("").trim_start_matches('[') } else { hostport.split(':').next().unwrap_or("") }.to_ascii_lowercase();
    if host.is_empty() {
        return Err("missing host".into());
    }
    if u.contains(['\r', '\n', ' ']) || u.contains('#') {
        return Err("bad characters".into());
    }
    let local = is_local_host(&host);
    match scheme {
        "https" => {}
        "http" if local => {}
        _ => return Err("must be https (http only for local hosts)".into()),
    }
    if local && actor == Actor::Agent {
        return Err("local/private hosts can only be configured by the user".into());
    }
    Ok(())
}

pub fn is_local_host(h: &str) -> bool {
    if h == "localhost" || h.ends_with(".localhost") || h.ends_with(".local") || h.ends_with(".internal") || h == "::1" || h == "[::1]" || h.starts_with("fe80") || h.starts_with("fc") || h.starts_with("fd") {
        return true;
    }
    let p: Vec<u8> = h.split('.').filter_map(|x| x.parse().ok()).collect();
    if p.len() == 4 && h.split('.').count() == 4 {
        return matches!((p[0], p[1]), (127, _) | (10, _) | (192, 168) | (169, 254) | (0, _)) || (p[0] == 172 && (16..32).contains(&p[1]));
    }
    false
}
