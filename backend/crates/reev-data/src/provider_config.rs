//! Personal provider config file + model selection (provider-node personal-provider-config-repository.ts,
//! model-selection-config-repository.ts, provider-config-file-codec.ts).
//!
//! Scope: the file envelope is fully ported (schemaVersion gate, strict keys, trimmed ModelSelection,
//! providerOrder, canonical re-encode, SHA-256 revision, atomic 0600 write, Node-compatible directory lock,
//! invalid-file recovery that never overwrites the user's file). The deep rule schemas
//! (`parsePersonalProviderConfigMap`, `parsePersonalModelConfigRules`) belong to the provider package and are
//! carried as opaque JSON that is preserved verbatim; they are validated by the CLI/provider runtime.
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Only file schema version this code reads and writes. Other versions give [`ProviderConfigError::UnsupportedVersion`].
pub const CURRENT_SCHEMA_VERSION: i64 = 1;
/// File name of the personal provider config.
pub const PERSONAL_PROVIDER_CONFIG_FILE_NAME: &str = "provider_config.json";

/// Errors from reading, writing or locking the provider config.
#[derive(Debug, thiserror::Error)]
pub enum ProviderConfigError {
    /// The file's `schemaVersion` is not supported; the message is shown as is.
    #[error("{0}")]
    UnsupportedVersion(String),
    /// The file or a value in it is malformed.
    #[error("invalid provider config: {0}")]
    Invalid(String),
    /// Filesystem error.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// JSON encode or decode error.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    /// Waiting for the directory lock exceeded the limit (milliseconds, lock path).
    #[error("Timed out after {0}ms waiting for the ZCode file lock: {1}")]
    LockTimeout(u128, String),
    /// The repository was used after `dispose`.
    #[error("NodePersonalProviderConfigRepository disposed")]
    Disposed,
}
type Result<T> = std::result::Result<T, ProviderConfigError>;
fn invalid<T>(m: impl Into<String>) -> Result<T> {
    Err(ProviderConfigError::Invalid(m.into()))
}

/// Default provider, model and optional reasoning level. Fields are trimmed on decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSelection {
    /// Provider id.
    pub provider_id: String,
    /// Model id.
    pub model_id: String,
    /// Reasoning level, if any.
    pub reasoning_level: Option<String>,
}
impl ModelSelection {
    /// Selection from the given parts. No trimming or validation here.
    pub fn new(provider: &str, model: &str, reasoning: Option<&str>) -> Self {
        Self { provider_id: provider.into(), model_id: model.into(), reasoning_level: reasoning.map(String::from) }
    }
    /// Encode as the JSON object stored in the file.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("providerId".into(), json!(self.provider_id));
        m.insert("modelId".into(), json!(self.model_id));
        if let Some(r) = &self.reasoning_level {
            m.insert("options".into(), json!({"reasoningLevel": r}));
        }
        Value::Object(m)
    }
    /// modelSelectionSchema (strict, trimmed, non-empty).
    pub fn parse(v: &Value) -> Result<Self> {
        let Some(o) = v.as_object() else { return invalid("modelSelection must be an object") };
        for k in o.keys() {
            if k != "providerId" && k != "modelId" && k != "options" {
                return invalid(format!("unrecognized key {k:?} in modelSelection"));
            }
        }
        let req = |k: &str| -> Result<String> {
            match o.get(k).and_then(|x| x.as_str()).map(crate::identity::js_trim) {
                Some(s) if !s.is_empty() => Ok(s.to_string()),
                _ => invalid(format!("modelSelection.{k} must be a non-empty string")),
            }
        };
        let provider_id = req("providerId")?;
        let model_id = req("modelId")?;
        let reasoning_level = match o.get("options") {
            None | Some(Value::Null) if o.get("options").is_none() => None,
            Some(Value::Object(opt)) => {
                for k in opt.keys() {
                    if k != "reasoningLevel" {
                        return invalid(format!("unrecognized key {k:?} in modelSelection.options"));
                    }
                }
                match opt.get("reasoningLevel") {
                    None => None,
                    Some(Value::String(s)) if !crate::identity::js_trim(s).is_empty() => Some(crate::identity::js_trim(s).to_string()),
                    _ => return invalid("options.reasoningLevel must be a non-empty string"),
                }
            }
            _ => return invalid("modelSelection.options must be an object"),
        };
        Ok(Self { provider_id, model_id, reasoning_level })
    }
}

/// ProviderConfigLayerUpdate (rules are opaque JSON).
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderConfigUpdate {
    /// `providerConfigRules.providerRules` (an object; empty when absent).
    pub provider_rules: Value,
    /// `modelConfigRules` verbatim (an object; empty when absent).
    pub model_rules: Value,
    /// Preferred provider order, if set.
    pub provider_order: Option<Vec<String>>,
    /// Default model selection, if set.
    pub default_model_selection: Option<ModelSelection>,
}
impl ProviderConfigUpdate {
    /// Update with empty rules and nothing else set.
    pub fn empty() -> Self {
        Self { provider_rules: json!({}), model_rules: json!({}), provider_order: None, default_model_selection: None }
    }
}
/// Config content plus its revision.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderConfigSnapshot {
    /// SHA-256 revision of the canonical encoding. Equal content gives an equal revision.
    pub revision: String,
    /// The decoded content.
    pub update: ProviderConfigUpdate,
}
impl ProviderConfigSnapshot {
    /// Shortcut to the default model selection.
    pub fn default_model_selection(&self) -> Option<&ModelSelection> {
        self.update.default_model_selection.as_ref()
    }
}

/// encodeProviderConfigFile
pub fn encode_provider_config_file(u: &ProviderConfigUpdate) -> Value {
    let mut config = Map::new();
    if let Some(o) = &u.provider_order {
        config.insert("providerOrder".into(), json!(o));
    }
    config.insert("providerConfigRules".into(), json!({"providerRules": u.provider_rules}));
    config.insert("modelConfigRules".into(), u.model_rules.clone());
    if let Some(s) = &u.default_model_selection {
        config.insert("defaultModelSelection".into(), s.to_json());
    }
    json!({"schemaVersion": CURRENT_SCHEMA_VERSION, "config": Value::Object(config)})
}

fn read_schema_version(v: &Value) -> Result<Option<i64>> {
    let Some(o) = v.as_object() else { return Ok(None) };
    let Some(ver) = o.get("schemaVersion") else { return Ok(None) };
    let n = ver.as_i64().or_else(|| ver.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64));
    match n {
        Some(n) if n >= 0 => Ok(Some(n)),
        _ => Err(ProviderConfigError::UnsupportedVersion("Provider Config schemaVersion 必须是非负整数".into())),
    }
}

/// decodeProviderConfigFile (no migrators exist below version 1, as in the original).
pub fn decode_provider_config_file(input: &Value) -> Result<ProviderConfigUpdate> {
    let Some(version) = read_schema_version(input)? else { return Err(ProviderConfigError::UnsupportedVersion("Provider Config 缺少 schemaVersion".into())) };
    if version > CURRENT_SCHEMA_VERSION {
        return Err(ProviderConfigError::UnsupportedVersion(format!("Provider Config schemaVersion {version} 高于当前支持的 {CURRENT_SCHEMA_VERSION}")));
    }
    if version < CURRENT_SCHEMA_VERSION {
        return Err(ProviderConfigError::UnsupportedVersion(format!("缺少 Provider Config schemaVersion {version} 到 {} 的迁移器", version + 1)));
    }
    let o = input.as_object().unwrap();
    for k in o.keys() {
        if k != "schemaVersion" && k != "config" {
            return invalid(format!("unrecognized key {k:?}"));
        }
    }
    let Some(config) = o.get("config").and_then(|c| c.as_object()) else { return invalid("config must be an object") };
    for k in config.keys() {
        if !["providerOrder", "providerConfigRules", "modelConfigRules", "defaultModelSelection"].contains(&k.as_str()) {
            return invalid(format!("unrecognized key {k:?} in config"));
        }
    }
    let provider_order = match config.get("providerOrder") {
        None => None,
        Some(Value::Array(a)) => {
            let mut out = vec![];
            for x in a {
                match x.as_str() {
                    Some(s) if !s.is_empty() => out.push(s.to_string()),
                    _ => return invalid("providerOrder entries must be non-empty strings"),
                }
            }
            Some(out)
        }
        _ => return invalid("providerOrder must be an array"),
    };
    let provider_rules = match config.get("providerConfigRules") {
        None | Some(Value::Null) => json!({}),
        Some(Value::Object(r)) => r.get("providerRules").cloned().unwrap_or_else(|| json!({})),
        _ => return invalid("providerConfigRules must be an object"),
    };
    let model_rules = match config.get("modelConfigRules") {
        None | Some(Value::Null) => json!({}),
        Some(v @ Value::Object(_)) => v.clone(),
        _ => return invalid("modelConfigRules must be an object"),
    };
    let default_model_selection = match config.get("defaultModelSelection") {
        None => None,
        Some(v) => Some(ModelSelection::parse(v)?),
    };
    Ok(ProviderConfigUpdate { provider_rules, model_rules, provider_order, default_model_selection })
}

fn snapshot_from_update(u: ProviderConfigUpdate) -> Result<ProviderConfigSnapshot> {
    let content = serde_json::to_string(&encode_provider_config_file(&u))?;
    Ok(ProviderConfigSnapshot { revision: hex::encode(Sha256::digest(content.as_bytes())), update: u })
}

// ---- file lock (atomicFileLock.ts compatible layout: `<file>.lock/owner-<token>.json`) ----
const LOCK_RETRY_DELAYS_MS: [u64; 5] = [25, 50, 100, 200, 400];
const LOCK_OWNERLESS_GRACE_MS: u128 = 100;
const LOCK_MAX_WAIT_MS: u128 = 8_000;

fn now_ms() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}
fn pid_alive(pid: u32) -> bool {
    if cfg!(unix) {
        Path::new(&format!("/proc/{pid}")).exists() || !Path::new("/proc/self").exists()
    } else {
        true
    }
}
fn owner_reclaimable(owner_file: &Path, grace_ms: u128) -> bool {
    let observed = now_ms();
    let Ok(raw) = fs::read_to_string(owner_file) else { return false };
    let parsed: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
    let pid = parsed.get("pid").and_then(|p| p.as_u64()).filter(|p| *p > 0 && *p <= u32::MAX as u64).map(|p| p as u32);
    let created = parsed.get("createdAt").and_then(|c| c.as_f64()).filter(|c| *c >= 0.0 && (*c as u128) <= observed + 300_000).map(|c| c as u128).or_else(|| {
        fs::metadata(owner_file).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis())
    });
    let exited = pid.is_some_and(|p| !pid_alive(p));
    let stale_ownerless = pid.is_none() && created.is_some_and(|c| observed.saturating_sub(c) >= grace_ms);
    exited || stale_ownerless
}
fn remove_abandoned(lock: &Path, grace_ms: u128) -> bool {
    let Ok(meta) = fs::metadata(lock) else { return false };
    if meta.is_dir() {
        let entries: Vec<_> = fs::read_dir(lock).map(|r| r.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
        let owners: Vec<&String> = entries.iter().filter(|e| e.starts_with("owner-") && e.ends_with(".json")).collect();
        if owners.len() == 1 {
            let f = lock.join(owners[0]);
            if !owner_reclaimable(&f, grace_ms) {
                return false;
            }
            let _ = fs::remove_file(&f);
            return fs::remove_dir(lock).is_ok();
        }
        let age = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| now_ms().saturating_sub(d.as_millis())).unwrap_or(0);
        if age < grace_ms {
            return false;
        }
        if !owners.iter().all(|o| owner_reclaimable(&lock.join(o), grace_ms)) {
            return false;
        }
        for e in &entries {
            let _ = fs::remove_file(lock.join(e));
        }
        return fs::remove_dir(lock).is_ok();
    }
    false
}

/// Guard for the directory lock next to the config file. Dropping it removes the lock.
pub struct FileLock {
    lock: PathBuf,
    owner: PathBuf,
}
impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.owner);
        let _ = fs::remove_dir(&self.lock);
    }
}
/// Take the lock for `file`, waiting up to `max_wait_ms`. Returns [`ProviderConfigError::LockTimeout`] on timeout.
pub fn acquire_file_lock(file: &Path, max_wait_ms: u128) -> Result<FileLock> {
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let lock = PathBuf::from(format!("{}.lock", file.display()));
    let token = format!("{}-{}-{}", std::process::id(), now_ms(), uuid::Uuid::new_v4().simple());
    let owner = lock.join(format!("owner-{token}.json"));
    let payload = format!("{}\n", json!({"pid": std::process::id(), "createdAt": now_ms() as u64, "token": token}));
    let started = Instant::now();
    let grace = LOCK_OWNERLESS_GRACE_MS.min(max_wait_ms / 2);
    let mut attempt = 0usize;
    loop {
        match fs::create_dir(&lock) {
            Ok(()) => {
                let write = fs::OpenOptions::new().write(true).create_new(true).open(&owner).and_then(|mut f| f.write_all(payload.as_bytes()));
                match write {
                    Ok(()) => {
                        let owners: Vec<_> = fs::read_dir(&lock)?.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|e| e.starts_with("owner-") && e.ends_with(".json")).collect();
                        if owners.len() == 1 && owners[0] == format!("owner-{token}.json") {
                            return Ok(FileLock { lock, owner });
                        }
                        let _ = fs::remove_file(&owner);
                        let _ = fs::remove_dir(&lock);
                    }
                    Err(_) => {
                        let _ = fs::remove_file(&owner);
                        let _ = fs::remove_dir(&lock);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
        let elapsed = started.elapsed().as_millis();
        if elapsed >= max_wait_ms {
            return Err(ProviderConfigError::LockTimeout(elapsed, lock.display().to_string()));
        }
        if remove_abandoned(&lock, grace) {
            continue;
        }
        let delay = LOCK_RETRY_DELAYS_MS[attempt.min(LOCK_RETRY_DELAYS_MS.len() - 1)] as u128;
        std::thread::sleep(Duration::from_millis(delay.min(max_wait_ms - elapsed) as u64));
        attempt += 1;
    }
}

/// atomicWritePrivateTextFile: same-directory temp file (0600) then rename.
pub fn atomic_write_private_text_file(path: &Path, content: &str) -> Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{}.{}.{}.tmp", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), std::process::id(), uuid::Uuid::new_v4().simple()));
    let res = (|| -> std::io::Result<()> {
        let mut o = fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(res?)
}

fn read_json_if_exists(path: &Path) -> Result<Option<Value>> {
    match fs::read_to_string(path) {
        Ok(t) => Ok(Some(serde_json::from_str(&t)?)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

type Listener = Box<dyn Fn(&str)>;
/// Repository over one personal provider config file. Single-threaded: listeners use `RefCell`.
pub struct PersonalProviderConfigRepository {
    path: PathBuf,
    import_legacy: Option<Box<dyn Fn() -> Option<ProviderConfigUpdate>>>,
    on_recovery: Option<Box<dyn Fn(&ProviderConfigError)>>,
    listeners: std::cell::RefCell<Vec<(u64, Listener)>>,
    next_listener: std::cell::Cell<u64>,
    observed_revision: std::cell::RefCell<Option<String>>,
    write_generation: std::cell::Cell<u64>,
    disposed: std::cell::Cell<bool>,
}

impl PersonalProviderConfigRepository {
    /// Repository for `path`. A blank path is rejected.
    pub fn new(path: impl Into<PathBuf>) -> Result<Self> {
        let path: PathBuf = path.into();
        if path.to_string_lossy().trim().is_empty() {
            return invalid("Personal Provider Config filePath 不能为空");
        }
        Ok(Self { path, import_legacy: None, on_recovery: None, listeners: Default::default(), next_listener: Default::default(), observed_revision: Default::default(), write_generation: Default::default(), disposed: Default::default() })
    }
    /// Supply a legacy importer used when the file does not exist.
    pub fn with_import_legacy(mut self, f: impl Fn() -> Option<ProviderConfigUpdate> + 'static) -> Self {
        self.import_legacy = Some(Box::new(f));
        self
    }
    /// Supply a callback invoked when an invalid file is recovered from. The user's file is not overwritten by recovery.
    pub fn with_on_recovery(mut self, f: impl Fn(&ProviderConfigError) + 'static) -> Self {
        self.on_recovery = Some(Box::new(f));
        self
    }
    /// Path of the config file.
    pub fn path(&self) -> &Path {
        &self.path
    }
    fn assert_alive(&self) -> Result<()> {
        if self.disposed.get() {
            Err(ProviderConfigError::Disposed)
        } else {
            Ok(())
        }
    }

    /// read(): lock-free fast path when the file is already canonical; an invalid file is preserved
    /// byte for byte and the process degrades to an in-memory empty overlay.
    pub fn read(&self) -> Result<ProviderConfigSnapshot> {
        self.assert_alive()?;
        let snap = match self.read_current() {
            Ok(s) => s,
            Err(e) => {
                if let Some(cb) = &self.on_recovery {
                    cb(&e);
                }
                snapshot_from_update(ProviderConfigUpdate::empty())?
            }
        };
        let mut obs = self.observed_revision.borrow_mut();
        if obs.is_none() {
            *obs = Some(snap.revision.clone());
        }
        Ok(snap)
    }

    fn read_current(&self) -> Result<ProviderConfigSnapshot> {
        let file = read_json_if_exists(&self.path)?;
        if file.is_none() && self.import_legacy.is_none() {
            return snapshot_from_update(ProviderConfigUpdate::empty());
        }
        if let Some(v) = &file {
            let update = decode_provider_config_file(v)?;
            if serde_json::to_string(v)? == serde_json::to_string(&encode_provider_config_file(&update))? {
                return snapshot_from_update(update);
            }
        }
        let _lock = acquire_file_lock(&self.path, LOCK_MAX_WAIT_MS)?;
        self.read_locked()
    }

    fn read_locked(&self) -> Result<ProviderConfigSnapshot> {
        match read_json_if_exists(&self.path)? {
            None => {
                let imported = self.import_legacy.as_ref().and_then(|f| f());
                match imported {
                    Some(u) => snapshot_from_update(self.write_locked(u)?),
                    None => snapshot_from_update(ProviderConfigUpdate::empty()),
                }
            }
            Some(v) => {
                let update = decode_provider_config_file(&v)?;
                if serde_json::to_string(&v)? != serde_json::to_string(&encode_provider_config_file(&update))? {
                    self.write_locked(update.clone())?;
                }
                snapshot_from_update(update)
            }
        }
    }

    fn write_locked(&self, update: ProviderConfigUpdate) -> Result<ProviderConfigUpdate> {
        // validate the whole result through the same decoder before touching the disk
        let canonical = decode_provider_config_file(&encode_provider_config_file(&update))?;
        let encoded = encode_provider_config_file(&canonical);
        atomic_write_private_text_file(&self.path, &serde_json::to_string_pretty(&encoded)?)?;
        self.write_generation.set(self.write_generation.get() + 1);
        Ok(canonical)
    }

    /// Read-modify-write under the file lock. Notifies listeners with `updated` after the lock is released.
    pub fn update(&self, transform: impl FnOnce(&ProviderConfigSnapshot) -> ProviderConfigUpdate) -> Result<ProviderConfigSnapshot> {
        self.assert_alive()?;
        let snapshot = {
            let _lock = acquire_file_lock(&self.path, LOCK_MAX_WAIT_MS)?;
            let current = self.read_locked()?;
            let next = transform(&current);
            let committed = self.write_locked(next)?;
            let snap = snapshot_from_update(committed)?;
            *self.observed_revision.borrow_mut() = Some(snap.revision.clone());
            snap
        };
        self.emit("updated");
        Ok(snapshot)
    }

    /// Register a listener called with the change reason. Returns an id for [`Self::off`].
    pub fn on_did_change(&self, listener: impl Fn(&str) + 'static) -> Result<u64> {
        self.assert_alive()?;
        let id = self.next_listener.get();
        self.next_listener.set(id + 1);
        self.listeners.borrow_mut().push((id, Box::new(listener)));
        Ok(id)
    }
    /// Remove a listener by id.
    pub fn off(&self, id: u64) {
        self.listeners.borrow_mut().retain(|(i, _)| *i != id);
    }

    /// One polling step (the host owns the timer). Emits "poll-changed" when the on-disk revision differs from
    /// the last one this process observed or wrote. An unreadable file reports Err without emitting.
    pub fn poll_once(&self) -> Result<Option<&'static str>> {
        self.assert_alive()?;
        let generation = self.write_generation.get();
        let snap = match read_json_if_exists(&self.path)? {
            None => snapshot_from_update(ProviderConfigUpdate::empty())?,
            Some(v) => snapshot_from_update(decode_provider_config_file(&v)?)?,
        };
        if generation != self.write_generation.get() {
            return Ok(None);
        }
        if self.observed_revision.borrow().as_deref() == Some(snap.revision.as_str()) {
            return Ok(None);
        }
        *self.observed_revision.borrow_mut() = Some(snap.revision);
        self.emit("poll-changed");
        Ok(Some("poll-changed"))
    }

    fn emit(&self, reason: &str) {
        if self.disposed.get() {
            return;
        }
        for (_, l) in self.listeners.borrow().iter() {
            l(reason);
        }
    }
    /// Drop all listeners and refuse further use. Safe to call twice.
    pub fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        self.listeners.borrow_mut().clear();
    }
}

/// NodeModelSelectionConfigRepository: the default selection is one field of the personal file.
pub struct ModelSelectionConfigRepository<'a> {
    personal: &'a PersonalProviderConfigRepository,
    subscriptions: std::cell::RefCell<Vec<u64>>,
    disposed: std::cell::Cell<bool>,
}
impl<'a> ModelSelectionConfigRepository<'a> {
    /// Wrap the shared personal repository.
    pub fn new(personal: &'a PersonalProviderConfigRepository) -> Self {
        Self { personal, subscriptions: Default::default(), disposed: Default::default() }
    }
    fn alive(&self) -> Result<()> {
        if self.disposed.get() {
            invalid("NodeModelSelectionConfigRepository 已 dispose")
        } else {
            Ok(())
        }
    }
    /// Current default selection, if any.
    pub fn read(&self) -> Result<Option<ModelSelection>> {
        self.alive()?;
        Ok(self.personal.read()?.update.default_model_selection)
    }
    /// Set (or clear with `None`) the default selection, leaving the other fields as they are. Returns the stored value.
    pub fn save_configured_default(&self, selection: Option<ModelSelection>) -> Result<Option<ModelSelection>> {
        self.alive()?;
        let snap = self.personal.update(|cur| ProviderConfigUpdate { default_model_selection: selection, ..cur.update.clone() })?;
        Ok(snap.update.default_model_selection)
    }
    /// Register a listener on the underlying file; removed on [`Self::dispose`].
    pub fn on_did_change(&self, listener: impl Fn(&str) + 'static) -> Result<u64> {
        self.alive()?;
        let id = self.personal.on_did_change(listener)?;
        self.subscriptions.borrow_mut().push(id);
        Ok(id)
    }
    /// Remove this wrapper's listeners. The shared repository stays alive.
    pub fn dispose(&self) {
        if self.disposed.replace(true) {
            return;
        }
        for id in self.subscriptions.borrow_mut().drain(..) {
            self.personal.off(id);
        }
        // the shared personal repository stays alive (owned by the config runtime)
    }
}

/// runtime-paths.ts
pub const ZCODE_BUILTIN_PROVIDER_CONFIG_FILE_ENV: &str = "ZCODE_BUILTIN_PROVIDER_CONFIG_FILE";
/// Env var naming the personal provider config file.
pub const ZCODE_PERSONAL_PROVIDER_CONFIG_FILE_ENV: &str = "ZCODE_PERSONAL_PROVIDER_CONFIG_FILE";
/// Read both config paths from the environment through `get`. Returns `None` when neither is set; setting only one is an error. Values are trimmed.
pub fn resolve_provider_runtime_paths(get: impl Fn(&str) -> Option<String>) -> Result<Option<(String, String)>> {
    let b = get(ZCODE_BUILTIN_PROVIDER_CONFIG_FILE_ENV).map(|s| crate::identity::js_trim(&s).to_string()).filter(|s| !s.is_empty());
    let p = get(ZCODE_PERSONAL_PROVIDER_CONFIG_FILE_ENV).map(|s| crate::identity::js_trim(&s).to_string()).filter(|s| !s.is_empty());
    match (b, p) {
        (None, None) => Ok(None),
        (Some(b), Some(p)) => Ok(Some((b, p))),
        _ => invalid("ZCode Built-in 与 Personal Provider Config 路径必须同时提供"),
    }
}
