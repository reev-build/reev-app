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
    NonEmptyStr,
    /// integer range, inclusive
    Int(i64, i64),
    NullInt(i64, i64),
    Object,
    /// one of the given strings
    Enum(&'static [&'static str]),
    /// null or one of the given strings
    NullEnum(&'static [&'static str]),
    /// array whose elements are each one of the given strings
    EnumArray(&'static [&'static str]),
    /// array of strings
    StrArray,
    /// embedded browser viewport preference (strict shape)
    Viewport,
    /// named zod shape (see valid_shape)
    Shape(&'static str),
    /// null or a named zod shape
    NullShape(&'static str),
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
            f!("recentProjects", StrArray, []),
            f!("locale", Enum(&["en-US"]), "en-US"),
            f!("shortcutBindings", Shape("string-array-map")),
            f!("localePreference", Enum(&["system", "en-US"]), "system"),
            f!("terminalInheritSystemProfile", Bool, true),
            f!("terminalFontFamily", NonEmptyStr),
            f!("integratedTerminalShell", Shape("terminal-shell")),
            f!("httpProxy", NonEmptyStr),
            f!("httpProxyNoProxy", NonEmptyStr),
            f!("httpProxyCaCertPath", NonEmptyStr),
            f!("embeddedBrowserAllowInsecureCertificates", Bool, false),
            f!("embeddedBrowserViewportPreference", Viewport, {"mode": "normal", "viewport": {"width": 393, "height": 852}, "zoom": "fit"}),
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
            f!("desktopZoomLevel", Int(-3, 5)),
            f!("desktopWindowSize", Object),
            f!("desktopChromiumHardwareAccelerationEnabled", Bool, true),
            f!("messageStreamShowReasoning", Bool, true),
            f!("messageStreamShowReasoningMigrationInitialized", Bool, true),
            f!("messageStreamShowTodos", Bool, false),
            f!("toolGroupingExploreEnabled", Bool, true),
            f!("toolGroupingTerminalEnabled", Bool, true),
            f!("toolGroupingChangesEnabled", Bool, false),
            f!("zcodeInteractionBehavior", Enum(&["queue", "guide"]), "queue"),
            f!("askUserQuestionAutoResolutionEnabled", Bool, true),
            f!("modelIoFullRetentionEnabled", Bool, false),
            f!("dynamicWorkflowMode", Enum(&["disabled", "onDemand", "alwaysOn"])),
            f!("enabledBuiltinAgentCliProviders", EnumArray(&["claude", "opencode", "gemini", "codex", "glm"]), ["glm"]),
            f!("startPlanRecommendationDismissed", Bool, false),
            f!("providerFamilyConnectionSelections", Shape("pf-selections"), {}),
            f!("providerFamilyDomain", Enum(&["zai", "bigmodel"])),
            f!("providerFamilyDomainUpdatedAt", Int(0, i64::MAX)),
            f!("providerFamilyDomainMigrated", Bool, false),
            f!("nativeSearchEnhancementsEnabled", Bool, true),
            f!("toolSearchMode", Enum(&["auto", "local", "off"]), "off"),
            f!(
            "onboardingOccupation",
            NullEnum(&[
                "office", "developer", "independent", "infrastructure", "product", "design",
                "student", "creator", "operations", "marketing", "finance", "accounting",
                "legal", "other",
            ])
        ),
            f!("proactiveSuggestionsEnabled", Bool),
            f!("memoryEnabled", Bool, true),
            f!("lastWorkspaceSession", Shape("session-array"), []),
            f!("lastActiveWorkspace", NullShape("session-entry")),
            f!("remoteConversationWorkspaceBySourceServerId", Shape("remote-conversation-map")),
            f!("sourceServers", Shape("source-server-array"), []),
            f!("connectionProfiles", Shape("connection-profile-array"), []),
            f!("sourceServerWorkspaceHistory", Shape("server-history-array"), []),
            f!("remoteStartupAutoReconnectEnabled", Bool),
            f!("sourceServerDirectoryMigrationVersion", Int(1, 1)),
            f!("remoteBoundaryOnboardingVersion", Int(2, 2)),
            f!("remoteBoundaryIntroAcknowledgedVersion", Int(1, 1)),
            f!("lastActiveTabIndex", Int(0, i64::MAX), 0),
            f!("lastActiveTaskByWorkspace", Shape("string-map")),
            f!("dataBaseDir", NonEmptyStr),
            f!("pendingPostUpdateReleaseNotes", Shape("release-notes")),
            f!("receivePreviewUpdates", Bool, false),
            f!("autoDownloadAndInstallUpdates", Bool, false),
            f!("skippedElectronUpdateVersions", Shape("skipped-versions"), {}),
            f!("settingsSyncFirstRunPromptHandled", Bool),
            f!("webRemoteControlRelayV2Device", Shape("relay-v2-device")),
            f!("webRemoteControlExternalRelayDevice", Shape("external-relay-device")),
            f!("webRemoteControlLastEnabledContext", Shape("last-enabled-context")),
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
        K::NonEmptyStr => v.as_str().is_some_and(|s| !s.is_empty()),
        K::Int(lo, hi) => v.as_i64().is_some_and(|n| n >= lo && n <= hi),
        K::NullInt(lo, hi) => v.is_null() || v.as_i64().is_some_and(|n| n >= lo && n <= hi),
        K::Object => v.is_object(),
        K::Enum(opts) => v.as_str().is_some_and(|s| opts.contains(&s)),
        K::NullEnum(opts) => v.is_null() || v.as_str().is_some_and(|s| opts.contains(&s)),
        K::EnumArray(opts) => v
            .as_array()
            .is_some_and(|a| a.iter().all(|e| e.as_str().is_some_and(|s| opts.contains(&s)))),
        K::StrArray => v
            .as_array()
            .is_some_and(|a| a.iter().all(Value::is_string)),
        K::Viewport => valid_viewport_preference(v),
        K::Shape(n) => valid_shape(n, v),
        K::NullShape(n) => v.is_null() || valid_shape(n, v),
    };
    if ok { Ok(()) } else { Err(format!("invalid value for {}", f.name)) }
}

/// Parse a full settings document: sanitizers + one-time migrations first (TS preprocess chain),
/// then strict validation - any remaining invalid known field resets the WHOLE document to
/// defaults, like `appSettingsSchema.safeParse` failing; unknown keys are stripped, defaults filled.
pub fn parse_settings(raw: &Value) -> Map<String, Value> {
    let empty = Map::new();
    let src = raw.as_object().unwrap_or(&empty);
    let mut o = src.clone();
    preprocess(&mut o);
    for f in fields() {
        if let Some(v) = o.get(f.name) {
            if check(f, v).is_err() || (v.is_null() && !nullable(f.kind)) {
                return defaults_map();
            }
        }
    }
    let mut out = Map::new();
    for f in fields() {
        match o.get(f.name) {
            Some(v) if !v.is_null() || nullable(f.kind) => {
                let mut v = v.clone();
                if matches!(f.kind, K::NonEmptyStr) {
                    if let Some(s) = v.as_str() {
                        v = json!(s.trim());
                    }
                }
                fill_shape_defaults(f, &mut v);
                out.insert(f.name.into(), v);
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

fn nullable(k: K) -> bool {
    matches!(k, K::NullInt(..) | K::NullEnum(..) | K::NullShape(..))
}

fn defaults_map() -> Map<String, Value> {
    let mut out = Map::new();
    for f in fields() {
        if let Some(d) = f.def {
            out.insert(f.name.into(), d());
        }
    }
    out
}

/// The TS `z.preprocess` chain, in the same (innermost-first) order.
/// `migrateLegacyWorkspaceSession` (lastOpenTabs/remoteWorkspaceHistory) is deliberately not
/// ported: Reev is a new app with no legacy installs (parent ruling).
fn preprocess(o: &mut Map<String, Value>) {
    // migrateTaskAutoArchiveReset: a legacy enabled toggle without the reset marker is forced off
    // once, so the fixed archiver never sweeps history unannounced.
    if o.get("taskAutoArchiveResetVersion").and_then(Value::as_i64) != Some(1) {
        o.insert("taskAutoArchiveEnabled".into(), Value::Bool(false));
        o.insert("taskAutoArchiveResetVersion".into(), json!(1));
    }
    // migrateRemoteBoundaryIntroAcknowledgement: a stored 3 (newer build) is folded back to the
    // v2 contract with the acknowledgement carried over, instead of resetting everything.
    if o.get("remoteBoundaryOnboardingVersion").and_then(Value::as_i64) == Some(3) {
        o.insert("remoteBoundaryOnboardingVersion".into(), json!(2));
        o.insert("remoteBoundaryIntroAcknowledgedVersion".into(), json!(1));
    }
    // migrateLegacyBuiltinAgentCliProviders: third-party CLI providers are retired; the enabled
    // list always normalizes to the single ZCode Agent provider.
    o.insert("enabledBuiltinAgentCliProviders".into(), json!(["glm"]));
    sanitize_zcode_endpoint_origin(o);
    // migrateLegacyLocalePreference: legacy files pin localePreference from locale.
    if !o.contains_key("localePreference") {
        if let Some(l) = o.get("locale").and_then(Value::as_str) {
            if l == "en-US" {
                o.insert("localePreference".into(), json!(l));
            }
        }
    }
    // migrateCloseToTrayOnWindowsDefault / migrateMessageStreamShowReasoningDefault: legacy files
    // cannot distinguish default-false from user-false, so both are switched on once and marked.
    if o.get("closeToTrayOnWindowsMigrationInitialized") != Some(&Value::Bool(true)) {
        o.insert("closeToTrayOnWindows".into(), Value::Bool(true));
        o.insert("closeToTrayOnWindowsMigrationInitialized".into(), Value::Bool(true));
    }
    if o.get("messageStreamShowReasoningMigrationInitialized") != Some(&Value::Bool(true)) {
        o.insert("messageStreamShowReasoning".into(), Value::Bool(true));
        o.insert("messageStreamShowReasoningMigrationInitialized".into(), Value::Bool(true));
    }
    // Non-critical preferences with their own sanitize-and-drop pass in TS (a bad value must not
    // reset the whole document); patch writes stay strict.
    if let Some(v) = o.get("desktopWindowSize") {
        if !valid_desktop_window_size(v) {
            o.remove("desktopWindowSize");
        }
    }
    if let Some(v) = o.get("embeddedBrowserViewportPreference") {
        if !valid_viewport_preference(v) {
            o.remove("embeddedBrowserViewportPreference");
        }
    }
    // dynamicWorkflowMode uses `.catch(undefined)`: an unknown mode is dropped, not fatal.
    if let Some(v) = o.get("dynamicWorkflowMode") {
        if !matches!(v.as_str(), Some("disabled" | "onDemand" | "alwaysOn")) {
            o.remove("dynamicWorkflowMode");
        }
    }
}

fn sanitize_zcode_endpoint_origin(o: &mut Map<String, Value>) {
    let Some(v) = o.get("zcodeEndpointOrigin").cloned() else { return };
    let normalized = v.as_str().and_then(|s| {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        let u = url::Url::parse(t).ok()?;
        if u.scheme() != "http" && u.scheme() != "https" {
            return None;
        }
        Some(u.origin().ascii_serialization())
    });
    match normalized {
        Some(origin) => {
            o.insert("zcodeEndpointOrigin".into(), json!(origin));
        }
        // A bad dev-override value only loses its own key, never the whole settings read.
        None => {
            o.remove("zcodeEndpointOrigin");
        }
    }
}

fn strict_str_keys(v: &Value, keys: &[&str]) -> bool {
    let Some(m) = v.as_object() else { return false };
    m.len() == keys.len() && keys.iter().all(|k| m.contains_key(*k))
}

fn valid_desktop_window_size(v: &Value) -> bool {
    // z.object (non-strict): extra keys are stripped, required keys must be typed.
    let Some(m) = v.as_object() else { return false };
    if !["width", "height", "maximized"].iter().all(|k| m.contains_key(*k)) {
        return false;
    }
    let wh = |k: &str, lo: i64| m.get(k).and_then(Value::as_i64).is_some_and(|n| n >= lo);
    wh("width", 480) && wh("height", 640) && m.get("maximized").is_some_and(Value::is_boolean)
}


// ---- zod shape ports (packages/shared validationAppSettings.ts + source-server/contracts.ts) ----

fn ne_str(v: &Value) -> bool {
    // nonEmptyStringSchema: trimmed, min 1
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn opt_ne_str(m: &Map<String, Value>, k: &str) -> bool {
    m.get(k).is_none_or(ne_str)
}
fn opt_str(m: &Map<String, Value>, k: &str) -> bool {
    m.get(k).is_none_or(|v| v.is_string())
}
fn opt_ts(m: &Map<String, Value>, k: &str) -> bool {
    // timestampSchema: int >= 0
    m.get(k).is_none_or(|v| v.as_i64().is_some_and(|n| n >= 0))
}
fn is_uuid(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let lens = [8, 4, 4, 4, 12];
    parts.len() == 5
        && parts.iter().zip(lens).all(|(p, l)| p.len() == l && p.chars().all(|c| c.is_ascii_hexdigit()))
}
fn opt_uuid(m: &Map<String, Value>, k: &str) -> bool {
    m.get(k).is_none_or(|v| v.as_str().is_some_and(is_uuid))
}
fn is_url(s: &str) -> bool {
    url::Url::parse(s).is_ok()
}

const KNOWN_PACKAGE_IDS: &[&str] = &["server-bundle", "node-runtime", "node-pty", "glm", "bfs", "ripgrep", "ugrep"];
const ASSET_INSTALL_MODES: &[&str] = &["local-download-upload", "remote-download"];

fn valid_wsl_user(s: &str) -> bool {
    let u = s.trim();
    !u.is_empty()
        && u.chars().count() <= 64
        && !u.chars().any(|c| (c as u32) < 32 || c == '\u{7f}')
        && !u.contains(':')
        && !u.contains('/')
        && !u.contains('\\')
}

/// remoteWorkspaceTargetSchema / sourceServerProfileTargetSchema (ssh|wsl|docker) plus the
/// workspace-session-only "server" variant when `allow_server` is set.
fn strict_keys(m: &Map<String, Value>, keys: &[&str]) -> bool {
    m.keys().all(|k| keys.contains(&k.as_str()))
}

fn valid_remote_target(v: &Value, allow_server: bool, strict: bool) -> bool {
    let Some(m) = v.as_object() else { return false };
    match m.get("kind").and_then(Value::as_str) {
        Some("ssh") => {
            if strict
                && !strict_keys(m, &["kind", "host", "port", "username", "sshConfigAlias", "privateKeyPath",
                    "assetInstallMode", "resourcePackages", "passwordCredentialKey", "privateKeyPassphraseCredentialKey"])
            {
                return false;
            }
            ne_str(m.get("host").unwrap_or(&Value::Null))
                && m.get("port").is_none_or(|p| p.as_i64().is_some_and(|n| (1..=65535).contains(&n)))
                && ne_str(m.get("username").unwrap_or(&Value::Null))
                && opt_ne_str(m, "sshConfigAlias")
                && opt_str(m, "privateKeyPath")
                && m.get("assetInstallMode").is_none_or(|x| x.as_str().is_some_and(|s| ASSET_INSTALL_MODES.contains(&s)))
                && m.get("resourcePackages").is_none_or(|rp| {
                    rp.as_object().is_some_and(|o| {
                        o.get("selectedPackageIds").is_none_or(|ids| {
                            ids.as_array().is_some_and(|a| {
                                a.iter().all(|e| e.as_str().is_some_and(|s| KNOWN_PACKAGE_IDS.contains(&s)))
                            })
                        })
                    })
                })
                && opt_ne_str(m, "passwordCredentialKey")
                && opt_ne_str(m, "privateKeyPassphraseCredentialKey")
        }
        Some("wsl") => {
            (!strict || strict_keys(m, &["kind", "distro", "user"]))
                && opt_str(m, "distro")
                && m.get("user").is_none_or(|u| u.as_str().is_some_and(valid_wsl_user))
        }
        Some("docker") => {
            (!strict || strict_keys(m, &["kind", "container"]))
                && ne_str(m.get("container").unwrap_or(&Value::Null))
        }
        Some("server") if allow_server => {
            m.get("url").and_then(Value::as_str).is_some_and(is_url)
                && opt_ne_str(m, "name")
                && opt_str(m, "workspacePath")
                && opt_ne_str(m, "serverId")
                && opt_ne_str(m, "tokenCredentialKey")
        }
        _ => false,
    }
}

fn valid_session_entry(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    let purpose = m.get("workspacePurpose").is_none_or(|p| matches!(p.as_str(), Some("project" | "conversation")));
    if !purpose || !ne_str(m.get("workspacePath").unwrap_or(&Value::Null)) {
        return false;
    }
    match m.get("kind").and_then(Value::as_str) {
        Some("local") => true,
        Some("remote") => {
            opt_ne_str(m, "localWorkspacePath")
                && opt_ne_str(m, "workspaceIdentity")
                && m.get("target").is_some_and(|t| valid_remote_target(t, true, false))
                && m.get("lastOpenedAt").and_then(Value::as_i64).is_some_and(|n| n >= 0)
                && matches!(m.get("lastConnectionStatus").and_then(Value::as_str), Some("connected" | "failed"))
                && opt_str(m, "lastConnectionError")
        }
        _ => false,
    }
}

fn valid_source_server(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    strict_keys(m, &["sourceServerId", "displayName", "osUser", "hostname", "lastSeenVersion",
        "lastOnlineAt", "preferredProfileId", "installState", "declaredWorkspaces"])
        && m.get("sourceServerId").and_then(Value::as_str).is_some_and(is_uuid)
        && ne_str(m.get("displayName").unwrap_or(&Value::Null))
        && opt_ne_str(m, "osUser")
        && opt_ne_str(m, "hostname")
        && opt_ne_str(m, "lastSeenVersion")
        && opt_ts(m, "lastOnlineAt")
        && opt_uuid(m, "preferredProfileId")
        && m.get("installState").is_none_or(|x| matches!(x.as_str(), Some("installed" | "uninstalled")))
        && m.get("declaredWorkspaces").is_none_or(|w| {
            w.as_array().is_some_and(|a| {
                a.iter().all(|e| {
                    e.as_object().is_some_and(|o| {
                        strict_keys(o, &["workspacePath", "workspaceIdentity", "label"])
                            && ne_str(o.get("workspacePath").unwrap_or(&Value::Null))
                            && ne_str(o.get("workspaceIdentity").unwrap_or(&Value::Null))
                            && opt_ne_str(o, "label")
                    })
                })
            })
        })
}

fn valid_connection_profile(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    if !(m.get("profileId").and_then(Value::as_str).is_some_and(is_uuid)
        && opt_uuid(m, "sourceServerId")
        && opt_ne_str(m, "displayName")
        && opt_ts(m, "lastConnectedAt")
        && opt_str(m, "lastConnectError")
        && m.get("createdAt").and_then(Value::as_i64).is_some_and(|n| n >= 0)
        && m.get("lifecycleState").is_none_or(|x| matches!(x.as_str(), Some("active" | "retired")))
        && m.get("retiredReason").is_none_or(|x| x.as_str() == Some("source-reinstalled"))
        && opt_ts(m, "retiredAt"))
    {
        return false;
    }
    if !strict_keys(m, &["profileId", "sourceServerId", "displayName", "lastConnectedAt",
        "lastConnectError", "createdAt", "lifecycleState", "retiredReason", "retiredAt",
        "transport", "target"])
    {
        return false;
    }
    match m.get("transport").and_then(Value::as_str) {
        Some("ssh" | "wsl" | "docker") => m.get("target").is_some_and(|t| valid_remote_target(t, false, true)),
        _ => false,
    }
}

fn valid_server_history_entry(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    strict_keys(m, &["workspacePath", "workspaceIdentity", "legacyWorkspaceIdentity",
        "profileId", "sourceServerId", "lastOpenedAt"])
        && ne_str(m.get("workspacePath").unwrap_or(&Value::Null))
        && opt_ne_str(m, "workspaceIdentity")
        && opt_ne_str(m, "legacyWorkspaceIdentity")
        && m.get("profileId").and_then(Value::as_str).is_some_and(is_uuid)
        && opt_uuid(m, "sourceServerId")
        && m.get("lastOpenedAt").and_then(Value::as_i64).is_some_and(|n| n >= 0)
}

fn valid_terminal_shell(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    match m.get("mode").and_then(Value::as_str) {
        Some("auto") => true,
        Some("shell") => {
            matches!(m.get("dialect").and_then(Value::as_str), Some("cmd" | "git-bash"))
                && ne_str(m.get("id").unwrap_or(&Value::Null))
                && ne_str(m.get("label").unwrap_or(&Value::Null))
                && ne_str(m.get("path").unwrap_or(&Value::Null))
        }
        _ => false,
    }
}

fn valid_pf_selection(v: &Value) -> bool {
    let Some(m) = v.as_object() else { return false };
    match m.get("kind").and_then(Value::as_str) {
        Some("start-plan" | "individual-coding-plan") => m.len() == 1, // strict
        Some("team-coding-plan") => {
            m.len() == 4
                && ne_str(m.get("productId").unwrap_or(&Value::Null))
                && ne_str(m.get("organizationId").unwrap_or(&Value::Null))
                && ne_str(m.get("projectId").unwrap_or(&Value::Null))
        }
        _ => false,
    }
}

fn valid_shape(name: &str, v: &Value) -> bool {
    match name {
        "session-array" => v.as_array().is_some_and(|a| a.iter().all(valid_session_entry)),
        "session-entry" => valid_session_entry(v),
        "remote-conversation-map" => v.as_object().is_some_and(|m| {
            m.values().all(|e| {
                e.as_object().is_some_and(|o| {
                    o.len() == 2
                        && ne_str(o.get("workspacePath").unwrap_or(&Value::Null))
                        && o.get("lastResolvedAt").and_then(Value::as_i64).is_some_and(|n| n >= 0)
                })
            })
        }),
        "source-server-array" => v.as_array().is_some_and(|a| a.iter().all(valid_source_server)),
        "connection-profile-array" => {
            v.as_array().is_some_and(|a| a.iter().all(valid_connection_profile))
        }
        "server-history-array" => {
            v.as_array().is_some_and(|a| a.iter().all(valid_server_history_entry))
        }
        "terminal-shell" => valid_terminal_shell(v),
        "pf-selections" => v.as_object().is_some_and(|m| {
            m.keys().all(|k| k == "zai" || k == "bigmodel") && m.values().all(valid_pf_selection)
        }),
        "string-array-map" => v.as_object().is_some_and(|m| {
            m.values().all(|a| a.as_array().is_some_and(|x| x.iter().all(Value::is_string)))
        }),
        "string-map" => v.as_object().is_some_and(|m| m.values().all(Value::is_string)),
        "release-notes" => v.as_object().is_some_and(|m| {
            ne_str(m.get("version").unwrap_or(&Value::Null))
                && ne_str(m.get("title").unwrap_or(&Value::Null))
                && ne_str(m.get("markdown").unwrap_or(&Value::Null))
                && opt_ne_str(m, "releaseDate")
        }),
        "skipped-versions" => v
            .as_object()
            .is_some_and(|m| m.keys().all(|k| k == "stable" || k == "preview") && m.values().all(ne_str)),
        "relay-v2-device" => v.as_object().is_some_and(|m| {
            m.get("deviceSid").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                && m.get("userId").and_then(Value::as_str).is_some_and(|s| !s.is_empty())
                && m.get("endpointOrigin").and_then(Value::as_str).is_some_and(is_url)
        }),
        "external-relay-device" => v
            .as_object()
            .is_some_and(|m| ne_str(m.get("deviceSid").unwrap_or(&Value::Null))),
        "last-enabled-context" => v.as_object().is_some_and(|m| {
            ne_str(m.get("workspacePath").unwrap_or(&Value::Null))
                && opt_ne_str(m, "workspaceIdentity")
                && opt_ne_str(m, "initialTaskId")
        }),
        _ => false,
    }
}

/// Nested zod defaults the TS schema fills during parse, plus .trim() output normalization for
/// nonEmptyString positions; applied so get() output matches.
fn trim_ne(m: &mut Map<String, Value>, k: &str) {
    if let Some(Value::String(s)) = m.get_mut(k) {
        let t = s.trim().to_string();
        *s = t;
    }
}
fn trim_target(t: &mut Value) {
    let Some(m) = t.as_object_mut() else { return };
    for k in ["host", "username", "sshConfigAlias", "container", "passwordCredentialKey",
        "privateKeyPassphraseCredentialKey", "name", "serverId", "tokenCredentialKey"]
    {
        trim_ne(m, k);
    }
}
fn normalize_session_entry(m: &mut Map<String, Value>) {
    trim_ne(m, "workspacePath");
    trim_ne(m, "localWorkspacePath");
    trim_ne(m, "workspaceIdentity");
    m.entry("workspacePurpose".to_string()).or_insert(json!("project"));
    if let Some(t) = m.get_mut("target") {
        trim_target(t);
    }
}
fn fill_shape_defaults(f: &F, v: &mut Value) {
    match f.name {
        "lastWorkspaceSession" => {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut().filter_map(Value::as_object_mut) {
                    normalize_session_entry(e);
                }
            }
        }
        "lastActiveWorkspace" => {
            if let Some(o) = v.as_object_mut() {
                normalize_session_entry(o);
            }
        }
        "sourceServers" => {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut().filter_map(Value::as_object_mut) {
                    for k in ["displayName", "osUser", "hostname", "lastSeenVersion"] {
                        trim_ne(e, k);
                    }
                    e.entry("installState".to_string()).or_insert(json!("installed"));
                    if let Some(Value::Array(ws)) = e.get_mut("declaredWorkspaces") {
                        for w in ws.iter_mut().filter_map(Value::as_object_mut) {
                            trim_ne(w, "workspacePath");
                            trim_ne(w, "workspaceIdentity");
                            trim_ne(w, "label");
                        }
                    }
                    e.entry("declaredWorkspaces".to_string()).or_insert(json!([]));
                }
            }
        }
        "connectionProfiles" => {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut().filter_map(Value::as_object_mut) {
                    trim_ne(e, "displayName");
                    e.entry("lifecycleState".to_string()).or_insert(json!("active"));
                    if let Some(t) = e.get_mut("target") {
                        trim_target(t);
                    }
                }
            }
        }
        "sourceServerWorkspaceHistory" => {
            if let Some(a) = v.as_array_mut() {
                for e in a.iter_mut().filter_map(Value::as_object_mut) {
                    trim_ne(e, "workspacePath");
                    trim_ne(e, "workspaceIdentity");
                    trim_ne(e, "legacyWorkspaceIdentity");
                }
            }
        }
        "integratedTerminalShell" => {
            if let Some(m) = v.as_object_mut() {
                for k in ["id", "label", "path"] {
                    trim_ne(m, k);
                }
            }
        }
        "providerFamilyConnectionSelections" => {
            if let Some(m) = v.as_object_mut() {
                for sel in m.values_mut().filter_map(Value::as_object_mut) {
                    for k in ["productId", "organizationId", "projectId"] {
                        trim_ne(sel, k);
                    }
                }
            }
        }
        "remoteConversationWorkspaceBySourceServerId" => {
            if let Some(m) = v.as_object_mut() {
                for e in m.values_mut().filter_map(Value::as_object_mut) {
                    trim_ne(e, "workspacePath");
                }
            }
        }
        "pendingPostUpdateReleaseNotes" => {
            if let Some(m) = v.as_object_mut() {
                for k in ["version", "title", "markdown", "releaseDate"] {
                    trim_ne(m, k);
                }
            }
        }
        "webRemoteControlLastEnabledContext" => {
            if let Some(m) = v.as_object_mut() {
                for k in ["workspacePath", "workspaceIdentity", "initialTaskId"] {
                    trim_ne(m, k);
                }
            }
        }
        "webRemoteControlExternalRelayDevice" => {
            if let Some(m) = v.as_object_mut() {
                trim_ne(m, "deviceSid");
            }
        }
        _ => {}
    }
}

const VIEWPORT_ZOOMS: &[&str] = &["fit", "50", "75", "100", "125", "150", "200"];

fn valid_viewport_preference(v: &Value) -> bool {
    if !strict_str_keys(v, &["mode", "viewport", "zoom"]) {
        return false;
    }
    let Some(m) = v.as_object() else { return false };
    if !matches!(m.get("mode").and_then(Value::as_str), Some("normal" | "responsive")) {
        return false;
    }
    if !matches!(m.get("zoom").and_then(Value::as_str), Some(z) if VIEWPORT_ZOOMS.contains(&z)) {
        return false;
    }
    let Some(vp) = m.get("viewport") else { return false };
    if !strict_str_keys(vp, &["width", "height"]) {
        return false;
    }
    let Some(vp) = vp.as_object() else { return false };
    let dim = |k: &str, lo: i64, hi: i64| vp.get(k).and_then(Value::as_i64).is_some_and(|n| (lo..=hi).contains(&n));
    dim("width", 320, 3840) && dim("height", 320, 2160)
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
        if v.is_null() && matches!(f.kind, K::NullInt(..) | K::NullEnum(..) | K::NullShape(..)) {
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
        let s = std::fs::read_to_string(&self.file).ok()?;
        if let Ok(v) = serde_json::from_str::<Value>(&s) {
            return Some(v);
        }
        // A concurrent update can briefly expose a half-written setting.json; retry 3x300ms
        // before treating the file as corrupt (TS SETTINGS_PARSE_RETRY_*).
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_millis(300));
            if let Some(v) = std::fs::read_to_string(&self.file)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            {
                return Some(v);
            }
        }
        backup_corrupt(&self.file);
        None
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
            let mut norm = norm;
            if norm.contains_key("enabledBuiltinAgentCliProviders") {
                // The TS patch schema transforms any valid list to the single ZCode Agent provider.
                norm.insert("enabledBuiltinAgentCliProviders".into(), json!(["glm"]));
            }
            for (k, v) in &norm {
                if v.is_null() && (!matches!(find(k).map(|f| f.kind), Some(K::NullInt(..)) | Some(K::NullEnum(..)) | Some(K::NullShape(..))) || find(k).is_some_and(|f| f.def.is_none())) {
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
