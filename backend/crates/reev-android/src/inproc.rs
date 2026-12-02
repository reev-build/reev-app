//! Adapter: the in-process Rust agent (`reev_agent_core::AgentClient`, e.g. `InProcessClient`)
//! as the hub's `plugin-management` agent (`reev_extensions::plugin_management::AgentClient`).
//! Error mapping matches `LazyCliAgent` so callers see the same fault codes with or without Node.
use reev_agent_core::{AgentClient as CoreAgent, AgentError};
use reev_extensions::plugin_management::AgentClient as HubAgent;
use serde_json::Value;
use std::sync::Arc;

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

/// The on-device agent: file-backed sessions under `files_dir/agent/sessions`, the built-in local tools
/// (sandboxed to each session's cwd plus `files_dir` and `cache_dir`), and the given model client.
/// WebFetch/WebSearch/MCP are not registered until an HTTP client is injected.
pub fn build_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    model: Arc<dyn reev_agent_core::ModelClient>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    build_agent_allow(files_dir, cache_dir, model, vec![])
}

/// As `build_agent`, with permission allow-rules (e.g. `Bash(echo:*)`) so scripted turns need no prompt.
pub fn build_agent_allow(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    model: Arc<dyn reev_agent_core::ModelClient>,
    allow: Vec<String>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
    let store = reev_agent_core::FileStore::new(files_dir.join("agent").join("sessions"))?;
    let tools = AgentTools::builtin(ToolsConfig {
        extra_roots: vec![files_dir.to_path_buf(), cache_dir.to_path_buf()],
        allow,
        ..Default::default()
    });
    let eng = reev_agent_core::Engine::new(reev_agent_core::EngineConfig::new(Arc::new(store), model, Arc::new(tools)));
    // Scheduled automations: tick every 30 s over `<files>/.zcode/v2/scheduler.json` (the store the scheduler/* channel
    // edits; `home` of the extension channels is files_dir). Pushes go to stderr until the host notify channel is wired.
    let runner = reev_agent_core::AutomationRunner::new(
        eng.clone(),
        Arc::new(crate::micro::SchedulerPort(reev_extensions::scheduler::Scheduler::new(&files_dir.join(".zcode").join("v2")))),
        Arc::new(|p| eprintln!("reev: automation push {p}")),
    );
    runner.spawn(30);
    std::mem::forget(runner); // lives as long as the process; the timer holds only a weak ref otherwise
    let agent = InProcAgent::new(Arc::new(reev_agent_core::InProcessClient::new(eng.clone())));
    Ok((agent, eng))
}

/// Offline agent for the on-device smoke test: real tools and file store, scripted model that answers "pong".
pub fn build_mock_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_core::{testing::ScriptedModel, ModelEvent, ToolCall};
    let read = files_dir.join("selftest.txt");
    // order matters (scripted, consumed turn by turn): 1 pong turn, then one tool turn (Read + Bash), then pongs
    let mut steps = vec![
        vec![ModelEvent::Text("pong".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "t1".into(), name: "Read".into(), input: serde_json::json!({"file_path": read}) })],
        vec![ModelEvent::ToolCall(ToolCall { id: "t2".into(), name: "Bash".into(), input: serde_json::json!({"command": "echo selftest-ok"}) })],
        vec![ModelEvent::Text("tools done".into())],
    ];
    steps.extend((0..12).map(|_| vec![ModelEvent::Text("pong".into())]));
    build_agent_allow(files_dir, cache_dir, Arc::new(ScriptedModel::new(steps)), vec!["Bash(echo:*)".into()])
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
    fn extra_headers(&self, provider: &str) -> Vec<(String, String)> {
        if self.ours(provider) { self.auth.extra_headers(provider) } else { vec![] }
    }
}

/// Production wiring: real provider client (directory = `<data>/.zcode/v2/provider_config.json` + builtin templates),
/// built-in tools plus WebFetch (ureq/rustls) and WebSearch (provider-native, via the default model's provider).
pub fn build_production_agent(
    files_dir: &std::path::Path,
    cache_dir: &std::path::Path,
    data_dir: &std::path::Path,
    tokens: Arc<reev_services::rpc::Services>,
) -> std::io::Result<(Arc<InProcAgent>, reev_agent_core::Engine)> {
    use reev_agent_models::{
        auth, directory::ProviderDirectory, transport::UreqTransport, web_net::{NativeWebSearch, UreqHttpClient},
        core_adapter::CoreModelClient,
    };
    use reev_agent_tools::{runtime::{AgentTools, ToolsConfig}, web::{WebFetch, WebSearch}, Registry};
    let dir = Arc::new(ProviderDirectory::from_file(reev_services::paths::personal_provider_file(data_dir)));
    let transport: Arc<dyn reev_agent_models::transport::HttpTransport> = Arc::new(UreqTransport::new());
    // Same `Services` instance as the settings channels (OAuth/credential state shared, no second copy).
    // Subscription sign-in (ChatGPT/Copilot/Qwen/xAI) via reev-agent-auth; provider_manage tool over its registry.
    let io = |e: reev_agent_auth::AuthError| std::io::Error::new(std::io::ErrorKind::Other, e.to_string());
    let auth_dir = files_dir.join("agent").join("auth");
    let auth_mgr = Arc::new(reev_agent_auth::manager::AuthManager::new(Arc::new(
        reev_agent_auth::token::FileTokenStore::new(auth_dir.join("tokens")).map_err(io)?,
    )));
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
    let metered = Arc::new(reev_agent_models::telemetry::MeteredClient::new(routed));
    // Usage/cost recording + budget enforcement (models overlay11/12): one sqlite file next to the sessions.
    let usage_store = reev_agent_models::usage::UsageStore::open(&files_dir.join("agent").join("usage.db").to_string_lossy())
        .or_else(|_| reev_agent_models::usage::UsageStore::in_memory())
        .map(Arc::new)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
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
    // SessionSearch (FTS5 over past sessions); scope "this" needs current_session set per turn (engine hook TODO)
    let session_search = reev_agent_tools::session_search::SessionSearch::new(files_dir.join("agent").join("sessions"));
    let current_session = session_search.current_session();
    reg.register(Arc::new(session_search));
    // Recall restores tool output / inputs the engine's cost gate cleared from the context
    let recall_store = crate::micro::recall_store(&files_dir.join("agent").join("recall.sqlite"));
    reg.register(Arc::new(reev_agent_tools::recall::Recall::new(recall_store.lookup())));
    let egress_policy = Arc::new(reev_agent_tools::egress::EgressPolicy::new());
    reg.register(Arc::new(WebFetch {
        http: reev_agent_tools::egress::EgressGuard::wrap(Arc::new(UreqHttpClient::with_policy(egress_policy.clone())), egress_policy.clone()),
        allow_private: false,
    }));
    let search_dir = dir.clone();
    let search = NativeWebSearch::new(
        transport,
        Box::new(move || {
            let found = search_dir.find(None)?;
            auth::from_provider_rule(&found.rule, &found.model_id, Some(tokens.clone()))
        }),
    );
    reg.register(Arc::new(WebSearch { provider: Arc::new(search) }));
    let tools = AgentTools::new(
        reg,
        ToolsConfig { extra_roots: vec![files_dir.to_path_buf(), cache_dir.to_path_buf()], ..Default::default() },
    )
    // the agent's own harness config (ask/deny rules + custom tools); lives inside files_dir, a sandbox root
    .with_harness(reev_agent_tools::admin::Harness::load(files_dir.join("agent").join("harness.json")))
    .with_providers(Arc::new(reev_agent_models::registry_bridge::RegistryProviderAdmin::new(provider_registry)))
    // CodeSearch: lexical always, vector when an embedder is configured (none on device yet)
    .with_code_search(Some(data_dir.join("code-index")), None);
    let store = reev_agent_core::FileStore::new(files_dir.join("agent").join("sessions"))?;
    // review/generateCommitMessage: short non-streaming call through the same metered/recorded client stack
    reev_protocol::services::review_github::set_commit_message_gen(crate::commit_message::generator(model.clone()));
    let tools: Arc<dyn reev_agent_core::ToolRuntime> = Arc::new(crate::egress_approval::EgressApproval::new(Arc::new(tools), egress_policy).with_current_session(current_session));
    let mut ecfg = reev_agent_core::EngineConfig::new(Arc::new(store), model, tools);
    ecfg.catalog = catalog;
    ecfg.compactor = Some(compactor);
    ecfg.microcompact = Some(reev_agent_core::MicroCfg { cfg_for: crate::micro::cfg_for(usage_store.clone()), store: recall_store });
    let warm_hook = warm.clone();
    ecfg.middleware = vec![warm, metered];
    // Hooks: legacy `hooks` object from <files>/agent/settings.json, no approval gate (user ruling), CommandHookRunner.
    let hooks_cfg = std::fs::read_to_string(files_dir.join("agent").join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default();
    let hooks = reev_extensions::hooks::from_legacy(&hooks_cfg, "user", "user");
    if !hooks.is_empty() { ecfg.hooks = Some(reev_agent_core::CommandHookRunner::new(hooks)); }
    ecfg.automation_cost = Some(crate::micro::automation_cost(usage_store.clone()));
    ecfg.generate_titles = true; // model-written session titles (real model only)
    let eng = reev_agent_core::Engine::new(ecfg);
    { let e2 = eng.clone(); warm_hook.set_on_ping(Arc::new(move |k| e2.note_cache_touch_head(k))); }
    // Rewind + review windows: one snapshot store per app (best effort; a failed open only disables rewind).
    match reev_hub::rewind::SnapshotRewinder::open_default(&files_dir.join("snapshots")) {
        Ok(r) => {
            let r = Arc::new(r);
            eng.set_file_rewinder(r.clone());
            eng.set_turn_observer(r);
        }
        Err(e) => eprintln!("reev: snapshot store unavailable, rewind disabled: {e}"),
    }
    let agent = InProcAgent::new(Arc::new(reev_agent_core::InProcessClient::new(eng.clone())));
    Ok((agent, eng))
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::testing::{FakeTools, ScriptedModel};
    use reev_agent_core::{Engine, EngineConfig, InProcessClient, MemStore, ModelEvent};
    use serde_json::json;
    use std::time::Duration;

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
        let (a, eng) = build_agent(d.path(), d.path(), Arc::new(ScriptedModel::new(steps))).unwrap();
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

    #[test]
    fn no_model_ends_turn_with_error_not_hang() {
        let d = tempfile::tempdir().unwrap();
        let (a, eng) = build_agent(d.path(), d.path(), Arc::new(NoModel)).unwrap();
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": d.path()})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(5)));
        let ev = a.request_hub("session/events", json!({"sessionId": sid})).unwrap().to_string();
        assert!(ev.contains("no model client"), "{ev}");
    }

    #[test]
    fn production_agent_without_provider_fails_turn_cleanly() {
        let d = tempfile::tempdir().unwrap();
        let (a, eng) = build_production_agent(d.path(), d.path(), d.path(), Arc::new(reev_services::rpc::Services::open(d.path(), reev_services::cipher::Cipher::from_secret("s"), vec![]))).unwrap();
        let sid = sid_of(&a.request_hub("session/create", json!({"cwd": d.path()})).unwrap());
        a.request_hub("session/send", json!({"sessionId": sid, "text": "go"})).unwrap();
        assert!(eng.wait_idle(&sid, Duration::from_secs(10)));
        let ev = a.request_hub("session/events", json!({"sessionId": sid})).unwrap().to_string();
        assert!(ev.contains("turn.failed") || ev.contains("error"), "{ev}");
    }
}
