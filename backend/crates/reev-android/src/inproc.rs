//! Adapter: the in-process Rust agent (`reev_agent_core::AgentClient`, e.g. `InProcessClient`)
//! as the hub's `plugin-management` agent (`reev_extensions::plugin_management::AgentClient`).
//! Error mapping matches `LazyCliAgent` so callers see the same fault codes with or without Node.
use reev_agent_core::{AgentClient as CoreAgent, AgentError};
use reev_extensions::plugin_management::AgentClient as HubAgent;
use serde_json::Value;
use std::sync::Arc;

/// The session-start handshake for the AskUserQuestion switch, in one place: read the rule off the settings
/// document and seed the registry. Both engine construction sites call this, so there is no second place that
/// could read a different variable and seed a different value. The registry owns the guard
/// (`interactionPreferenceCommandApplied`): once an explicit workspace command has been seen, a late handshake
/// applies nothing, so boot cannot overwrite a newer choice with the value the file had when the process started.
pub fn apply_ask_auto_resolution(eng: &reev_agent_core::Engine, settings: &Value) {
    let (enabled, _source) = reev_protocol::settings_file::ask_auto_resolution_from_doc(settings);
    eng.auto_resolution().initialize(enabled);
}

static ROUTE_OBSERVER: std::sync::Mutex<Option<Arc<reev_agent_models::route_observe::RouteObserver>>> = std::sync::Mutex::new(None);

/// `permissionTimeoutSeconds` from `<files>/agent/settings.json`, by the protocol crate's one rule
/// (`reev_protocol::settings_file::permission_timeout_secs`): integer seconds, default 120, accepted range
/// 30-3600. Absent, 0, negative or out of range all mean 120 - there is deliberately no sentinel for never
/// (0 is not infinite): park-forever cannot be expressed in config at all. An ignored value logs one line
/// naming the value and the range.
fn permission_timeout_from_settings(settings: &Value) -> std::time::Duration {
    use reev_protocol::settings_file::{
        permission_timeout_secs, Source, PERMISSION_TIMEOUT_DEFAULT_SECS, PERMISSION_TIMEOUT_KEY,
        PERMISSION_TIMEOUT_MAX_SECS, PERMISSION_TIMEOUT_MIN_SECS,
    };
    let (secs, source) = permission_timeout_secs(settings);
    if source == Source::Default {
        if let Some(v) = settings.get(PERMISSION_TIMEOUT_KEY) {
            log::warn!(
                "REEV_SETTINGS ignoring permissionTimeoutSeconds={v} (accepted range {PERMISSION_TIMEOUT_MIN_SECS}-{PERMISSION_TIMEOUT_MAX_SECS} seconds, default {PERMISSION_TIMEOUT_DEFAULT_SECS})"
            );
        }
    }
    std::time::Duration::from_secs(secs)
}

/// The live source the engine reads at the start of every permission and elicitation wait: the settings file
/// itself, so a value the settings route writes reaches a running engine without a restart. Read once per prompt
/// rather than once per poll iteration, so a wait costs one small file read however long it lasts. A missing or
/// corrupt file is the default, never a pin.
fn permission_timeout_live(
    path: std::path::PathBuf,
) -> std::sync::Arc<dyn Fn() -> Option<std::time::Duration> + Send + Sync> {
    std::sync::Arc::new(move || {
        let doc = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .unwrap_or(Value::Null);
        Some(permission_timeout_from_settings(&doc))
    })
}

pub struct InProcAgent {
    inner: Arc<dyn CoreAgent>,
}

impl InProcAgent {
    pub fn new(inner: Arc<dyn CoreAgent>) -> Arc<Self> {
        Arc::new(Self { inner })
    }
    /// The engine handle, for wiring notifications / host requests to the hub.
    pub fn core(&self) -> &Arc<dyn CoreAgent> {
        &self.inner
    }
    pub fn request_hub(&self, m: &str, p: Value) -> Result<Value, (String, String)> {
        HubAgent::request(self, m, p)
    }
    pub fn shutdown(&self) {
        // close the open route-outcome record (run end)
        if let Some(o) = ROUTE_OBSERVER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() { o.flush(); }
        self.inner.close();
    }
}

impl HubAgent for InProcAgent {
    fn request(&self, method: &str, params: Value) -> Result<Value, (String, String)> {
        self.inner.request(method, params).map_err(|e| match e {
            AgentError::Rpc(r) => (format!("fault.agent.{}", r.code), r.message),
            AgentError::Closed(m) => ("fault.agent.closed".into(), m),
        })
    }
}

/// Model used until a real provider client is injected: every step fails with a clear, non-retryable error.
pub struct NoModel;
impl reev_agent_core::ModelClient for NoModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(
        &self,
        _req: &reev_agent_core::ModelRequest,
        _cancel: &reev_agent_core::Cancel,
        _emit: &mut dyn FnMut(reev_agent_core::ModelEvent),
    ) -> Result<reev_agent_core::StopReason, reev_agent_core::ModelError> {
        Err(reev_agent_core::ModelError {
            kind: "no_model".into(),
            message: "no model client configured in this build".into(),
            retryable: false,
        })
    }
}

/// The Skill tool's view of the catalog: the same roots the Skills page, the mention catalog and
/// slash resolution read (`Env::skill_roots`), and the same `skills-disabled.json` the page writes.
/// One wiring point so the tool cannot drift from `skills_live` or from the page: a skill the user
/// switched off is not invocable, and plugin and bundled skills are.
pub(crate) fn skill_tool_for(
    files_dir: &std::path::Path,
    workspace: &std::path::Path,
) -> reev_agent_tools::skill_tool::SkillTool {
    let env = reev_extensions::rpc::Env { home: files_dir.to_path_buf() };
    let mut tool = reev_agent_tools::skill_tool::SkillTool::new(env.skill_roots(Some(workspace)));
    tool.disabled = env.disabled_skills();
    tool
}

/// The on-device agent: file-backed sessions under `files_dir/agent/sessions`, the built-in local tools
/// (sandboxed to each session's cwd plus the workspace root, `files_dir` and `cache_dir`), and the given
/// model client. `workspace` is the default Android workspace root: sessions created without a cwd land
/// there and the tools sandbox always allows it.
/// WebFetch/WebSearch/MCP are not registered until an HTTP client is injected.
/// Tool-output trim cap, in tokens (bytes/4), for the shipped in-process engine.
///
/// The mechanism (`reev_agent_core::trim`) has been in the tree, tested and switched off: the model saw
/// every tool result in full on every step of every turn, and a shell-heavy session re-sent megabytes per
/// step. 8000 tokens keeps 16 KB of head and 16 KB of tail of an oversized result in view, marks what it
/// cut with the result id, and leaves `tool_output_get` for the rest; edit/write/patch results are exempt,
/// and the transform is a pure function of the message so the provider's cached prefix never changes.
///
/// Measured with `crates/reev-agent-core/tests/trim_measure.rs` on the real `trim_message`:
///   - chat-transcript results (mean 719 B, max 11 KB): no effect at any cap, so this costs nothing there;
///   - 40 KB results: 3 per turn over 500 turns, 61.6 MB -> 49.7 MB at this cap;
///   - 200 KB results: 301.6 MB -> 49.7 MB (6.1x), against 25.7 MB at 4000 and 97.7 MB at 16000.
/// 4000 tokens saves more and cuts results the model then has to fetch back; 16000 barely bites. This is
/// also the cap the engine's own `tool_output_get` window defaults to (engine.rs:2280).
pub const TOOL_OUTPUT_TRIM_TOKENS: usize = 8_000;

/// Production engine limits that must not depend on a caller remembering them.
pub fn apply_production_limits(cfg: &mut reev_agent_core::EngineConfig) {
    cfg.tool_output_trim_tokens = Some(TOOL_OUTPUT_TRIM_TOKENS);
}

pub fn build_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    workspace: &std::path::Path,
    model: Arc<dyn reev_agent_core::ModelClient>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    build_agent_allow(files_dir, cache_dir, workspace, model, vec![])
}

/// As `build_agent`, with permission allow-rules (e.g. `Bash(echo:*)`) so scripted turns need no prompt.
pub fn build_agent_allow(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    workspace: &std::path::Path,
    model: Arc<dyn reev_agent_core::ModelClient>,
    allow: Vec<String>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
    let store = reev_agent_core::FileStore::new(files_dir.join("agent").join("sessions"))?;
    let tools = AgentTools::builtin(ToolsConfig {
        extra_roots: vec![workspace.to_path_buf(), files_dir.to_path_buf(), cache_dir.to_path_buf()],
        allow,
        // mirror the production wiring so tests exercise the device path
        root_remap: Some((files_dir.to_path_buf(), workspace.to_path_buf())),
        ..Default::default()
    })
    .with_file_history(reev_agent_tools::change_log::ChangeRecorder::shared(&files_dir.join("agent").join("sessions")));
    let mut ecfg = reev_agent_core::EngineConfig::new(Arc::new(store), model, Arc::new(tools));
    ecfg.default_cwd = Some(workspace.to_string_lossy().into_owned());
    // mirror the production wiring: permissionTimeoutSeconds from <files>/agent/settings.json, read live so a
    // value written while this agent runs lands on the next prompt instead of waiting for a restart
    let settings = std::fs::read_to_string(files_dir.join("agent").join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    ecfg.permission_timeout = Some(permission_timeout_from_settings(&settings));
    ecfg.permission_timeout_fn = Some(permission_timeout_live(files_dir.join("agent").join("settings.json")));
    apply_production_limits(&mut ecfg);
    let eng = reev_agent_core::Engine::new(ecfg);
    // The session-start handshake for the question switch, from the same settings.json this function read.
    apply_ask_auto_resolution(&eng, &settings);
    // Scheduled automations: tick every 30 s over `<files>/.zcode/v2/scheduler.json` (the store the scheduler/* channel
    // edits; `home` of the extension channels is files_dir). The scheduler's own pushes go to stderr; the
    // marketplace sink below uses the engine's host notify channel instead.
    let runner = reev_agent_core::AutomationRunner::new(
        eng.clone(),
        Arc::new(crate::micro::SchedulerPort(reev_extensions::scheduler::Scheduler::new(&files_dir.join(".zcode").join("v2")))),
        Arc::new(|p| eprintln!("reev: automation push {p}")),
    );
    runner.spawn(30);
    std::mem::forget(runner); // lives as long as the process; the timer holds only a weak ref otherwise
    // Marketplace: `plugins/*` agent methods (the Node CLI used to answer these). The sink is the
    // engine's own host push (`Engine::host_notify`), so a plugin operation's progress reaches the app
    // on the channel session events already use instead of being written to stderr and dropped.
    let plugin_sink: reev_extensions::plugins_agent::NotifySink = {
        let e = eng.clone();
        Arc::new(move |m: &str, p: serde_json::Value| { e.host_notify(m, p); })
    };
    let pa = reev_extensions::plugins_agent::PluginsAgent::with_parts(
        files_dir,
        Arc::new(reev_extensions::plugin_install::http_get_ureq),
        Some(plugin_sink),
    );
    eng.add_extension(Arc::new(move |m, p| {
        pa.handle(m, p).map(|r| r.map_err(|(code, msg)| {
            let n = code.rsplit('.').next().and_then(|c| c.parse::<i64>().ok()).unwrap_or(reev_agent_core::RpcError::INTERNAL);
            reev_agent_core::RpcError::new(n, msg)
        }))
    }));
    // MCP server statuses: `mcp/list` in the reference shape. stdio servers
    // whose runtime the device lacks (npx/node on Android) fail fast with
    // `runtime_unavailable` instead of spinning "connecting" forever;
    // http/sse servers connect normally.
    let ms = crate::mcp_status::McpStatus::new(files_dir);
    eng.add_extension(Arc::new(move |m, p| {
        ms.handle(m, p).map(|r| r.map_err(|(code, msg)| {
            let n = code.rsplit('.').next().and_then(|c| c.parse::<i64>().ok()).unwrap_or(reev_agent_core::RpcError::INTERNAL);
            reev_agent_core::RpcError::new(n, msg)
        }))
    }));
    let agent = InProcAgent::new(Arc::new(reev_agent_core::InProcessClient::new(eng.clone())));
    Ok((agent, eng))
}

/// Stable per-install host id for the official siwc flow (`ext_agent_host_id`). Unused while the
/// default ChatGPT sign-in runs the Codex-CLI-shaped flow (which sends no host id); kept for when the
/// official flow is re-enabled.
#[allow(dead_code)]
fn chatgpt_host_id(auth_dir: &std::path::Path) -> String {
    let path = auth_dir.join("chatgpt-host-id");
    if let Ok(s) = std::fs::read_to_string(&path) {
        let s = s.trim();
        if s.starts_with("urn:uuid:") {
            return s.to_string();
        }
    }
    let id = reev_agent_auth::util::new_host_id();
    if std::fs::create_dir_all(auth_dir).is_ok() {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, &id).is_ok() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
            }
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    id
}

/// Offline agent for the on-device smoke test: real tools and file store, scripted model that answers "pong".
pub fn build_mock_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    workspace: &std::path::Path,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_core::{testing::ScriptedModel, ModelEvent, ToolCall};
    // Inside the workspace: the mock builder mirrors production root_remap (files_dir -> workspace),
    // so an absolute path under files_dir but outside the workspace would be remapped away. The
    // fixture is owned here so the scripted Read path and the file can never disagree.
    let _ = std::fs::create_dir_all(workspace);
    let _ = std::fs::write(workspace.join("selftest.txt"), "selftest file\n");
    let read = workspace.join("selftest.txt");
    // order matters (scripted, consumed turn by turn): 1 pong turn, then one tool turn (Read + Bash), then pongs
    let mut steps = vec![
        vec![ModelEvent::Text("pong".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "t1".into(), name: "Read".into(), input: serde_json::json!({"file_path": read}) })],
        vec![ModelEvent::ToolCall(ToolCall { id: "t2".into(), name: "Bash".into(), input: serde_json::json!({"command": "echo selftest-ok"}) })],
        vec![ModelEvent::Text("tools done".into())],
    ];
    steps.extend((0..12).map(|_| vec![ModelEvent::Text("pong".into())]));
    build_agent_allow(files_dir, cache_dir, workspace, Arc::new(ScriptedModel::new(steps)), vec!["Bash(echo:*)".into()])
}

/// OAuth token source: subscription sign-ins and vault secrets (`AuthTokenSource`, reev-agent-auth) first, then the
/// settings service's account providers (zhipu etc.).
struct CombinedTokens {
    auth: reev_agent_models::registry_bridge::AuthTokenSource,
    services: Arc<reev_services::rpc::Services>,
}
impl CombinedTokens {
    fn ours(&self, provider: &str) -> bool {
        provider.starts_with("secret:") || matches!(self.auth.auth.token_set(provider), Ok(Some(_)))
    }
}
impl reev_agent_models::auth::TokenSource for CombinedTokens {
    fn access_token(&self, provider: &str) -> Result<Option<String>, String> {
        let t = if self.ours(provider) { self.auth.access_token(provider) } else { self.services.access_token(provider) };
        if let Ok(Some(tok)) = &t {
            reev_agent_tools::scrub::register_secret(tok);
        }
        t
    }
    fn refresh(&self, provider: &str) -> bool {
        if self.ours(provider) { self.auth.refresh(provider) } else { self.services.refresh(provider) }
    }
    /// Dispatch the renewal to the side that owns the credential, exactly like the three methods above. Without this
    /// override the trait default runs, and it can only answer Renewed or Refused: an unreachable token endpoint, a
    /// 429, a 5xx or an unreadable body all arrive as Refused, the turn's 401 stands, and the host signs the account
    /// out mid-conversation. Both real implementations already tell the three outcomes apart.
    fn renew(&self, provider: &str) -> reev_agent_models::auth::Renewal {
        reev_agent_models::auth::renew_dispatch(self.ours(provider), &self.auth, &*self.services, provider)
    }
    fn extra_headers(&self, provider: &str) -> Vec<(String, String)> {
        if self.ours(provider) { self.auth.extra_headers(provider) } else { vec![] }
    }
}

/// Production wiring: real provider client (directory = `<data>/.zcode/v2/provider_config.json` + builtin templates),
/// built-in tools plus WebFetch (ureq/rustls) and WebSearch (provider-native, via the default model's provider).
/// Net guard config for the model stack: the user's own provider config is the opt-in list for
/// intentional local providers (a home Ollama, a lab box). Exact hosts/IPs only, never suffixes.
fn local_provider_net_guard(dir: &reev_agent_models::directory::ProviderDirectory) -> reev_services::net_guard::NetGuardConfig {
    let mut allow_local: Vec<String> = vec![];
    for p in dir.list_all() {
        let Some(url) = p["config"]["api"]["baseUrl"].as_str() else { continue };
        let auth = url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("");
        let host = if let Some(h) = auth.strip_prefix('[').and_then(|a| a.split(']').next()) {
            h.to_string()
        } else {
            auth.split(':').next().unwrap_or("").to_string()
        };
        if host.is_empty() {
            continue;
        }
        let local = match host.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V4(v4)) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
            Ok(std::net::IpAddr::V6(v6)) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
            Err(_) => {
                let h = host.to_ascii_lowercase();
                h == "localhost" || h.ends_with(".lan") || h.ends_with(".local") || h.ends_with(".internal")
            }
        };
        if local && !allow_local.iter().any(|x| x == &host) {
            allow_local.push(host);
        }
    }
    reev_services::net_guard::NetGuardConfig { allow_local }
}

/// Everything the boot path has already built when the app's tool registry is assembled.
///
/// These are ports the boot path owns and keeps using afterwards; registration only reads them, so
/// nothing here is consumed. Splitting them out is what lets a test drive the real registration
/// without booting an agent.
pub struct AppToolDeps<'a> {
    pub files_dir: &'a std::path::Path,
    pub cache_dir: &'a std::path::Path,
    pub workspace: &'a std::path::Path,
    pub services: Arc<reev_services::rpc::Services>,
    pub directory: Arc<reev_agent_models::directory::ProviderDirectory>,
    pub transport: Arc<dyn reev_agent_models::transport::HttpTransport>,
    pub tokens: Arc<dyn reev_agent_models::auth::TokenSource>,
}

/// What `register_app_tools` hands back to the boot path for the engine wiring that follows.
pub struct AppHandles {
    /// Held here rather than dropped at the end of registration: the boot path calls
    /// `resume_unsettled` on it once the engine exists.
    pub workflow: Arc<crate::workflow_host::WorkflowRuntime>,
    pub wf_engine: Arc<std::sync::OnceLock<reev_agent_core::Engine>>,
    pub sub_port: Arc<crate::subagent_port::DevicePort>,
    pub recall_store: Arc<reev_agent_core::RecallStore>,
    pub egress_policy: Arc<reev_agent_tools::egress::EgressPolicy>,
    pub current_session: Arc<std::sync::Mutex<Option<String>>>,
    pub mcp: Arc<reev_agent_tools::mcp_client::McpManager>,
}

/// The app's tool registry: every tool the app advertises, registered into `reg`.
///
/// Process-global installs (`set_usage_handler`, `install_hub_handler`, the route observer, the
/// pin gate) stay in the boot path on purpose - they are wiring for the process, not tools.
pub fn register_app_tools(reg: &mut reev_agent_tools::Registry, deps: &AppToolDeps<'_>) -> AppHandles {
    use reev_agent_models::{auth, web_net::{NativeWebSearch, UreqHttpClient}};
    use reev_agent_tools::web::{WebFetch, WebSearch};
    // SessionSearch (FTS5 over past sessions); scope "this" reads the per-call session id the
    // engine stamps on the tool context, with this process-wide handle as a fallback for hosts
    // that do not stamp (EgressApproval refreshes it before every tool executes).
    let session_search = reev_agent_tools::session_search::SessionSearch::new(deps.files_dir.join("agent").join("sessions"));
    let current_session = session_search.current_session();
    reg.register(Arc::new(session_search));
    // Recall restores tool output / inputs the engine's cost gate cleared from the context
    let recall_store = crate::micro::recall_store(&deps.files_dir.join("agent").join("recall.sqlite"));
    reg.register(Arc::new(reev_agent_tools::recall::Recall::new(recall_store.lookup())));
    // Agent/Task/SendMessage over child engine sessions + the shared mailbox; the engine is installed after it is built.
    let sub_port = Arc::new(crate::subagent_port::DevicePort::new(deps.files_dir));
    reg.register(Arc::new(reev_agent_tools::agent::AgentTool::new(sub_port.clone())));
    reg.register(Arc::new(reev_agent_tools::agent::TaskTool { inner: reev_agent_tools::agent::AgentTool::new(sub_port.clone()) }));
    reg.register(Arc::new(reev_agent_tools::messaging::SendMessage { port: sub_port.clone() }));
    // Browser: Android WebView host over the in-process bridge (answers backend_unavailable-style timeouts until Kotlin attaches).
    reg.register(Arc::new(crate::browser_tool::BrowserTool::new(
        reev_agent_tools::browser::executor::MobileBrowserExecutor::new(Arc::new(crate::browser_bridge::global().clone()), Some(30_000), None),
        deps.cache_dir,
    )));
    // Workflow runs: RunHost + LiveRuns + row sink; CreateWorkflow / FillWorkflowHole / EvalWorkflowSnippet; hub channel `workflow`.
    // Actors are persistent child engine sessions (ActorDriver over EngineActorTurns); the engine is set once built.
    let wf_engine: Arc<std::sync::OnceLock<reev_agent_core::Engine>> = Arc::new(std::sync::OnceLock::new());
    let wf_runtime = {
        use reev_agent_tools::actor_turns::{engine_parent_info, ActorToolPorts, EngineActorTurns};
        use reev_workflow::actor_driver::{ActorDriver, ActorPorts, ActorRegistry, RecordFn};
        let svc = deps.services.clone();
        let registry = ActorRegistry::new();
        let cell = wf_engine.clone();
        let factory_registry = registry.clone();
        let world_files = deps.files_dir.to_path_buf();
        // Saved workflows live in the app files dir (never the cache dir): global at
        // `<files>/.zcode/workflows`, project at `<workspace>/.zcode/workflows`.
        let saved_workflows: Arc<dyn reev_agent_tools::workflow_support::SavedWorkflowFiles> = Arc::new(
            reev_agent_tools::saved_workflow_store::FsSavedWorkflows::new(deps.files_dir.join(".zcode/workflows")),
        );
        let wf = crate::workflow_host::WorkflowRuntime::new_with_actors(
            &deps.files_dir.join("workflows"),
            Arc::new(move |ev, data| svc.emit_event("workflow", ev, data)),
            Box::new(move |link| {
                let Some(eng) = cell.get() else { return Box::new(crate::workflow_host::UnwiredDriver) };
                let turns = Arc::new(EngineActorTurns::new(eng.clone(), engine_parent_info(eng.clone())));
                let l2 = link.clone();
                let record: RecordFn = Arc::new(move |ev| l2.with_engine(|e| e.record_event(ev)).unwrap_or_else(|| Err("run is gone".into())));
                let ports = ActorPorts::new(link.clone(), record, factory_registry.clone());
                // world reads (files.glob/read/grep, git.*): scoped to the run's cwd plus files_dir; world.run is refused
                let world = Arc::new(reev_agent_tools::world_reader::FsWorldReader::new(link.cwd(), &world_files));
                Box::new(ActorDriver::new(link.clone(), turns, world, ports))
            }),
            registry.clone(),
            saved_workflows,
        );
        // The catalog AmendWorkflow resolves a requested subagent model against: the same live port
        // ListModels serves, built by the same function. Without it the tool refuses every requested
        // model with workflow_subagent_model_unresolved and carries only an inherited one.
        // The workflow authoring gate's probe (TS `context.hasLoadedSkill`): a session may author a
        // script only after a successful `Skill(dynamic-workflows)` call is still in its visible
        // history, and a compaction that pushes the manual out closes the gate again. `wf_engine`
        // is filled once the engine is built, and a session id that has not resolved answers false,
        // which closes the gate rather than opening it.
        let probe_engine = wf_engine.clone();
        let skill_probe: reev_agent_tools::workflow_support::SkillProbe = Arc::new(move |skill: &str, session_id: &str| {
            probe_engine.get().map(|e| e.session_loaded_skill(session_id, skill)).unwrap_or(false)
        });
        wf.register_tools(reg, Some(skill_probe), Some(crate::model_catalog::live_catalog(&deps.directory)));
        let ctl = Arc::new(ActorToolPorts::new(registry));
        reg.register(Arc::new(reev_agent_tools::workflow_ctl::SubmitResult { port: ctl.clone() }));
        reg.register(Arc::new(reev_agent_tools::workflow_ctl::Escalate { port: ctl.clone() }));
        reg.register(Arc::new(reev_agent_tools::workflow_ctl::ResolveWorkflowQuestion { port: ctl }));
        wf
    };
    let egress_policy = Arc::new(reev_agent_tools::egress::EgressPolicy::new());
    seed_fixed_egress_hosts(&egress_policy);
    // Cron tools (CronCreate/List/Update/Delete) over the extensions scheduler, over the
    // shell-published device UTC offset (.zcode/tz_offset.json, written before ReevNative.start).
    // Registered unconditionally: a tool that is absent because a small file is malformed is a
    // capability the model never sees and the user cannot ask about - absent rather than refused.
    // The refusal belongs on the call, where it can be relayed and acted on: the port re-reads the
    // offset on every schedule operation and fails with an explicit error, never a silent UTC
    // schedule (app-shell contract). CronList and CronDelete never read the offset at all, so
    // gating them cost the user two working tools for a file they have nothing to do with.
    {
        fn now_ms() -> i64 {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
        }
        let zcode = deps.files_dir.join(".zcode");
        // Diagnostic only: what the file says right now. Scheduling re-reads it per call, so a file
        // repaired after this line is picked up without a restart.
        match reev_extensions::tz_offset::live_offset_min(&zcode, now_ms()) {
            Ok(off) => log::info!(target: "REEV", "REEV_TZ offset {off}min from .zcode/tz_offset.json"),
            Err(e) => log::warn!(target: "REEV", "REEV_TZ {e}; Cron scheduling will refuse until the file is readable"),
        }
        let tz_zcode = zcode.clone();
        let port: Arc<dyn reev_agent_tools::ports::AutomationPort> = Arc::new(reev_hub::ports_glue::SchedulerAutomationPort::new(
            zcode.join("v2"),
            deps.workspace.to_string_lossy().into_owned(),
            Arc::new(now_ms),
            // The plain sentence first - it is what the model relays - and the reader's own string
            // after it as the diagnostic detail, path included, for whoever has to fix the file.
            Arc::new(move || {
                reev_extensions::tz_offset::live_offset_min(&tz_zcode, now_ms())
                    .map_err(|e| reev_extensions::tz_offset::schedule_refusal(&e))
            }),
        ));
        reg.register(Arc::new(reev_agent_tools::automation::CronCreateTool { port: port.clone() }));
        reg.register(Arc::new(reev_agent_tools::automation::CronListTool { port: port.clone() }));
        reg.register(Arc::new(reev_agent_tools::automation::CronUpdateTool { port: port.clone() }));
        reg.register(Arc::new(reev_agent_tools::automation::CronDeleteTool { port }));
    }
    // Idle-time (off-peak) tools over the host's service, when one is armed. The port wraps the same
    // `Arc<OffPeakService>` the sync and dispatch loops drive, so a task the model creates here is one the
    // loop will claim and run. `register_offpeak` is the advertising gate: it registers OffPeakCreate and
    // OffPeakList only when a configured port stands behind them, and returns the gate it applied.
    match reev_hub::offpeak_host::OffPeakHost::shared() {
        Some(host) => {
            let workspace = deps.workspace.to_string_lossy().into_owned();
            let port = host.port(workspace, Arc::new(|| true), Arc::new(Vec::new));
            let gate = reev_agent_tools::runtime::AgentTools::register_offpeak(reg, port);
            log::info!(target: "REEV", "REEV_OFFPEAK_TOOLS {gate:?}");
        }
        None => log::warn!(target: "REEV", "REEV_OFFPEAK_TOOLS absent: no idle-time host is armed on this path"),
    }
    reg.register(Arc::new(WebFetch {
        http: reev_agent_tools::egress::EgressGuard::wrap(Arc::new(UreqHttpClient::with_policy(egress_policy.clone())), egress_policy.clone()),
        allow_private: false,
    }));
    let search_dir = deps.directory.clone();
    let search_tokens = deps.tokens.clone();
    let search = NativeWebSearch::new(
        deps.transport.clone(),
        Box::new(move || {
            let found = search_dir.find(None)?;
            auth::from_provider_rule(&found.rule, &found.model_id, Some(search_tokens.clone()))
        }),
    );
    // Provider-independent fallback: the native search only works on Anthropic-compatible
    // endpoints, so an HTML search through the app's egress-guarded client backs it up.
    let search = reev_agent_tools::web::ChainSearch {
        providers: vec![
            Arc::new(search),
            Arc::new(reev_agent_models::web_net::HtmlFallbackSearch {
                http: reev_agent_tools::egress::EgressGuard::wrap(Arc::new(UreqHttpClient::with_policy(egress_policy.clone())), egress_policy.clone()),
            }),
        ],
    };
    reg.register(Arc::new(WebSearch { provider: Arc::new(search) }));
    // MCP servers (user-level records), pin-gated: approved tools join the registry; new/changed
    // pins are withheld, logged and broadcast (channel "mcp", event "pinsWithheld") so a future
    // approval UI can hook them. The vault comes from the same credential service the settings
    // channels use: the CLI installs it inside the hub registry build (reev-hub lib.rs), but the
    // in-process Android build never runs that path, which is why MCP was always skipped on
    // device with "REEV_MCP vault not installed yet".
    let vault = reev_hub::vault_glue::install(deps.services.credentials.clone());
    // Retained: host/mcp-pins/pending + approveLive answer from this live manager, and pin
    // approval releases its tools into the registry without a restart.
    let mcp_mgr = std::sync::Arc::new(reev_hub::vault_glue::build_mcp_manager(deps.files_dir, None, &vault));
    {
            // Same pin store the host/mcp-pins channel uses (<files>/.zcode/v2/mcp-pins.json).
            // It previously read <files>/mcp-pins.json, which no channel ever wrote, so runtime
            // gating and channel approvals could never line up.
            let pins = reev_extensions::pinning::Pins::new(&deps.files_dir.join(".zcode").join("v2"));
            let (approved, withheld) = mcp_mgr.tools_pinned(&pins);
            for t in approved {
                reg.register(t);
            }
            if !withheld.is_empty() {
                let names: Vec<String> = withheld.iter().map(|(s, n, w)| format!("{s}/{n} ({w})")).collect();
                log::warn!(target: "REEV", "REEV_MCP pins withheld: {}", names.join(", "));
                deps.services.emit_event("mcp", "pinsWithheld", serde_json::json!({"count": names.len(), "names": names}));
            }
    }
    // Skill tool: exactly the roots and the disabled set the rest of the app uses (see
    // `skill_tool_for`), so the tool can neither see more than the page nor load a skill the user
    // switched off.
    reg.register(Arc::new(skill_tool_for(deps.files_dir, deps.workspace)));
    // 2P mode (spec §34): DbQueryPort backed by the db-profile service. The tools are registered
    // unconditionally (the registry is shared across sessions); the engine surfaces them only in
    // twop sessions, and the handlers re-check mode + profile with the reference's guidance text.
    {
        // The pool's idle window lives in `<files>/agent/settings.json` (`dbPoolIdleMinutes`, default 90, 0 =
        // never close). Handing the worker a closure, not a number, is what makes a change in Settings land on
        // the next idle check instead of at the next restart.
        let settings_file = deps.files_dir.join("agent").join("settings.json");
        deps.services.db_profile.set_pool_idle(std::sync::Arc::new(move || {
            reev_protocol::settings_file::pool_idle_window(&settings_file)
        }));
        // Open the connection now, off the boot path: TCP, TLS and login are each up to 15s and none of that may
        // hold up the host. A failure is not swallowed - the worker records it and the tools' refusal names it.
        {
            let services = deps.services.clone();
            let _ = std::thread::Builder::new().name("db-profile-warm".into()).spawn(move || {
                match services.db_profile.warm() {
                    Some(Err((code, message))) => log::warn!("REEV_DB pool warm failed ({code}): {message}"),
                    Some(Ok(())) => log::info!("REEV_DB pool warm ok"),
                    None => {}
                }
            });
        }
        struct DbPortAdapter(Arc<reev_services::rpc::Services>);
        impl reev_agent_tools::ports::DbQueryPort for DbPortAdapter {
            fn available(&self) -> bool {
                self.0.db_profile.db_available()
            }
            /// The named cause behind an unavailable connection, so the tool's refusal says what to
            /// fix (no profile / no saved password / the warm connection went down) instead of "not
            /// available". `Untried` is not a failure: the pool opens on the first request when the
            /// startup warm-up had nothing to open.
            fn state(&self) -> reev_agent_tools::ports::DbPortState {
                use reev_agent_tools::ports::DbPortState;
                use reev_services::db_profile::PoolHealth;
                let b = self.0.db_profile.bundle();
                let a = &b["availability"];
                if a["available"] == true {
                    match self.0.db_profile.pool_health() {
                        PoolHealth::Down(why) => DbPortState::PoolDown(why),
                        PoolHealth::Up | PoolHealth::Untried => DbPortState::Ready,
                    }
                } else if a["secretFault"] == "credential_unreadable" {
                    // Saved, but unreadable: the app key changed or the store was damaged. Saying "missing" here
                    // would send the user looking for a password they never deleted.
                    DbPortState::SecretUnreadable(
                        a["secretDetail"].as_str().unwrap_or("the credential store is unreadable").to_string(),
                    )
                } else if a["profileFile"] == true {
                    DbPortState::NoSecret
                } else {
                    DbPortState::NotConfigured
                }
            }
            fn query(&self, sql: &str) -> Result<Value, (String, String)> {
                self.0.db_profile.query(sql)
            }
            fn schema(&self, scope: Option<&str>) -> Result<Value, (String, String)> {
                self.0.db_profile.schema(scope)
            }
            fn search_entities(&self, query: &str, limit: Option<i64>, entity_type: Option<&str>) -> Result<Value, (String, String)> {
                self.0.db_profile.search_entities(query, limit, entity_type)
            }
            fn read_entity_profile(&self, entity_id: i64, entity_type: Option<&str>) -> Result<Value, (String, String)> {
                self.0.db_profile.read_entity_profile(entity_id, entity_type)
            }
            fn read_rules(&self) -> Result<Value, (String, String)> {
                self.0.db_profile.read_rules()
            }
            fn lookup_entities(&self, entity_type: &str, id: Option<i64>, value: Option<&str>, limit: Option<i64>) -> Result<Value, (String, String)> {
                self.0.db_profile.lookup_entities(entity_type, id, value, limit)
            }
            fn read_relation(&self, from_table: &str, to_table: &str) -> Result<Value, (String, String)> {
                self.0.db_profile.read_relation(from_table, to_table)
            }
            fn read_status(&self, entity_type: Option<&str>, entity_ids: Option<&[i64]>) -> Result<Value, (String, String)> {
                self.0.db_profile.read_entity_statuses(entity_type, entity_ids)
            }
        }
        let db_port: Arc<dyn reev_agent_tools::ports::DbQueryPort> = Arc::new(DbPortAdapter(deps.services.clone()));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbQueryTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbSchemaTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbSearchTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbProfileTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbRulesTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbLookupTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbRelationTool { port: db_port.clone() }));
        reg.register(Arc::new(reev_agent_tools::db_tools::DbStatusTool { port: db_port }));
    }
    // Doctor: harness self-diagnostics. Built-in cache-layout check runs over a snapshot of the
    // registered tool defs (the system prompt is assembled per session by the engine, so only
    // the tools half is checked from here), plus host probes: sessions-root writable, provider
    // reachable (plain HTTPS GET of `{baseUrl}/models`, the path the catalog reads: 2xx passes, an
    // auth refusal is an answer, a 404 or a 5xx is a finding, and no answer is a failure),
    // recorder consent (no session recorder on device: honest skip).
    {
        use reev_agent_tools::doctor::{probe_fail, probe_ok, probe_skip, Doctor, Probe};
        use reev_agent_tools::web::HttpClient as _;
        let tool_defs = reg.model_definitions();
        let sessions_root = deps.files_dir.join("agent").join("sessions");
        let doctor_dir = deps.directory.clone();
        let doctor_http = Arc::new(UreqHttpClient::new());
        let doctor = Doctor::new("", &tool_defs)
            .with_probe(Probe::new("sessions-root-writable", "sessions root writable", move || {
                let probe = sessions_root.join(".doctor-probe");
                match std::fs::write(&probe, b"x").and_then(|_| std::fs::remove_file(&probe)) {
                    Ok(()) => probe_ok("temp file write+remove ok"),
                    Err(e) => probe_fail(format!("{e}")),
                }
            }))
            .with_probe(Probe::new("provider-reachable", "provider reachability", move || {
                // every connected provider, each labelled: the doctor does not know which one the asking session uses
                reev_agent_tools::doctor::probe_providers(&doctor_dir.usable_providers(), &|url: &str| {
                    let t0 = std::time::Instant::now();
                    doctor_http.get(url, 1024).map(|r| (r.status, t0.elapsed().as_millis())).map_err(|e| format!("{e}"))
                })
            }))
            .with_probe({
                // Reports where the change recorder writes, and proves it can: a hardcoded "no session recorder in
                // this build" would be a lie the Doctor screen shows a user, and an empty probe would pass by
                // having nothing to say.
                let rec_root = deps.files_dir.join("agent").join("sessions");
                Probe::new("recorder-consent", "change recorder", move || {
                    let probe = rec_root.join(".recorder-probe");
                    match std::fs::write(&probe, b"x").and_then(|_| std::fs::remove_file(&probe)) {
                        Ok(()) => probe_ok(format!("records file changes to {}", rec_root.display())),
                        Err(e) => probe_fail(format!("cannot write {}: {e}", rec_root.display())),
                    }
                })
            })
            .with_probe({
                // Scheduling refuses when this file cannot be read, and the tools stay registered, so
                // the refusal is invisible unless something says why. This probe calls the same reader
                // the port calls, on the same path, and shows the same sentence the port would show -
                // not a second reading of the file and not a second wording of the refusal. A probe
                // that paraphrases the failure is a probe that can disagree with the schedule path.
                let tz_dir = deps.files_dir.join(".zcode");
                Probe::new("device-timezone", "device timezone", move || {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as i64)
                        .unwrap_or(0);
                    match reev_extensions::tz_offset::live_offset_min(&tz_dir, now) {
                        Ok(off) => probe_ok(format!("offset {off}min from {}", tz_dir.join("tz_offset.json").display())),
                        Err(e) => probe_fail(reev_extensions::tz_offset::schedule_refusal(&e)),
                    }
                })
            });
        reg.register(Arc::new(doctor));
    }

    AppHandles {
        workflow: wf_runtime,
        wf_engine,
        sub_port,
        recall_store,
        egress_policy,
        current_session,
        mcp: mcp_mgr,
    }
}

pub fn build_production_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    data_dir: &std::path::Path,
    workspace: &std::path::Path,
    tokens: Arc<reev_services::rpc::Services>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_models::{
        directory::ProviderDirectory, transport::UreqTransport,
        core_adapter::CoreModelClient,
    };
    use reev_agent_tools::{runtime::{AgentTools, ToolsConfig}, Registry};
    let dir = Arc::new(ProviderDirectory::from_file(reev_services::paths::personal_provider_file(data_dir)));
    // Live ruleset feed (rules_feed): the client-configs release carries `config.modelConfigRules`, our ruleset
    // shape, so the directory can read the provider server's own model metadata instead of only the bundled
    // snapshot. Same endpoint and env as the coding-plan snapshot (zcode_origin + ZCODE_VERSION + platform_key).
    // Hourly, with backoff; the bundled rules stay the fallback and a failed or malformed fetch changes nothing.
    {
        let env: std::collections::HashMap<String, String> = std::env::vars().collect();
        let origin = reev_services::oauth_providers::zcode_origin(&env).unwrap_or_else(|_| "https://zcode.z.ai".to_string());
        reev_agent_models::rules_feed::start_hourly(
            dir.clone(),
            Arc::new(reev_agent_models::builtin_release::UreqRelease),
            origin,
            reev_services::oauth_providers::ZCODE_VERSION.to_string(),
            reev_services::coding_plan::platform_key(),
        );
    }
    // Publish the model catalog this agent already owns, so the session snapshot can carry
    // each model's reasoning levels to the composer. `catalog` is the hub directory's own shape
    // ({ref, label, providerLabel, contextWindow, supportsImage, reasoning:{levels,defaultLevel}});
    // no second directory and no second spelling of a level.
    // A source, not a value: the hourly rules feed above replaces the rules the directory
    // answers with, and the snapshot reads this on every build, so an installed ruleset reaches
    // the composer without a restart. Publishing the value here was a startup snapshot that
    // never changed again.
    {
        let d = dir.clone();
        tokens.set_model_catalog_source(std::sync::Arc::new(move || serde_json::Value::Array(d.catalog(&d.rules()))));
    }
    // SSRF decision: provider base URLs come from user/remote config, so the model stack resolves
    // through the net_guard block list; a provider whose configured baseUrl is intentionally local
    // (private/loopback literal or localhost/.lan/.local/.internal) is opted in via allow_local.
    // Fixed first-party endpoints (oauth, usage-stats, highspeed) keep their own plain clients.
    let transport: Arc<dyn reev_agent_models::transport::HttpTransport> = Arc::new(UreqTransport::guarded_with(local_provider_net_guard(&dir)));
    // Same `Services` instance as the settings channels (OAuth/credential state shared, no second copy).
    // Subscription sign-in (ChatGPT/Copilot/Qwen/xAI) via reev-agent-auth; provider_manage tool over its registry.
    let io = |e: reev_agent_auth::AuthError| std::io::Error::other(e.to_string());
    let auth_dir = files_dir.join("agent").join("auth");
    let auth_mgr = Arc::new(reev_agent_auth::manager::AuthManager::new(Arc::new(
        reev_agent_auth::token::FileTokenStore::new(auth_dir.join("tokens")).map_err(io)?,
    )));
    publish_chatgpt_credential_changes(&auth_mgr, &tokens);
    let catalog = Arc::new(
        reev_agent_auth::catalog::CatalogStore::open(reev_agent_auth::catalog::MODELS_DEV_URL, auth_dir.join("catalog"), 24 * 3600).map_err(io)?,
    );
    struct CredSecrets(Arc<reev_services::rpc::Services>);
    impl reev_agent_auth::registry::SecretResolver for CredSecrets {
        fn secret(&self, name: &str) -> Option<String> {
            let v = self.0.credentials.load(name).ok().flatten();
            if let Some(v) = &v {
                reev_agent_tools::scrub::register_secret(v); // held secrets are masked in tool output and logs
            }
            v
        }
    }
    let secrets: Arc<dyn reev_agent_auth::registry::SecretResolver> = Arc::new(CredSecrets(tokens.clone()));
    let provider_registry = Arc::new(
        reev_agent_auth::registry::ProviderRegistry::open(
            auth_dir.join("providers.json"),
            catalog,
            auth_mgr.clone(),
            secrets.clone(),
        )
        .map_err(io)?,
    );
    // Fail-open providers file (auth o120): a corrupt providers.json is quarantined to
    // providers.json.bak and the hub starts on builtin presets — say so loudly in logcat.
    if let Some(note) = provider_registry.take_quarantine_note() {
        log::warn!(target: "REEV", "REEV_HUB_START {note}");
    }
    {
        // "Sign in with ChatGPT": Codex-CLI-shaped browser flow (public client id, loopback port 1455,
        // identity scopes), matching 9router/Codex. The official siwc dynamic-client flow hit
        // `account_deactivated` on auth.openai.com for this account. Tokens are stored under `chatgpt`
        // so the account:chatgpt-plan rule, Codex-backend headers and refresh are unchanged.
        // RPCs are served on host channel provider.auth.chatgpt via the join-channel installed in reev_hub.
        // Entitlement runtime: publishes the account:chatgpt-plan rule (gpt-5-codex, gpt-5 on the
        // Codex backend) as usable once the sign-in token exists, and re-publishes on sign-in/out.
        // CodexPlan = token key "chatgpt" over the Codex backend (what the Codex sign-in saves);
        // neither existing Target fits device storage (Official rewrites the base URL to
        // api.openai.com, CodexLegacy reads a "chatgpt-codex" key nothing saves).
        let account_source = Arc::new(reev_agent_models::chatgpt_signin::ChatGptAccountSource::new(
            auth_mgr.clone(),
            &dir,
            reev_agent_models::chatgpt_signin::Target::CodexPlan,
        ));
        let account_runtime = Arc::new(reev_agent_models::runtime::ProviderRuntime::new(dir.clone(), Some(account_source.clone())));
        account_runtime.start();
        // The picker's model list (provider-settings/model-selection channels on `tokens`) reads the
        // old provider_config Doc; entitled sign-in accounts (ChatGPT plan) merge in from the directory.
        {
            let dir = dir.clone();
            tokens.set_account_models(std::sync::Arc::new(move || {
                reev_agent_models::runtime::account_provider_view_entries(&dir)
            }));
        }
        // Smart configuration in the settings model editor: the recommended baseline for a provider
        // identity comes from the same rules the picker resolves with, with no personal layer, so a
        // draft is never diffed against itself. The engine is in reev-agent-models, hence the hook.
        {
            let dir = dir.clone();
            tokens.set_model_inherited(std::sync::Arc::new(move |pid: &str, mid: &str, api: &str, base: &str, template: Option<&str>| {
                reev_agent_models::runtime::model_inherited_config(&dir, pid, mid, api, base, template)
            }));
        }
        // Settings > Discover models on the ChatGPT-login provider: the account's own Codex catalog (no stored key).
        {
            let auth = auth_mgr.clone();
            let src = account_source.clone();
            let rt = account_runtime.clone();
            tokens.set_account_discover(std::sync::Arc::new(move |pid: &str| {
                if pid != reev_agent_models::chatgpt_signin::PLAN_PROVIDER_ID { return None; }
                Some(match reev_agent_models::chatgpt_signin::fetch_codex_models(&auth, reev_agent_auth::chatgpt::PROVIDER_KEY) {
                    // The fetch only means something if the runtime ends up in the state it implies: hand the list to
                    // the source and refresh, so the picker and the settings rows get the models the page was just
                    // shown. Returning it to the page alone leaves them on whatever the last refresh published -
                    // nothing at all after a failed start fetch, which is when Discover gets pressed.
                    Ok(list) => {
                        src.prime(list.clone());
                        rt.refresh("discover");
                        serde_json::json!({"success": true, "models": list.iter().map(|m| serde_json::json!({"id": m["id"], "name": m["displayName"]})).collect::<Vec<_>>()})
                    }
                    Err(e) => serde_json::json!({"success": false, "error": {"message": e}}),
                })
            }));
        }
        // Settings > Discover models > Test on a ChatGPT account row: the account has no personal doc row and
        // no stored key, so the account answers for itself. The catalog fetch is only a fast pre-step, capped at 3s
        // (a model the account does not list is refused without spending a completion); the verdict is one minimal
        // completion through that model with the Codex bearer - 2xx succeeds, anything else is the provider's own
        // error text.
        {
            let auth = auth_mgr.clone();
            tokens.set_account_test(std::sync::Arc::new(move |pid: &str, mid: &str| {
                if pid != reev_agent_models::chatgpt_signin::PLAN_PROVIDER_ID { return None; }
                Some((|| {
                    match reev_agent_models::chatgpt_signin::fetch_codex_models_within(&auth, reev_agent_auth::chatgpt::PROVIDER_KEY, reev_agent_models::chatgpt_signin::MODELS_PRESTEP_TIMEOUT) {
                        Ok(list) if !list.iter().any(|m| m["id"].as_str() == Some(mid)) => {
                            return serde_json::json!({"success": false, "error": {"message": format!("chatgpt: the account does not offer {mid}")}})
                        }
                        // The completion below is the verdict; a catalog hiccup must not decide the test.
                        _ => {}
                    }
                    let t = match auth.load_token_set(reev_agent_auth::chatgpt::PROVIDER_KEY) {
                        Ok(t) => t,
                        Err(_) => return serde_json::json!({"success": false, "error": {"message": "chatgpt.notSignedIn: sign in with ChatGPT first"}}),
                    };
                    let account_id = t.account.account_id.clone();
                    match reev_services::provider_connect::test_account_completion(
                        std::sync::Arc::new(reev_services::http_ureq::UreqClient::default()),
                        reev_agent_models::chatgpt_signin::CODEX_BASE_URL,
                        "openai-responses",
                        &t.access_token,
                        account_id.as_deref(),
                        mid,
                    ) {
                        Ok(()) => serde_json::json!({"success": true}),
                        Err(e) => serde_json::json!({"success": false, "error": {"message": e}}),
                    }
                })())
            }));
        }
        let signin = Arc::new(reev_agent_models::chatgpt_signin::ChatGptSignIn::new_codex(
            auth_mgr.clone(),
            Arc::new(reev_agent_auth::codex_legacy::CodexLegacy::default()),
            Arc::new(reev_agent_auth::http::Http::new("reev/reev-agent-auth")),
            Some(account_runtime),
        ));
        // Settings card for the signed-in account: provider-settings/getView lists account:chatgpt-plan with
        // its state and its last cached usage, so the card renders without an API key. The view never blocks
        // on the network: it serves the last read and, when that read is older than the cache window, asks for
        // a fresh one off the view path. Without that kick the card painted the boot-time read forever, so a
        // reached state stayed on screen after its window had reset.
        {
            let st = signin.clone();
            let refreshing = Arc::new(std::sync::atomic::AtomicBool::new(false));
            tokens.set_account_state(std::sync::Arc::new(move || {
                let w = st.clone();
                let done = refreshing.clone();
                chatgpt_account_rows(&st, &refreshing, move || {
                    std::thread::spawn(move || {
                        let _ = w.quota(&serde_json::json!({}));
                        done.store(false, std::sync::atomic::Ordering::SeqCst);
                    });
                })
            }));
            let warm = signin.clone();
            std::thread::spawn(move || { let _ = warm.quota(&serde_json::json!({})); });
        }
        reev_hub::set_chatgpt_handler(Arc::new(move |m, a| signin.call(m, a)));
    }
    let services_arc = tokens.clone();
    let tokens: Arc<dyn reev_agent_models::auth::TokenSource> = Arc::new(CombinedTokens {
        auth: reev_agent_models::registry_bridge::AuthTokenSource { auth: auth_mgr.clone(), secrets: secrets.clone() },
        services: tokens,
    });
    let core_client = Arc::new(CoreModelClient::new(dir.clone(), Some(tokens.clone()), transport.clone()));
    reev_agent_models::registry_bridge::sync_registry(&dir, &provider_registry); // hot reload: registry changes -> directory
    let catalog = core_client.catalog();
    // Model middleware stack (models overlay10): warming (cache keepalive) -> thread overrides -> routing -> metering.
    // Routing is a no-op until a cheap/strong pair is configured on the policy (opt-in).
    let warm = Arc::new(reev_agent_models::warm::WarmingClient::new(core_client.clone(), reev_agent_models::warm::WarmConfig::default()));
    warm.spawn(30);
    let overrides = Arc::new(reev_agent_models::overrides::OverrideClient::new(warm.clone()));
    let routed = Arc::new(reev_agent_models::routing::RoutingModelClient::new(overrides.clone(), reev_agent_models::routing::RoutePolicy::default()));
    // Route observe (models overlay30): wraps the router; OFF until `provider.routeObserve.enable`, then one
    // outcome record per user turn (no message content). Records persist to agent/route_outcomes.db.
    let observer = Arc::new(reev_agent_models::route_observe::RouteObserver::new());
    let _ = std::fs::create_dir_all(files_dir.join("agent"));
    if let Err(e) = observer.open_store(&files_dir.join("agent").join("route_outcomes.db").to_string_lossy()) {
        log::warn!(target: "REEV", "route observer store unavailable: {e}");
    }
    {
        let o = observer.clone();
        reev_hub::set_route_handler(Arc::new(move |m, a| o.call(m, a)));
        *ROUTE_OBSERVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(observer.clone());
    }
    let observing: Arc<dyn reev_agent_core::ModelClient> =
        Arc::new(reev_agent_models::route_observe::ObservingModelClient::new(routed.clone(), Some(routed.clone()), observer));
    let metered = Arc::new(reev_agent_models::telemetry::MeteredClient::new(observing));
    // Usage/cost recording + budget enforcement (models overlay11/12): one sqlite file next to the sessions.
    let usage_store = reev_agent_models::usage::UsageStore::open(&files_dir.join("agent").join("usage.db").to_string_lossy())
        .or_else(|_| reev_agent_models::usage::UsageStore::in_memory())
        .map(Arc::new)
        .map_err(std::io::Error::other)?;
    // Retention: usage.db had no purge caller, so it grew without bound. Once per process start, before
    // any model call: old raw rows are rolled into daily rollups (lifetime totals survive) and deleted.
    usage_store.enforce_retention(reev_agent_models::usage::now_ms());
    {
        // Daily budget rollover at LOCAL midnight: the device offset the shell publishes at
        // `.zcode/tz_offset.json` is the default, so a client that never sends tzOffsetMinutes still
        // gets his own day instead of 00:00 UTC. A budget that stores an offset still wins.
        let zcode = files_dir.join(".zcode");
        usage_store.set_tz_offset_provider(Arc::new(move || {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            reev_extensions::tz_offset::live_offset_min(&zcode, now)
        }));
    }
    {
        let us = usage_store.clone();
        reev_hub::set_usage_handler(Arc::new(move |m, a| us.call(m, a)));
    }
    let model: Arc<dyn reev_agent_core::ModelClient> = Arc::new(reev_agent_models::usage::RecordingClient::new(metered.clone(), usage_store.clone()));
    // Background compaction: summary precomputed at the soft threshold, applied at the hard one or when the cache is cold.
    let compactor = Arc::new(reev_agent_models::compaction::BackgroundCompactor::new(
        Arc::new(reev_agent_models::compaction::ModelSummarizer { client: core_client.clone(), model: None, system: None }),
        reev_agent_models::compaction::CompactionConfig::default(),
    ));

    let mut reg = Registry::with_builtin();
    let handles = register_app_tools(
        &mut reg,
        &AppToolDeps {
            files_dir,
            cache_dir,
            workspace,
            services: services_arc.clone(),
            directory: dir.clone(),
            transport: transport.clone(),
            tokens: tokens.clone(),
        },
    );
    // Process-global: the hub answers `workflow` requests through the runtime built above. Installed
    // here, not in `register_app_tools`, so the registration stays a pure registry build.
    handles.workflow.install_hub_handler();
    let mut tools_cfg = ToolsConfig {
        extra_roots: vec![workspace.to_path_buf(), files_dir.to_path_buf(), cache_dir.to_path_buf()],
        dyn_roots: Some(reev_agent_tools::runtime::DynRoots(crate::user_roots::source())),
        // Anchor: resolved paths under the files dir but outside the workspace (absolute paths
        // the model builds from stale session info, relative paths in a pre-workspace resumed
        // session) are rewritten into the workspace, where the Files panel and terminal look.
        root_remap: Some((files_dir.to_path_buf(), workspace.to_path_buf())),
        ..Default::default()
    };
    // Deferred tool loading follows `toolSearchMode`, and the setting is off unless the file says
    // otherwise. The tools crate defaults the path ON, so without this read every session would be sent
    // a smaller advertised toolset than the user chose, whichever way the setting points.
    if tool_search_mode(&files_dir) == "off" {
        tools_cfg.tool_search = reev_agent_tools::tool_search_host::ToolSearchConfig::off();
    }
    let tools = AgentTools::new(reg, tools_cfg)
    // the agent's own harness config (ask/deny rules + custom tools); lives inside files_dir, a sandbox root
    .with_harness(reev_agent_tools::admin::Harness::load(files_dir.join("agent").join("harness.json")))
    .with_providers(Arc::new(reev_agent_models::personal_admin::PersonalProviderAdmin::new(services_arc.clone())))
    // ListModels over the same live directory the send path resolves through. Before this, the tool
    // existed and the contract knew it, and workflow_support told the model to "call ListModels" for
    // a tool no session had: reachable now, and read fresh per call so a mid-session sign-in shows up.
    .with_model_catalog(crate::model_catalog::live_catalog(&dir))
    // ReadSessionContext over the engine's own session store: the same <files>/agent/sessions the
    // engine writes and SessionSearch indexes. The tool was declared and implemented with no host
    // wiring, and the store it needs was already here.
    .with_session_context(
        Arc::new(crate::session_context_port::FileStoreSessions::new(files_dir.join("agent").join("sessions"))?),
        None,
        None,
        None,
    )
    // CodeSearch: lexical always, vector when an embedder is configured (none on device yet)
    .with_code_search(Some(data_dir.join("code-index")), None)
    // The change recorder is the FileHistoryPort's first listener. Before this, `with_file_history` had no
    // caller, so every history_before/history_after in the write tools was a no-op and no session carried a
    // change summary. It writes <files>/agent/sessions/<session>/changes.json, never the cache directory.
    .with_file_history(reev_agent_tools::change_log::ChangeRecorder::shared(&files_dir.join("agent").join("sessions")));
    let tools = std::sync::Arc::new(tools);
    // Live pin gate for host/mcp-pins/pending + approveLive: the app lists withheld MCP tools and
    // approves them; released tools are registered into this live registry (next specs() read).
    reev_extensions::pinning::set_live(std::sync::Arc::new(crate::mcp_live::LiveMcpPins::new(
        handles.mcp.clone(),
        reev_extensions::pinning::Pins::new(&files_dir.join(".zcode").join("v2")),
        tools.clone(),
    )));
    let store = reev_agent_core::FileStore::new(files_dir.join("agent").join("sessions"))?;
    // review/generateCommitMessage: short non-streaming call through the same metered/recorded client stack
    reev_protocol::services::review_github::set_commit_message_gen(crate::commit_message::generator(model.clone()));
    // Does this host register the Agent tool? The agent-listing reminder is only true if it does
    // (reference: `tools.some(name === "Agent")`), so read it before `tools` is erased into the runtime.
    let agent_tool_live = reev_agent_core::ToolRuntime::specs(&*tools, reev_agent_core::types::Mode::Build).iter().any(|t| t.name == "Agent");
    let tools: Arc<dyn reev_agent_core::ToolRuntime> = Arc::new(crate::egress_approval::EgressApproval::new(tools, handles.egress_policy.clone()).with_current_session(handles.current_session.clone()));
    let mut ecfg = reev_agent_core::EngineConfig::new(Arc::new(store), model, tools);
    // Sessions created without a cwd land in the default Android workspace root (tool cwd == workspace root).
    ecfg.default_cwd = Some(workspace.to_string_lossy().into_owned());
    apply_production_limits(&mut ecfg);
    ecfg.catalog = catalog;
    // Live: re-read the directory on every snapshot so a later sign-in / API key adds its models without a restart.
    let live_catalog = core_client.clone();
    ecfg.catalog_fn = Some(Arc::new(move || live_catalog.catalog()));
    // Arabic-first (ar UX doc): normalized model copy of user input, reply-language rule; stored text is untouched
    ecfg.normalize_user_input = true;
    ecfg.reply_language_rule = true;
    // 2P mode (spec §34): the "Database Analysis Mode (2P)" system-prompt section reads the saved profile + custom instructions.
    {
        let sa = services_arc.clone();
        ecfg.twop_context = Some(Arc::new(move || {
            sa.db_profile.prompt_context().map(|c| reev_agent_core::twop::TwopContext {
                engine: c.engine,
                host: c.host,
                port: c.port,
                database: c.database,
                custom_system_prompt: c.custom_system_prompt,
            })
        }));
    }
    // Subagent-run policy (context thresholds, compact/handoff/stop directives) over the shared store.
    {
        let sa = services_arc.clone();
        let bc: crate::subagent_runs_port::Broadcast = Arc::new(move |channel: &str, payload: serde_json::Value| {
            sa.emit_event("broadcast", "onMessage", serde_json::json!({"channel": channel, "payload": payload}));
        });
        ecfg.subagent_runs = Some(Arc::new(crate::subagent_runs_port::StorePort::new(files_dir).with_broadcast(bc)));
    }
    // @-mentions: workspace-confined, symlink-safe, secret-skipping file reader.
    ecfg.mention_reader = Some(Arc::new(|cwd: &str, rel: &str| crate::mention_reader::read_mention(cwd, rel)));
    // Project instructions (AGENTS.md/CLAUDE.md) in the system prompt + the hash behind `instructions.changed`.
    {
        let (f1, f2) = (files_dir.to_path_buf(), files_dir.to_path_buf());
        ecfg.project_instructions = Some(Arc::new(move |cwd: &str| crate::instr_glue::project_instructions(&f1, cwd)));
        ecfg.instructions_hash = Some(Arc::new(move |cwd: &str| crate::instr_glue::instructions_hash(&f2, cwd)));
    }
    // Skills-live probe: one `skillsLive` message when the installed skill set changes between turns.
    {
        let f = files_dir.to_path_buf();
        ecfg.skills_live = Some(Arc::new(move |cwd: &str| crate::skills_glue::skills_live(&f, cwd)));
    }
    // Agent listing: the Agent tool's description points the model at a <system-reminder> listing of the
    // types it can launch, so a host that registers Agent has to supply it. Installed only when the tool is
    // actually registered (same gate as the reference: tools.some(name === "Agent")); the block itself comes
    // from the same profile discovery the mention catalog uses.
    if agent_tool_live {
        let env = reev_extensions::rpc::Env { home: files_dir.to_path_buf() };
        ecfg.agent_listing = Some(Arc::new(move |cwd: &str| env.agent_listing(Some(std::path::Path::new(cwd)))));
        // The colour a profile was given in settings, resolved at call time from the same discovery the
        // listing above uses. It rides the Agent call's own input, which the transcript keeps, so the
        // timeline card paints the name with it on a live run and after a reload; a profile with no
        // colour resolves to None and the card keeps its name-hash colour.
        let env = reev_extensions::rpc::Env { home: files_dir.to_path_buf() };
        ecfg.subagent_color = Some(Arc::new(move |cwd: &str, name: &str| {
            env.agent_color(Some(std::path::Path::new(cwd)), name)
        }));
    }
    ecfg.nested_instructions = Some(Arc::new(|cwd: &str, p: &str, loaded: &std::collections::HashSet<String>| crate::instr_glue::nested_instructions(cwd, p, loaded)));
    // Memory extractor: one side call per completed turn, proposals only (engine approval gate stays on).
    // OFF unless `memoryExtractProposals: true` is in the settings file: no client surface can accept a
    // proposal yet, so an always-on extractor spends a model call per turn to fill a queue nobody can open.
    let extract_cell: crate::memory_extract::EngineCell = Arc::new(std::sync::OnceLock::new());
    ecfg.memory_extractor = Some(crate::memory_extract::hook(
        ecfg.model.clone(),
        extract_cell.clone(),
        crate::memory_extract::proposals_enabled_live(files_dir.join("agent").join("settings.json")),
    ));
    // Agent memory: proposals need approval (engine default) and land in files_dir/agent/memory.
    ecfg.memory_store = Some(Arc::new(crate::instr_glue::FileMemoryStore::new(files_dir)));
    // Session mailbox: drain unread cross-session messages (moved to read/ by drain_unread), one block each.
    {
        let mb = reev_agent_tools::mailbox::FsMailbox::new(files_dir.join("agent").join("mailbox"));
        ecfg.mailbox = Some(Arc::new(move |sid: &str, limit: usize| {
            use reev_agent_tools::mailbox::SessionMailbox;
            match mb.drain_unread(sid, Some(limit)) {
                Ok(msgs) => msgs.iter().map(|m| reev_agent_tools::mailbox::format_mailbox_messages(std::slice::from_ref(m))).collect(),
                Err(e) => { log::warn!("REEV_MAILBOX drain failed: {e}"); vec![] }
            }
        }));
    }
    ecfg.compactor = Some(compactor);
    ecfg.microcompact = Some(reev_agent_core::MicroCfg { cfg_for: crate::micro::cfg_for(usage_store.clone()), store: handles.recall_store.clone() });
    let warm_hook = warm.clone();
    ecfg.middleware = vec![warm, metered];
    // Hooks: legacy `hooks` object from <files>/agent/settings.json, no approval gate (user ruling), CommandHookRunner.
    let hooks_cfg = std::fs::read_to_string(files_dir.join("agent").join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let hooks = reev_extensions::hooks::from_legacy(&hooks_cfg, "user", "user");
    if !hooks.is_empty() { ecfg.hooks = Some(reev_agent_core::CommandHookRunner::new(hooks)); }
    // permissionTimeoutSeconds (same settings.json, top-level camelCase): unanswered permission /
    // elicitation prompts deny with "no answer" after this long instead of pinning the turn. Read live, so the
    // settings route can change it under a running engine: the engine re-reads the file at each prompt.
    ecfg.permission_timeout = Some(permission_timeout_from_settings(&hooks_cfg));
    ecfg.permission_timeout_fn = Some(permission_timeout_live(files_dir.join("agent").join("settings.json")));
    ecfg.automation_cost = Some(crate::micro::automation_cost(usage_store.clone()));
    // session/retryStronger: next tier (reasoning level on the same model first, then the next model rung).
    ecfg.tier_ladder = Some(reev_agent_models::tier_ladder::TierLadder::new(dir.clone()).with_prices(usage_store.clone()).with_routing(routed.policy.clone()).into_fn());
    ecfg.generate_titles = true; // model-written session titles (real model only)
    // Real model context window (default model) so auto-compaction and the history adapter use the
    // true limit instead of the engine fallback; None (no model configured yet) keeps the fallback.
    ecfg.context_window = core_client.context_window(None, None).map(|w| w as usize);
    {
        // o49 model gate: reject unentitled/disconnected providers at selection time, not first request.
        let gate = core_client.clone();
        ecfg.model_gate = Some(Arc::new(move |m, sel| gate.check_model_allowed(m, sel)));
    }
    {
        // d47: route model 401/403s to the oauth logout-if-current-credential check; o27: schema stats log file.
        let t2 = services_arc.clone();
        core_client.set_unauthorized_hook(move |url, hdr| {
            match t2.oauth.logout_if_current_credential_request(url, hdr) {
                Ok(true) => log::info!(target: "REEV", "oauth: 401 on current credential, session logged out"),
                _ => {}
            }
        });
        core_client.schema_stats.set_log(Some(std::path::PathBuf::from(files_dir).join("schema_stats.log")));
    }
    // Earlier-history retrieval (docs/engine-history-context-adapter.md): FTS over the recorded
    // sessions, off until the index exists. The block is request-only (never stored, never cached).
    let fts_path = data_dir.join("search").join("fts.db");
    if fts_path.is_file() {
        // A kill mid-write can tear the index; the recovering open restores the newest verified backup
        // instead of leaving earlier-history retrieval off for the life of the install.
        match reev_fts::FtsIndex::open_recovering(&fts_path) {
            Ok((fts, rec)) => {
                if matches!(rec.action, reev_fts::durability::RecoveryAction::Recreated) {
                    // The index is derived data and nothing on this path rebuilds it, so say that retrieval
                    // is empty rather than let it look like the user has no earlier history.
                    log::warn!("REEV_HISTORY_RECOVERY store=fts note=index recreated empty; earlier-history retrieval returns nothing until it is synced again");
                }
                crate::history_recovery::record(crate::history_recovery::Note {
                    store: "fts",
                    action: match rec.action {
                        reev_fts::durability::RecoveryAction::None => "none",
                        reev_fts::durability::RecoveryAction::RestoredBackup(_) => "restoredBackup",
                        reev_fts::durability::RecoveryAction::Recreated => "recreated",
                    },
                    entries_lost: 0,
                    reason: rec.reason.clone(),
                });
                struct FtsHistory {
                    fts: std::sync::Mutex<reev_fts::FtsIndex>,
                }
                impl reev_agent_core::HistoryContextProvider for FtsHistory {
                    fn history_context(&self, q: &reev_agent_core::HistoryContextQuery) -> Option<String> {
                        let ctx = self.fts.lock().ok()?.build_history_context(&reev_fts::HistoryContextRequest {
                            query: q.query.clone(),
                            max_bytes: q.max_bytes as u64,
                            session_id: Some(q.session_id.clone()),
                            recent: q.recent,
                        }).ok()?;
                        Some(ctx.text).filter(|t| !t.trim().is_empty())
                    }
                    fn knows(&self, session_id: &str, tokens: &[String]) -> bool {
                        let Ok(fts) = self.fts.lock() else { return false };
                        tokens.iter().any(|t| fts.find_in_session(session_id, t, 1).map(|v| !v.is_empty()).unwrap_or(false))
                    }
                }
                ecfg.history_context = Some(reev_agent_core::HistoryContextCfg::new(Arc::new(FtsHistory { fts: std::sync::Mutex::new(fts) })));
            }
            Err(e) => eprintln!("reev: fts index unavailable, history context off: {e}"),
        }
    }
    // Gen-ui host side: the model writes widget fragments under <data>/gen-ui/widgets; the app layer
    // reports widget state as JSON files <data>/gen-ui/state/<session_id>/<widget>.json carrying
    // {path, state:{modelContent, privateContent}}.
    struct FileGenUiState {
        root: std::path::PathBuf,
    }
    impl reev_agent_core::genui::GenUiStateProvider for FileGenUiState {
        fn entries(&self, session_id: &str, _cwd: &str) -> Vec<(String, serde_json::Value)> {
            let mut out = vec![];
            if let Ok(rd) = std::fs::read_dir(self.root.join(session_id)) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.extension().and_then(|x| x.to_str()) != Some("json") {
                        continue;
                    }
                    if let Ok(v) = std::fs::read_to_string(&p).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))) {
                        if let Some(path) = v["path"].as_str() {
                            out.push((path.to_string(), v["state"].clone()));
                        }
                    }
                }
            }
            out
        }
    }
    ecfg.gen_ui = Some(reev_agent_core::genui::GenUiCfg {
        state: Some(Arc::new(FileGenUiState { root: data_dir.join("gen-ui").join("state") })),
        output_root: Some(data_dir.join("gen-ui").join("widgets").to_string_lossy().into_owned()),
    });
    let eng = reev_agent_core::Engine::new(ecfg);
    // The session-start handshake for the question switch, from the same settings.json the hooks and the permission
    // timeout come from.
    apply_ask_auto_resolution(&eng, &hooks_cfg);
    let _ = extract_cell.set(eng.clone());
    let _ = handles.wf_engine.set(eng.clone());
    // runs that never settled (the app was killed) resume by replay from their file journals; needs the engine just installed
    handles.workflow.resume_unsettled();
    handles.sub_port.set_engine(eng.clone());
    { let e2 = eng.clone(); warm_hook.set_on_ping(Arc::new(move |k| e2.note_cache_touch_head(k))); }
    // Rewind + review windows: one snapshot store per app (best effort; a failed open only disables rewind).
    match reev_hub::rewind::SnapshotRewinder::open_default_recovering(&files_dir.join("snapshots")) {
        Ok((r, rec)) => {
            crate::history_recovery::record(crate::history_recovery::Note {
                store: "snapshots",
                action: rec.action,
                entries_lost: rec.entries_lost,
                reason: rec.reason.clone(),
            });
            let r = Arc::new(r);
            eng.set_file_rewinder(r.clone());
            eng.set_turn_observer(r);
            reev_hub::rewind::set_rewinder_available(true);
        }
        Err(e) => {
            reev_hub::rewind::set_rewinder_available(false);
            log::error!("REEV_HISTORY_RECOVERY store=snapshots action=unavailable err={e}");
            eprintln!("reev: snapshot store unavailable, rewind disabled: {e}");
        }
    }
    let agent = InProcAgent::new(Arc::new(reev_agent_core::InProcessClient::new(eng.clone())));
    Ok((agent, eng))
}

/// Hosts the app's own code calls regardless of model input, seeded onto the default-deny egress
/// policy. The WebSearch HTML fallback queries one fixed provider endpoint (chosen by us, never by
/// the model), so denying it only breaks WebSearch - device 894ebcf failed exactly this way, with
/// no approval card because EgressApproval turns only model-chosen WebFetch hosts into an Ask.
fn seed_fixed_egress_hosts(policy: &reev_agent_tools::egress::EgressPolicy) {
    policy.allow_host("html.duckduckgo.com");
}

/// `toolSearchMode` from the settings file the settings service itself writes
/// (`reev_services::paths::settings_file`), `off` when it is unset or unreadable. Read once when the
/// host is built: the tool registry is process-wide in this port, so the pick applies to the whole
/// process - the reference re-reads it per session.
fn tool_search_mode(files_dir: &std::path::Path) -> String {
    std::fs::read_to_string(reev_services::paths::settings_file(files_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        .and_then(|v| v.get("toolSearchMode").and_then(|m| m.as_str()).map(str::to_string))
        .unwrap_or_else(|| "off".into())
}

/// Tell the settings view when the ChatGPT account's credential set changes. A sign-in that finishes in the
/// browser writes its token inside the auth engine, not through an RPC, so the provider-settings fan-out in
/// `Services::call` never sees it and the account row stays as it was until the app restarts. The view is built on
/// a thread of its own: a token write never waits on the provider service, and the provider service never reads
/// tokens while a save holds its lock.
fn publish_chatgpt_credential_changes(
    auth: &Arc<reev_agent_auth::manager::AuthManager>,
    services: &Arc<reev_services::rpc::Services>,
) {
    let svc = services.clone();
    auth.on_change(Arc::new(move |key: &str| {
        if key != reev_agent_auth::chatgpt::PROVIDER_KEY {
            return;
        }
        let svc = svc.clone();
        std::thread::spawn(move || {
            if let Ok(view) = svc.call("provider-settings", "getView", &[]) {
                svc.emit_event("provider-settings", "onDidChange", view);
            }
        });
    }));
}

/// The ChatGPT account row the settings view renders, and the one refresh it asks for when the read on hand is
/// older than the cache window. Lifted out of the view closure so the decision can be tested on its own: a stale
/// read that never triggers a new one is the false "limit reached" bug wearing a different hat. `refresh` is
/// called at most once per view while a refresh is in flight, and it owns clearing the flag when it finishes.
fn chatgpt_account_rows(
    st: &reev_agent_models::chatgpt_signin::ChatGptSignIn,
    refreshing: &std::sync::atomic::AtomicBool,
    refresh: impl FnOnce(),
) -> Vec<serde_json::Value> {
    let s = st.status();
    if s["signedIn"] != serde_json::json!(true) {
        return Vec::new();
    }
    if st.quota_is_stale() && !refreshing.swap(true, std::sync::atomic::Ordering::SeqCst) {
        refresh();
    }
    let usage = st.cached_quota().filter(|q| q["success"] == serde_json::json!(true)).unwrap_or(serde_json::Value::Null);
    vec![serde_json::json!({
        "providerId": reev_agent_models::chatgpt_signin::PLAN_PROVIDER_ID,
        "access": {"type": "chatgpt-account", "accountType": "chatgpt"},
        "account": {"signedIn": true, "email": s["email"], "planUsageGranted": s["planUsageGranted"], "usage": usage}
    })]
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::testing::{FakeTools, ScriptedModel};
    use reev_agent_core::{Engine, EngineConfig, InProcessClient, MemStore, ModelEvent};
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn permission_timeout_from_settings_range_and_default() {
        let d = Duration::from_secs(120);
        assert_eq!(permission_timeout_from_settings(&json!({})), d, "absent means default");
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 0})), d, "0 is not infinite");
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": -5})), d);
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 29})), d, "below range");
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 3601})), d, "above range");
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": "120"})), d, "string is not an integer");
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 30})), Duration::from_secs(30));
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 3600})), Duration::from_secs(3600));
        assert_eq!(permission_timeout_from_settings(&json!({"permissionTimeoutSeconds": 300})), Duration::from_secs(300));
    }

    #[test]
    fn the_handshake_seeds_the_registry_from_the_file_and_yields_to_a_command() {
        let cfg = EngineConfig::new(
            Arc::new(MemStore::new()),
            Arc::new(ScriptedModel::new(vec![])),
            Arc::new(FakeTools),
        );
        let eng = Engine::new(cfg);
        assert!(eng.auto_resolution().is_enabled(), "the host schema's default is on");
        apply_ask_auto_resolution(&eng, &json!({"askUserQuestionAutoResolutionEnabled": false}));
        assert!(!eng.auto_resolution().is_enabled(), "the file's off reaches the engine");
        apply_ask_auto_resolution(&eng, &json!({"permissionTimeoutSeconds": 300}));
        assert!(eng.auto_resolution().is_enabled(), "an absent key is the default, not the previous value");
        eng.auto_resolution().set_enabled(false);
        apply_ask_auto_resolution(&eng, &json!({"askUserQuestionAutoResolutionEnabled": true}));
        assert!(!eng.auto_resolution().is_enabled(), "a handshake after an explicit command applies nothing");
    }

    #[test]
    fn the_live_timeout_follows_the_file_it_reads() {
        // The route writes this file while the engine runs; this closure is what makes the new value reach the
        // next prompt. A closure that captured the number once would pass every test the engine has and still
        // leave a user's change waiting for a restart.
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("agent").join("settings.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let live = permission_timeout_live(p.clone());
        assert_eq!(live(), Some(Duration::from_secs(120)), "no file yet: the default, not a pin");
        std::fs::write(&p, json!({"permissionTimeoutSeconds": 300}).to_string()).unwrap();
        assert_eq!(live(), Some(Duration::from_secs(300)));
        std::fs::write(&p, json!({"permissionTimeoutSeconds": 45, "hooks": {"PreToolUse": []}}).to_string()).unwrap();
        assert_eq!(live(), Some(Duration::from_secs(45)), "a value written while the engine runs is what the next prompt uses");
        std::fs::write(&p, "not json").unwrap();
        assert_eq!(live(), Some(Duration::from_secs(120)), "a corrupt file is the default, never a pin");
        std::fs::write(&p, json!({"permissionTimeoutSeconds": 2}).to_string()).unwrap();
        assert_eq!(live(), Some(Duration::from_secs(120)), "below the range is the default, same as the route reports");
    }

    #[test]
    fn fixed_search_host_is_seeded_but_model_hosts_stay_denied() {
        let policy = reev_agent_tools::egress::EgressPolicy::new();
        seed_fixed_egress_hosts(&policy);
        assert!(policy.check_url("https://html.duckduckgo.com/html/?q=flutter").is_ok());
        assert!(policy.check_url("https://anything-else.example.com/").is_err());
    }

    #[test]
    fn local_provider_net_guard_opts_in_only_configured_local_hosts() {
        use reev_agent_models::directory::ProviderDirectory;
        let dir = ProviderDirectory::fixed(
            vec![
                json!({"providerId":"cloud","config":{"api":{"type":"openai-chat-completions","baseUrl":"https://api.example.com/v1"},"access":{"type":"api-key","apiKey":"k"},"builtinModelIds":["m"]}}),
                json!({"providerId":"home","config":{"api":{"type":"openai-chat-completions","baseUrl":"http://192.168.1.10:11434/v1"},"access":{"type":"api-key","apiKey":"k"},"builtinModelIds":["m"]}}),
                json!({"providerId":"ollama","config":{"api":{"type":"openai-chat-completions","baseUrl":"http://ollama.lan:11434/v1"},"access":{"type":"api-key","apiKey":"k"},"builtinModelIds":["m"]}}),
                json!({"providerId":"v6","config":{"api":{"type":"openai-chat-completions","baseUrl":"http://[::1]:8080/v1"},"access":{"type":"api-key","apiKey":"k"},"builtinModelIds":["m"]}}),
            ],
            None,
        );
        let cfg = local_provider_net_guard(&dir);
        assert!(cfg.allow_local.iter().any(|h| h == "192.168.1.10"));
        assert!(cfg.allow_local.iter().any(|h| h == "ollama.lan"));
        assert!(cfg.allow_local.iter().any(|h| h == "::1"));
        assert!(!cfg.allow_local.iter().any(|h| h == "api.example.com"));
    }

    /// CLI wire shape: the id sits in the session snapshot.
    fn sid_of(v: &serde_json::Value) -> String {
        ["/sessionId", "/session/sessionId", "/session/id", "/id"]
            .iter()
            .find_map(|p| v.pointer(p).and_then(|x| x.as_str()))
            .unwrap_or_else(|| panic!("no session id in {v}"))
            .to_string()
    }

    fn agent(steps: Vec<Vec<ModelEvent>>) -> (Arc<InProcAgent>, Engine) {
        let cfg = EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(FakeTools));
        let eng = Engine::new(cfg);
        (InProcAgent::new(Arc::new(InProcessClient::new(eng.clone()))), eng)
    }

    #[test]
    fn turn_round_trip_through_hub_trait() {
        let (a, eng) = agent(vec![vec![ModelEvent::Text("hi".into())]]);
        let hub: Arc<dyn HubAgent> = a.clone();
        let id = sid_of(&hub.request("session/create", json!({"cwd": "/w"})).unwrap());
        hub.request("session/send", json!({"sessionId": id, "text": "yo"})).unwrap();
        assert!(eng.wait_idle(&id, Duration::from_secs(5)));
        let m = eng.handle("session/messages", json!({"sessionId": id})).unwrap();
        assert_eq!(m["messages"][1]["parts"][0]["text"], "hi");
    }

    #[test]
    fn unknown_method_maps_to_fault_code() {
        let (a, _) = agent(vec![]);
        let e = HubAgent::request(&*a, "nope/nothing", json!({})).unwrap_err();
        assert_eq!(e.0, "fault.agent.-32601");
    }

    #[test]
    fn plugin_management_svc_accepts_it() {
        let (a, _) = agent(vec![]);
        let _svc = reev_extensions::plugin_management::PluginManagementSvc(a);
    }

    #[test]
    fn real_tools_and_file_store_round_trip() {
        use reev_agent_core::{ToolCall, ModelEvent as E};
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let file = ws.join("n.txt");
        let steps = vec![
            vec![E::ToolCall(ToolCall { id: "c1".into(), name: "Write".into(), input: json!({"file_path": file, "content": "hi\n"}) })],
            vec![E::Text("ok".into())],
        ];
        let (a, eng) = build_agent(d.path(), d.path(), d.path(), Arc::new(ScriptedModel::new(steps))).unwrap();
        let e2 = eng.clone();
        eng.set_request_handler(Arc::new(move |id, _m, _p| {
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": ws})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(20)));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "hi\n");
        assert!(d.path().join("agent/sessions").is_dir());
    }

    /// Device 29d3c22 e2e: a session persisted by an older build carries the pre-workspace files
    /// dir as cwd. Resuming it must anchor the cwd to the workspace, and a relative Write must
    /// land in the workspace the Files panel shows.
    #[test]
    fn resume_with_persisted_pre_workspace_cwd_writes_into_workspace() {
        use reev_agent_core::{ModelEvent as E, ToolCall};
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let cache = d.path().join("cache");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let steps = vec![
            vec![E::ToolCall(ToolCall { id: "c1".into(), name: "Write".into(), input: json!({"file_path": "b.txt", "content": "from-resume\n"}) })],
            vec![E::Text("ok".into())],
        ];
        let (a, eng) = build_agent(&files, &cache, &ws, Arc::new(ScriptedModel::new(steps))).unwrap();
        let e2 = eng.clone();
        eng.set_request_handler(Arc::new(move |id, _m, _p| {
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": ws})).unwrap());
        a.request_hub("session/close", json!({"sessionId": sid})).unwrap();
        // simulate the old persisted meta: cwd is the pre-workspace files root
        let meta = files.join("agent").join("sessions").join(&sid).join("meta.json");
        let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
        v["cwd"] = json!(files.to_string_lossy());
        std::fs::write(&meta, serde_json::to_string(&v).unwrap()).unwrap();
        a.request_hub("session/resume", json!({"sessionId": sid})).unwrap();
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(20)));
        assert_eq!(std::fs::read_to_string(ws.join("b.txt")).unwrap(), "from-resume\n");
        assert!(!files.join("b.txt").exists(), "the write must not land in the old files-root cwd");
    }

    #[test]
    fn no_model_ends_turn_with_error_not_hang() {
        let d = tempfile::tempdir().unwrap();
        let (a, eng) = build_agent(d.path(), d.path(), d.path(), Arc::new(NoModel)).unwrap();
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": d.path()})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(5)));
        let ev = a.request_hub("session/events", json!({"sessionId": sid})).unwrap().to_string();
        assert!(ev.contains("no model client"), "{ev}");
    }

    #[test]
    fn route_observe_is_wired_off_by_default_and_toggles_via_rpc() {
        let d = tempfile::tempdir().unwrap();
        let _ = build_production_agent(d.path(), d.path(), d.path(), d.path(), Arc::new(reev_services::rpc::Services::open(d.path(), reev_services::cipher::Cipher::from_secret("s"), vec![]))).unwrap();
        let o = ROUTE_OBSERVER.lock().unwrap().clone().expect("observer installed");
        assert!(!o.enabled(), "default OFF");
        assert!(d.path().join("agent").join("route_outcomes.db").is_file(), "store opened");
        assert_eq!(o.call("provider.routeObserve.enable", &json!({"enabled": true})).is_ok(), true);
        assert!(o.enabled());
        assert!(o.call("provider.routeOutcome.mark", &json!({"turnId": "nope", "event": "retry_stronger"})).is_err());
        assert!(o.call("provider.routeOutcome.mark", &json!({"turnId": "t", "event": "bogus"})).is_err());
        assert!(o.call("provider.routeStats", &json!({})).is_ok());
        o.set_enabled(false);
    }

    /// Startup must not block on the model catalog: no network, empty dirs, still up fast
    /// (regression: per-lookup regex recompiles made catalog()/context_window() take ~23 s each in debug).
    #[test]
    fn production_agent_starts_fast_with_no_network() {
        let d = tempfile::tempdir().unwrap();
        let t = std::time::Instant::now();
        let _ = build_production_agent(d.path(), d.path(), d.path(), d.path(), Arc::new(reev_services::rpc::Services::open(d.path(), reev_services::cipher::Cipher::from_secret("s"), vec![]))).unwrap();
        assert!(t.elapsed() < Duration::from_secs(10), "startup took {:?}", t.elapsed());
        // the in-process build installs the credential vault itself, so MCP servers are no
        // longer skipped with "REEV_MCP vault not installed yet" (device sweep item H/J)
        assert!(reev_hub::vault_glue::installed().is_some(), "production build must install the MCP vault");
    }

    /// The Android workspace fix: a session created with no cwd lands in the default workspace
    /// root, and a relative write (the reported `hello.txt` case) goes there, not to the gen-ui
    /// output dir, and passes the tools sandbox (workspace is always a sandbox root).
    #[test]
    fn session_without_cwd_lands_in_default_workspace_and_relative_write_works() {
        use reev_agent_core::{ModelEvent as E, ToolCall};
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let steps = vec![
            vec![E::ToolCall(ToolCall { id: "c1".into(), name: "Write".into(), input: json!({"file_path": "hello.txt", "content": "hi\n"}) })],
            vec![E::Text("ok".into())],
        ];
        let (a, eng) = build_agent(d.path(), d.path(), &ws, Arc::new(ScriptedModel::new(steps))).unwrap();
        let e2 = eng.clone();
        eng.set_request_handler(Arc::new(move |id, _m, _p| {
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let sid = sid_of(&a.request_hub("session/create", json!({})).unwrap());
        let s = eng.handle("session/read", json!({"sessionId": sid})).unwrap();
        assert_eq!(s["session"]["cwd"], json!(ws.to_string_lossy().as_ref()), "tool cwd == workspace root");
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(20)));
        assert_eq!(std::fs::read_to_string(ws.join("hello.txt")).unwrap(), "hi\n");
        assert!(!d.path().join("gen-ui/widgets/hello.txt").exists(), "must not leak into the gen-ui output root");
    }

    /// Device regression (894ebcf): the app creates the session through request_hub with the
    /// files dir spelled via a symlink (/data/user/0/... vs /data/data/...). The anchor must
    /// compare canonical paths so the cwd shown to the model is <files>/workspace.
    #[test]
    fn create_with_symlinked_files_dir_anchors_to_workspace() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("real").join("files");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(d.path().join("real"), &link).unwrap();
        let (a, eng) = build_agent(&files, &d.path().join("cache"), &ws, Arc::new(ScriptedModel::new(vec![]))).unwrap();
        let raw = link.join("files").to_string_lossy().to_string();
        let sid = sid_of(&a.request_hub("session/create", json!({"workspacePath": raw, "workspaceKey": "files"})).unwrap());
        let s = eng.handle("session/read", json!({"sessionId": sid})).unwrap();
        assert_eq!(s["session"]["cwd"], json!(ws.to_string_lossy().as_ref()), "symlinked files dir must anchor to the workspace");
    }

    /// Bug A: Stop mid-run must abort the turn — kill the foreground Bash process group and end
    /// with turn.interrupted, not leave the run spinning.
    #[test]
    fn stop_mid_run_kills_foreground_bash_and_ends_turn() {
        use reev_agent_core::{ModelEvent as E, ToolCall};
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        std::fs::create_dir_all(&ws).unwrap();
        let steps = vec![
            vec![E::ToolCall(ToolCall { id: "c1".into(), name: "Bash".into(), input: json!({"command": "sleep 90; echo finished"}) })],
            vec![E::Text("after".into())],
        ];
        let (a, eng) = build_agent(d.path(), d.path(), &ws, Arc::new(ScriptedModel::new(steps))).unwrap();
        let e2 = eng.clone();
        eng.set_request_handler(Arc::new(move |id, _m, _p| {
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": "allow"})));
        }));
        let sid = sid_of(&a.request_hub("session/create", json!({})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        // wait until the sleep is actually running
        let mut tries = 0;
        loop {
            let out = std::process::Command::new("pgrep").arg("-f").arg("sleep 90").output().unwrap();
            if !out.stdout.is_empty() { break; }
            assert!(tries < 200, "sleep 90 never started");
            tries += 1;
            std::thread::sleep(Duration::from_millis(50));
        }
        let t0 = std::time::Instant::now();
        a.request_hub("session/stop", json!({"sessionId": sid})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(15)), "turn did not end after stop");
        assert!(t0.elapsed() < Duration::from_secs(15), "stop took {:?}", t0.elapsed());
        std::thread::sleep(Duration::from_millis(400));
        let out = std::process::Command::new("pgrep").arg("-f").arg("sleep 90").output().unwrap();
        assert!(out.stdout.is_empty(), "sleep survived stop: {}", String::from_utf8_lossy(&out.stdout));
        let ev = a.request_hub("session/events", json!({"sessionId": sid})).unwrap().to_string();
        // Wire contract: the engine's turn.interrupted is delivered to the shell as
        // turn.completed with resultType "cancelled" (wire.rs), so the UI can leave the
        // running state. The tool result must be the cancellation marker, and the
        // cancelled command must never reach its own output.
        assert!(ev.contains("\"type\":\"turn.completed\""), "expected a terminal turn.completed event: {ev}");
        assert!(ev.contains("\"resultType\":\"cancelled\""), "expected resultType cancelled: {ev}");
        assert!(ev.contains("[command cancelled]"), "expected the bash cancellation marker: {ev}");
        // the command's own output never arrives (JSON-escaped "finished\n" would only
        // appear as produced output; the command echo ends at the quote)
        assert!(!ev.contains("finished\\n"), "the cancelled command must not complete: {ev}");
    }

    #[test]
    fn production_agent_without_provider_fails_turn_cleanly() {
        let d = tempfile::tempdir().unwrap();
        let (a, eng) = build_production_agent(d.path(), d.path(), d.path(), d.path(), Arc::new(reev_services::rpc::Services::open(d.path(), reev_services::cipher::Cipher::from_secret("s"), vec![]))).unwrap();
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": d.path()})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(30)));
        let ev = a.request_hub("session/events", json!({"sessionId": sid})).unwrap().to_string();
        assert!(ev.contains("turn.failed") || ev.contains("error"), "{ev}");
    }

}

#[cfg(test)]
mod production_limits_tests {
    use super::*;
    use reev_agent_core::testing::{FakeTools, ScriptedModel};
    use std::sync::Arc;

    /// The shipped engine must trim oversized tool results. The mechanism existed and was tested; nothing
    /// in production ever set the cap, so the model re-read every result in full on every step.
    #[test]
    fn production_config_enables_tool_output_trim() {
        let mut cfg = reev_agent_core::EngineConfig::new(
            Arc::new(reev_agent_core::MemStore::new()),
            Arc::new(ScriptedModel::new(vec![])),
            Arc::new(FakeTools),
        );
        assert_eq!(cfg.tool_output_trim_tokens, None, "the engine default stays off");
        apply_production_limits(&mut cfg);
        assert_eq!(cfg.tool_output_trim_tokens, Some(TOOL_OUTPUT_TRIM_TOKENS));
        assert_eq!(TOOL_OUTPUT_TRIM_TOKENS, 8_000);
    }
}


/// The tool surface the app actually advertises, read as one set.
///
/// `Registry::with_builtin()` is not the app's surface: the boot path registers a dozen more tools
/// on top of it (session search, recall, Agent/Task/SendMessage, the browser, workflow, cron, web,
/// MCP, skill, db, doctor) and nothing read that whole set. So any one of those registrations could
/// offer the model a tool with no contract entry, or a description or schema it cannot act on, and
/// no test would say so - `every_served_workflow_tool_is_declared` (workflow_host.rs) looks only at
/// names containing "Workflow".
mod app_tool_surface_tests {
    use super::*;

    struct NoTokens;
    impl reev_agent_models::auth::TokenSource for NoTokens {
        fn access_token(&self, _provider: &str) -> Result<Option<String>, String> {
            Ok(None)
        }
        fn refresh(&self, _provider: &str) -> bool {
            false
        }
    }

    /// The app's own tools, each with where its schema is written. These eleven are Reev's, not the
    /// reference CLI's: their schemas are hand-written in Rust, and they are deliberately absent from
    /// contract/tools.json, which is a verbatim dump of the reference's builtInTools table and whose
    /// length is itself asserted (contract.rs). So this list IS their declaration - the place a reader
    /// looks to learn that an advertised tool exists on purpose and where its schema lives - not a set
    /// of exceptions to it.
    ///
    /// The surface is not closed, and this list is where that is stated first: contract/tools.json is
    /// not a closed enumeration of what the model is offered, the registry is, and the guard below
    /// reads `specs()` on top of it. The eleven below are declared while their schemas are written in
    /// Rust, so the contract file is no longer the only place a tool's shape is described - two places
    /// describe tools now, and this guard is what keeps them honest. It fails on an advertised name
    /// neither place declares, on an advertised tool whose description or input schema a model cannot
    /// act on, and on a line here that the contract has since taken over or the app no longer serves.
    ///
    /// Two rules, both from the review of this guard. The list only shrinks: a tool that acquires a
    /// contract entry, or stops being advertised, loses its line in the same patch. And a name new to
    /// it needs the owner's approval - a newly advertised tool with no contract entry is a question
    /// for him, not a line to append.
    const APP_NATIVE_TOOLS: &[(&str, &str)] = &[
        ("ApplyPatch", "hand-written schema in patch.rs; his app ships no ApplyPatch row (its builtInTools dump has none) and upstream comments the entry out at apps/zcode-cli/packages/core/src/tool/handlers/index.ts:86, so this tool is ours on purpose - wider than his app, never narrower"),
        ("Browser", "hand-written schema in browser_tool.rs (the WebView command envelope)"),
        ("CodeSearch", "hand-written schema in semantic.rs"),
        ("Doctor", "hand-written schema in doctor.rs"),
        ("LS", "hand-written schema in fs_tools.rs"),
        ("ManageHarness", "hand-written schema in reev-agent-tools/src/admin.rs (the agent's own harness config)"),
        ("ManageProviders", "hand-written schema in reev-agent-tools/src/admin.rs (provider admin, secrets never pass through)"),
        ("MultiEdit", "hand-written schema in fs_tools.rs"),
        ("RepoMap", "hand-written schema in repo_map.rs"),
        ("Recall", "hand-written schema in recall.rs"),
        ("SessionSearch", "hand-written schema in session_search.rs"),
    ];

    /// Every advertised tool carries a description and an object input schema with properties, and
    /// every advertised name is either declared in contract/tools.json or named in APP_NATIVE_TOOLS.
    #[test]
    fn every_advertised_tool_is_declared_and_usable() {
        let d = tempfile::tempdir().unwrap();
        let files = d.path().join("files");
        let cache = d.path().join("cache");
        let ws = files.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let services = Arc::new(reev_services::rpc::Services::open(
            &files,
            reev_services::cipher::Cipher::from_secret("s"),
            vec![],
        ));
        let directory = Arc::new(reev_agent_models::directory::ProviderDirectory::from_file(
            reev_services::paths::personal_provider_file(&files),
        ));
        let transport: Arc<dyn reev_agent_models::transport::HttpTransport> = Arc::new(
            reev_agent_models::transport::UreqTransport::guarded_with(local_provider_net_guard(&directory)),
        );
        let deps = AppToolDeps {
            files_dir: &files,
            cache_dir: &cache,
            workspace: &ws,
            services,
            directory,
            transport,
            tokens: Arc::new(NoTokens),
        };
        let mut reg = reev_agent_tools::Registry::with_builtin();
        let handles = register_app_tools(&mut reg, &deps);

        // The advertised surface is not the registry either. `AgentTools::new` registers the two
        // idle-time tools on every runtime, and the builder chain adds the harness, provider and
        // catalog tools on top; the deferral decision can also take ToolSearch and DeferredToolCall
        // back out. So the guard builds the same chain the boot path builds and reads `specs()`,
        // which is the block the model is actually sent - the tools a registry-only read cannot see
        // are the ones an undeclared or unusable tool would hide behind.
        let mut tools_cfg = reev_agent_tools::runtime::ToolsConfig {
            extra_roots: vec![ws.clone(), files.clone(), cache.clone()],
            ..Default::default()
        };
        if tool_search_mode(&files) == "off" {
            tools_cfg.tool_search = reev_agent_tools::tool_search_host::ToolSearchConfig::off();
        }
        let tools = reev_agent_tools::runtime::AgentTools::new(reg, tools_cfg)
            .with_harness(reev_agent_tools::admin::Harness::load(files.join("agent").join("harness.json")))
            .with_providers(Arc::new(reev_agent_models::personal_admin::PersonalProviderAdmin::new(deps.services.clone())))
            .with_model_catalog(crate::model_catalog::live_catalog(&deps.directory))
            .with_session_context(
                Arc::new(crate::session_context_port::FileStoreSessions::new(files.join("agent").join("sessions")).unwrap()),
                None,
                None,
                None,
            )
            .with_code_search(Some(d.path().join("code-index")), None)
            .with_file_history(reev_agent_tools::change_log::ChangeRecorder::shared(&files.join("agent").join("sessions")));
        let defs: Vec<serde_json::Value> = {
            use reev_agent_core::ToolRuntime as _;
            tools
                .specs(reev_agent_core::types::Mode::Build)
                .into_iter()
                .map(|s| serde_json::json!({"name": s.name, "description": s.description, "input_schema": s.input_schema}))
                .collect()
        };
        let mut served: Vec<&str> = defs.iter().filter_map(|d| d["name"].as_str()).collect();
        served.sort_unstable();
        assert!(!served.is_empty(), "the app advertises no tools at all");

        // What the model can act on. A tool whose description is blank, or whose schema is not an
        // object schema with properties, is a tool the model has to guess at - and the guess is
        // what the user pays for.
        let mut unusable: Vec<String> = Vec::new();
        for def in &defs {
            let name = def["name"].as_str().unwrap_or("<unnamed>");
            let description = def["description"].as_str().unwrap_or("");
            if description.trim().is_empty() {
                unusable.push(format!("{name}: no description"));
            }
            let schema = &def["input_schema"];
            let object = schema.is_object();
            let typed = schema.get("type").and_then(|t| t.as_str()) == Some("object");
            let props = schema.get("properties").map(|p| p.is_object()).unwrap_or(false);
            if !(object && typed && props) {
                unusable.push(format!("{name}: input schema is not an object schema with properties: {schema}"));
            }
        }
        assert!(
            unusable.is_empty(),
            "the app advertises tool(s) a model cannot act on: {unusable:#?}"
        );

        let declared: std::collections::HashSet<&str> =
            reev_agent_tools::contract::all().iter().map(|c| c.name.as_str()).collect();
        let native: Vec<&str> = APP_NATIVE_TOOLS.iter().map(|(n, _)| *n).collect();
        let undeclared: Vec<&str> = served
            .iter()
            .copied()
            .filter(|n| !declared.contains(n) && !native.contains(n))
            .collect();
        assert!(
            undeclared.is_empty(),
            "the app advertises tool(s) that are neither in the reference contract nor declared in \
             APP_NATIVE_TOOLS: {undeclared:?}. Add each one to APP_NATIVE_TOOLS with where its schema \
             is written, and only with the owner's approval."
        );
        let stale: Vec<&str> = native.iter().copied().filter(|n| declared.contains(n) || !served.contains(n)).collect();
        assert!(
            stale.is_empty(),
            "APP_NATIVE_TOOLS names that are in the reference contract now, or no longer advertised: \
             {stale:?}. An entry that no longer describes the tree is worse than none - remove it."
        );

        let _ = &handles;
        let _ = std::fs::remove_dir_all(d.path());
    }
}

#[cfg(test)]
mod credential_change_tests {
    //! A ChatGPT sign-in finishes in the browser and writes its token inside the auth engine, never through an
    //! RPC. Nothing in Services::call's fan-out sees that write, so the settings view keeps the account row it read
    //! at startup until the app restarts. This is the sequence, at the layer that decides it.
    use super::*;
    use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};

    fn token_set() -> TokenSet {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        TokenSet {
            provider: "chatgpt".into(),
            client_id: Some("client-1".into()),
            access_token: "at-secret".into(),
            refresh_token: Some("rt-secret".into()),
            id_token: None,
            expires_at: now + 3600,
            scopes: ["openid", "email"].iter().map(|s| s.to_string()).collect(),
            account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct-1".into()) },
            extra: Default::default(),
        }
    }

    fn services(dir: &std::path::Path) -> Arc<reev_services::rpc::Services> {
        Arc::new(reev_services::rpc::Services::open(
            dir,
            reev_services::cipher::Cipher::from_secret("s"),
            vec![],
        ))
    }

    #[test]
    fn a_token_write_outside_any_rpc_publishes_the_provider_view() {
        let d = std::env::temp_dir().join(format!("cred-change-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let svc = services(&d);
        let seen: Arc<std::sync::Mutex<Vec<(String, String)>>> = Arc::new(std::sync::Mutex::new(Vec::new()));
        let s2 = seen.clone();
        svc.set_event_sink(Arc::new(move |c, e, _| {
            s2.lock().unwrap().push((c.to_string(), e.to_string()));
        }));

        let auth = Arc::new(reev_agent_auth::manager::AuthManager::new(Arc::new(MemoryTokenStore::default())));
        publish_chatgpt_credential_changes(&auth, &svc);
        // The sign-in, as the engine does it: a token write and no RPC anywhere.
        auth.save(reev_agent_auth::chatgpt::PROVIDER_KEY, &token_set()).unwrap();

        let mut hit = false;
        for _ in 0..40 {
            if seen.lock().unwrap().iter().any(|(c, e)| c == "provider-settings" && e == "onDidChange") {
                hit = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(
            hit,
            "a ChatGPT credential written outside any RPC published no provider-settings onDidChange, so the settings view keeps the row it read at startup until the app restarts; events seen: {:?}",
            seen.lock().unwrap()
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod chatgpt_account_rows_tests {
    //! The refresh decision, on its own. The card is only as good as the read behind it, and the read is only
    //! replaced when the view asks for a new one - the one thing here that can silently stop happening.
    use super::*;
    use reev_agent_auth::token::{AccountInfo, MemoryTokenStore, TokenSet};
    use std::sync::atomic::AtomicBool;

    /// A sign-in handle over an empty token store, optionally with the session a real sign-in would have saved.
    fn signin(signed_in: bool) -> reev_agent_models::chatgpt_signin::ChatGptSignIn {
        let auth = Arc::new(reev_agent_auth::manager::AuthManager::new(Arc::new(MemoryTokenStore::default())));
        if signed_in {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            auth.save(
                reev_agent_auth::chatgpt::PROVIDER_KEY,
                &TokenSet {
                    provider: "chatgpt".into(),
                    client_id: Some("client-1".into()),
                    access_token: "at-secret".into(),
                    refresh_token: Some("rt-secret".into()),
                    id_token: None,
                    expires_at: now + 3600,
                    scopes: ["openid", "email"].iter().map(|s| s.to_string()).collect(),
                    account: AccountInfo { email: Some("a@b.c".into()), subject: None, account_id: Some("acct-1".into()) },
                    extra: Default::default(),
                },
            )
            .unwrap();
        }
        reev_agent_models::chatgpt_signin::ChatGptSignIn::new_codex(
            auth,
            Arc::new(reev_agent_auth::codex_legacy::CodexLegacy::default()),
            Arc::new(reev_agent_auth::http::Http::new("reev/reev-agent-auth")),
            None,
        )
    }

    #[test]
    fn a_read_nobody_has_taken_asks_for_one_and_serves_no_numbers() {
        let st = signin(true);
        let refreshing = AtomicBool::new(false);
        let mut asked = 0;
        let rows = chatgpt_account_rows(&st, &refreshing, || asked += 1);
        assert_eq!(asked, 1, "with no read at all the view must ask for one");
        assert_eq!(rows.len(), 1, "a signed-in account always publishes its row");
        assert_eq!(rows[0]["providerId"], serde_json::json!(reev_agent_models::chatgpt_signin::PLAN_PROVIDER_ID));
        assert_eq!(rows[0]["account"]["usage"], serde_json::Value::Null, "nothing read yet: the card gets no numbers");
        assert!(refreshing.load(std::sync::atomic::Ordering::SeqCst), "the flag is held until the refresh finishes");
    }

    #[test]
    fn a_refresh_already_in_flight_is_not_asked_for_again() {
        let st = signin(true);
        let refreshing = AtomicBool::new(true);
        let mut asked = 0;
        let rows = chatgpt_account_rows(&st, &refreshing, || asked += 1);
        assert_eq!(asked, 0, "one refresh at a time, however often the view is built");
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn signed_out_publishes_nothing_and_asks_for_nothing() {
        let st = signin(false);
        let refreshing = AtomicBool::new(false);
        let mut asked = 0;
        let rows = chatgpt_account_rows(&st, &refreshing, || asked += 1);
        assert!(rows.is_empty(), "signed out means no account row");
        assert_eq!(asked, 0, "nothing to read, so nothing to refresh");
        assert!(!refreshing.load(std::sync::atomic::Ordering::SeqCst));
    }
}
