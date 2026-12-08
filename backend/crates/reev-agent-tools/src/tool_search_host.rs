//! The seam that turns the ported deferred-loading mechanism on.
//!
//! `deferred.rs` owns the mechanism (mode resolution, which tools defer, the announcement, the
//! `DeferredToolCall` boundary) and `catalog.rs` owns the `ToolSearch` tool. Neither reaches into a
//! registry, and nothing in this tree called them. This module is the wiring: it reads the live
//! registry into the exposure rows the mechanism wants, resolves the mode once, registers the two
//! control entries, and points `Registry::set_tool_search` at the catalog so a `DeferredToolCall`
//! resolves at the dispatch boundary.
//!
//! ## The surface, and why it stays still
//!
//! The tool block the model is sent is whatever `ToolRuntime::specs` returns, and
//! `Engine::effective_tools` freezes that per session so the provider's prompt cache hits on every
//! step after the first. Deferral must not become a second writer of that block. It does not: the
//! advertised set is a pure function of (registry contents, mode resolved at build time). A
//! discovery is not an input to it. `ToolSearch` answers with the names of deferred tools and the
//! model calls them through `DeferredToolCall`, which the registry unwraps before dispatch, so a
//! discovered tool never joins the tool block and the block never changes mid-session.
//!
//! ## One rule for both surfaces
//!
//! A tool is either in the block or in the catalog, never both and never neither:
//! `deferred = a contract tool outside `simple::CORE`` (plus MCP tools, which the reference always
//! defers). That is the same cut `Registry::model_definitions` already made once `ToolSearch` was
//! registered, so the two cannot drift apart.

use crate::deferred::{self, ExposureRow, ResolvedMode, ToolSearchCapability, ToolSearchMode};
use crate::ports::{ToolSearchCandidate, ToolSearchCatalog};
use crate::{simple, Registry};
use std::collections::HashSet;
use serde_json::Value;
use std::sync::{Arc, RwLock};

/// What a host decides once, when it builds the tool layer.
#[derive(Debug, Clone, Copy)]
pub struct ToolSearchConfig {
    /// Requested mode. `Auto` (the default) resolves to `Local` in this tree: there is no
    /// provider-native tool-search adapter, so `protocol_supported` stays false.
    pub mode: ToolSearchMode,
    /// Model capabilities the resolution reads.
    pub caps: ToolSearchCapability,
}

impl Default for ToolSearchConfig {
    fn default() -> Self {
        Self {
            mode: ToolSearchMode::Auto,
            caps: ToolSearchCapability { protocol_supported: false, default_enabled: false, supports_tool_call: true },
        }
    }
}

impl ToolSearchConfig {
    /// The pre-deferral behaviour: every registered tool in the tool block.
    pub fn off() -> Self {
        Self { mode: ToolSearchMode::Off, ..Default::default() }
    }
}

/// `mcp__server__tool` -> `(server, tool)`; `None` for a local tool name.
fn mcp_presentation(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("mcp__")?;
    let idx = rest.find("__")?;
    let (server, tool) = rest.split_at(idx);
    let tool = &tool[2..];
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some((server.to_string(), tool.to_string()))
}

/// One row per registered tool, in the shape `deferred::is_deferred_tool` reads.
pub fn exposure_rows(reg: &Registry) -> Vec<ExposureRow> {
    reg.names()
        .into_iter()
        .map(|name| {
            let Some(tool) = reg.get(&name) else { return ExposureRow { name, ..Default::default() } };
            let contract = crate::contract::get(&name);
            ExposureRow {
                description: contract
                    .and_then(|c| c.meta.get("description").and_then(|d| d.as_str()).map(str::to_string))
                    .or_else(|| Some(tool.description())),
                aliases: Vec::new(),
                search_hint: simple::find(&name).map(|st| st.guidance.chars().take(160).collect()),
                provider_native: tool.provider_native(),
                always_load: contract.map(|c| c.flag("alwaysLoad")).unwrap_or(false),
                // REEV's resident set is `simple::CORE`. The reference's `shouldDefer` flag marks 33
                // of the 52 contracts, TodoWrite/WebFetch/js among them, which this tree keeps
                // resident on purpose (see simple.rs). Deferring is therefore "a contract tool
                // outside CORE" - the same cut `model_definitions` makes - and MCP tools, which the
                // reference always defers.
                should_defer: contract.is_some() && !simple::is_core(&name),
                mcp_presentation: mcp_presentation(&name),
                name,
            }
        })
        .collect()
}

/// The live catalog `ToolSearch` searches and `DeferredToolCall` resolves against. Rows are
/// recomputed from the registry (a tool registered later - an MCP pin released, a harness tool -
/// is discoverable on the next read); the mode is resolved once and never moves.
pub struct RegistryCatalog {
    caps: ToolSearchCapability,
    mode: ResolvedMode,
    rows: RwLock<Vec<ToolSearchCandidate>>,
    /// Canonical input schema per tool, refreshed with the rows. Local mode hands the model the
    /// schema in the discovery result: it has no provider-side `tool_reference` expansion, so this
    /// is the only place a tool it was never sent can describe its parameters.
    schemas: RwLock<std::collections::HashMap<String, Value>>,
    /// Tools the model has already loaded through `DeferredToolCall`. A loaded tool leaves the
    /// catalog: it is registered and callable directly, and keeping the row would let
    /// `select:<name>` hand it straight back on the next search, which is the loop this set exists
    /// to stop.
    loaded: RwLock<HashSet<String>>,
}

impl RegistryCatalog {
    pub fn new(caps: ToolSearchCapability) -> Self {
        Self {
            caps,
            mode: ResolvedMode::Local,
            rows: RwLock::new(Vec::new()),
            schemas: RwLock::new(std::collections::HashMap::new()),
            loaded: RwLock::new(HashSet::new()),
        }
    }

    /// Recompute the rows from the registry and return the names the tool block must not
    /// advertise. Deterministic in the registry contents: the same registry always yields the
    /// same set, which is what keeps the block byte-stable across steps.
    pub fn refresh(&self, reg: &Registry) -> HashSet<String> {
        let rows = exposure_rows(reg);
        let res = deferred::resolve_tool_search_catalog(self.caps, ToolSearchMode::Local, &rows, &HashSet::new());
        let deferred: HashSet<String> = res.deferred.iter().cloned().collect();
        let mut schemas = std::collections::HashMap::new();
        for name in reg.names() {
            if let Some(t) = reg.get(&name) {
                schemas.insert(name, t.input_schema());
            }
        }
        *self.schemas.write().unwrap_or_else(|e| e.into_inner()) = schemas;
        let mut slot = self.rows.write().unwrap_or_else(|e| e.into_inner());
        *slot = res.catalog;
        deferred
    }

    pub fn mode(&self) -> ResolvedMode {
        self.mode
    }

    /// Whether the path is on (the mode is resolved once, at construction).
    pub fn enabled(&self) -> bool {
        self.mode != ResolvedMode::Off
    }

    pub fn candidates(&self) -> Vec<ToolSearchCandidate> {
        let loaded = self.loaded.read().unwrap_or_else(|e| e.into_inner()).clone();
        self.rows
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|r| !loaded.contains(&r.name))
            .cloned()
            .collect()
    }
}

impl ToolSearchCatalog for RegistryCatalog {
    fn enabled(&self) -> bool {
        self.mode != ResolvedMode::Off
    }
    fn catalog(&self) -> Vec<ToolSearchCandidate> {
        self.candidates()
    }
    fn schema(&self, name: &str) -> Option<Value> {
        self.schemas.read().unwrap_or_else(|e| e.into_inner()).get(name).cloned()
    }
    fn mark_loaded(&self, name: &str) {
        self.loaded.write().unwrap_or_else(|e| e.into_inner()).insert(name.to_string());
    }
}

/// Wire the deferred path into `registry`. `None` means the path stays off - the mode resolved to
/// `Off`, this tree has no adapter for the resolved mode, or nothing in this registry defers - and
/// the tool block is then exactly what it was before.
pub fn enable(registry: &mut Registry, cfg: &ToolSearchConfig) -> Option<Arc<RegistryCatalog>> {
    // `DeferredToolCall` is registered unconditionally, the way the reference's `builtInTools` array
    // carries `deferredToolCallEntry` outside any search setting. It is the boundary a deferred call
    // goes through; with search off there is simply nothing deferred to resolve, and a call answers
    // with the reference's own "not available for this request" rejection. Registering it only when
    // the setting is on made the block the model was sent omit a tool the reference offers, which is
    // the difference between a tool that answers and a tool that does not exist. `ToolSearch` is the
    // discovery control and stays behind the setting, as it is in the reference.
    registry.register(Arc::new(deferred::DeferredToolCall));
    if cfg.mode == ToolSearchMode::Off {
        return None;
    }
    // Both control entries have to be rows before the catalog resolves: the resolution needs to see
    // ToolSearch (the control) and, in Local mode, DeferredToolCall (the boundary).
    let mut rows = exposure_rows(registry);
    for name in [deferred::TOOL_SEARCH_NAME, deferred::DEFERRED_TOOL_CALL_NAME] {
        rows.push(ExposureRow { name: name.to_string(), ..Default::default() });
    }
    let res = deferred::resolve_tool_search_catalog(cfg.caps, cfg.mode, &rows, &HashSet::new());
    if res.mode != ResolvedMode::Local {
        log::info!("deferred tools: resolved mode {:?} is not wired in this tree ({:?})", res.mode, res.reason);
        return None;
    }
    if !res.enabled {
        log::info!("deferred tools: not enabled ({:?})", res.reason);
        return None;
    }
    let catalog = Arc::new(RegistryCatalog::new(cfg.caps));
    let _ = catalog.refresh(registry);
    registry.register(Arc::new(crate::catalog::ToolSearch::new(catalog.clone())));
    registry.set_tool_search(Some((catalog.clone(), ResolvedMode::Local)));
    log::info!("deferred tools: {} deferred, {} advertised", res.deferred.len(), registry.names().len() - res.deferred.len());
    Some(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{AgentTools, ToolsConfig};
    use crate::{Tool, ToolCtx, ToolKind, ToolOutput, ToolResult};
    use reev_agent_core::traits::ToolRuntime;
    use reev_agent_core::types::{Cancel, Mode, ToolCall, ToolSpec};
    use serde_json::{json, Value};
    use std::sync::atomic::AtomicBool;

    /// A registered tool that presents its contract verbatim - the surface the host's contract
    /// tools present to the model.
    struct ContractTool(&'static str, bool);

    impl Tool for ContractTool {
        fn name(&self) -> &str {
            self.0
        }
        fn description(&self) -> String {
            crate::contract::get(self.0).map(|c| c.provider_description()).unwrap_or_default()
        }
        fn input_schema(&self) -> Value {
            crate::contract::get(self.0).map(|c| c.input_schema.clone()).unwrap_or_else(|| json!({"type": "object"}))
        }
        fn kind(&self) -> ToolKind {
            ToolKind::Read
        }
        fn call(&self, _ctx: &ToolCtx, _input: Value) -> ToolResult {
            Ok(ToolOutput::ok(format!("{} ran", self.0)))
        }
        fn always_ask(&self) -> bool {
            self.1
        }
    }

    /// The builtin set plus one tool per contract the host registers outside `simple::CORE`: the
    /// same registry for the before and the after measurement.
    pub(super) fn host_like_registry() -> Registry {
        let mut reg = Registry::with_builtin();
        for c in crate::contract::all() {
            if simple::is_core(&c.name) || c.name == deferred::TOOL_SEARCH_NAME || c.name == deferred::DEFERRED_TOOL_CALL_NAME {
                continue;
            }
            if reg.get(&c.name).is_none() {
                reg.register(Arc::new(ContractTool(Box::leak(c.name.clone().into_boxed_str()), c.name == "CreateWorkflow")));
            }
        }
        reg
    }

    fn bytes(specs: &[ToolSpec]) -> usize {
        serde_json::to_string(specs).unwrap().len()
    }

    pub(super) fn ctx() -> reev_agent_core::traits::ToolContext {
        reev_agent_core::traits::ToolContext {
            subagents: None,
            input: None,
            turn_id: "t1".into(),
            session_id: "s1".into(),
            cwd: "/tmp".into(),
            mode: reev_agent_core::types::Mode::Yolo,
            todos: Arc::new(std::sync::Mutex::new(vec![])),
            session_kind: reev_agent_core::types::SessionKind::Main,
        }
    }

    fn names(specs: &[ToolSpec]) -> Vec<String> {
        specs.iter().map(|s| s.name.clone()).collect()
    }

    /// The whole justification, measured on one registry: what the model is sent with the path off
    /// and with it on. `cargo test -p reev-agent-tools measurement -- --nocapture` prints it.
    #[test]
    fn measurement_deferral_off_versus_on() {
        let off = AgentTools::new(host_like_registry(), ToolsConfig { tool_search: ToolSearchConfig::off(), ..Default::default() });
        let on = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let a = ToolRuntime::specs(&off, Mode::Build);
        let b = ToolRuntime::specs(&on, Mode::Build);
        println!("MEASURE off: {} tools, {} bytes", a.len(), bytes(&a));
        println!("MEASURE on:  {} tools, {} bytes", b.len(), bytes(&b));
        assert!(b.len() < a.len(), "deferral must shrink the block");
        assert!(bytes(&b) < bytes(&a), "deferral must shrink the bytes");
        assert!(names(&a).contains(&"CreateWorkflow".to_string()));
        assert!(!names(&b).contains(&"CreateWorkflow".to_string()), "a deferred tool is not sent");
        assert!(names(&b).contains(&"ToolSearch".to_string()));
        assert!(names(&b).contains(&"DeferredToolCall".to_string()));
        // every registered tool is on exactly one side of the line
        let advertised: HashSet<String> = names(&b).into_iter().collect();
        for name in on.registry().names() {
            let discoverable = on.tool_search_catalog().unwrap().candidates().iter().any(|c| c.name == name && c.deferred);
            assert!(advertised.contains(&name) || discoverable, "{name} is neither advertised nor discoverable");
        }
    }

    /// Constraint 1: the block is byte-identical between steps, and a discovery does not move it.
    #[test]
    fn surface_is_stable_across_steps_and_discovery() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let first = ToolRuntime::specs(&rt, Mode::Build);
        let second = ToolRuntime::specs(&rt, Mode::Build);
        assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&second).unwrap());

        // the model discovers a tool it was not sent...
        let ctx = ctx();
        let cancel = Cancel::new(AtomicBool::new(false));
        let found = rt.execute(&ToolCall { id: "c1".into(), name: "ToolSearch".into(), input: json!({"query": "select:CreateWorkflow"}) }, &ctx, &cancel);
        assert!(!found.is_error, "{}", found.content);
        assert!(found.content.contains("CreateWorkflow"), "{}", found.content);

        // ...and the block it is sent on the next step is byte-for-byte the same.
        let third = ToolRuntime::specs(&rt, Mode::Build);
        assert_eq!(serde_json::to_string(&first).unwrap(), serde_json::to_string(&third).unwrap());
        assert!(!names(&third).contains(&"CreateWorkflow".to_string()), "discovery never adds a tool to the block");
    }

    /// Constraint 2: a tool that was not sent is reachable - search for it, then call it.
    #[test]
    fn deferred_tool_is_reachable_end_to_end() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let ctx = ctx();
        let cancel = Cancel::new(AtomicBool::new(false));
        assert!(!names(&ToolRuntime::specs(&rt, Mode::Build)).contains(&"ListSavedWorkflows".to_string()));

        let found = rt.execute(&ToolCall { id: "c1".into(), name: "ToolSearch".into(), input: json!({"query": "select:ListSavedWorkflows"}) }, &ctx, &cancel);
        assert!(!found.is_error, "{}", found.content);
        assert!(found.content.contains("ListSavedWorkflows"), "{}", found.content);

        let out = rt.execute(
            &ToolCall { id: "c2".into(), name: "DeferredToolCall".into(), input: json!({"name": "ListSavedWorkflows", "input": {}}) },
            &ctx,
            &cancel,
        );
        assert!(!out.is_error, "deferred call must dispatch to the target: {}", out.content);
        assert!(out.content.contains("ListSavedWorkflows ran"), "{}", out.content);
    }

    /// The engine's permission answer is the TARGET's, not the wrapper's: a deferred write tool
    /// asks like a write tool, and a deferred unknown name is refused by the resolver.
    #[test]
    fn wrapper_resolves_to_the_target_for_permissions() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let ctx = ctx();
        let wrapper = ToolCall { id: "c1".into(), name: "DeferredToolCall".into(), input: json!({"name": "CreateWorkflow", "input": {}}) };
        assert!(!rt.is_mutating(&wrapper), "CreateWorkflow is a read: the wrapper must not be judged by its own kind");
        let unknown = ToolCall { id: "c2".into(), name: "DeferredToolCall".into(), input: json!({"name": "NoSuchTool", "input": {}}) };
        let cancel = Cancel::new(AtomicBool::new(false));
        let out = rt.execute(&unknown, &ctx, &cancel);
        assert!(out.is_error);
        assert!(out.content.contains("NoSuchTool"), "the resolver names what was asked for: {}", out.content);
    }

    /// The send class belongs to the tool that will run: the taint rule and plan mode both key on
    /// it, and a deferred send tool must not fall out of either because of its wrapper's name.
    #[test]
    fn send_class_resolves_the_wrapper() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let w = |n: &str| ToolCall { id: "c".into(), name: "DeferredToolCall".into(), input: json!({"name": n, "input": {}}) };
        assert!(rt.send_class(&w("SendMessage")), "a deferred send tool is still send class");
        assert!(!rt.send_class(&w("ListSavedWorkflows")));
        assert!(!rt.send_class(&w("NoSuchTool")));
        assert!(rt.send_class(&ToolCall { id: "c".into(), name: "SendMessage".into(), input: json!({}) }));
    }

    /// Constraint 3: a discovery that finds nothing is an error that names the query.
    #[test]
    fn failed_discovery_names_the_query() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let ctx = ctx();
        let cancel = Cancel::new(AtomicBool::new(false));
        let out = rt.execute(&ToolCall { id: "c1".into(), name: "ToolSearch".into(), input: json!({"query": "zzzqqq"}) }, &ctx, &cancel);
        assert!(out.is_error, "an empty discovery is a failure, not an empty result");
        assert!(out.content.contains("zzzqqq"), "{}", out.content);
    }
}

#[cfg(test)]
mod schema_cost {
    use super::tests::*;
    use super::*;
    use crate::runtime::{AgentTools, ToolsConfig};
    use reev_agent_core::traits::ToolRuntime;
    use reev_agent_core::types::{Cancel, ToolCall};
    use serde_json::json;
    use std::sync::atomic::AtomicBool;

    /// What the schema in the discovery result costs, and what it buys: the same name answered as a
    /// free-text match (names only) and as a `select:` (names + schema), plus the corrective error a
    /// call built without the schema comes back with.
    #[test]
    fn discovery_schema_cost_and_what_it_saves() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let ctx = ctx();
        let cancel = Cancel::new(AtomicBool::new(false));
        let search = |q: &str| {
            rt.execute(&ToolCall { id: "c".into(), name: "ToolSearch".into(), input: json!({"query": q}) }, &ctx, &cancel)
        };
        let names_only = search("ListSavedWorkflows");
        let with_schema = search("select:ListSavedWorkflows");
        assert!(!with_schema.is_error, "{}", with_schema.content);
        assert!(with_schema.content.contains("input schema"), "{}", with_schema.content);
        assert!(with_schema.content.contains("\"type\""), "{}", with_schema.content);

        let cf_schema = search("select:CreateWorkflow");
        // A tool whose input is not obvious: what a guessed call costs when the model has no schema.
        // The guessed call is made last on purpose: a DeferredToolCall records the load even when the
        // target then refuses, so asking for the schema after it would answer "already loaded".
        let guessed = rt.execute(
            &ToolCall { id: "c".into(), name: "DeferredToolCall".into(), input: json!({"name": "CreateWorkflow", "input": {}}) },
            &ctx,
            &cancel,
        );
        assert!(guessed.is_error, "CreateWorkflow is always-ask and this context has no approver: {}", guessed.content);
        println!(
            "MEASURE discovery names-only: {} bytes | with schema: {} bytes (+{}) | guessed-call error: {} bytes",
            names_only.content.len(),
            with_schema.content.len(),
            with_schema.content.len().saturating_sub(names_only.content.len()),
            guessed.content.len()
        );
        println!("MEASURE CreateWorkflow select answer: {} bytes", cf_schema.content.len());
        assert!(cf_schema.content.contains("required") || cf_schema.content.contains("script"), "{}", cf_schema.content);
    }

    // The catalog side of the loaded set: a loaded tool leaves the catalog, so `select:<name>` -
    // which falls back to the whole catalog when the deferred lookup misses - cannot hand it back.
    #[test]
    fn a_loaded_tool_leaves_the_catalog() {
        let cat = RegistryCatalog::new(ToolSearchConfig::default().caps);
        *cat.rows.write().unwrap_or_else(|e| e.into_inner()) = vec![ToolSearchCandidate {
            name: "CreateWorkflow".into(),
            description: None,
            search_hint: None,
            deferred: true,
            aliases: vec![],
            mcp: None,
        }];
        let first = crate::catalog::search_tools("select:CreateWorkflow", &cat.catalog(), Some(8)).names;
        assert_eq!(first, ["CreateWorkflow"]);
        cat.mark_loaded("CreateWorkflow");
        let second = crate::catalog::search_tools("select:CreateWorkflow", &cat.catalog(), Some(8)).names;
        assert!(second.is_empty(), "a loaded tool is not discoverable again: {second:?}");
    }

    // The dispatch side: the wrapper records the load, so the same question asked twice in one turn
    // answers empty the second time. Negative control: remove the mark from `Registry::execute_inner`
    // and the two answers are identical, which is the loop the engine's step budget used to bound.
    #[test]
    fn a_second_discovery_call_in_one_turn_returns_nothing() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let c = ctx();
        let cancel = Cancel::new(AtomicBool::new(false));
        let search = |q: &str| rt.execute(&ToolCall { id: "s".into(), name: "ToolSearch".into(), input: json!({"query": q}) }, &c, &cancel);
        let first = search("select:ListSavedWorkflows");
        assert!(!first.is_error, "{}", first.content);
        assert!(first.content.contains("ListSavedWorkflows"), "{}", first.content);
        let load = rt.execute(
            &ToolCall { id: "d".into(), name: "DeferredToolCall".into(), input: json!({"name": "ListSavedWorkflows", "input": {}}) },
            &c,
            &cancel,
        );
        assert!(!load.is_error, "the wrapper has to resolve for the load to be recorded: {}", load.content);
        let second = search("select:ListSavedWorkflows");
        // An empty discovery is an error that names the query (see failed_discovery_names_the_query),
        // so the second identical question is expected to come back red and empty.
        assert!(second.is_error, "the second identical discovery must find nothing: {}", second.content);
        // The empty-discovery error names the query, so the tool name appears in it by design: what
        // must be gone is the schema the first answer handed back.
        assert!(!second.content.contains("input schema"), "already loaded, so no schema is handed back again: {}", second.content);
        assert!(second.content.contains("0 of"), "the second answer offers nothing: {}", second.content);
    }
}

#[cfg(all(test, feature = "always-ask-hooks"))]
mod always_ask {
    use super::tests::*;
    use crate::runtime::{AgentTools, ToolsConfig};
    use reev_agent_core::traits::ToolRuntime;
    use reev_agent_core::types::ToolCall;
    use serde_json::json;

    /// The always-ask answer belongs to the tool that will run, not to the wrapper: otherwise a
    /// deferred tool would drop off (or onto) the always-ask list just by being deferred.
    #[test]
    fn always_ask_is_the_targets_answer() {
        let rt = AgentTools::new(host_like_registry(), ToolsConfig::default());
        let wrapper = |n: &str| ToolCall { id: "c".into(), name: "DeferredToolCall".into(), input: json!({"name": n, "input": {}}) };
        assert!(rt.always_ask_for(&wrapper("CreateWorkflow")), "a deferred always-ask tool still always asks");
        assert!(!rt.always_ask_for(&wrapper("ListSavedWorkflows")), "a deferred plain tool does not inherit the wrapper's flag");
        // an unresolved wrapper keeps the name-only answer, which fails closed
        assert!(rt.always_ask_for(&wrapper("NoSuchTool")));
        // a resident tool is unchanged
        assert!(!rt.always_ask_for(&ToolCall { id: "c".into(), name: "Read".into(), input: json!({}) }));
    }
}
/// MIRROR OF THE APP'S REGISTRATION LIST, NOT THE APP ITSELF.
///
/// `inproc.rs` in `reev-android` is where a shipped session's registry is built, and that crate
/// is not host-compilable, so this test copies its list by hand and pins what the deferred path
/// does with it. If `inproc.rs` gains or loses a tool, this mirror is stale and these assertions
/// are pinning a number that no longer describes the app: update the mirror and re-derive the
/// count. The exact names are asserted for that reason - arithmetic alone stays green when the
/// list moves but stays self-consistent.
#[cfg(test)]
mod inproc_registration_mirror {
    use super::*;
    use crate::{Registry, Tool, ToolCtx, ToolError, ToolKind, ToolResult};
    use serde_json::Value;

    /// The names `AgentTools::builtin` registers: `Registry::with_builtin()` is the same set.
    const BUILTIN: &[&str] = &[
        "ApplyPatch", "AskUserQuestion", "Bash", "CodeSearch", "Edit", "EnterPlanMode", "ExitPlanMode", "Glob", "Grep",
        "LS", "MultiEdit", "Read", "RepoMap", "TaskOutput", "TaskStop", "TodoRead", "TodoWrite", "Write",
    ];
    /// `js` is registered by `Registry::with_builtin()` only when the embedded QuickJS runtime is
    /// compiled in (lib.rs:650-653), and it is in `simple::CORE`, so it is advertised rather than
    /// deferred. Both sets below gain it in that build only: a mirror that listed it unconditionally
    /// would pin a name the plain build never registers.
    const JS: &[&str] = if cfg!(feature = "quickjs") { &["js"] } else { &[] };
    /// What `inproc.rs` registers on top of the builtin set.
    const INPROC_EXTRA: &[&str] = &[
        "SessionSearch", "Recall", "Agent", "Task", "SendMessage", "Browser", "submit_result", "escalate",
        "ResolveWorkflowQuestion", "CronCreate", "CronList", "CronUpdate", "CronDelete", "WebFetch",
        "WebSearch", "Skill", "DbQuery", "DbSchema", "DbSearch", "DbProfile", "DbRules", "DbLookup",
        "DbRelation", "DbStatus", "Doctor",
    ];
    /// Contract tools outside `simple::CORE`, i.e. the discoverable set.
    const DEFERRED: &[&str] = &[
        "CronCreate", "CronDelete", "CronList", "CronUpdate", "DbLookup", "DbProfile", "DbQuery",
        "DbRelation", "DbRules", "DbSchema", "DbSearch", "DbStatus", "ResolveWorkflowQuestion",
        "SendMessage", "Skill", "Task", "escalate", "submit_result",
    ];
    /// What the model is sent, including the two control entries the deferred path adds.
    const ADVERTISED: &[&str] = &[
        "Agent", "ApplyPatch", "AskUserQuestion", "Bash", "Browser", "CodeSearch", "DeferredToolCall", "Doctor", "Edit",
        "EnterPlanMode", "ExitPlanMode", "Glob", "Grep", "LS", "MultiEdit", "Read", "Recall", "RepoMap",
        "SessionSearch", "TaskOutput", "TaskStop", "TodoRead", "TodoWrite", "ToolSearch", "WebFetch",
        "WebSearch", "Write",
    ];
    const CONTROL: &[&str] = &["ToolSearch", "DeferredToolCall"];

    struct Named(&'static str);
    impl Tool for Named {
        fn name(&self) -> &str { self.0 }
        fn description(&self) -> String { "mirror stub: this test pins names, not implementations".into() }
        fn input_schema(&self) -> Value { serde_json::json!({"type": "object"}) }
        fn kind(&self) -> ToolKind { ToolKind::Read }
        fn call(&self, _c: &ToolCtx, _i: Value) -> ToolResult { Err(ToolError::Failed("stub".into())) }
    }

    fn sorted(mut v: Vec<String>) -> Vec<String> { v.sort(); v }

    #[test]
    fn the_production_registry_defers_exactly_these_tools() {
        let mut reg = Registry::with_builtin();
        for n in INPROC_EXTRA { reg.register(Arc::new(Named(n))); }
        let mut expected_registered: Vec<String> = BUILTIN.iter().chain(INPROC_EXTRA).chain(JS.iter()).map(|s| s.to_string()).collect();
        expected_registered.sort();
        assert_eq!(sorted(reg.names()), expected_registered,
            "inproc's registration list changed - update this mirror and re-derive the deferred count");

        let cat = enable(&mut reg, &ToolSearchConfig::default())
            .expect("the deferred path enables on the production list");
        let deferred = sorted(cat.refresh(&reg).into_iter().collect());
        assert_eq!(deferred, sorted(DEFERRED.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
            "inproc's registration list changed - update this mirror and re-derive the deferred count");

        let advertised = sorted(reg.model_definitions_excluding(&cat.refresh(&reg)).iter()
            .map(|d| d["name"].as_str().unwrap_or_default().to_string()).collect());
        assert_eq!(advertised, sorted(ADVERTISED.iter().chain(JS.iter()).map(|s| s.to_string()).collect::<Vec<_>>()),
            "the advertised set changed: the model is being sent a different block than this mirror pins");

        // Every registered tool is either advertised or deferred, and the two control entries are
        // advertised without being registered.
        let real_advertised = advertised.iter().filter(|n| !CONTROL.contains(&n.as_str())).count();
        assert_eq!(deferred.len() + real_advertised, expected_registered.len(),
            "deferred ({}) + advertised ({real_advertised}) must account for every registered tool ({})",
            deferred.len(), expected_registered.len());
    }
}
