//! Setting service: `setting.json`, schema-lite validation (known keys, scalar types, defaults),
//! patch normalisation, serialized read-modify-write under a file lock, atomic replace,
//! corrupt-file quarantine, account-connection CAS, recentProjects dedupe/cap.
use crate::fsutil::{atomic_write, backup_corrupt, with_file_lock};
use crate::{ServiceError, ServiceResult};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::sync::Mutex;

const MAX_RECENT_PROJECTS: usize = 10;

#[derive(Clone, Copy)]
enum K {
    Bool,
    Str,
    NonEmptyStr,
    /// integer range, inclusive
    Int(i64, i64),
    NullInt(i64, i64),
    Array,
    Object,
    /// object or null
    ObjNull,
    Any,
}
struct F {
    name: &'static str,
    kind: K,
    /// default when absent (None => optional, no default)
    def: Option<fn() -> Value>,
}
macro_rules! f {
    ($n:expr, $k:expr) => { F { name: $n, kind: $k, def: None } };
    ($n:expr, $k:expr, $d:tt) => { F { name: $n, kind: $k, def: Some(|| json!($d)) } };
}

fn fields() -> &'static [F] {
    use K::*;
    static T: std::sync::OnceLock<Vec<F>> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        vec![
            f!("recentProjects", Array, []),
            f!("locale", Str, "en-US"),
            f!("shortcutBindings", Object),
            f!("localePreference", Str, "system"),
            f!("terminalInheritSystemProfile", Bool, true),
            f!("terminalFontFamily", NonEmptyStr),
            f!("integratedTerminalShell", Object),
            f!("httpProxy", NonEmptyStr),
            f!("httpProxyNoProxy", NonEmptyStr),
            f!("httpProxyCaCertPath", NonEmptyStr),
            f!("embeddedBrowserAllowInsecureCertificates", Bool, false),
            f!("embeddedBrowserViewportPreference", Any, {"mode": "auto"}),
            f!("computerUseComposerEntryHidden", Bool, true),
            f!("taskAutoArchiveEnabled", Bool, false),
            f!("taskAutoArchiveResetVersion", Int(1, 1), 1),
            f!("taskAutoArchiveOlderThanDays", Int(1, 365), 30),
            f!("taskAutoDeleteEnabled", Bool, false),
            f!("taskAutoDeleteAfterDays", NullInt(1, 365), null),
            f!("closeToTrayOnWindows", Bool, true),
            f!("closeToTrayOnWindowsMigrationInitialized", Bool, true),
            f!("closeToTrayLinuxMigrationInitialized", Bool, false),
            f!("keepAwakeWhileRunning", Bool, false),
            f!("desktopZoomLevel", Any),
            f!("desktopWindowSize", Object),
            f!("desktopChromiumHardwareAccelerationEnabled", Bool, true),
            f!("messageStreamShowReasoning", Bool, true),
            f!("messageStreamShowReasoningMigrationInitialized", Bool, true),
            f!("messageStreamShowTodos", Bool, false),
            f!("toolGroupingExploreEnabled", Bool, true),
            f!("toolGroupingTerminalEnabled", Bool, true),
            f!("toolGroupingChangesEnabled", Bool, false),
            f!("zcodeInteractionBehavior", Str, "queue"),
            f!("askUserQuestionAutoResolutionEnabled", Bool, true),
            f!("modelIoFullRetentionEnabled", Bool, false),
            f!("dynamicWorkflowMode", Str),
            f!("enabledBuiltinAgentCliProviders", Array, []),
            f!("startPlanRecommendationDismissed", Bool, false),
            f!("providerFamilyConnectionSelections", Object, {}),
            f!("providerFamilyDomain", NonEmptyStr),
            f!("providerFamilyDomainUpdatedAt", Int(0, i64::MAX)),
            f!("providerFamilyDomainMigrated", Bool, false),
            f!("nativeSearchEnhancementsEnabled", Bool, true),
            f!("toolSearchMode", Str, "off"),
            f!("onboardingOccupation", ObjNull),
            f!("proactiveSuggestionsEnabled", Bool),
            f!("memoryEnabled", Bool, true),
            f!("lastWorkspaceSession", Array, []),
            f!("lastActiveWorkspace", ObjNull),
            f!("remoteConversationWorkspaceBySourceServerId", Object),
            f!("sourceServers", Array, []),
            f!("connectionProfiles", Array, []),
            f!("sourceServerWorkspaceHistory", Array, []),
            f!("remoteStartupAutoReconnectEnabled", Bool),
            f!("sourceServerDirectoryMigrationVersion", Int(1, 1)),
            f!("remoteBoundaryOnboardingVersion", Int(2, 2)),
            f!("remoteBoundaryIntroAcknowledgedVersion", Int(1, 1)),
            f!("lastActiveTabIndex", Int(0, i64::MAX), 0),
            f!("lastActiveTaskByWorkspace", Object),
            f!("dataBaseDir", NonEmptyStr),
            f!("pendingPostUpdateReleaseNotes", Object),
            f!("receivePreviewUpdates", Bool, false),
            f!("autoDownloadAndInstallUpdates", Bool, false),
            f!("skippedElectronUpdateVersions", Object),
            f!("settingsSyncFirstRunPromptHandled", Bool),
            f!("webRemoteControlRelayV2Device", Object),
            f!("webRemoteControlExternalRelayDevice", Object),
            f!("webRemoteControlLastEnabledContext", Object),
            f!("zcodeEndpointOrigin", NonEmptyStr),
        ]
    })
}

fn find(name: &str) -> Option<&'static F> {
    fields().iter().find(|f| f.name == name)
}

fn check(f: &F, v: &Value) -> Result<(), String> {
    let ok = match f.kind {
        K::Bool => v.is_boolean(),
        K::Str => v.is_string(),
        K::NonEmptyStr => v.as_str().is_some_and(|s| !s.is_empty()),
        K::Int(lo, hi) => v.as_i64().is_some_and(|n| n >= lo && n <= hi),
        K::NullInt(lo, hi) => v.is_null() || v.as_i64().is_some_and(|n| n >= lo && n <= hi),
        K::Array => v.is_array(),
        K::Object => v.is_object(),
        K::ObjNull => v.is_object() || v.is_null() || v.is_string(),
        K::Any => true,
    };
    if ok { Ok(()) } else { Err(format!("invalid value for {}", f.name)) }
}

/// Parse a full settings document: strip unknown keys, drop invalid values (to default), fill defaults.
pub fn parse_settings(raw: &Value) -> Map<String, Value> {
    let empty = Map::new();
    let src = raw.as_object().unwrap_or(&empty);
    let mut out = Map::new();
    for f in fields() {
        match src.get(f.name) {
            Some(v) if check(f, v).is_ok() && !(v.is_null() && !matches!(f.kind, K::NullInt(..) | K::ObjNull)) => {
                out.insert(f.name.into(), v.clone());
            }
            _ => {
                if let Some(d) = f.def {
                    out.insert(f.name.into(), d());
                }
            }
        }
    }
    out
}

fn trimmed_or_remove(m: &mut Map<String, Value>, k: &str) {
    if let Some(Value::String(s)) = m.get(k) {
        let t = s.trim();
        if t.is_empty() {
            m.remove(k);
        } else {
            let t = t.to_string();
            m.insert(k.into(), Value::String(t));
        }
    }
}

/// Mirrors normalizeSettingsPatch: empty strings mean "clear", `locale` alone pins localePreference, etc.
/// A removed key is expressed as `Value::Null` in the returned patch (applied as deletion by `update`).
pub fn normalize_patch(patch: &Map<String, Value>) -> Map<String, Value> {
    let mut p = patch.clone();
    if p.contains_key("locale") && !p.contains_key("localePreference") {
        if let Some(l) = p.get("locale").filter(|v| v.is_string()).cloned() {
            p.insert("localePreference".into(), l);
        }
    }
    for k in ["terminalFontFamily", "httpProxy", "httpProxyNoProxy", "httpProxyCaCertPath", "zcodeEndpointOrigin"] {
        if matches!(p.get(k), Some(Value::String(_))) {
            trimmed_or_remove(&mut p, k);
            if !p.contains_key(k) {
                p.insert(k.into(), Value::Null);
            }
        }
    }
    if let Some(Value::Object(sel)) = p.get("integratedTerminalShell").cloned() {
        match sel.get("mode").and_then(|m| m.as_str()) {
            Some("auto") => {
                p.insert("integratedTerminalShell".into(), Value::Null);
            }
            Some("shell") => {
                let mut s = sel.clone();
                for k in ["id", "label", "path"] {
                    if let Some(Value::String(v)) = s.get(k) {
                        let t = v.trim().to_string();
                        s.insert(k.into(), Value::String(t));
                    }
                }
                p.insert("integratedTerminalShell".into(), Value::Object(s));
            }
            _ => {}
        }
    }
    if let Some(Value::String(s)) = p.get("providerFamilyDomain") {
        if s.trim().is_empty() {
            p.insert("providerFamilyDomain".into(), Value::Null);
        }
    }
    if p.get("dynamicWorkflowMode").and_then(|v| v.as_str()) == Some("") {
        p.insert("dynamicWorkflowMode".into(), Value::Null);
    }
    p
}

fn validate_patch(p: &Map<String, Value>) -> ServiceResult<()> {
    for (k, v) in p {
        let f = find(k).ok_or_else(|| ServiceError::Invalid(format!("unknown setting {k}")))?;
        // null = explicit clear (from normalisation) for optional fields; taskAutoDeleteAfterDays allows null itself
        if v.is_null() && f.def.is_none() {
            continue;
        }
        if v.is_null() && matches!(f.kind, K::NullInt(..) | K::ObjNull) {
            continue;
        }
        if k == "dynamicWorkflowMode" || k == "providerFamilyDomain" {
            check(f, v).map_err(ServiceError::Invalid)?;
            continue;
        }
        check(f, v).map_err(ServiceError::Invalid)?;
    }
    Ok(())
}

/// The three fields compared by the account-connection CAS.
#[derive(Debug, Clone, Default)]
pub struct ExpectedAccountSettings {
    pub provider_family_domain: Option<String>,
    pub provider_family_domain_updated_at: Option<u64>,
    pub provider_family_connection_selections: Option<Value>,
}
impl ExpectedAccountSettings {
    pub fn from_value(v: &Value) -> Self {
        Self {
            provider_family_domain: v.get("providerFamilyDomain").and_then(|x| x.as_str()).map(String::from),
            provider_family_domain_updated_at: v.get("providerFamilyDomainUpdatedAt").and_then(|x| x.as_u64()),
            provider_family_connection_selections: v.get("providerFamilyConnectionSelections").cloned(),
        }
    }
}

pub struct SettingService {
    file: PathBuf,
    queue: Mutex<()>,
}

fn needs_migration_persist(raw: &Value) -> bool {
    let Some(o) = raw.as_object() else { return false };
    o.get("remoteBoundaryOnboardingVersion").and_then(|v| v.as_i64()) == Some(3)
        || o.get("closeToTrayOnWindowsMigrationInitialized") != Some(&Value::Bool(true))
        || o.get("messageStreamShowReasoningMigrationInitialized") != Some(&Value::Bool(true))
        || o.get("taskAutoArchiveResetVersion").and_then(|v| v.as_i64()) != Some(1)
}

impl SettingService {
    pub fn new(file: PathBuf) -> Self {
        Self { file, queue: Mutex::new(()) }
    }

    fn read_raw(&self) -> Option<Value> {
        match std::fs::read_to_string(&self.file) {
            Ok(s) => match serde_json::from_str::<Value>(&s) {
                Ok(v) => Some(v),
                Err(_) => {
                    backup_corrupt(&self.file);
                    None
                }
            },
            Err(_) => None,
        }
    }
    fn read_settings(&self) -> Map<String, Value> {
        parse_settings(&self.read_raw().unwrap_or(Value::Null))
    }
    fn write_settings(&self, m: &Map<String, Value>) -> ServiceResult<()> {
        let s = serde_json::to_string_pretty(&Value::Object(m.clone()))?;
        atomic_write(&self.file, s.as_bytes(), false)
    }

    /// Full settings (defaults filled). Persists pending migrations once, like the original.
    pub fn get(&self) -> ServiceResult<Value> {
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let raw = self.read_raw();
        let settings = parse_settings(raw.as_ref().unwrap_or(&Value::Null));
        if raw.as_ref().is_some_and(needs_migration_persist) {
            with_file_lock(&self.file, || {
                let latest = parse_settings(&self.read_raw().unwrap_or(Value::Null));
                self.write_settings(&latest)
            })?;
        }
        Ok(Value::Object(settings))
    }

    pub fn update(&self, patch: &Value, expected: Option<&ExpectedAccountSettings>) -> ServiceResult<()> {
        let patch_obj = patch
            .as_object()
            .ok_or_else(|| ServiceError::Invalid("patch must be an object".into()))?;
        let _g = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        with_file_lock(&self.file, || {
            let norm = normalize_patch(patch_obj);
            validate_patch(&norm)?;
            let mut current = self.read_settings();
            let writes_connections = patch_obj.contains_key("providerFamilyConnectionSelections");
            if writes_connections && expected.and_then(|e| e.provider_family_domain_updated_at).is_none() {
                return Err(ServiceError::ui("reev.error.ACCOUNT_CONNECTION_CAS_REQUIRED", "Account connection CAS required"));
            }
            if let Some(e) = expected {
                let cur_domain = current.get("providerFamilyDomain").and_then(|v| v.as_str()).map(String::from);
                let cur_ts = current.get("providerFamilyDomainUpdatedAt").and_then(|v| v.as_u64()).unwrap_or(0);
                let cur_sel = current.get("providerFamilyConnectionSelections").cloned().unwrap_or(json!({}));
                let exp_sel = e.provider_family_connection_selections.clone().unwrap_or(json!({}));
                if cur_domain != e.provider_family_domain
                    || e.provider_family_domain_updated_at.is_some_and(|t| t != cur_ts)
                    || cur_sel != exp_sel
                {
                    return Err(ServiceError::ui("reev.error.ACCOUNT_CONNECTION_SETTINGS_CHANGED", "Account connection settings changed"));
                }
            }
            for (k, v) in &norm {
                if v.is_null() && !matches!(find(k).map(|f| f.kind), Some(K::NullInt(..)) | Some(K::ObjNull)) {
                    current.remove(k);
                } else if v.is_null() && find(k).is_some_and(|f| f.def.is_none()) {
                    current.remove(k);
                } else {
                    current.insert(k.clone(), v.clone());
                }
            }
            let mut merged = parse_settings(&Value::Object(current));
            if writes_connections {
                let cur_ts = self.read_settings().get("providerFamilyDomainUpdatedAt").and_then(|v| v.as_u64()).unwrap_or(0);
                let want = norm.get("providerFamilyDomainUpdatedAt").and_then(|v| v.as_u64()).unwrap_or_else(now_ms);
                merged.insert("providerFamilyDomainUpdatedAt".into(), json!(want.max(cur_ts + 1)));
            }
            if let Some(Value::Array(a)) = merged.get("recentProjects").cloned() {
                let mut seen = std::collections::HashSet::new();
                let dedup: Vec<Value> = a
                    .into_iter()
                    .filter(|v| seen.insert(v.to_string()))
                    .take(MAX_RECENT_PROJECTS)
                    .collect();
                merged.insert("recentProjects".into(), Value::Array(dedup));
            }
            self.write_settings(&merged)
        })
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}
