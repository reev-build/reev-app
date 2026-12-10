//! Single bootstrap for the hub's host service channels.
//!
//! `build_registry` = built-ins (zcode-session, file, git, terminal, file-watcher)
//! + settings family (setting, credential, provider-settings, model-selection, oauth)
//! + extensions (skills, subagents, commands, hooks, output-style, mcp-sync, plugins, mention-catalog)
//! + optional `runtime` (Node CLI supervisor).

/// Lock poisoning is self-healing for this state (it is rebuilt or re-read on the next call), so
/// recover the guard instead of cascading a panic from an unrelated thread - the same wedge class
/// as the engine (overlay 103) and tools (overlay 104) fixes.
#[allow(dead_code)]
pub(crate) fn lock_recover<T>(m: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
use reev_protocol::services::ServiceRegistry;
use reev_extensions::plugin_management::{AgentClient, PluginManagementSvc};
#[cfg(feature = "node")]
use reev_protocol::cli_bridge::{CliClient, CliError, SpawnOptions, DEFAULT_REQUEST_TIMEOUT};
use reev_services::cipher::Cipher;
use reev_services::oauth::OAuthProviderAdapter;
use reev_supervisor::channel::RuntimeService;
use std::path::PathBuf;
pub mod account_backend;
pub mod vault_glue;
pub mod ports_glue;
mod mcp_apps_svc;
pub mod jobs;
pub mod offpeak_host;
pub mod offpeak_runner;
pub mod maintenance;
pub mod growth;
pub mod rewind;
pub mod search;
pub mod rows_bridge;
pub mod share_svc;
pub mod seed;
pub mod subagent_liveness;
use std::sync::Arc;
#[cfg(feature = "node")]
use std::sync::Mutex;

pub struct Bootstrap {
    /// User home for extension discovery (`~/.zcode`, `~/.claude`, ...).
    pub home: PathBuf,
    /// Base dir for settings/credentials (`{base}/.zcode/v2`).
    pub data_dir: PathBuf,
    pub cipher: Cipher,
    pub oauth_adapters: Vec<Box<dyn OAuthProviderAdapter>>,
    /// `(supervisor, port)`; None leaves the `runtime` channel unregistered.
    pub runtime: Option<(reev_supervisor::Supervisor, u16)>,
    /// CLI agent JSON-RPC; None leaves `plugin-management` unregistered.
    pub agent: Option<Arc<dyn AgentClient>>,
    /// Search/export/backup channels over reev-fts; None leaves them unregistered.
    pub search: Option<search::SearchPaths>,
}

#[cfg(feature = "node")]
type CliCmd = (String, Vec<String>, String, Vec<(String, String)>);

/// `AgentClient` over a lazily spawned Node CLI (`app-server --stdio`) that respawns after it dies.
#[cfg(feature = "node")]
pub struct LazyCliAgent {
    cmd: CliCmd,
    cur: Mutex<Option<Arc<CliClient>>>,
}

#[cfg(feature = "node")]
impl LazyCliAgent {
    pub fn new(cmd: CliCmd) -> Arc<Self> {
        Arc::new(Self { cmd, cur: Mutex::new(None) })
    }
    pub fn from_supervisor(cfg: &reev_supervisor::SupervisorConfig) -> Arc<Self> {
        Self::new(cfg.cli_command())
    }
    /// The single shared CLI process (spawned on first use, respawned after it dies).
    pub fn client(&self) -> Result<Arc<CliClient>, (String, String)> {
        let mut g = crate::lock_recover(&self.cur);
        if let Some(c) = g.as_ref() {
            if !c.is_closed() {
                return Ok(c.clone());
            }
        }
        let mut o = SpawnOptions::new(&self.cmd.0, &[]);
        o.args = self.cmd.1.clone();
        o.cwd = Some(self.cmd.2.clone());
        o.env = self.cmd.3.clone();
        let c = CliClient::spawn(o).map_err(|e| ("fault.agent.spawn".to_string(), e.to_string()))?;
        *g = Some(c.clone());
        Ok(c)
    }
    pub fn shutdown(&self) {
        if let Some(c) = crate::lock_recover(&self.cur).take() {
            c.kill();
        }
    }
}

#[cfg(feature = "node")]
impl AgentClient for LazyCliAgent {
    fn request(&self, method: &str, params: serde_json::Value) -> Result<serde_json::Value, (String, String)> {
        self.client()?.request(method, params, DEFAULT_REQUEST_TIMEOUT).map_err(|e| match e {
            CliError::Remote { code, message, .. } => (format!("fault.agent.{code}"), message),
            CliError::Timeout(m) => ("fault.agent.timeout".into(), m),
            CliError::Closed(m) => ("fault.agent.closed".into(), m),
            CliError::Io(m) => ("fault.agent.io".into(), m),
        })
    }
}

/// Like `build_registry`, but `zcode-session` is served by `agent` (e.g. the in-process
/// `reev_agent_core::InProcessClient`), so no Node child process is needed.
pub fn build_registry_with_agent(b: Bootstrap, agent: Arc<dyn reev_agent_core::AgentClient>) -> ServiceRegistry {
    build_registry_with_agent_shared(b, agent, None)
}

/// As `build_registry_with_agent`, with an externally held settings `Services` (so the agent's model client can use
/// the same OAuth/credential state instance as the settings channels).
/// The preview origin's HTTP options, in one place so the OAuth loopback callback cannot be forgotten here
/// again. `GET /oauth/mcp/callback` answers 404 whenever `oauth_callback` is None (http_routes.rs:292), and
/// that is exactly where an MCP server sign-in lands: the browser is sent to the provider, the provider
/// redirects to the loopback route, and without this the user authorizes and then meets a 404 while the row
/// still reads not authenticated. The callback runs the same `mcp_oauth_flow::complete` the Android shell
/// wires, so the `state` this hub minted is the state the flow completes.
pub(crate) fn http_options(data_dir: &std::path::Path, roots: Vec<std::path::PathBuf>) -> reev_protocol::http_routes::HttpOptions {
    reev_protocol::http_routes::HttpOptions {
        roots,
        cache_dir: Some(data_dir.join(".zcode")),
        allow_private_hosts: false,
        oauth_callback: Some(std::sync::Arc::new(|params: std::collections::HashMap<String, String>| {
            reev_agent_tools::mcp_oauth_flow::global().complete(&params).map(|_| "Authorization complete.".to_string())
        })),
        dyn_roots: None,
        pressure: None,
        api: None,
        ..Default::default()
    }
}

pub fn build_registry_with_agent_shared(
    b: Bootstrap,
    agent: Arc<dyn reev_agent_core::AgentClient>,
    services: Option<Arc<reev_services::rpc::Services>>,
) -> ServiceRegistry {
    // Take the catalog source before `services` is handed on: it is published by the host
    // that owns the provider directory, and a host that publishes none keeps today's
    // behaviour. The source, not its value: the session reads it per snapshot, so a ruleset
    // installed after startup reaches the composer without a restart.
    let model_catalog = services.as_ref().and_then(|s| s.model_catalog_source());
    let mut r = build_registry_shared(b, services);
    // The one place production gives the host the ability to start a task: the registry that has an agent
    // client is the registry whose idle-time tasks can run. A host that failed to arm stays without a
    // runner, and its due tasks then say so on every pass instead of looking dispatched.
    if let Some(host) = offpeak_host::OffPeakHost::shared() {
        offpeak_runner::install(&host, agent.clone());
    }
    let backend = Arc::new(reev_protocol::services::AgentBackend::new(agent.clone()));
    // The run's other end, wired in the same place the runner is: the backend that carries a user turn's
    // events also tells the idle-time host when a run's turn has ended, so the task is marked terminal and
    // its ticket settles. Set here - in the registry built with the agent, at boot - rather than when the
    // idle-time screen mounts, because a run that started has to be closed even if nobody opens it.
    if let Some(host) = offpeak_host::OffPeakHost::shared() {
        let h = host.clone();
        backend.on_turn_end(Arc::new(move |conversation_id: &str, outcome: &str| {
            h.run_finished(conversation_id, outcome);
        }));
    }
    let mut session = reev_protocol::services::ZCodeSessionService::with_backend(backend.clone());
    if let Some(source) = model_catalog {
        session = session.with_model_catalog_source(source);
    }
    r.register(Arc::new(session));
    // overlay49: client-side model-switch contract on channel `session` (shares the same engine backend)
    r.register(Arc::new(reev_protocol::services::model_switch::ModelSwitchService::new(backend.clone())));
    // overlay85: engine RPCs with no client route (retryStronger, subagent limits/cancel, breaker signoff, memory review)
    r.register(Arc::new(reev_protocol::services::agent_control::AgentControlService::new(backend)));
    r
}

pub fn build_registry(b: Bootstrap) -> ServiceRegistry {
    build_registry_shared(b, None)
}

/// `services`: Some = register the settings channels over that instance (b.cipher/oauth_adapters unused);
/// None = open a private instance under `b.data_dir`.
pub fn build_registry_shared(b: Bootstrap, services: Option<Arc<reev_services::rpc::Services>>) -> ServiceRegistry {
    let shared = services.clone();
    // Keep the credential store for channels that resolve auth from it (highspeed-card), and the
    // `Services` handle itself for the idle-time host, which resolves plan credentials through it.
    let (mut r, credentials, settings_svc) = match services {
        Some(s) => {
            let mut r = ServiceRegistry::with_defaults();
            r.register_settings(s.clone());
            (r, s.credentials.clone(), s)
        }
        None => {
            // Same as `ServiceRegistry::with_settings`, keeping the Services handle.
            let s = Arc::new(reev_services::rpc::Services::open(&b.data_dir, b.cipher, b.oauth_adapters));
            let mut r = ServiceRegistry::with_defaults();
            r.register_settings(s.clone());
            (r, s.credentials.clone(), s)
        }
    };
    // Idle-time (off-peak) tasks: build the service once and arm its sync loop. Arming is idempotent
    // and never fatal - a host that cannot open the repo leaves the idle-time tools answering with
    // their configuration error instead of taking the whole registry down with it.
    let _ = offpeak_host::OffPeakHost::arm(
        settings_svc,
        &b.data_dir,
        Arc::new(reev_services::http_ureq::UreqClient::default()),
        std::env::vars().collect(),
    );
    reev_protocol::services_settings::register_project(&mut r, &b.data_dir).expect("project service");
    reev_protocol::services_remote::register_remote_projects(&mut r, &b.data_dir);
    reev_protocol::services_remote::register_highspeed(&mut r, credentials.clone(), std::env::vars().collect());
    reev_protocol::services_bots::register_bots(&mut r, &b.data_dir, credentials.clone());
    match shared {
        Some(s) => {
            let auth = reev_services::account_auth::AccountUsageAuth::new(
                reev_services::account_auth::AccountRequestAuthService::new(Arc::new(account_backend::OAuthStoreBackend::new(s))),
                std::env::vars().collect(),
            );
            let svc = reev_services::usage_stats::UsageStatsService::new(Arc::new(reev_services::http_ureq::UreqClient::default()), Arc::new(auth), std::env::vars().collect());
            r.register(Arc::new(reev_protocol::services_settings::UsageStatsChannel(Arc::new(svc))));
        }
        None => reev_protocol::services_settings::register_usage_stats(&mut r),
    }
    // d41 wire-contract adapter supersedes the d53b one (same channel + command set, adds
    // clientRequestId idempotency, payload_sha256 confirm binding and publishProgress events).
    share_svc::register(&mut r, b.home.clone(), credentials.clone(), std::env::vars().collect());
    reev_protocol::services_backend::register_backend(&mut r, Arc::new(reev_services::http_ureq::UreqClient::default()), std::env::vars().collect());
    reev_protocol::services_taskgroups::register_task_groups(&mut r, &b.data_dir).expect("task-groups");
    reev_protocol::services_taskgroups::register_cloud_content(&mut r);
    reev_protocol::services_taskgroups::register_coding_plan(&mut r, credentials.clone(), Arc::new(reev_services::http_ureq::UreqClient::default()), std::env::vars().collect());
    reev_protocol::services_taskgroups::register_pairing(&mut r, device_store(&b.data_dir));
    // `usage` channel (session/summary/export/quota/alerts/budget/purge/wipe): forwards to the in-process
    // agent's UsageStore once the host installs it with `set_usage_handler`.
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new("usage", USAGE_COMMANDS, Box::new(|c, a, _| {
        let h = USAGE_HANDLER.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(h) = h else { return Err(reev_services::ServiceError::Project("usage store unavailable".into())) };
        let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
        h(&format!("usage.{c}"), &args).map_err(reev_services::ServiceError::Project)
    }))));
    {
        // Separate tokenless preview origin (F5): capability URLs for workspace html files only.
        let mut roots = vec![b.data_dir.join(".zcode").join("workspace"), b.data_dir.join(".zcode")];
        roots.extend(PREVIEW_ROOTS.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned());
        let opts = http_options(&b.data_dir, roots);
        match reev_protocol::preview_origin::PreviewOrigin::start(0, opts.clone()) {
            Ok(origin) => reev_protocol::services_taskgroups::register_preview(&mut r, origin, opts),
            Err(e) => eprintln!("preview origin disabled: {e}"),
        }
    }
    // `provider.auth.chatgpt` channel (begin/complete/status/signOut): joins channel + "." + command into the
    // full dotted method ChatGptSignIn::call expects; backend installed by the in-process agent build.
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new("provider.auth.chatgpt", CHATGPT_COMMANDS, Box::new(|c, a, _| {
        let h = CHATGPT_HANDLER.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let Some(h) = h else { return Err(reev_services::ServiceError::Project("chatgpt sign-in unavailable".into())) };
        let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
        h(&format!("provider.auth.chatgpt.{c}"), &args).map_err(reev_services::ServiceError::Project)
    }))));
    // Route observe (models overlay30): channel `provider.routeStats` (command `get`), `provider.routeOutcome`
    // (list, mark), `provider.routeObserve` (enable). The handler is installed by the in-process agent build.
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new("provider.routeStats", &["get"], Box::new(|_, a, _| route_call("provider.routeStats", a)))));
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new("provider.routeOutcome", &["list", "mark"], Box::new(|c, a, _| route_call(&format!("provider.routeOutcome.{c}"), a)))));
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new("provider.routeObserve", &["enable"], Box::new(|c, a, _| route_call(&format!("provider.routeObserve.{c}"), a)))));
    // Workflow runs (run host, reev-android workflow_host): channel `workflow`. Handler installed by the
    // in-process agent build. Every command the handler answers is declared here: `dispatch` refuses a
    // command that is not in this list with fault.service.unknownCommand before the handler is reached,
    // so a method missing here is a method the app can never call.
    r.register(Arc::new(reev_protocol::services_backend::FnChannel::new(
        "workflow",
        &["runs", "status", "cancel", "resume", "questions", "saved", "start"],
        Box::new(|c, a, _| workflow_call(c, a)),
    )));
    let vault = vault_glue::install(credentials.clone());
    r.register(Arc::new(mcp_apps_svc::McpAppsSvc(b.home.clone(), vault, Default::default())));
    reev_extensions::rpc::register_all(&mut r, b.home);
    r.register(Arc::new(jobs::JobsService::shared()));
    if let Some(sp) = b.search.clone() {
        match search::register_search(&mut r, sp.into_config()) {
            Ok(w) => search::set_global(w),
            Err(e) => eprintln!("search disabled: {e}"),
        }
    }
    if let Some(a) = b.agent {
        r.register(Arc::new(PluginManagementSvc(a)));
    }
    if let Some((sup, port)) = b.runtime {
        r.register(Arc::new(RuntimeService::new(sup, port)));
    }
    r
}

/// Process-wide pairing store for `data_dir` (`REEV_DEVICES_FILE` overrides the path). The pairing RPC channel and
/// the WS hub (`HubConfig.devices`) must share one instance so redeemed device tokens are seen by `check_upgrade`.
pub fn device_store(data_dir: &std::path::Path) -> Arc<reev_services::device_auth::DeviceAuthStore> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static STORES: OnceLock<Mutex<HashMap<PathBuf, Arc<reev_services::device_auth::DeviceAuthStore>>>> = OnceLock::new();
    let file: PathBuf = std::env::var_os("REEV_DEVICES_FILE").map(Into::into).unwrap_or_else(|| data_dir.join("devices.json"));
    let mut m = STORES.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    m.entry(file.clone()).or_insert_with(|| Arc::new(reev_services::device_auth::DeviceAuthStore::open(file))).clone()
}

static PREVIEW_ROOTS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
/// Extra workspace roots the preview origin may serve html from. Call before `build_registry*`.
pub fn set_preview_roots(roots: Vec<PathBuf>) {
    *PREVIEW_ROOTS.lock().unwrap_or_else(|e| e.into_inner()) = roots;
}

const USAGE_COMMANDS: &[&str] = &["session", "summary", "export", "quota", "alerts", "budget.get", "budget.set", "budget.approve", "purge", "wipe"];
pub type UsageHandler = Arc<dyn Fn(&str, &serde_json::Value) -> Result<serde_json::Value, String> + Send + Sync>;
static USAGE_HANDLER: std::sync::Mutex<Option<UsageHandler>> = std::sync::Mutex::new(None);

/// Full-dotted-method handler for `provider.auth.chatgpt.*` (ChatGptSignIn::call joins channel+method itself).
static CHATGPT_HANDLER: std::sync::Mutex<Option<UsageHandler>> = std::sync::Mutex::new(None);
/// Install the ChatGPT sign-in RPC backend (`ChatGptSignIn::call`). Safe to call before or after `build_registry*`.
pub fn set_chatgpt_handler(h: UsageHandler) {
    *CHATGPT_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
}
const CHATGPT_COMMANDS: &[&str] = &["begin", "complete", "poll", "status", "signOut", "quota", "models"];
/// Route-observe RPC backend (`RouteObserver::call`): full dotted methods
/// `provider.routeStats|routeOutcome.list|routeOutcome.mark|routeObserve.enable`. OFF by default.
static ROUTE_HANDLER: std::sync::Mutex<Option<UsageHandler>> = std::sync::Mutex::new(None);
pub fn set_route_handler(h: UsageHandler) {
    *ROUTE_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
}
fn route_call(method: &str, a: &[serde_json::Value]) -> Result<serde_json::Value, reev_services::ServiceError> {
    let h = ROUTE_HANDLER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(h) = h else { return Err(reev_services::ServiceError::Project("route observer unavailable".into())) };
    let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
    h(method, &args).map_err(reev_services::ServiceError::Project)
}
/// Workflow run RPC backend: `runs` (reducer state), `status {runId}`, `cancel {runId}`. Unavailable until the in-process agent installs it.
static WORKFLOW_HANDLER: std::sync::Mutex<Option<UsageHandler>> = std::sync::Mutex::new(None);
pub fn set_workflow_handler(h: UsageHandler) {
    *WORKFLOW_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
}
fn workflow_call(method: &str, a: &[serde_json::Value]) -> Result<serde_json::Value, reev_services::ServiceError> {
    let h = WORKFLOW_HANDLER.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let Some(h) = h else { return Err(reev_services::ServiceError::Project("workflow runtime unavailable".into())) };
    let args = a.first().cloned().unwrap_or(serde_json::Value::Null);
    h(method, &args).map_err(reev_services::ServiceError::Project)
}
/// Install the usage RPC backend (`UsageStore::call`). Safe to call before or after `build_registry*`.
pub fn set_usage_handler(h: UsageHandler) {
    *USAGE_HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(h);
}

#[cfg(test)]
mod tests {
    /// The MCP OAuth flow finishes on a loopback redirect from the user's browser, and the hub's preview
    /// origin answers `/oauth/mcp/callback` with 404 when no callback is wired. This asserts the route answers
    /// through the hub's own options: an unknown state is the flow's own 400, never a 404, which is what a
    /// user would see after authorizing at the provider.
    #[tokio::test]
    async fn the_hub_answers_the_oauth_loopback_route_instead_of_404() {
        let dir = tempfile::tempdir().unwrap();
        let opts = super::http_options(dir.path(), vec![]);
        let server = reev_protocol::ws::ServerConfig {
            token: std::sync::Arc::new("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".into()),
            allowed_origins: vec![],
            allow_missing_origin: true,
            allowed_hosts: vec![],
            host_caps: reev_protocol::handshake::HelloMessage::mobile_default_capabilities(),
            auth_rate: None,
        };
        let r = reev_protocol::http_routes::handle_head(
            "GET /oauth/mcp/callback?state=not-a-live-state HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            &server,
            &opts,
            "127.0.0.1",
        )
        .await;
        let body = String::from_utf8_lossy(&r.body).to_string();
        assert_ne!(r.status, 404, "the hub must answer the OAuth loopback route, not 404 it: {body}");
        assert_eq!(r.status, 400, "an unknown state is refused by the flow itself: {body}");
        assert!(body.contains("unknown or expired state"), "the refusal names the reason: {body}");
    }
}
