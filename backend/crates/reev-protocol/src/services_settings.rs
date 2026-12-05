//! Host channels backed by `reev-services`: setting, credential, provider-settings, model-selection, oauth,
//! db-profile, gen-ui, doctor.
//! Params: the original positional RPC arguments, as a JSON array (or `{"args":[...]}`; null = no args).
use crate::services::{svc_err, EventSink, Service, ServiceRegistry, SvcResult};
use reev_services::cipher::Cipher;
use reev_services::oauth::OAuthProviderAdapter;
use reev_services::rpc::Services;
use reev_services::ServiceError;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

pub struct Channel {
    name: &'static str,
    commands: &'static [&'static str],
    svc: Arc<Services>,
}

fn args(p: Value) -> Result<Vec<Value>, (String, String)> {
    match p {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a),
        Value::Object(mut o) => match o.remove("args") {
            Some(Value::Array(a)) => Ok(a),
            None if o.is_empty() => Ok(vec![]),
            _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
        },
        _ => Err(svc_err("proto.invalidPayload", "params must be an argument array")),
    }
}

fn map_err(e: ServiceError) -> (String, String) {
    let code = match &e {
        ServiceError::Ui { code, message } => return (code.to_string(), message.clone()),
        ServiceError::Invalid(_) | ServiceError::Json(_) => "proto.invalidPayload".to_string(),
        ServiceError::Project(m) => return (m.clone(), m.clone()),
        ServiceError::Db(_) => "fault.service.db".to_string(),
        ServiceError::Network(_) => "fault.service.network".to_string(),
        ServiceError::UnknownMethod(_) => "fault.service.unknownCommand".to_string(),
        ServiceError::Conflict(_) => "fault.service.conflict".to_string(),
        ServiceError::NotFound(_) => "fault.service.notFound".to_string(),
        ServiceError::Decrypt(_) => "fault.credential.decrypt".to_string(),
        ServiceError::Corrupt(_) => "fault.credential.corrupt".to_string(),
        ServiceError::Io(_) => "fault.service.io".to_string(),
    };
    (code, e.to_string())
}

impl Service for Channel {
    fn set_event_sink(&self, sink: EventSink) {
        self.svc.set_event_sink(sink);
    }
    fn channel(&self) -> &'static str {
        self.name
    }
    fn commands(&self) -> &'static [&'static str] {
        self.commands
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        self.svc.call(self.name, command, &args(params)?).map_err(map_err)
    }
}

const SETTING: &[&str] = &["get", "update"];
const CREDENTIAL: &[&str] = &["load", "save", "delete"];
const PROVIDER_SETTINGS: &[&str] = &[
    "getView", "refresh", "createPersonalProvider", "savePersonalProviderOverlay", "deletePersonalProvider",
    "reorderPersonalProviders", "reorderPersonalModels", "addPersonalModel", "renamePersonalModel",
    "deletePersonalModel", "setPersonalModelEnabled", "setPersonalModelLabel", "setPersonalModelConfig",
    "setPersonalProviderEnabled", "discoverModels", "testModelConnectivity",
];
const MODEL_SELECTION: &[&str] = &["getView", "setDefault"];
/// `DbProfileService::dispatch` answers exactly these four (`reev-services/src/db_profile.rs`).
const DB_PROFILE: &[&str] = &["get", "save", "clear", "test"];
/// The `gen-ui` arm of `Services::dispatch` (reev-services/src/rpc.rs). Without this registration
/// the app's `host/gen-ui/getState`, `setState` and `readDocument` came back unknown-channel.
const GEN_UI: &[&str] = &["listState", "getState", "setState", "readDocument"];
/// `Services::doctor`: read-only counts and booleans, no secret material.
const DOCTOR: &[&str] = &["check"];
const OAUTH: &[&str] = &[
    "getProviders", "getActiveProvider", "restoreCachedSession", "startOAuth", "handleCallback",
    "refreshToken", "logout", "logoutAll", "cancelPending", "startOAuthWithPolling", "pollPendingOAuth",
    "restoreCachedSessionState",
];

impl ServiceRegistry {
    /// Register the eight settings-family channels over one `Services` instance. Every channel
    /// `reev_services::rpc::DISPATCH_CHANNELS` lists must appear here: one that is dispatched but
    /// not registered is unknown-channel to the app, which is how the db-profile and gen-ui
    /// sections stayed dark.
    pub fn register_settings(&mut self, svc: Arc<Services>) {
        for (name, commands) in [
            ("setting", SETTING),
            ("credential", CREDENTIAL),
            ("provider-settings", PROVIDER_SETTINGS),
            ("model-selection", MODEL_SELECTION),
            ("oauth", OAUTH),
            ("db-profile", DB_PROFILE),
            ("gen-ui", GEN_UI),
            ("doctor", DOCTOR),
        ] {
            self.register(Arc::new(Channel { name, commands, svc: svc.clone() }));
        }
    }
    /// Defaults plus settings channels rooted at `base` (`{base}/.zcode/v2`).
    pub fn with_settings(base: &Path, cipher: Cipher, adapters: Vec<Box<dyn OAuthProviderAdapter>>) -> Self {
        let mut r = Self::with_defaults();
        r.register_settings(Arc::new(Services::open(base, cipher, adapters)));
        r
    }
}

const PROJECT: &[&str] = &[
    "readDirectory", "readProjects", "readTree", "saveProject", "deleteProject", "moveTask",
    "reorderProjects", "prepareSession", "resolveSessionDirectories",
];

/// `project` channel over the host SQLite (`{data_dir}/.zcode/v2/tasks-index.sqlite`).
pub struct ProjectChannel(pub Arc<reev_services::project::ProjectService>);
impl Service for ProjectChannel {
    fn channel(&self) -> &'static str {
        "project"
    }
    fn commands(&self) -> &'static [&'static str] {
        PROJECT
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        self.0.call(command, &args(params)?).map_err(map_err)
    }
}

/// One registration line for the bootstrap: opens the project service under `data_dir`.
pub fn register_project(r: &mut ServiceRegistry, data_dir: &Path) -> Result<(), ServiceError> {
    let db = reev_services::paths::app_config_dir(data_dir).join("tasks-index.sqlite");
    let ws = data_dir.join(".zcode").join("workspace");
    let svc = reev_services::project::ProjectService::open(&db, ws, None)?;
    r.register(Arc::new(ProjectChannel(Arc::new(svc))));
    Ok(())
}

const USAGE_STATS: &[&str] = &["getSnapshot", "getCodingPlanUsageSnapshot", "getCodingPlanRegularTps"];

/// `usage-stats` channel (BigModel/Z.AI monitor APIs).
pub struct UsageStatsChannel(pub Arc<reev_services::usage_stats::UsageStatsService>);
impl Service for UsageStatsChannel {
    fn channel(&self) -> &'static str {
        "usage-stats"
    }
    fn commands(&self) -> &'static [&'static str] {
        USAGE_STATS
    }
    fn call(&self, command: &str, params: Value) -> SvcResult {
        self.0.call(command, &args(params)?).map_err(map_err)
    }
}

/// One registration line for the bootstrap: usage-stats over the real HTTP client, env API key only
/// (hosts with account auth use `UsageStatsChannel` directly with their own `UsageAuth`).
pub fn register_usage_stats(r: &mut ServiceRegistry) {
    let svc = reev_services::usage_stats::UsageStatsService::new(
        Arc::new(reev_services::http_ureq::UreqClient::default()),
        Arc::new(reev_services::usage_stats::NoUsageAuth),
        std::env::vars().collect(),
    );
    r.register(Arc::new(UsageStatsChannel(Arc::new(svc))));
}
