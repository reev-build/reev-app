//! Channel dispatch for the hub's WS RPC layer: `Services::call(channel, method, args)`.
//! `args` is the positional argument list of the original RPC call. Channels:
//! setting, credential, provider-settings, model-selection, oauth, gen-ui.
use crate::cipher::Cipher;
use crate::gen_ui::{GenUiService, GenUiStateStore};
use crate::credential::CredentialService;
use crate::oauth::{OAuthProviderAdapter, OAuthService};
use crate::provider_config::ProviderConfigService;
use crate::settings::{ExpectedAccountSettings, SettingService};
use crate::{paths, ServiceError, ServiceResult};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

/// Every channel `dispatch` answers, with the methods it answers on each. It sits beside the match
/// so the registry (`reev_protocol::services_settings::register_settings`) can be checked against
/// the dispatch surface instead of drifting away from it: a channel that is dispatched here and not
/// registered there is unknown-channel to the app, which is how the db-profile and gen-ui settings
/// sections stayed dark. **Add a channel here when you add an arm to `dispatch`.**
pub const DISPATCH_CHANNELS: &[(&str, &[&str])] = &[
    ("setting", &["get", "update"]),
    ("credential", &["load", "save", "delete"]),
    ("provider-settings", &[
        "getView", "refresh", "createPersonalProvider", "savePersonalProviderOverlay", "deletePersonalProvider",
        "reorderPersonalProviders", "reorderPersonalModels", "addPersonalModel", "renamePersonalModel",
        "deletePersonalModel", "setPersonalModelEnabled", "setPersonalModelLabel", "setPersonalModelConfig",
        "setPersonalProviderEnabled", "discoverModels", "testModelConnectivity",
    ]),
    ("model-selection", &["getView", "setDefault"]),
    ("oauth", &[
        "getProviders", "getActiveProvider", "restoreCachedSession", "restoreCachedSessionState",
        "startOAuth", "startOAuthWithPolling", "pollPendingOAuth", "handleCallback", "refreshToken",
        "logout", "logoutAll", "cancelPending",
    ]),
    ("db-profile", &["get", "save", "clear", "test"]),
    ("gen-ui", &["listState", "getState", "setState", "readDocument"]),
    ("doctor", &["check"]),
];

/// Push sink: `(channel, event, data)`.
pub type EventSink = Arc<dyn Fn(&str, &str, Value) + Send + Sync>;

/// Model catalog source: read on demand, not captured once at startup. The
/// provider directory's ruleset is refreshed at runtime (the hourly rules feed),
/// so a value frozen when the host published it goes stale and the composer never
/// gains a model or a reasoning level until the app restarts.
pub type ModelCatalogSource = Arc<dyn Fn() -> Value + Send + Sync>;

pub struct Services {
    sink: Arc<std::sync::Mutex<Option<EventSink>>>,
    /// Model catalog source published by the host that owns the provider
    /// directory (the production agent builds it). Published once at startup and
    /// read per snapshot afterwards, so it is a one-shot cell rather than a lock.
    /// Absent, the session snapshot carries no available models.
    model_catalog: std::sync::OnceLock<ModelCatalogSource>,
    pub settings: SettingService,
    pub credentials: Arc<CredentialService>,
    pub providers: ProviderConfigService,
    pub db_profile: crate::db_profile::DbProfileService,
    pub oauth: OAuthService,
    gen_ui: Option<GenUiService>,
    gen_ui_output_root: Option<std::path::PathBuf>,
    /// Applies the AskUserQuestion auto-resolution switch to the running engine: `(enabled) -> how many
    /// live countdowns it snoozed`. Set by the host that owns the engine; absent, the setting is stored
    /// and the engine keeps whatever it had, which is the state this hook exists to end.
    ask_auto_resolution: std::sync::OnceLock<Arc<dyn Fn(bool) -> usize + Send + Sync>>,
}

fn arg(a: &[Value], i: usize) -> ServiceResult<&Value> {
    a.get(i).ok_or_else(|| ServiceError::Invalid(format!("missing argument {i}")))
}
fn s(a: &[Value], i: usize) -> ServiceResult<&str> {
    arg(a, i)?.as_str().ok_or_else(|| ServiceError::Invalid(format!("argument {i} must be a string")))
}
fn opt_s(a: &[Value], i: usize) -> Option<&str> {
    a.get(i).and_then(|v| v.as_str())
}
fn strs(a: &[Value], i: usize) -> ServiceResult<Vec<String>> {
    arg(a, i)?
        .as_array()
        .ok_or_else(|| ServiceError::Invalid(format!("argument {i} must be an array")))?
        .iter()
        .map(|x| x.as_str().map(String::from).ok_or_else(|| ServiceError::Invalid("array of strings expected".into())))
        .collect()
}

impl Services {
    /// Wire everything under `{base}/.zcode/v2` with the original file names.
    pub fn open(base: &Path, cipher: Cipher, adapters: Vec<Box<dyn OAuthProviderAdapter>>) -> Self {
        let credentials = Arc::new(CredentialService::new(paths::credentials_file(base), cipher));
        let sink: Arc<std::sync::Mutex<Option<EventSink>>> = Arc::new(std::sync::Mutex::new(None));
        let oauth = OAuthService::new(credentials.clone(), adapters);
        // Session events come from the service itself (every persist, logout, expiry or corrupt
        // recovery), not from RPC method names.
        let s2 = sink.clone();
        oauth.on_did_change_session(Arc::new(move |state: &str| {
            let f = s2.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(f) = f { f("oauth", "onDidChangeSession", json!(state)); }
        }));
        Self {
            model_catalog: std::sync::OnceLock::new(),
            sink,
            settings: SettingService::new(paths::settings_file(base)),
            providers: ProviderConfigService::new(paths::personal_provider_file(base)),
            db_profile: crate::db_profile::DbProfileService::new(paths::app_config_dir(base), credentials.clone()),
            oauth,
            credentials,
            gen_ui: None,
            gen_ui_output_root: None,
            ask_auto_resolution: std::sync::OnceLock::new(),
        }
    }

    /// Attach the gen-ui state store (reev-data owns persistence). Without it the channel
    /// answers `unavailable`.
    pub fn enable_gen_ui(&mut self, store: Arc<dyn GenUiStateStore>) {
        self.gen_ui = Some(GenUiService::new(store));
    }

    /// Attach the Host-owned gen-ui output root for `gen-ui readDocument` (files.ts
    /// readGenUiDocument). Without it the method answers `unavailable`.
    pub fn enable_gen_ui_documents(&mut self, output_root: std::path::PathBuf) {
        self.gen_ui_output_root = Some(output_root);
    }

    /// Publish a fixed model catalog once, at startup. Later calls are ignored.
    /// A host whose catalog can change publishes a source instead.
    pub fn set_model_catalog(&self, catalog: Value) {
        self.set_model_catalog_source(Arc::new(move || catalog.clone()));
    }

    /// Publish a catalog source once, at startup. Later calls are ignored. It is
    /// read every time a session snapshot is built, so a ruleset installed after
    /// startup reaches the composer without a restart.
    pub fn set_model_catalog_source(&self, source: ModelCatalogSource) {
        let _ = self.model_catalog.set(source);
    }

    /// The source published by the host, or None when no host published one.
    pub fn model_catalog_source(&self) -> Option<ModelCatalogSource> {
        self.model_catalog.get().cloned()
    }

    /// The catalog as it stands now, read through the published source.
    pub fn model_catalog_value(&self) -> Option<Value> {
        self.model_catalog.get().map(|read| read())
    }

    pub fn set_event_sink(&self, sink: EventSink) {
        *self.sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
    }
    fn emit(&self, channel: &str, event: &str, data: Value) {
        let sink = self.sink.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(f) = sink {
            f(channel, event, data);
        }
    }
    /// Publish a host event to the attached sink (hub broadcast). No-op before a sink is attached.
    pub fn emit_event(&self, channel: &str, event: &str, data: Value) {
        self.emit(channel, event, data);
    }
    /// Give the settings channel a way to reach the running engine. One-shot: the first host to own an
    /// engine sets it, and a second set is ignored rather than quietly replacing a live one.
    pub fn set_ask_auto_resolution(&self, f: Arc<dyn Fn(bool) -> usize + Send + Sync>) {
        let _ = self.ask_auto_resolution.set(f);
    }

    /// Dispatch, then publish the matching change events after a successful mutation.
    pub fn call(&self, channel: &str, method: &str, a: &[Value]) -> ServiceResult<Value> {
        let r = self.dispatch(channel, method, a)?;
        match (channel, method) {
            ("setting", "update") => {
                if let Ok(v) = self.settings.get() {
                    // The switch reaches the engine that is running, not only the file the next boot reads:
                    // without this a person turns auto-resolution off and the countdown answers anyway.
                    if let Some(on) = v.get("askUserQuestionAutoResolutionEnabled").and_then(Value::as_bool) {
                        if let Some(apply) = self.ask_auto_resolution.get() {
                            apply(on);
                        }
                    }
                    self.emit("setting", "onDidChange", v);
                }
            }
            // Read-only probes are not mutations: no onDidChange fan-out.
            ("provider-settings", m) if m != "getView" && m != "refresh" && m != "discoverModels" && m != "testModelConnectivity" && m != "resolveModelConfig" => {
                // The event payload is always the full updated view (reference facade onDidChange
                // semantics), independent of the individual mutation's own return value.
                if let Ok(v) = self.providers.get_view() {
                    self.emit("provider-settings", "onDidChange", v);
                }
                if let Ok(v) = self.providers.model_selection_view() {
                    self.emit("model-selection", "onDidChange", v);
                }
            }
            ("db-profile", "save" | "clear" | "test") => {
                self.emit("db-profile", "onDidChange", self.db_profile.bundle());
            }
            ("model-selection", "setDefault") => self.emit("model-selection", "onDidChange", r.clone()),
            _ => {}
        }
        Ok(r)
    }

    /// Device wiring: entitled account providers (directory-backed) merged into model-selection getView.
    pub fn set_account_models(&self, f: std::sync::Arc<dyn Fn() -> Vec<Value> + Send + Sync>) {
        self.providers.set_account_models(f);
    }
    pub fn set_account_discover(&self, f: crate::provider_config::AccountDiscover) {
        self.providers.set_account_discover(f);
    }
    /// Device wiring: sign-in account state merged into the provider-settings view.
    pub fn set_account_state(&self, f: crate::provider_config::AccountState) {
        self.providers.set_account_state(f);
    }
    /// Device wiring: connectivity probe for sign-in account providers.
    pub fn set_account_test(&self, f: crate::provider_config::AccountTest) {
        self.providers.set_account_test(f);
    }
    /// Device wiring: the recommended-config engine behind `resolveModelConfig` (smart configuration).
    pub fn set_model_inherited(&self, f: crate::provider_config::ModelInherited) {
        self.providers.set_model_inherited(f);
    }

    fn dispatch(&self, channel: &str, method: &str, a: &[Value]) -> ServiceResult<Value> {
        match channel {
            "setting" => self.setting(method, a),
            "credential" => match method {
                "load" => Ok(self.credentials.load(s(a, 0)?)?.map(Value::String).unwrap_or(Value::Null)),
                "save" => self.credentials.save(s(a, 0)?, s(a, 1)?).map(|_| Value::Null),
                "delete" => self.credentials.delete(s(a, 0)?).map(|_| Value::Null),
                m => Err(ServiceError::UnknownMethod(format!("credential.{m}"))),
            },
            "provider-settings" => self.provider_settings(method, a),
            "db-profile" => self.db_profile.dispatch(method, a),
            "model-selection" => match method {
                "getView" => self.providers.model_selection_view(),
                "setDefault" => self.providers.set_default_model_selection(a.first().filter(|v| !v.is_null())),
                m => Err(ServiceError::UnknownMethod(format!("model-selection.{m}"))),
            },
            "oauth" => self.oauth_call(method, a),
            "doctor" => match method {
                "check" => Ok(self.doctor()),
                m => Err(ServiceError::UnknownMethod(format!("doctor.{m}"))),
            },
            "gen-ui" => {
                let Some(g) = &self.gen_ui else {
                    return Err(ServiceError::ui("reev.error.GEN_UI_STORE_NOT_CONFIGURED", "gen-ui state store not configured"));
                };
                let r = match method {
                    "listState" => g.list_state(arg(a, 0)?)?,
                    "getState" => g.get_state(arg(a, 0)?)?,
                    "setState" => {
                        let input = arg(a, 0)?;
                        let change = g.set_state(input.get("target").unwrap_or(&Value::Null), input.get("state").unwrap_or(&Value::Null))?;
                        // void to the caller; the change is the onStateChanged event payload
                        self.emit("gen-ui", "onStateChanged", change);
                        return Ok(Value::Null);
                    }
                    "readDocument" => {
                        let Some(root) = &self.gen_ui_output_root else {
                            return Err(ServiceError::ui("reev.error.GEN_UI_DOC_ROOT_NOT_CONFIGURED", "gen-ui document root not configured"));
                        };
                        let doc = crate::gen_ui_files::read_gen_ui_document(arg(a, 0)?, &root.to_string_lossy())?;
                        serde_json::to_value(doc)?
                    }
                    m => return Err(ServiceError::UnknownMethod(format!("gen-ui.{m}"))),
                };
                Ok(r)
            }
            c => Err(ServiceError::UnknownMethod(format!("{c}.{method}"))),
        }
    }

    /// Diagnostic self-check for the settings UI: probes each service and reports
    /// health/config-completeness as counts and booleans only. No secret material:
    /// the credential probe uses a sentinel key, never real tokens.
    pub fn doctor(&self) -> Value {
        let mut services: Vec<Value> = Vec::new();
        let mut push = |name: &str, ok: bool, details: Value| {
            services.push(json!({"name": name, "ok": ok, "details": details}));
        };
        let setting_ok = self.settings.get().is_ok();
        push("setting", setting_ok, json!({"readable": setting_ok}));
        let probe = self.credentials.load("__reev_doctor_probe__").is_ok();
        push("credential", probe, json!({"storeReadable": probe}));
        match self.providers.get_view() {
            Ok(v) => push("provider-settings", true, json!({
                "customCount": v["customProviders"].as_array().map(|a| a.len()).unwrap_or(0),
                "overriddenOfficialCount": v["officialOverrides"].as_object().map(|m| m.len()).unwrap_or(0),
            })),
            Err(_) => push("provider-settings", false, json!({})),
        }
        match self.providers.model_selection_view() {
            Ok(v) => push("model-selection", true, json!({
                "rulesCount": v["modelTypeRules"].as_array().map(|a| a.len()).unwrap_or(0),
                "defaultSelected": !v["defaultModel"].is_null(),
            })),
            Err(_) => push("model-selection", false, json!({})),
        }
        push("oauth", true, json!({
            "providerCount": self.oauth.get_providers().as_array().map(|a| a.len()).unwrap_or(0),
            "hasActiveProvider": self.oauth.get_active_provider().ok().flatten().is_some(),
        }));
        push("gen-ui", true, json!({
            "storeConfigured": self.gen_ui.is_some(),
            "documentRootConfigured": self.gen_ui_output_root.is_some(),
        }));
        let ok = services.iter().all(|s| s["ok"].as_bool().unwrap_or(false));
        json!({"services": services, "ok": ok})
    }

    fn setting(&self, m: &str, a: &[Value]) -> ServiceResult<Value> {
        match m {
            "get" => self.settings.get(),
            "update" => {
                let exp = a.get(1).filter(|v| v.is_object()).map(ExpectedAccountSettings::from_value);
                self.settings.update(arg(a, 0)?, exp.as_ref()).map(|_| Value::Null)
            }
            m => Err(ServiceError::UnknownMethod(format!("setting.{m}"))),
        }
    }

    fn provider_settings(&self, m: &str, a: &[Value]) -> ServiceResult<Value> {
        let p = &self.providers;
        match m {
            "getView" | "refresh" => p.get_view(),
            "createPersonalProvider" => p.create_personal_provider(a.first().unwrap_or(&json!({}))),
            "savePersonalProviderOverlay" => p.save_personal_provider_overlay(s(a, 0)?, arg(a, 1)?, a.get(2)),
            "deletePersonalProvider" => p.delete_personal_provider(s(a, 0)?),
            "reorderPersonalProviders" => p.reorder_personal_providers(&strs(a, 0)?),
            "reorderPersonalModels" => p.reorder_personal_models(s(a, 0)?, &strs(a, 1)?),
            "addPersonalModel" => p.add_personal_model(s(a, 0)?, s(a, 1)?, arg(a, 2)?),
            "renamePersonalModel" => p.rename_personal_model(s(a, 0)?, s(a, 1)?, s(a, 2)?),
            "setPersonalModelLabel" => p.set_personal_model_label(s(a, 0)?, s(a, 1)?, s(a, 2)?),
            "deletePersonalModel" => p.delete_personal_model(s(a, 0)?, s(a, 1)?),
            "setPersonalModelConfig" => p.set_personal_model_config(s(a, 0)?, s(a, 1)?, arg(a, 2)?),
            "resolveModelConfig" => p.resolve_model_config(s(a, 0)?, s(a, 1)?),
            "setPersonalProviderEnabled" => p.save_personal_provider_overlay_meta_enabled(s(a, 0)?, arg(a, 1)?.as_bool().ok_or_else(|| ServiceError::Invalid("enabled must be boolean".into()))?),
            "discoverModels" => p.discover_models(s(a, 0)?, a.get(1).filter(|v| !v.is_null())),
            "testModelConnectivity" => p.test_model_connectivity(s(a, 0)?, s(a, 1)?, a.get(2).filter(|v| !v.is_null())),
            "setPersonalModelEnabled" => p.set_personal_model_enabled(s(a, 0)?, s(a, 1)?, arg(a, 2)?.as_bool().ok_or_else(|| ServiceError::Invalid("enabled must be boolean".into()))?),
            m => Err(ServiceError::UnknownMethod(format!("provider-settings.{m}"))),
        }
    }

    fn oauth_call(&self, m: &str, a: &[Value]) -> ServiceResult<Value> {
        let o = &self.oauth;
        match m {
            "getProviders" => Ok(o.get_providers()),
            "getActiveProvider" => Ok(o.get_active_provider()?.map(Value::String).unwrap_or(Value::Null)),
            "restoreCachedSession" => Ok(o.restore_cached_session()?.unwrap_or(Value::Null)),
            "restoreCachedSessionState" => o.restore_cached_session_state(),
            "startOAuth" => o.start_oauth(s(a, 0)?),
            "startOAuthWithPolling" => o.start_oauth_with_polling(s(a, 0)?),
            "pollPendingOAuth" => Ok(o.poll_pending_oauth()?.unwrap_or(Value::Null)),
            "handleCallback" => Ok(o.handle_callback(s(a, 0)?)?.unwrap_or(Value::Null)),
            "refreshToken" => o.refresh_token(opt_s(a, 0)).map(|_| Value::Null),
            "logout" => o.logout(opt_s(a, 0)).map(|_| Value::Null),
            "logoutAll" => o.logout_all().map(|_| Value::Null),
            "cancelPending" => {
                o.cancel_pending();
                Ok(Value::Null)
            }
            m => Err(ServiceError::UnknownMethod(format!("oauth.{m}"))),
        }
    }
}
