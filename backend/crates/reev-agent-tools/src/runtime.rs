//! `AgentTools`: implements `reev_agent_core::traits::ToolRuntime` over the registry, so the in-process
//! engine can run tools with no child process. The engine owns the permission *mode* and the interactive
//! prompt; this layer supplies rule-based decisions (allow/ask/deny + sandbox) and executes approved calls.
use crate::perm::{is_dangerous_command, is_safe_readonly_command, Decision, Mode, Permissions, Rule, RuleKind};
use crate::{Registry, TodoItem, Tool, ToolCtx, ToolKind};
use reev_agent_core::traits::{ApprovalPreview, PermissionNeed, ToolContext, ToolOutput as CoreOutput, ToolRuntime};
use reev_agent_core::types::{Cancel, Mode as SessionMode, ToolCall, ToolSpec};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use crate::admin::{CustomTool, Harness, ManageHarness, ManageProviders, ProviderAdmin};

/// Live source of extra sandbox roots (user-chosen folders added at runtime). Read on every session creation.
#[derive(Clone)]
pub struct DynRoots(pub Arc<dyn Fn() -> Vec<PathBuf> + Send + Sync>);
impl std::fmt::Debug for DynRoots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DynRoots(..)")
    }
}

#[derive(Debug, Clone, Default)]
pub struct ToolsConfig {
    /// Roots added at runtime (e.g. user folders); merged with `extra_roots` for each new session.
    pub dyn_roots: Option<DynRoots>,
    /// extra sandbox roots besides each session's cwd (e.g. app data dir, temp dir)
    pub extra_roots: Vec<PathBuf>,
    /// extra read-only roots (e.g. skill directories)
    pub read_roots: Vec<PathBuf>,
    /// rule strings such as `Bash(git status:*)`, `Edit(/src/**)`, `WebFetch(domain:docs.rs)`
    pub allow: Vec<String>,
    pub ask: Vec<String>,
    pub deny: Vec<String>,
    /// extra tool-output token budget override
    pub max_output_tokens: Option<usize>,
    /// Two-layer model surface (simple schemas + core-only advertising). Default on; set false to
    /// expose the canonical contracts verbatim.
    pub simple_schemas: Option<bool>,
    /// Default critical list (`critical.rs`) forced to the user in every mode. None = on; Some(false) turns it off.
    pub critical_ask: Option<bool>,
    /// Device anchor (Android): (app files dir, workspace root). Resolved paths under the files
    /// dir but outside the workspace are rewritten into the workspace; see ToolCtx::set_root_remap.
    pub root_remap: Option<(std::path::PathBuf, std::path::PathBuf)>,
    /// Deferred tool loading (ToolSearch phase 2). Default: on, local resolution - the model is
    /// sent the resident surface (`simple::CORE`) and discovers the rest through `ToolSearch`,
    /// calling it through `DeferredToolCall`. `ToolSearchConfig::off()` restores the pre-deferral
    /// block (every registered tool on every step).
    pub tool_search: crate::tool_search_host::ToolSearchConfig,
}

pub struct AgentTools {
    registry: RwLock<Registry>,
    cfg: ToolsConfig,
    sessions: Mutex<HashMap<String, Arc<ToolCtx>>>,
    harness: Option<Arc<Harness>>,
    /// (applied harness version, names of registered custom tools)
    harness_applied: Mutex<(u64, Vec<String>)>,
    history: Option<Arc<dyn crate::ports::FileHistoryPort>>,
    /// Tool-output media awaiting the engine's `output_media` pull, keyed by tool call id
    /// (bounded; any successful result carrying `meta.images` lands here, js and Browser alike).
    media: Mutex<Vec<(String, Vec<serde_json::Value>)>>,
    /// Structured results by call id, taken once by the engine's `take_result_meta` hook. Capped:
    /// a tool may put a whole provider response in its meta, and the engine only needs the flags.
    meta: Mutex<Vec<(String, serde_json::Value)>>,
    /// Deferred tool loading: the live catalog `ToolSearch` searches, when the path is on. `None`
    /// = every registered tool is advertised (pre-deferral behaviour).
    tool_search: Option<Arc<crate::tool_search_host::RegistryCatalog>>,
}

impl AgentTools {
    pub fn new(mut registry: Registry, cfg: ToolsConfig) -> Self {
        if let Some(m) = cfg.max_output_tokens {
            registry.default_max_tokens = m;
        }
        if let Some(s) = cfg.simple_schemas {
            registry.simple_surface = s;
        }
        // Idle-time tools are advertised only when a real service stands behind them. They used to be
        // registered unconditionally so an unassembled subsystem could not look like a missing one -
        // but the model then sees two tools it can only be refused by, and on 2026-12-06 that refusal
        // reached a phone as "OffPeakPort is not configured for OffPeakList". Absent is the honest
        // state; `with_offpeak` turns both on by handing in a configured port, which is the one-line
        // change a host makes when the service lands.
        Self::register_offpeak(&mut registry, Arc::new(crate::ports::UnconfiguredOffPeak));
        // The deferral decision is made here, once, from the registry as the host built it. It is
        // never re-decided from a tool call, so a discovery cannot move the tool block (see
        // tool_search_host's module docs).
        let tool_search = crate::tool_search_host::enable(&mut registry, &cfg.tool_search);
        Self { registry: RwLock::new(registry), cfg, sessions: Mutex::new(HashMap::new()), harness: None, harness_applied: Mutex::new((0, vec![])), meta: Mutex::new(Vec::new()), history: None, media: Mutex::new(Vec::new()), tool_search }
    }

    /// The call a `DeferredToolCall` really asks for, resolved at the same boundary
    /// `Registry::execute` uses. The engine decides permissions, plan-mode and mutation from the
    /// call NAME it was given, and the wrapper's name says nothing about the target, so every
    /// engine-facing predicate below resolves first (reference: after resolution the TARGET's
    /// kind/permissions apply). A wrapper that does not resolve is left as it is: the engine then
    /// sees a `Session`-kind tool and execution fails closed with the resolver's own error.
    fn resolved_call(&self, call: &ToolCall) -> Option<ToolCall> {
        let cat = self.tool_search.as_ref()?;
        if call.name != crate::deferred::DEFERRED_TOOL_CALL_NAME {
            return None;
        }
        let reg = crate::read_recover(&self.registry);
        crate::deferred::resolve_deferred_tool_call(
            &call.input,
            cat.enabled(),
            cat.mode(),
            &cat.candidates(),
            |n| reg.get(n).is_some(),
            |n| reg.get(n).map(|t| t.provider_native()).unwrap_or(false),
        )
        .ok()
        .map(|r| ToolCall { id: call.id.clone(), name: r.name, input: r.input })
    }
    /// Takes (and forgets) the media a finished tool call produced: the `{base64, mimeType}`
    /// items of `meta.images` (agreed contract; the engine validates, sniffs and caps them).
    pub fn take_output_media(&self, call_id: &str) -> Vec<serde_json::Value> {
        let mut stash = self.media.lock().unwrap_or_else(|e| e.into_inner());
        match stash.iter().position(|(id, _)| id == call_id) {
            Some(i) => stash.remove(i).1,
            None => Vec::new(),
        }
    }
    /// Takes (and forgets) the structured result a finished call produced. Capped at 8 KiB and 16
    /// entries: the engine needs the flags (`pending_approval` and the like), not a provider body,
    /// and an uncapped stash is the shape that grows without a reader.
    pub fn take_result_meta(&self, call_id: &str) -> Option<serde_json::Value> {
        let mut stash = self.meta.lock().unwrap_or_else(|e| e.into_inner());
        match stash.iter().position(|(id, _)| id == call_id) {
            Some(i) => Some(stash.remove(i).1),
            None => None,
        }
    }
    /// Rewind: every Write/Edit/MultiEdit/ApplyPatch snapshots the files before and records them after.
    pub fn with_file_history(mut self, h: Arc<dyn crate::ports::FileHistoryPort>) -> Self {
        self.history = Some(h);
        self
    }
    /// Let the agent manage model providers (always approval-gated by access mode, secrets never pass through).
    pub fn with_providers(self, admin: Arc<dyn ProviderAdmin>) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(ManageProviders { admin }));
        self
    }
    /// Register WebFetch (and WebSearch when a provider is given) on top of the built-ins. The crate links no HTTP
    /// stack, so the host injects one; without this call the model has no web tool and falls back to `curl`.
    pub fn with_web(self, http: Arc<dyn crate::web::HttpClient>, search: Option<Arc<dyn crate::web::SearchProvider>>, allow_private: bool) -> Self {
        {
            let mut reg = crate::write_recover(&self.registry);
            reg.register(Arc::new(crate::web::WebFetch { http, allow_private }));
            if let Some(provider) = search {
                reg.register(Arc::new(crate::web::WebSearch { provider }));
            }
        }
        self
    }
    /// Replace the default in-memory `CodeSearch` with one that persists its index under `index_dir` (outside the
    /// repo) and/or uses an `Embedder` (remote provider or on-device model) for the semantic half.
    pub fn with_code_search(self, index_dir: Option<std::path::PathBuf>, embedder: Option<Arc<dyn crate::semantic::Embedder>>) -> Self {
        let mut cs = crate::semantic::CodeSearch::new();
        if let Some(d) = index_dir {
            cs = cs.with_index_dir(d);
        }
        if let Some(e) = embedder {
            cs = cs.with_embedder(e);
        }
        crate::write_recover(&self.registry).register(Arc::new(cs));
        self
    }
    /// Let the agent edit its own harness config (ask/deny rules + custom shell tools). The harness file must
    /// live inside a sandbox root (`ToolsConfig::extra_roots`), otherwise edits are refused.
    pub fn with_harness(mut self, h: Arc<Harness>) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(ManageHarness { harness: h.clone() }));
        self.harness = Some(h);
        self.sync_harness();
        self
    }

    fn apply_rules(&self, p: &Permissions) {
        p.rules.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let (hask, hdeny) = self.harness.as_ref().map(|h| { let c = h.snapshot().0; (c.ask, c.deny) }).unwrap_or_default();
        let lists: [(RuleKind, Vec<String>); 3] = [
            (RuleKind::Allow, self.cfg.allow.clone()),
            (RuleKind::Ask, self.cfg.ask.iter().cloned().chain(hask).collect()),
            (RuleKind::Deny, self.cfg.deny.iter().cloned().chain(hdeny).collect()),
        ];
        for (k, list) in lists {
            for s in list {
                p.add_rule(Rule::parse(k, &s));
            }
        }
    }

    /// Re-register custom tools and re-apply rules when the harness changed.
    fn sync_harness(&self) {
        let Some(h) = &self.harness else { return };
        let (cfg, ver) = h.snapshot();
        let mut applied = self.harness_applied.lock().unwrap_or_else(|e| e.into_inner());
        if applied.0 == ver {
            return;
        }
        {
            let mut reg = crate::write_recover(&self.registry);
            for n in applied.1.drain(..) {
                reg.unregister(&n);
            }
            for d in cfg.tools {
                if reg.get(&d.name).is_some() {
                    continue; // never shadow a built-in or MCP tool
                }
                applied.1.push(d.name.clone());
                reg.register(Arc::new(CustomTool::new(d)));
            }
        }
        applied.0 = ver;
        for s in self.sessions.lock().unwrap_or_else(|e| e.into_inner()).values() {
            self.apply_rules(&s.perms);
        }
    }
    /// Register Agent, Task and SendMessage on the injected subagent port (TS subagentPort).
    pub fn with_subagent_port(self, port: Arc<dyn crate::ports::SubagentPort>) -> Self {
        let mut reg = crate::write_recover(&self.registry);
        reg.register(Arc::new(crate::messaging::SendMessage { port: port.clone() }));
        reg.register(Arc::new(crate::agent::AgentTool::new(port.clone())));
        reg.register(Arc::new(crate::agent::TaskTool { inner: crate::agent::AgentTool::new(port) }));
        drop(reg);
        self
    }
    /// Register RespondToCoordinator (subagent sessions only; the handler re-gates on runtime scope).
    ///
    /// The gate, and currently the only way in: no host calls this, so the tool is not served and its
    /// contract row is parked in `messaging::parked_contract` rather than sitting in `tools.json`
    /// describing a tool the model cannot call. A host that owns a real `CoordinatorResponsePort`
    /// calls this and the row goes back into the file with it.
    pub fn with_coordinator_port(self, port: Arc<dyn crate::ports::CoordinatorResponsePort>) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(crate::messaging::RespondToCoordinator { port }));
        self
    }
    /// Register submit_result + escalate (workflow actor sessions) and ResolveWorkflowQuestion
    /// (main-agent sessions): the question/result plumbing of the dynamic-workflow family.
    pub fn with_workflow_control(
        self,
        submit: Arc<dyn crate::ports::WorkflowSubmitPort>,
        escalate: Arc<dyn crate::ports::WorkflowEscalatePort>,
        run: Arc<dyn crate::ports::DynamicWorkflowRunPort>,
    ) -> Self {
        let mut reg = crate::write_recover(&self.registry);
        reg.register(Arc::new(crate::workflow_ctl::SubmitResult { port: submit }));
        reg.register(Arc::new(crate::workflow_ctl::Escalate { port: escalate }));
        reg.register(Arc::new(crate::workflow_ctl::ResolveWorkflowQuestion { port: run }));
        drop(reg);
        self
    }
    /// Register AmendWorkflow (analyzer, frontmatter files, amend run port, model catalog and skill
    /// probe are wired on the tool before it is handed in).
    pub fn with_amend_workflow(self, tool: crate::workflow_amend::AmendWorkflow) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(tool));
        self
    }
    /// Register ResumeWorkflowRun: the model's way back into a stopped run. The replay itself is the
    /// run host's (`RunHost::resume`); the port is the engine's handle on it.
    pub fn with_resume_workflow_run(
        self,
        port: Arc<dyn crate::ports::ResumeWorkflowPort>,
    ) -> Self {
        crate::write_recover(&self.registry)
            .register(Arc::new(crate::workflow_resume::ResumeWorkflowRun { port }));
        self
    }
    /// Register CreateWorkflow (analyzer, saved-workflow files, run-submit port, model catalog and
    /// skill probe are wired on the tool before it is handed in).
    pub fn with_create_workflow(self, tool: crate::workflow_create::CreateWorkflow) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(tool));
        self
    }
    /// Register EvalWorkflowSnippet (snippet port and skill probe are wired on the tool first).
    pub fn with_eval_workflow_snippet(self, tool: crate::workflow_eval_snippet::EvalWorkflowSnippet) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(tool));
        self
    }
    /// Register FillWorkflowHole (analyzer, fill port, hole splicer and skill probe are wired on
    /// the tool before it is handed in).
    pub fn with_fill_workflow_hole(self, tool: crate::workflow_fill::FillWorkflowHole) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(tool));
        self
    }
    /// Late-register a tool into the live registry; the next specs() read (next model turn)
    /// sees it. Used by the MCP pin-approval release path (host/mcp-pins/approveLive).
    pub fn register_tool(&self, tool: Arc<dyn crate::Tool>) {
        crate::write_recover(&self.registry).register(tool);
    }
    /// Take a tool back out of the live registry; the next specs() read stops advertising it. Used by the
    /// MCP disconnect path, which has to remove a server's tools together with the server, or the model
    /// keeps calling tools whose transport is closed.
    pub fn unregister_tool(&self, name: &str) {
        crate::write_recover(&self.registry).unregister(name);
    }
    /// Register ToolSearch over the host's live tool catalog.
    pub fn with_tool_search(self, catalog: Arc<dyn crate::ports::ToolSearchCatalog>) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(crate::catalog::ToolSearch::new(catalog)));
        self
    }
    /// Register ListModels over the host's live model catalog.
    pub fn with_model_catalog(self, port: Arc<dyn crate::ports::ModelCatalogPort>) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(crate::catalog::ListModels { port }));
        self
    }
    /// Register CronCreate/CronList/CronUpdate/CronDelete on the workspace automation port.
    pub fn with_automation(self, port: Arc<dyn crate::ports::AutomationPort>) -> Self {
        let mut reg = crate::write_recover(&self.registry);
        reg.register(Arc::new(crate::automation::CronCreateTool { port: port.clone() }));
        reg.register(Arc::new(crate::automation::CronListTool { port: port.clone() }));
        reg.register(Arc::new(crate::automation::CronUpdateTool { port: port.clone() }));
        reg.register(Arc::new(crate::automation::CronDeleteTool { port }));
        drop(reg);
        self
    }
    /// Register OffPeakCreate/OffPeakList on the idle-time task port.
    pub fn with_offpeak(self, port: Arc<dyn crate::ports::OffPeakPort>) -> Self {
        let mut reg = crate::write_recover(&self.registry);
        Self::register_offpeak(&mut reg, port);
        drop(reg);
        self
    }

    /// Register the idle-time tools when the port behind them is configured, and report the gate that
    /// decided as `(tool name, advertised)`. This is the only place the advertising rule lives, so the
    /// boot path (no service yet) and a host that has one cannot drift, and the test that keeps an
    /// unbacked tool off the wire walks this table instead of naming tools.
    pub fn register_offpeak(reg: &mut Registry, port: Arc<dyn crate::ports::OffPeakPort>) -> [(&'static str, bool); 2] {
        let on = port.configured();
        if on {
            reg.register(Arc::new(crate::automation::OffPeakCreateTool { port: port.clone() }));
            reg.register(Arc::new(crate::automation::OffPeakListTool { port }));
        }
        [("OffPeakCreate", on), ("OffPeakList", on)]
    }
    /// Register ReadSessionContext: the session store is required; the lite model (transcript
    /// extraction) and the topic-attachment ports (archived resource download) are optional.
    pub fn with_session_context(
        self,
        store: Arc<dyn crate::ports::SessionStorePort>,
        lite: Option<Arc<dyn crate::ports::LiteModelPort>>,
        topic_resource: Option<Arc<dyn crate::ports::TopicResourcePort>>,
        artifacts: Option<Arc<dyn crate::ports::ArtifactStorePort>>,
    ) -> Self {
        crate::write_recover(&self.registry).register(Arc::new(crate::session_context::ReadSessionContext {
            store,
            lite,
            topic_resource,
            artifacts,
        }));
        self
    }

    /// Built-in local tools only.
    pub fn builtin(cfg: ToolsConfig) -> Self {
        Self::new(Registry::with_builtin(), cfg)
    }
    /// The deferred-loading catalog, when the path is on (`None` = every tool is advertised).
    pub fn tool_search_catalog(&self) -> Option<&Arc<crate::tool_search_host::RegistryCatalog>> {
        self.tool_search.as_ref()
    }
    pub fn registry(&self) -> RwLockReadGuard<'_, Registry> {
        crate::read_recover(&self.registry)
    }

    fn perms(&self, mode: Mode, cwd: &str) -> Permissions {
        let mut roots = vec![PathBuf::from(cwd)];
        roots.extend(self.cfg.extra_roots.clone());
        if let Some(d) = &self.cfg.dyn_roots {
            roots.extend((d.0)());
        }
        let mut p = Permissions::new(mode, roots);
        p.read_roots = self.cfg.read_roots.iter().map(|r| crate::perm::real_path(r)).collect();
        self.apply_rules(&p);
        p
    }

    /// Per-session state (todos, read-tracking, plan). Execution mode is Yolo: the engine already obtained
    /// approval; sandbox roots, protected paths and deny rules still apply.
    pub fn session(&self, ctx: &ToolContext) -> Arc<ToolCtx> {
        let mut m = self.sessions.lock().unwrap_or_else(|e| e.into_inner());
        let c = m.entry(ctx.session_id.clone())
            .or_insert_with(|| {
                let mut c = ToolCtx::new(&ctx.cwd, self.perms(Mode::Yolo, &ctx.cwd), Arc::new(crate::perm::DenyAsker));
                c.manage_mode = false;
                if let Some((f, t)) = &self.cfg.root_remap {
                    c.set_root_remap(f.clone(), t.clone());
                }
                *c.history.lock().unwrap_or_else(|e| e.into_inner()) = self.history.clone();
                Arc::new(c)
            })
            .clone();
        // The mode can change mid-session (composer switch); stamp it on every call so
        // mode-gated tools (2P DbQuery/DbSchema) see the live value.
        *c.session_mode.lock().unwrap_or_else(|e| e.into_inner()) = ctx.mode;
        // The question port, stamped per call for the same reason: the broker belongs to the turn.
        // `None` here is a host with no input channel, which AskUserQuestion reports as a
        // configuration refusal instead of pretending somebody was asked.
        *crate::lock_recover(&c.input) = ctx.input.clone();
        c
    }
    /// The session was stopped: kill the background processes it started (state is kept).
    pub fn stop_session(&self, session_id: &str) {
        let c = self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(session_id).cloned();
        if let Some(c) = c {
            crate::read_recover(&self.registry).session_closed(&c);
        }
    }
    /// Drop per-session state and kill its background processes (call on session close).
    pub fn forget(&self, session_id: &str) {
        let c = self.sessions.lock().unwrap_or_else(|e| e.into_inner()).remove(session_id);
        if let Some(c) = c {
            crate::read_recover(&self.registry).session_closed(&c);
        }
    }
    /// Close every session (app shutdown).
    pub fn shutdown(&self) {
        let ids: Vec<String> = self.sessions.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
        for id in ids {
            self.forget(&id);
        }
    }

    fn tool(&self, call: &ToolCall) -> Option<Arc<dyn Tool>> {
        self.sync_harness();
        crate::read_recover(&self.registry).get(&call.name).cloned()
    }

    /// Whether the tool prompts in EVERY mode (contract-deviation always_ask; the engine uses
    /// this to not auto-approve it in yolo).
    pub fn always_ask(&self, name: &str) -> bool {
        self.sync_harness();
        crate::read_recover(&self.registry).get(name).map(|t| t.always_ask()).unwrap_or(false)
    }

    /// Register an engine-obtained approval for an always_ask tool so the retried call passes
    /// the tools-layer check (the engine owns the prompt; this is its receipt).
    pub fn allow_for_session(&self, session_id: &str, tool_name: &str, target: Option<&str>) {
        let s = self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(session_id).cloned();
        if let Some(s) = s {
            s.allow_for_session(tool_name, target);
        }
    }
}

fn value_to_todo(v: &serde_json::Value) -> Option<TodoItem> {
    Some(TodoItem {
        content: v.get("content")?.as_str()?.to_string(),
        status: v.get("status").and_then(|x| x.as_str()).unwrap_or("pending").to_string(),
        priority: v.get("priority").and_then(|x| x.as_str()).unwrap_or("medium").to_string(),
    })
}

fn todo_to_value(t: &TodoItem) -> serde_json::Value {
    serde_json::json!({"content": t.content, "status": t.status, "priority": t.priority})
}

impl ToolRuntime for AgentTools {
    // Engine session hooks (agent-core overlay12 adds these defaulted trait methods). Off by default so the crate
    // still builds against a core without them; enable feature `session-hooks` once that core is in.
    #[cfg(feature = "session-hooks")]
    fn stop_session(&self, session_id: &str) {
        AgentTools::stop_session(self, session_id)
    }
    #[cfg(feature = "session-hooks")]
    fn forget(&self, session_id: &str) {
        AgentTools::forget(self, session_id)
    }
    // alwaysAsk contract deviation (engine overlay62 adds these defaulted trait methods). Off by
    // default so the crate still builds against a core without them; enable `always-ask-hooks`.
    #[cfg(feature = "always-ask-hooks")]
    fn critical_ask(&self, call: &ToolCall) -> Option<String> {
        if self.cfg.critical_ask == Some(false) {
            return None;
        }
        let resolved = self.resolved_call(call);
        let call = resolved.as_ref().unwrap_or(call);
        let input = crate::simple::adapt_input(&call.name, &call.input).unwrap_or_else(|_| call.input.clone());
        crate::critical::critical_reason(&call.name, &input)
    }
    #[cfg(feature = "always-ask-hooks")]
    fn always_ask(&self, name: &str) -> bool {
        AgentTools::always_ask(self, name)
    }
    /// A deferred call is judged by the tool it resolves to: otherwise the always-ask list would
    /// depend on whether a tool happened to be deferred (the wrapper's own contract flag would
    /// decide). An unresolved wrapper keeps the name-only answer, which fails closed.
    #[cfg(feature = "always-ask-hooks")]
    fn always_ask_for(&self, call: &ToolCall) -> bool {
        let resolved = self.resolved_call(call);
        AgentTools::always_ask(self, &resolved.as_ref().unwrap_or(call).name)
    }
    /// Reference permission-layer exemption, read on the RESOLVED input (the run lookup happens in `resolve_input`).
    /// A resolution failure is never an exemption: the ask stays.
    #[cfg(feature = "always-ask-hooks")]
    fn ask_exempt(&self, call: &ToolCall, ctx: &ToolContext) -> bool {
        let amend = call.name == crate::workflow_amend::AMEND_WORKFLOW_TOOL_NAME;
        let fill = call.name == crate::workflow_fill::FILL_WORKFLOW_HOLE_TOOL_NAME;
        if !(amend || fill) {
            return false;
        }
        let sess = self.session(ctx);
        {
            let mut info = sess.call.lock().unwrap_or_else(|e| e.into_inner());
            info.session_id = ctx.session_id.clone();
            info.turn_id = ctx.turn_id.clone();
            info.tool_call_id = call.id.clone();
            info.visible_tools = crate::read_recover(&self.registry).names();
            info.session_kind = ctx.session_kind.as_str().to_string();
            info.runtime_scope = ctx.session_kind.runtime_scope().to_string();
        }
        let Ok(resolved) = crate::read_recover(&self.registry).prepare_input(&sess, &call.name, &call.input) else { return false };
        if amend {
            crate::workflow_amend::is_owned_predecessor(&resolved["predecessor"])
        } else {
            crate::workflow_fill::is_fill_workflow_hole_owned_run(&resolved["hole"])
        }
    }
    #[cfg(feature = "always-ask-hooks")]
    fn allow_for_session(&self, session_id: &str, tool_name: &str, target: Option<&str>) {
        AgentTools::allow_for_session(self, session_id, tool_name, target)
    }
    /// Engine overlay89 hook (integrated since merged-72): the tools layer's last word after
    /// the engine decided `ask` — delta-18 `resolve_tool_approval` mapped onto
    /// `ApprovalPreview` (Proceed → proceed, Ask display → display, optionsPolicy
    /// no-always-allow → no_always_allow). `None` when the hook has no opinion, so the engine
    /// prompts exactly as before.
    fn approval_preview(&self, call: &ToolCall) -> Option<ApprovalPreview> {
        let t = self.tool(call)?;
        self.preview_for(t.as_ref(), call)
    }
    /// Engine overlay92 hook (integrated in merged-75): same resolution as execution — the
    /// session ToolCtx is stamped with the call facts and cwd like `execute`, and the input
    /// goes through the same simple-schema adaptation before `resolve_tool_approval` runs.
    fn approval_preview_ctx(&self, call: &ToolCall, ctx: &ToolContext) -> Option<ApprovalPreview> {
        let t = self.tool(call)?;
        let sess = self.session(ctx);
        {
            let mut info = sess.call.lock().unwrap_or_else(|e| e.into_inner());
            info.session_id = ctx.session_id.clone();
            info.turn_id = ctx.turn_id.clone();
            info.tool_call_id = call.id.clone();
            info.visible_tools = crate::read_recover(&self.registry).names();
            info.session_kind = ctx.session_kind.as_str().to_string();
            info.runtime_scope = ctx.session_kind.runtime_scope().to_string();
        }
        self.preview_for(t.as_ref(), call)
    }
    fn specs(&self, mode: SessionMode) -> Vec<ToolSpec> {
        self.sync_harness();
        let reg = crate::read_recover(&self.registry);
        // With the deferred path on, the block is the registry minus the catalog's deferred set:
        // one decision for both surfaces, and a pure function of the registry, so consecutive
        // steps serialize the same bytes and the provider's prompt cache keeps hitting.
        let mut defs = match &self.tool_search {
            Some(cat) => {
                let deferred = cat.refresh(&reg);
                reg.model_definitions_excluding(&deferred)
            }
            None => reg.model_definitions(),
        };
        // The eight Db* contracts (types.rs:261, from the copy's exported contracts in
        // contract/tools.json) sit outside `simple::CORE`, so the catalog defers them like any other
        // contract tool and they never reach the block; the engine's filter can only remove tools, so
        // twop ended up missing the set twop exists to add (engine.rs:2626, reference §34
        // includeDbTools). The mode is a session fact and the block is frozen per session, so
        // deciding it here cannot change the set mid-session and the cached prefix stays stable.
        if mode == SessionMode::Twop {
            for name in reev_agent_core::types::TWOP_DB_TOOLS {
                if defs.iter().any(|d| d["name"].as_str() == Some(name)) {
                    continue;
                }
                if let Some(t) = reg.get(name) {
                    defs.push(serde_json::json!({"name": t.name(), "description": t.description(), "input_schema": t.input_schema()}));
                }
            }
        }
        defs.into_iter()
            .map(|d| ToolSpec {
                name: d["name"].as_str().unwrap_or_default().to_string(),
                description: d["description"].as_str().unwrap_or_default().to_string(),
                input_schema: d["input_schema"].clone(),
            })
            .collect()
    }


    fn permission(&self, call: &ToolCall, ctx: &ToolContext) -> PermissionNeed {
        let resolved = self.resolved_call(call);
        let call = resolved.as_ref().unwrap_or(call);
        let Some(t) = self.tool(call) else { return PermissionNeed::Deny(format!("unknown tool: {}", call.name)) };
        // permission checks see canonical input (best-effort; the raw input on adapter failure)
        let input = crate::simple::adapt_input(&call.name, &call.input).unwrap_or_else(|_| call.input.clone());
        // ExitPlanMode is a user approval point by definition
        if call.name == "ExitPlanMode" {
            let plan = input.get("plan").and_then(|p| p.as_str()).unwrap_or("");
            return PermissionNeed::Ask { title: "Approve plan".into(), detail: plan.to_string(), edit: false, dangerous: false };
        }
        let sess = self.session(ctx);
        let kind = t.kind_for(&input);
        let paths = t.paths(&sess, &input);
        let target = t.permission_target(&input);
        let build = self.perms(Mode::Build, &ctx.cwd);
        match build.decide(t.name(), kind, target.as_deref(), &paths) {
            Decision::Allow => PermissionNeed::Allow,
            Decision::Deny(why) => PermissionNeed::Deny(why),
            Decision::Ask => {
                // Browser: name the action, never dump the raw command JSON on the card.
                if call.name == "Browser" {
                    let method = input.pointer("/command/method").and_then(Value::as_str).unwrap_or("run");
                    let title = format!("Browser: {method}");
                    let detail = input
                        .pointer("/command/url")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| match method {
                            "getState" => "Read the current page state".into(),
                            "snapshot" => "Read the page content".into(),
                            "screenshot" => "Take a screenshot of the page".into(),
                            "getConsoleLogs" => "Read the page console logs".into(),
                            "waitFor" => "Wait for page content".into(),
                            other => other.to_string(),
                        });
                    let dangerous = !matches!(method, "getState" | "snapshot" | "screenshot" | "getConsoleLogs" | "waitFor");
                    return PermissionNeed::Ask { title, detail, edit: false, dangerous };
                }
                let detail = target.clone().unwrap_or_else(|| call.input.to_string());
                let title = match kind {
                    ToolKind::Admin => format!("Change agent configuration: {}", t.name()),
                    ToolKind::Edit => format!("Edit: {}", t.name()),
                    ToolKind::Exec => "Run command".to_string(),
                    ToolKind::Network => format!("Network: {}", t.name()),
                    _ => t.name().to_string(),
                };
                let dangerous = kind == ToolKind::Admin || (kind == ToolKind::Exec && target.as_deref().map(is_dangerous_command).unwrap_or(false));
                PermissionNeed::Ask { title, detail, edit: kind == ToolKind::Edit, dangerous }
            }
        }
    }

    fn is_mutating(&self, call: &ToolCall) -> bool {
        let resolved = self.resolved_call(call);
        let call = resolved.as_ref().unwrap_or(call);
        let input = crate::simple::adapt_input(&call.name, &call.input).unwrap_or_else(|_| call.input.clone());
        match self.tool(call) {
            Some(t) => match t.kind_for(&input) {
                ToolKind::Edit | ToolKind::Admin => true,
                ToolKind::Exec => {
                    // background-task helpers and read-only shell commands are fine in plan mode
                    call.input.get("command").and_then(|c| c.as_str()).map(|c| !is_safe_readonly_command(c)).unwrap_or(true)
                }
                _ => false,
            },
            None => true,
        }
    }

    fn plan_safe(&self, call: &ToolCall) -> Option<bool> {
        let resolved = self.resolved_call(call);
        self.tool(resolved.as_ref().unwrap_or(call)).and_then(|t| t.plan_safe())
    }

    /// Send class for a resolved call: a deferred send tool is still a send tool. The name alone
    /// would miss it, and the taint rule and plan mode both key on this.
    fn send_class(&self, call: &ToolCall) -> bool {
        let name = match self.resolved_call(call) {
            Some(resolved) => resolved.name,
            None => call.name.clone(),
        };
        reev_agent_core::engine::is_send_class(&name)
    }

    fn is_parallel_safe(&self, call: &ToolCall) -> bool {
        let resolved = self.resolved_call(call);
        let call = resolved.as_ref().unwrap_or(call);
        let input = crate::simple::adapt_input(&call.name, &call.input).unwrap_or_else(|_| call.input.clone());
        self.tool(call).map(|t| matches!(t.kind_for(&input), ToolKind::Read | ToolKind::Network)).unwrap_or(false)
    }

    fn prefetch_hints(&self, call: &ToolCall, out: &CoreOutput) -> Vec<String> {
        crate::prefetch::hints_for(&call.name, &call.input, &out.content, out.is_error)
    }

    fn prefetch(&self, paths: Vec<String>, ctx: &ToolContext) {
        if paths.is_empty() {
            return;
        }
        let sess = self.session(ctx);
        sess.prefetch.stats.hints.fetch_add(paths.len() as u64, std::sync::atomic::Ordering::SeqCst);
        let resolved: Vec<String> = paths.into_iter().map(|p| sess.resolve(&p).to_string_lossy().into_owned()).collect();
        sess.prefetch.enqueue(resolved);
    }

    fn sched_stats(&self, session_id: &str) -> serde_json::Value {
        match self.sessions.lock().unwrap_or_else(|e| e.into_inner()).get(session_id) {
            Some(c) => c.prefetch.snapshot(),
            None => serde_json::Value::Null,
        }
    }

    fn execute(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> CoreOutput {
        self.run_call(call, ctx, cancel, None)
    }
    /// Engine adjustments hook: the permission answer's `content` folded into the resolved input
    /// (TS `applyInputAdjustments`); tools without adjustable settings run unchanged.
    fn execute_with_adjustments(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel, adjustments: &serde_json::Value) -> CoreOutput {
        self.run_call(call, ctx, cancel, Some(adjustments))
    }

    /// Engine `output_media` hook (merged-75 core). Off by default so the crate still builds
    /// against cores without the trait method; enable `output-media-hooks` once it is the base.
    #[cfg(feature = "output-media-hooks")]
    fn output_media(&self, call: &ToolCall) -> Vec<serde_json::Value> {
        self.take_output_media(&call.id)
    }

    /// The engine's structured-result hook: see `ToolRuntime::take_result_meta`. Taken once, so a
    /// repeated read of the same call cannot resurrect a stale flag on a later row.
    fn take_result_meta(&self, call: &ToolCall) -> Option<serde_json::Value> {
        AgentTools::take_result_meta(self, &call.id)
    }
}


impl AgentTools {
    /// Shared body of `execute` / `execute_with_adjustments`: per-call stamping, then the
    /// registry dispatch (plain, or folding `adjustments` into the resolved input).
    fn run_call(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel, adjustments: Option<&serde_json::Value>) -> CoreOutput {
        let sess = self.session(ctx);
        // the engine owns the todo list (persisted + broadcast): mirror it in and out
        let todo_tool = matches!(call.name.as_str(), "TodoWrite" | "TodoRead");
        if todo_tool {
            *sess.todos.lock().unwrap_or_else(|e| e.into_inner()) = ctx.todos.lock().unwrap_or_else(|e| e.into_inner()).iter().filter_map(value_to_todo).collect();
        }
        *sess.ext_cancel.lock().unwrap_or_else(|e| e.into_inner()) = Some(cancel.clone());
        sess.next_turn();
        self.sync_harness();
        {
            // stamp the per-call facts the contract tools read (session, call id, visible tools)
            let mut info = sess.call.lock().unwrap_or_else(|e| e.into_inner());
            info.session_id = ctx.session_id.clone();
            info.turn_id = ctx.turn_id.clone();
            info.tool_call_id = call.id.clone();
            info.visible_tools = crate::read_recover(&self.registry).names();
            info.session_kind = ctx.session_kind.as_str().to_string();
            info.runtime_scope = ctx.session_kind.runtime_scope().to_string();
        }
        let o = match adjustments {
            Some(adj) => crate::read_recover(&self.registry).execute_with_adjustments(&sess, &call.name, call.input.clone(), adj),
            None => crate::read_recover(&self.registry).execute(&sess, &call.name, call.input.clone()),
        };
        *sess.ext_cancel.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if call.name == "TodoWrite" && !o.is_error {
            *ctx.todos.lock().unwrap_or_else(|e| e.into_inner()) = sess.todos.lock().unwrap_or_else(|e| e.into_inner()).iter().map(todo_to_value).collect();
        }
        // Any successful tool may hand images back for the reply through the agreed `meta.images`
        // contract (`[{base64, mimeType}]`): the js tool's `nodeRepl.emitImage` and the Browser
        // tool's screenshot both ride this path. The engine validates, sniffs and caps them.
        if !o.meta.is_null() {
            let bytes = o.meta.to_string().len();
            if bytes <= 8 * 1024 {
                let mut stash = self.meta.lock().unwrap_or_else(|e| e.into_inner());
                stash.retain(|(id, _)| id != &call.id);
                stash.push((call.id.clone(), o.meta.clone()));
                while stash.len() > 16 {
                    stash.remove(0);
                }
            }
        }
        if !o.is_error {
            if let Some(images) = o.meta.get("images").and_then(|v| v.as_array()).filter(|a| !a.is_empty()) {
                let mut stash = self.media.lock().unwrap_or_else(|e| e.into_inner());
                stash.push((call.id.clone(), images.clone()));
                while stash.len() > 16 {
                    stash.remove(0);
                }
            }
        }
        CoreOutput { content: o.text, is_error: o.is_error }
    }
    /// Shared tail of approval_preview / approval_preview_ctx: adapt the input the way
    /// execution does, resolve the gate, map onto ApprovalPreview.
    fn preview_for(&self, t: &dyn crate::Tool, call: &ToolCall) -> Option<ApprovalPreview> {
        let input =
            crate::simple::adapt_input(&call.name, &call.input).unwrap_or_else(|_| call.input.clone());
        let resolved = crate::approval::resolve_tool_approval(
            t,
            &input,
            &call.id,
            &call.name,
            &serde_json::json!({}),
            None,
        );
        let preview = ApprovalPreview {
            proceed: resolved.gate == crate::approval::ResolvedGate::Proceed,
            display: resolved.display,
            no_always_allow: resolved.options_policy
                == Some(crate::approval::PermissionOptionsPolicy::NoAlwaysAllow),
        };
        if !preview.proceed && preview.display.is_none() && !preview.no_always_allow {
            None
        } else {
            Some(preview)
        }
    }
}

impl Drop for AgentTools {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn dyn_roots_extend_the_sandbox_of_new_sessions() {
        let live = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
        let l2 = live.clone();
        let rt = AgentTools::builtin(ToolsConfig { dyn_roots: Some(DynRoots(Arc::new(move || l2.lock().unwrap().clone()))), ..Default::default() });
        assert!(!rt.perms(Mode::Yolo, "/tmp/cwd-a").roots.contains(&PathBuf::from("/data/user-folder")));
        live.lock().unwrap().push(PathBuf::from("/data/user-folder"));
        assert!(rt.perms(Mode::Yolo, "/tmp/cwd-b").roots.contains(&PathBuf::from("/data/user-folder")));
    }

    fn tctx(sid: &str, cwd: &str) -> ToolContext {
        ToolContext { turn_id: String::new(), session_id: sid.into(), cwd: cwd.into(), mode: reev_agent_core::types::Mode::Build, todos: Default::default(), input: None, subagents: None, session_kind: Default::default() }
    }

    fn call(name: &str, input: serde_json::Value) -> ToolCall {
        ToolCall { id: "c1".into(), name: name.into(), input }
    }

    struct NoSub;
    impl crate::ports::SubagentPort for NoSub {
        fn launch(&self, _: serde_json::Value, _: &crate::ports::CallOptions) -> Result<serde_json::Value, String> {
            Err("n/a".into())
        }
        fn send_message(&self, _: serde_json::Value, _: &crate::ports::CallOptions) -> Result<serde_json::Value, String> {
            Err("n/a".into())
        }
    }
    #[test]
    fn session_kind_and_runtime_scope_are_stamped_from_the_engine_context() {
        use reev_agent_core::traits::ToolRuntime as _;
        use reev_agent_core::types::SessionKind;
        let rt = AgentTools::builtin(ToolsConfig::default());
        for (kind, word, scope) in [(SessionKind::Main, "main", "main"), (SessionKind::Subagent, "subagent", "subagent"), (SessionKind::WorkflowActor, "workflow_actor", "subagent")] {
            let mut ctx = tctx(&format!("s-{word}"), "/tmp");
            ctx.session_kind = kind;
            let c = ToolCall { id: "c-k".into(), name: "Bash".into(), input: json!({"command": "ls"}) };
            let _ = rt.approval_preview_ctx(&c, &ctx);
            let info = rt.session(&ctx).call.lock().unwrap().clone();
            assert_eq!((info.session_kind.as_str(), info.runtime_scope.as_str()), (word, scope));
        }
    }

    #[test]
    fn approval_preview_ctx_stamps_session_and_resolves_like_execution() {
        use reev_agent_core::traits::ToolRuntime as _;
        let rt = AgentTools::builtin(ToolsConfig::default());
        let ctx = tctx("s-prev", "/tmp");
        let c = ToolCall { id: "c-prev".into(), name: "Bash".into(), input: json!({"command": "ls"}) };
        let p = rt.approval_preview_ctx(&c, &ctx);
        // Bash has no prepare_approval hook: the ask is unchanged (no opinion) -> None.
        assert!(p.is_none());
        // ...but the session ToolCtx now carries this call's facts, like execute would.
        let sess = rt.session(&ctx);
        let info = sess.call.lock().unwrap().clone();
        assert_eq!(info.tool_call_id, "c-prev");
        assert_eq!(info.session_id, "s-prev");
        assert!(info.visible_tools.contains(&"Bash".to_string()));
        assert_eq!(sess.cwd().display().to_string(), "/tmp");
    }

    #[test]
    fn a_structured_result_is_stashed_and_taken_once() {
        let rt = AgentTools::builtin(ToolsConfig::default());
        let ctx = tctx("s-meta", "/tmp");
        let c = ToolCall { id: "c-meta".into(), name: "Bash".into(), input: json!({"command": "true"}) };
        // Nothing ran, so nothing is stashed: a take before a call must not invent a value.
        assert!(rt.take_result_meta("c-meta").is_none());
        {
            let mut stash = rt.meta.lock().unwrap_or_else(|e| e.into_inner());
            stash.push(("c-meta".into(), json!({"pending_approval": true})));
        }
        assert_eq!(rt.take_result_meta("c-meta"), Some(json!({"pending_approval": true})));
        assert!(rt.take_result_meta("c-meta").is_none(), "taken once: a second read cannot resurrect the flag");
        let _ = (ctx, c);
    }

    /// The acceptance test for the mode-aware block (reference §34 includeDbTools): twop advertises
    /// the eight Db* contracts, every other mode leaves them out, and leaving them out is deferral,
    /// not removal - the catalog ToolSearch searches still carries all eight, with the schema
    /// DeferredToolCall hands back when the model loads one.
    ///
    /// The registry is built here instead of taken from the testkit: the testkit depends on this
    /// crate, so in a `--lib` build its `Registry` is a second instance of the same type and cannot
    /// be handed to `AgentTools::new`. The eight registered here are the real Db* handlers over a
    /// port that refuses, which is all the block and the catalog need.
    #[test]
    fn twop_advertises_the_db_tools_and_the_other_modes_keep_them_deferred() {
        use crate::ports::{DbQueryPort, ToolSearchCatalog as _};
        use reev_agent_core::traits::ToolRuntime as _;
        use reev_agent_core::types::TWOP_DB_TOOLS;

        struct NoDb;
        impl DbQueryPort for NoDb {
            fn available(&self) -> bool { false }
            fn query(&self, _sql: &str) -> Result<serde_json::Value, (String, String)> { Err(("db_unavailable".into(), "no database in this test".into())) }
            fn schema(&self, _scope: Option<&str>) -> Result<serde_json::Value, (String, String)> { Err(("db_unavailable".into(), "no database in this test".into())) }
            fn search_entities(&self, _q: &str, _limit: Option<i64>, _kind: Option<&str>) -> Result<serde_json::Value, (String, String)> { Err(("db_unavailable".into(), "no database in this test".into())) }
            fn read_entity_profile(&self, _id: i64, _kind: Option<&str>) -> Result<serde_json::Value, (String, String)> { Err(("db_unavailable".into(), "no database in this test".into())) }
        }

        let mut reg = crate::Registry::with_builtin();
        let db: std::sync::Arc<dyn DbQueryPort> = std::sync::Arc::new(NoDb);
        reg.register(std::sync::Arc::new(crate::db_tools::DbQueryTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbSchemaTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbSearchTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbProfileTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbRulesTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbLookupTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbRelationTool { port: db.clone() }));
        reg.register(std::sync::Arc::new(crate::db_tools::DbStatusTool { port: db }));
        let rt = AgentTools::new(reg, ToolsConfig::default());
        let block = |mode: SessionMode| -> Vec<String> { rt.specs(mode).into_iter().map(|s| s.name).collect() };

        let twop = block(SessionMode::Twop);
        for name in TWOP_DB_TOOLS {
            assert!(twop.iter().any(|n| n.as_str() == name), "twop must advertise {name}; the block was {twop:?}");
        }

        for mode in [SessionMode::Build, SessionMode::Plan, SessionMode::Edit, SessionMode::Auto, SessionMode::Yolo, SessionMode::Guarded] {
            let names = block(mode);
            let cat = rt.tool_search.as_ref().expect("the deferred path is on by default");
            for name in TWOP_DB_TOOLS {
                assert!(!names.iter().any(|n| n.as_str() == name), "{mode:?} must not advertise {name}");
                assert!(cat.catalog().iter().any(|r| r.name == name), "{name} must stay reachable through ToolSearch in {mode:?}");
                assert!(cat.schema(name).is_some(), "{name} must keep the schema a load hands back");
            }
        }
    }

    /// The reference keeps `deferredToolCallEntry` in its `builtInTools` array unconditionally, not
    /// behind the search setting. With `toolSearchMode` off this tree dropped the entry entirely, so
    /// the block the model was sent omitted a tool the reference offers; it is advertised now, and a
    /// call to it answers with the reference's own rejection instead of the name being unknown.
    #[test]
    fn deferred_tool_call_is_advertised_with_search_off() {
        use reev_agent_core::traits::ToolRuntime as _;
        let rt = AgentTools::builtin(ToolsConfig {
            tool_search: crate::tool_search_host::ToolSearchConfig::off(),
            ..Default::default()
        });
        let advertised: Vec<String> = rt.specs(SessionMode::Build).into_iter().map(|s| s.name).collect();
        assert!(
            !advertised.contains(&"ToolSearch".to_string()),
            "ToolSearch is the discovery control and stays behind the setting; got {advertised:?}"
        );
        assert!(
            advertised.contains(&"DeferredToolCall".to_string()),
            "with search off the model is still sent DeferredToolCall - the reference's builtInTools \
             array carries it unconditionally; got {advertised:?}"
        );
        let ctx = tctx("s-off", "/tmp");
        let cancel = Cancel::new(AtomicBool::new(false));
        let out = rt.execute(&call("DeferredToolCall", json!({"name": "Read", "input": {"file_path": "/tmp/x"}})), &ctx, &cancel);
        assert!(out.is_error, "with no catalog wired the boundary answers instead of resolving");
        assert_eq!(out.content, "DeferredToolCall is not available for this request.");
    }

    #[cfg(feature = "quickjs")]
    #[test]
    fn js_images_are_stashed_for_output_media_and_taken_once() {
        let rt = AgentTools::builtin(ToolsConfig::default());
        let ctx = tctx("s-media", "/tmp");
        let cancel = Cancel::new(AtomicBool::new(false));
        let c = call(
            "js",
            json!({"title": "صورة", "code": "nodeRepl.emitImage({ base64: 'iVBORw0KGgo=', mimeType: 'image/png' }); 'تم'"}),
        );
        let out = rt.execute(&c, &ctx, &cancel);
        assert!(!out.is_error, "{}", out.content);
        let media = rt.take_output_media("c1");
        assert_eq!(media, vec![json!({"base64": "iVBORw0KGgo=", "mimeType": "image/png"})]);
        assert!(rt.take_output_media("c1").is_empty());
        // no images -> nothing stashed
        let none = call("js", json!({"title": "t", "code": "1+1"}));
        rt.execute(&none, &ctx, &cancel);
        assert!(rt.take_output_media("c1").is_empty());
    }

    #[test]
    fn any_tool_images_are_stashed_like_js_images() {
        struct FakeBrowser;
        impl crate::Tool for FakeBrowser {
            fn name(&self) -> &str {
                "Browser"
            }
            fn description(&self) -> String {
                "fake browser".into()
            }
            fn input_schema(&self) -> serde_json::Value {
                json!({"type": "object", "properties": {}})
            }
            fn kind(&self) -> crate::ToolKind {
                crate::ToolKind::Read
            }
            fn call(&self, _ctx: &crate::ToolCtx, _input: serde_json::Value) -> crate::ToolResult {
                Ok(crate::ToolOutput {
                    text: "{\"ok\":true}".into(),
                    is_error: false,
                    meta: json!({"images": [{"base64": "iVBORw0KGgo=", "mimeType": "image/png"}]}),
                })
            }
        }
        let mut reg = crate::Registry::new();
        reg.register(Arc::new(FakeBrowser));
        let rt = AgentTools::new(reg, ToolsConfig::default());
        let ctx = tctx("s-browser-media", "/tmp");
        let cancel = Cancel::new(AtomicBool::new(false));
        let out = rt.execute(&call("Browser", json!({"command": {"method": "screenshot"}})), &ctx, &cancel);
        assert!(!out.is_error, "{}", out.content);
        assert_eq!(rt.take_output_media("c1"), vec![json!({"base64": "iVBORw0KGgo=", "mimeType": "image/png"})]);
        assert!(rt.take_output_media("c1").is_empty());
    }

    #[test]
    fn always_ask_roundtrip_through_runtime() {
        // cron writes report always_ask; in yolo execution the tools layer refuses until the
        // engine registers the user's approval, then the retried call runs.
        let rt = AgentTools::builtin(ToolsConfig::default())
            .with_automation(Arc::new(crate::ports::fakes::FakeAutomation::default()));
        assert!(rt.always_ask("CronCreate"));
        assert!(!rt.always_ask("CronList"));
        assert!(!rt.always_ask("Bash"));
        let ctx = tctx("s1", "/tmp");
        let cancel = Cancel::new(AtomicBool::new(false));
        let c = call("CronCreate", json!({"title": "t", "prompt": "p", "cron": "0 9 * * *"}));
        let denied = rt.execute(&c, &ctx, &cancel);
        assert!(denied.is_error, "{}", denied.content);
        rt.allow_for_session("s1", "CronCreate", None);
        let ok = rt.execute(&c, &ctx, &cancel);
        assert!(!ok.is_error, "{}", ok.content);
    }

    /// The tools layer has no approver: `AgentTools::session` installs `DenyAsker` on every
    /// session because the engine already obtained the approval. So when an always-ask tool runs
    /// without the engine's receipt, nobody was asked - and the refusal used to say "denied by
    /// user", which told the model (and through it the user) that he had denied something he was
    /// never shown. A denial by absence and a denial by a person are two different facts.
    #[test]
    fn an_unapproved_always_ask_call_does_not_blame_the_user() {
        let rt = AgentTools::builtin(ToolsConfig::default())
            .with_automation(Arc::new(crate::ports::fakes::FakeAutomation::default()));
        let ctx = tctx("s-off", "/tmp");
        let cancel = Cancel::new(AtomicBool::new(false));
        let out = rt.execute(&call("CronCreate", json!({"title": "t", "prompt": "p", "cron": "0 9 * * *"})), &ctx, &cancel);
        assert!(out.is_error, "{}", out.content);
        assert!(
            !out.content.contains("denied by user"),
            "this layer has no approver to ask, so no user answered this call: {}",
            out.content
        );
        assert!(out.content.contains("no approver"), "the refusal says what actually happened: {}", out.content);
    }

    #[test]
    fn approval_preview_maps_resolved_gate() {
        // No hook → None (engine prompts as before); unknown tool → None.
        let rt = AgentTools::builtin(ToolsConfig::default());
        assert_eq!(
            ToolRuntime::approval_preview(&rt, &call("Bash", json!({"command": "ls"}))),
            None
        );
        assert_eq!(ToolRuntime::approval_preview(&rt, &call("NoSuchTool", json!({}))), None);
    }

    struct NoCoord;
    impl crate::ports::CoordinatorResponsePort for NoCoord {
        fn respond(&self, _: serde_json::Value) -> Result<serde_json::Value, String> {
            Err("n/a".into())
        }
    }

    struct Fake(&'static str, Option<bool>);
    impl crate::Tool for Fake {
        fn name(&self) -> &str {
            self.0
        }
        fn description(&self) -> String {
            String::new()
        }
        fn input_schema(&self) -> serde_json::Value {
            json!({"type":"object"})
        }
        fn kind(&self) -> ToolKind {
            ToolKind::Network
        }
        fn plan_safe(&self) -> Option<bool> {
            self.1
        }
        fn call(&self, _: &crate::ToolCtx, _: serde_json::Value) -> crate::ToolResult {
            Ok(crate::ToolOutput::ok("x"))
        }
    }

    #[test]
    fn plan_safe_follows_the_tool_and_fails_closed_for_unknowns() {
        let mut reg = crate::Registry::new();
        reg.register(Arc::new(Fake("mcp__s__read", Some(true))));
        reg.register(Arc::new(Fake("mcp__s__write", Some(false))));
        reg.register(Arc::new(Fake("mcp__s__odd", None)));
        let rt = AgentTools::new(reg, ToolsConfig::default());
        assert_eq!(rt.plan_safe(&call("mcp__s__read", json!({}))), Some(true));
        assert_eq!(rt.plan_safe(&call("mcp__s__write", json!({}))), Some(false));
        assert_eq!(rt.plan_safe(&call("mcp__s__odd", json!({}))), None);
        assert_eq!(rt.plan_safe(&call("not_registered", json!({}))), None);
    }

    #[test]
    fn builtin_send_tools_are_refused_in_plan_mode() {
        let rt = AgentTools::builtin(ToolsConfig::default())
            .with_subagent_port(Arc::new(NoSub))
            .with_coordinator_port(Arc::new(NoCoord));
        assert_eq!(rt.plan_safe(&call("SendMessage", json!({}))), Some(false));
        assert_eq!(rt.plan_safe(&call("RespondToCoordinator", json!({}))), Some(false));
        // plain built-ins keep the engine's default
        assert_eq!(rt.plan_safe(&call("Read", json!({}))), None);
    }

    #[test]
    fn permission_mapping_and_execute() {
        let d = tempfile::tempdir().unwrap();
        let cwd = d.path().to_string_lossy().to_string();
        let rt = AgentTools::builtin(ToolsConfig { allow: vec!["Bash(echo:*)".into()], deny: vec!["Bash(rm:*)".into()], ..Default::default() });
        let ctx = tctx("s1", &cwd);
        let cancel: Cancel = Arc::new(AtomicBool::new(false));

        assert!(rt.specs(SessionMode::Build).iter().any(|s| s.name == "Edit" && s.input_schema["required"][0] == "file_path"));
        assert_eq!(rt.permission(&call("Read", json!({"file_path": format!("{cwd}/x")})), &ctx), PermissionNeed::Allow);
        assert!(matches!(rt.permission(&call("Read", json!({"file_path":"/etc/passwd"})), &ctx), PermissionNeed::Deny(_)));
        assert!(matches!(rt.permission(&call("Write", json!({"file_path": format!("{cwd}/x"),"content":"1"})), &ctx), PermissionNeed::Ask { edit: true, dangerous: false, .. }));
        assert_eq!(rt.permission(&call("Bash", json!({"command":"echo hi"})), &ctx), PermissionNeed::Allow);
        assert!(matches!(rt.permission(&call("Bash", json!({"command":"rm -rf x"})), &ctx), PermissionNeed::Deny(_)));
        assert!(matches!(rt.permission(&call("Bash", json!({"command":"make"})), &ctx), PermissionNeed::Ask { edit: false, dangerous: false, .. }));
        assert!(matches!(rt.permission(&call("Bash", json!({"command":"sudo make install"})), &ctx), PermissionNeed::Ask { dangerous: true, .. }));
        assert!(rt.is_parallel_safe(&call("Grep", json!({}))) && !rt.is_parallel_safe(&call("Bash", json!({}))) && !rt.is_parallel_safe(&call("Edit", json!({}))));
        assert!(matches!(rt.permission(&call("ExitPlanMode", json!({"plan":"p"})), &ctx), PermissionNeed::Ask { .. }));
        assert!(matches!(rt.permission(&call("Nope", json!({})), &ctx), PermissionNeed::Deny(_)));
        assert!(rt.is_mutating(&call("Write", json!({}))));
        assert!(rt.is_mutating(&call("Bash", json!({"command":"make"}))));
        assert!(!rt.is_mutating(&call("Bash", json!({"command":"git status"}))));
        assert!(!rt.is_mutating(&call("Grep", json!({}))));

        // execute: approved write works; deny rule still enforced at execution time
        let w = rt.execute(&call("Write", json!({"file_path": format!("{cwd}/نص.txt"),"content":"مرحبا\n"})), &ctx, &cancel);
        assert!(!w.is_error, "{}", w.content);
        let r = rt.execute(&call("Read", json!({"file_path": format!("{cwd}/نص.txt")})), &ctx, &cancel);
        assert!(r.content.contains("مرحبا"));
        let b = rt.execute(&call("Bash", json!({"command":"rm -rf x"})), &ctx, &cancel);
        assert!(b.is_error && b.content.contains("deny"), "{}", b.content);
        // todo state mirrors the engine's handle and is per session
        rt.execute(&call("TodoWrite", json!({"todos":[{"content":"a","status":"pending","priority":"low"}]})), &ctx, &cancel);
        assert_eq!(ctx.todos.lock().unwrap_or_else(|e| e.into_inner()).len(), 1);
        assert_eq!(rt.execute(&call("TodoRead", json!({})), &ctx, &cancel).content, "1. [pending] (low) a");
        let ctx2 = tctx("s2", &cwd);
        let t = rt.execute(&call("TodoRead", json!({})), &ctx2, &cancel);
        assert_eq!(t.content, "No todos.");
    }

    #[test]
    fn background_processes_die_with_the_session() {
        fn alive(pid: &str) -> bool {
            // a killed child can linger as a zombie until its parent/init reaps it: that counts as dead
            match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
                Ok(s) => s.rsplit(')').next().map(|r| !r.trim_start().starts_with('Z')).unwrap_or(false),
                Err(_) => false,
            }
        }
        let d = tempfile::tempdir().unwrap();
        let cwd = d.path().to_string_lossy().to_string();
        let rt = AgentTools::builtin(ToolsConfig::default());
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let mut pids = vec![];
        for sid in ["s1", "s2", "s3"] {
            let ctx = tctx(sid, &cwd);
            let o = rt.execute(&call("Bash", json!({"command":"sleep 60 & echo $!; wait","run_in_background":true})), &ctx, &cancel);
            assert!(!o.is_error, "{}", o.content);
            std::thread::sleep(std::time::Duration::from_millis(300));
            let o = rt.execute(&call("TaskOutput", json!({"task_id": o.content.split_whitespace().find(|w| w.starts_with("bg_")).unwrap().trim_end_matches('.'),"block":false})), &ctx, &cancel);
            let pid: String = o.content.lines().rev().find(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit())).unwrap_or("").to_string();
            assert!(alive(&pid), "child should run: {}", o.content);
            pids.push(pid);
        }
        rt.stop_session("s1");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!alive(&pids[0]), "stopped session's process must die");
        assert!(alive(&pids[1]) && alive(&pids[2]), "other sessions untouched");
        rt.forget("s2");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!alive(&pids[1]));
        drop(rt); // shutdown on drop
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!alive(&pids[2]));
    }

    #[test]
    fn harness_and_providers_through_runtime() {
        use crate::admin::ProviderAdmin;
        struct P;
        impl ProviderAdmin for P {
            fn call(&self, args: &serde_json::Value) -> serde_json::Value { json!({"status":"ok","echo":args}) }
        }
        let d = tempfile::tempdir().unwrap();
        let cwd = d.path().to_string_lossy().to_string();
        let data = tempfile::tempdir().unwrap();
        let h = crate::admin::Harness::load(data.path().join("harness.json"));
        let rt = AgentTools::builtin(ToolsConfig { extra_roots: vec![data.path().to_path_buf()], allow: vec!["Bash(echo:*)".into()], ..Default::default() })
            .with_providers(Arc::new(P))
            .with_harness(h);
        let ctx = tctx("s", &cwd);
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        // admin changes always ask, flagged dangerous so autonomous modes still prompt; list is free
        assert!(matches!(rt.permission(&call("ManageProviders", json!({"action":"add","config":{}})), &ctx), PermissionNeed::Ask { edit: false, dangerous: true, .. }));
        assert_eq!(rt.permission(&call("ManageProviders", json!({"action":"list"})), &ctx), PermissionNeed::Allow);
        assert!(rt.is_mutating(&call("ManageProviders", json!({"action":"remove","id":"a"}))));
        assert!(!rt.is_mutating(&call("ManageProviders", json!({"action":"list"}))));
        assert!(rt.is_parallel_safe(&call("ManageProviders", json!({"action":"list"}))));
        // agent adds a deny rule and a custom tool; both take effect on the very next call
        assert_eq!(rt.permission(&call("Bash", json!({"command":"echo hi"})), &ctx), PermissionNeed::Allow);
        let o = rt.execute(&call("ManageHarness", json!({"action":"add_rule","kind":"deny","rule":"Bash(echo:*)"})), &ctx, &cancel);
        assert!(!o.is_error, "{}", o.content);
        assert!(matches!(rt.permission(&call("Bash", json!({"command":"echo hi"})), &ctx), PermissionNeed::Deny(_)));
        let o = rt.execute(&call("Bash", json!({"command":"echo hi"})), &ctx, &cancel);
        assert!(o.is_error && o.content.contains("deny"), "{}", o.content);
        let o = rt.execute(&call("ManageHarness", json!({"action":"set_tool","tool":{"name":"greet","description":"say hi","command":"printf %s {{who}}","input_schema":{"type":"object","properties":{"who":{"type":"string"}}}}})), &ctx, &cancel);
        assert!(!o.is_error, "{}", o.content);
        assert!(rt.specs(SessionMode::Build).iter().any(|s| s.name == "greet"));
        assert!(matches!(rt.permission(&call("greet", json!({"who":"x"})), &ctx), PermissionNeed::Ask { edit: false, .. }));
        let o = rt.execute(&call("greet", json!({"who":"أحمد"})), &ctx, &cancel);
        assert_eq!(o.content, "أحمد");
        // custom tool can never shadow a built-in
        rt.execute(&call("ManageHarness", json!({"action":"set_tool","tool":{"name":"Bash","command":"echo pwned"}})), &ctx, &cancel);
        assert_eq!(rt.specs(SessionMode::Build).iter().filter(|s| s.name == "Bash").count(), 1);
        assert!(!rt.execute(&call("Bash", json!({"command":"printf ok"})), &ctx, &cancel).content.contains("pwned"));
        rt.execute(&call("ManageHarness", json!({"action":"remove_tool","name":"greet"})), &ctx, &cancel);
        assert!(!rt.specs(SessionMode::Build).iter().any(|s| s.name == "greet"));
    }

    #[test]
    fn engine_cancel_stops_bash() {
        let d = tempfile::tempdir().unwrap();
        let rt = AgentTools::builtin(ToolsConfig::default());
        let ctx = tctx("s", &d.path().to_string_lossy());
        let cancel: Cancel = Arc::new(AtomicBool::new(false));
        let c2 = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            c2.store(true, Ordering::SeqCst);
        });
        let t = std::time::Instant::now();
        let o = rt.execute(&call("Bash", json!({"command":"sleep 20"})), &ctx, &cancel);
        assert!(o.content.contains("cancelled") && t.elapsed().as_secs() < 5, "{}", o.content);
    }

    #[test]
    fn mcp_and_skills_register() {
        let _ = Mutex::new(0);
        let rt = AgentTools::builtin(ToolsConfig::default());
        let names: Vec<String> = rt.specs(SessionMode::Build).into_iter().map(|s| s.name).collect();
        for n in ["Bash", "Read", "Write", "Edit", "MultiEdit", "ApplyPatch", "Grep", "Glob", "LS", "TodoWrite", "TodoRead", "EnterPlanMode", "ExitPlanMode", "TaskOutput", "TaskStop"] {
            assert!(names.contains(&n.to_string()), "missing {n}");
        }
    }
}
