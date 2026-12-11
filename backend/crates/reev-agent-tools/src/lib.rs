//! Agent tools runtime. Tool names/input schemas follow the zcode CLI contract
//! (`Bash`, `Read`, `Write`, `Edit`, `ApplyPatch`, `Grep`, `Glob`, `LS`, `TodoWrite`, `TodoRead`,
//! `EnterPlanMode`, `ExitPlanMode`, `Skill`, `WebFetch`, `WebSearch`, `mcp__server__tool`).
//! The `contract` module embeds the verbatim dumped contracts for the ported contract tools:
//! `Agent`/`Task`, `SendMessage`, `RespondToCoordinator`, `submit_result`, `escalate`,
//! `ResolveWorkflowQuestion`, `ToolSearch`, `ListModels`, `CronCreate/List/Update/Delete`,
//! `OffPeakCreate/List`, `ReadSessionContext`.
//!
//! Tool lifecycle (workflow tools): `Tool` has default hooks `validate_input`, `resolve_input`,
//! `apply_input_adjustments`, `call_with_adjustments`. `Registry::execute` = adapt + validate +
//! resolve BEFORE `authorize`. An engine that runs the approval hook (prepareApproval) itself
//! calls `Registry::prepare_input` ONCE, then `Registry::execute_resolved` with the resolved
//! input and the applied adjustments; it must not call `execute` after `prepare_input`.
//!
//! DOCUMENTED ASSUMPTIONS (behind `@zcode/shared`, to verify against the reference app): the
//! model picker format `providerId/modelId[$level]` and the script sentinel `/* zcode-workflow`.
//! PINNED (not ported): analyzer graph/display/model_references behind `WorkflowScriptAnalyzer`
//! (so unbound-model 9011 diagnostics need an analyzer that supplies model_references; the Rust
//! front end does not), saved-workflow store behind `SavedWorkflowFiles`, run submission behind
//! `WorkflowRunSubmitPort`. Deviations: recordReadFileStateMetadata not ported, plan_safe None,
//! skill probe is a closure on the tool.
//!
//! Synchronous by design (no async runtime, no Node): the agent core calls
//! `Registry::execute` from a worker thread / `spawn_blocking`.
pub mod output_schemas;
pub mod admin;
pub mod agent;
pub mod approval;
pub mod ask_user;
pub mod automation;
pub mod bash;
pub mod tool_store;
pub mod change_log;
pub mod catalog;
pub mod deferred;
pub mod tool_search_host;
pub mod browser;
pub mod contract;
pub mod critical;
pub mod egress;
pub mod exec_route;
pub mod fs_tools;
pub mod mailbox;
pub mod messaging;
pub mod ports;
pub mod workflow_amend;
pub mod workflow_create;
pub mod fill_host;
pub mod run_backend;
#[cfg(feature = "run-host")]
pub mod run_submit;
#[cfg(feature = "run-host")]
pub mod actor_turns;
#[cfg(feature = "run-host")]
pub mod world_reader;
pub mod workflow_amend_host;
pub mod workflow_fill;
pub mod workflow_runs;
pub mod workflow_ctl;
pub mod workflow_resume;
pub mod workflow_eval_snippet;
pub mod workflow_support;
pub mod saved_workflow_store;
pub mod saved_workflow_tools;
pub mod glob;
pub mod jsrepl;
pub mod mcp_client;
pub mod mcp_oauth_flow;
pub mod mcp_media;
pub mod mcp_remote;
pub mod mcp_sampling;
pub mod mcp_sampling_host;
pub mod patch;
pub mod repo_map;
#[cfg(feature = "session-search")]
pub mod session_search;
pub mod perm;
pub mod process_tree;
pub mod runtime;
pub mod scrub;
pub mod prefetch;
pub mod recall;
pub mod doctor;
pub mod search_fallback;
pub mod result_budget;
pub mod search_tools;
pub mod session_context;
pub mod semantic;
pub mod simple;
pub mod skill_tool;
pub mod db_tools;
pub mod streaming;
pub mod planner;
pub mod orchestrator;
pub mod todo;
pub mod web;

use perm::{Asker, Decision, Mode, Permissions};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// read/search only
    Read,
    /// modifies files
    Edit,
    /// runs subprocesses
    Exec,
    /// network access
    Network,
    /// session-local state (todo, plan mode)
    Session,
    /// changes the agent's own configuration (providers, harness): plan denies, yolo allows, every other mode asks
    Admin,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub text: String,
    pub is_error: bool,
    /// structured result (mirrors the CLI `outputSchema` of each tool)
    pub meta: Value,
}

impl ToolOutput {
    pub fn ok(text: impl Into<String>) -> Self {
        Self { text: text.into(), is_error: false, meta: Value::Null }
    }
    pub fn with_meta(mut self, meta: Value) -> Self {
        self.meta = meta;
        self
    }
    pub fn err(text: impl Into<String>) -> Self {
        Self { text: text.into(), is_error: true, meta: Value::Null }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ToolError {
    InvalidInput(String),
    PermissionDenied(String),
    NotFound(String),
    Io(String),
    Cancelled,
    /// Port / execution failure whose message is already final (mirrors the reference's CoreError
    /// text reaching the error tool_result verbatim).
    Failed(String),
}

impl std::fmt::Display for ToolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolError::InvalidInput(s) => write!(f, "invalid input: {s}"),
            ToolError::PermissionDenied(s) => write!(f, "permission denied: {s}"),
            ToolError::NotFound(s) => write!(f, "not found: {s}"),
            ToolError::Io(s) => write!(f, "io error: {s}"),
            ToolError::Cancelled => write!(f, "cancelled"),
            ToolError::Failed(s) => write!(f, "{s}"),
        }
    }
}
impl std::error::Error for ToolError {}
impl From<std::io::Error> for ToolError {
    fn from(e: std::io::Error) -> Self {
        ToolError::Io(e.to_string())
    }
}

pub type ToolResult = Result<ToolOutput, ToolError>;

#[derive(Debug, Clone, PartialEq)]
pub struct TodoItem {
    pub content: String,
    pub status: String,
    pub priority: String,
}

/// Per-session mutable state shared by every tool call.
pub struct ToolCtx {
    cwd: Mutex<PathBuf>,
    /// Bash's persistent-shell cwd after a `cd`. Kept separate from `cwd` so a `cd` inside one
    /// Bash call never moves where Read/Write/Edit/Glob/Grep resolve relative paths: file tools
    /// always resolve against the session workspace root.
    shell_cwd: Mutex<Option<PathBuf>>,
    pub perms: Permissions,
    pub read_cache: Mutex<reev_context::ReadCache>,
    /// files read in this session (edit requires a prior read; value = content hash at read time)
    pub read_files: Mutex<BTreeMap<String, u64>>,
    pub todos: Mutex<Vec<TodoItem>>,
    pub plan: Mutex<Option<String>>,
    pub turn: AtomicU32,
    pub cancel: Arc<AtomicBool>,
    pub require_read_before_edit: bool,
    pub asker: Arc<dyn Asker>,
    /// The engine's input broker for this call: the handle AskUserQuestion blocks on. `None` when no
    /// host is attached, which the tool reports as a configuration refusal rather than an answer.
    pub input: Mutex<Option<reev_agent_core::traits::InputBroker>>,
    /// session allow-list added by "always allow" answers
    pub session_allow: Mutex<HashSet<String>>,
    /// mode before EnterPlanMode
    pub prev_mode: Mutex<Option<perm::Mode>>,
    /// Live engine mode stamped from ToolContext on every call (2P tools gate on Mode::Twop).
    pub session_mode: Mutex<reev_agent_core::types::Mode>,
    /// false when an external engine owns the permission mode (EnterPlanMode/ExitPlanMode then only record state)
    pub manage_mode: bool,
    /// cancel flag of the caller (engine), checked in addition to `cancel`
    pub ext_cancel: Mutex<Option<Arc<AtomicBool>>>,
    /// Per-call facts the engine stamps before `Registry::execute` (the Rust counterpart of the
    /// reference handler's `ToolExecutionContext`: sessionId/turnId/toolCallId/trace/scope/flags).
    /// speculative read prefetch cache (delta L); Read consults it, Write/Edit write through
    pub prefetch: prefetch::Prefetch,
    pub call: Mutex<CallInfo>,
    /// rewind hook (snapshot before/after every file edit); None = no history
    pub history: Mutex<Option<Arc<dyn ports::FileHistoryPort>>>,
    /// Device anchor (Android): (app files dir, workspace root), both canonical. A resolved path
    /// under the files dir but outside the workspace is rewritten into the workspace, so absolute
    /// paths the model builds from stale session info and relative paths in a pre-workspace
    /// session both land where the Files panel and the terminal look.
    root_remap: Mutex<Option<(PathBuf, PathBuf)>>,
}

/// Canonicalize the nearest existing ancestor and re-append the missing tail (the path itself may
/// not exist yet, e.g. a Write target). Android reaches the same files dir as /data/user/0/... and
/// /data/data/... via a symlink; a lexical compare misses the other spelling (overlay-105 lesson).
pub(crate) fn canon_existing(p: &Path) -> PathBuf {
    let mut missing: Vec<std::ffi::OsString> = Vec::new();
    let mut cur = p;
    loop {
        if let Ok(c) = std::fs::canonicalize(cur) {
            let mut out = c;
            for part in missing.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match cur.file_name() {
            Some(name) => {
                missing.push(name.to_os_string());
                cur = cur.parent().unwrap_or(Path::new("/"));
            }
            None => return p.to_path_buf(),
        }
    }
}

/// Rust counterpart of the reference `ToolExecutionContext` fields the contract tools read.
/// Fields the engine cannot supply stay empty; the ported handlers treat them exactly like the
/// reference treats an absent optional context field.
#[derive(Debug, Clone, Default)]
pub struct CallInfo {
    pub session_id: String,
    pub turn_id: String,
    pub tool_call_id: String,
    pub trace_id: String,
    pub span_id: String,
    pub parent_span_id: String,
    /// TS `runtimeScope`: "main" | "subagent". Empty when unknown (fails closed).
    /// "main" | "subagent" | "workflow_actor", stamped from the engine's session kind each call. Empty when unknown
    /// (actor-only tools fail closed).
    pub session_kind: String,
    pub runtime_scope: String,
    /// True while executing a scheduled automation turn (cron writes are denied there).
    pub automation_turn: bool,
    /// True while executing an idle-time (off-peak) dispatch turn.
    pub off_peak_turn: bool,
    /// Names of the tools visible to the caller (Agent's `callerCanReadOutputFile` probes it).
    pub visible_tools: Vec<String>,
    /// `providerId/modelId` of the session model.
    pub model: Option<String>,
    pub subagent_model_override: Option<String>,
}

impl CallInfo {
    /// TS `resolveToolTraceContext(context)`.
    pub fn trace(&self) -> Value {
        json!({
            "traceId": self.trace_id,
            "spanId": self.span_id,
            "parentSpanId": self.parent_span_id,
            "sessionId": self.session_id,
            "turnId": self.turn_id,
        })
    }
    pub fn options(&self) -> ports::CallOptions {
        ports::CallOptions { model: self.model.clone(), model_override: self.subagent_model_override.clone() }
    }
}

impl ToolCtx {
    pub fn new(cwd: impl Into<PathBuf>, perms: Permissions, asker: Arc<dyn Asker>) -> Self {
        Self {
            cwd: Mutex::new(cwd.into()),
            shell_cwd: Mutex::new(None),
            perms,
            read_cache: Mutex::new(reev_context::ReadCache::new()),
            read_files: Mutex::new(BTreeMap::new()),
            todos: Mutex::new(vec![]),
            plan: Mutex::new(None),
            turn: AtomicU32::new(0),
            cancel: Arc::new(AtomicBool::new(false)),
            require_read_before_edit: true,
            asker,
            input: Mutex::new(None),
            session_allow: Mutex::new(HashSet::new()),
            prev_mode: Mutex::new(None),
            session_mode: Mutex::new(reev_agent_core::types::Mode::Build),
            manage_mode: true,
            ext_cancel: Mutex::new(None),
            prefetch: prefetch::Prefetch::new(),
            call: Mutex::new(CallInfo::default()),
            root_remap: Mutex::new(None),
            history: Mutex::new(None),
        }
    }
    /// Snapshot `paths` before they are edited (no-op without a history port; errors are ignored so an
    /// edit is never blocked by the rewind store).
    pub fn history_before(&self, paths: &[PathBuf]) {
        let h = crate::lock_recover(&self.history).clone();
        if let Some(h) = h {
            let c = crate::lock_recover(&self.call).clone();
            if !c.session_id.is_empty() {
                let _ = h.before_edit(&c.session_id, &c.turn_id, &self.cwd(), paths);
            }
        }
    }
    /// Record the after-state of `paths` once the edit is written.
    pub fn history_after(&self, paths: &[PathBuf]) {
        let h = crate::lock_recover(&self.history).clone();
        if let Some(h) = h {
            let c = crate::lock_recover(&self.call).clone();
            if !c.session_id.is_empty() {
                let _ = h.after_edit(&c.session_id, &c.turn_id, &self.cwd(), paths);
            }
        }
    }
    pub fn cwd(&self) -> PathBuf {
        crate::lock_recover(&self.cwd).clone()
    }
    pub fn set_cwd(&self, p: PathBuf) {
        *crate::lock_recover(&self.cwd) = p;
    }
    /// The cwd Bash runs in: the shell's own cwd after a `cd`, else the session root.
    pub fn shell_cwd(&self) -> PathBuf {
        crate::lock_recover(&self.shell_cwd).clone().unwrap_or_else(|| self.cwd())
    }
    /// Move only the shell's cwd (a `cd` inside Bash). File tools are unaffected.
    pub fn set_shell_cwd(&self, p: PathBuf) {
        *crate::lock_recover(&self.shell_cwd) = Some(p);
    }
    /// Register an engine-obtained approval for an `always_ask` tool, so the retried call passes
    /// the registry's downgraded yolo check. Same key shape as the registry's "always allow".
    pub fn allow_for_session(&self, tool_name: &str, target: Option<&str>) {
        crate::lock_recover(&self.session_allow).insert(format!("{tool_name}:{}", target.unwrap_or_default()));
    }
    pub fn next_turn(&self) -> u32 {
        self.turn.fetch_add(1, Ordering::SeqCst) + 1
    }
    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst) || crate::lock_recover(&self.ext_cancel).as_ref().map(|c| c.load(Ordering::SeqCst)).unwrap_or(false)
    }
    /// The device root remap, stored canonical (see `canon_existing`).
    pub fn set_root_remap(&self, from: PathBuf, to: PathBuf) {
        *crate::lock_recover(&self.root_remap) = Some((canon_existing(&from), canon_existing(&to)));
    }
    /// Resolve a (possibly relative) path against the session cwd, lexically normalised, then
    /// remapped into the workspace when it lands under the app files dir but outside it.
    pub fn resolve(&self, p: &str) -> PathBuf {
        let pb = Path::new(p);
        let joined = if pb.is_absolute() { pb.to_path_buf() } else { self.cwd().join(pb) };
        self.remap_into_workspace(perm::normalize(&joined))
    }
    /// As `resolve`, but the caller learns what happened to the path it asked for.
    ///
    /// An absolute path that would have been rewritten into the workspace is refused instead. The app
    /// files dir holds live data - the session store, `agent/harness.json`, the scheduler, the
    /// extension home - so a rewrite does not catch a stale path to a user document, it catches a real
    /// agent-owned file and lands on a same-named file in the workspace: absent, or someone else's
    /// content. A refusal is recoverable; a wrong-file write is not. A relative path is still remapped
    /// (that is the pre-workspace-resume case the remap exists for) and reports both paths, so the
    /// result can say what it did.
    pub fn resolve_reported(&self, p: &str) -> Result<ResolvedPath, RefusedPath> {
        let pb = Path::new(p);
        let absolute = pb.is_absolute();
        let joined = if absolute { pb.to_path_buf() } else { self.cwd().join(pb) };
        let n = perm::normalize(&joined);
        match self.remap_target(&n) {
            None => Ok(ResolvedPath { path: n, requested: None }),
            Some(to) if absolute => Err(RefusedPath { requested: n, would_be: to }),
            Some(to) => Ok(ResolvedPath { path: to, requested: Some(n) }),
        }
    }
    /// The same rule as the file tools, for the tools that search or patch: refuse an absolute path
    /// the workspace remap would have moved, and hand back the line that says so when it moved a
    /// relative one. A model that meets the refusal in Read and then silently gets a different file
    /// from Grep is worse off than with either behaviour on its own.
    pub fn resolve_or_refuse(&self, p: &str) -> Result<(PathBuf, Option<String>), String> {
        let r = self.resolve_reported(p).map_err(|e| e.to_string())?;
        let note = r
            .requested
            .map(|req| format!("(requested {}, resolved {})", req.display(), r.path.display()));
        Ok((r.path, note))
    }
    /// Where the workspace remap would send `n`, or `None` when the path is used as given.
    fn remap_target(&self, n: &Path) -> Option<PathBuf> {
        let pair = crate::lock_recover(&self.root_remap).clone();
        let (from, to) = pair?;
        let c = canon_existing(n);
        // <files>/gen-ui is the widget output root the prompt names ("Write widget files under <files>/gen-ui/widgets/")
        // and the one place the visualize directive resolves from. Remapped into the workspace the file was written
        // where nothing reads it. It stays a sandbox root (files_dir is one), so no new access is granted.
        if c.starts_with(from.join("gen-ui")) {
            return None;
        }
        if c.starts_with(&from) && !c.starts_with(&to) {
            if let Ok(rel) = c.strip_prefix(&from) {
                return Some(to.join(rel));
            }
        }
        None
    }
    fn remap_into_workspace(&self, n: PathBuf) -> PathBuf {
        self.remap_target(&n).unwrap_or(n)
    }
}

/// A path as the caller asked for it and as the sandbox will use it.
#[derive(Debug, Clone)]
pub struct ResolvedPath {
    pub path: PathBuf,
    /// The path the caller asked for, set only when the workspace remap moved it.
    pub requested: Option<PathBuf>,
}

/// An absolute path the workspace remap would have redirected: refused rather than followed.
#[derive(Debug, Clone)]
pub struct RefusedPath {
    pub requested: PathBuf,
    pub would_be: PathBuf,
}

impl std::fmt::Display for RefusedPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} is outside the workspace; the same file inside the workspace is {}. Re-run with that path if it is the one you meant.",
            self.requested.display(),
            self.would_be.display()
        )
    }
}

pub trait Tool: Send + Sync {
    /// The session behind `ctx` stopped or closed: release anything the tool started for it (background processes...).
    fn on_session_close(&self, _ctx: &ToolCtx) {}
    fn name(&self) -> &str;
    fn description(&self) -> String;
    /// JSON schema of the input (what is sent to the model).
    fn input_schema(&self) -> Value;
    fn kind(&self) -> ToolKind;
    /// Kind for this particular call (e.g. `list` is a read, `add` is an admin change).
    fn kind_for(&self, _input: &Value) -> ToolKind {
        self.kind()
    }
    /// Text matched by permission rules: a command for Bash, a path for file tools, a URL for web.
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("file_path").or_else(|| input.get("path")).and_then(Value::as_str).map(str::to_string)
    }
    /// Filesystem paths touched (checked against the sandbox roots).
    fn paths(&self, _ctx: &ToolCtx, _input: &Value) -> Vec<PathBuf> {
        vec![]
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult;
    /// Max output tokens before trimming; `None` uses the registry default.
    fn max_output_tokens(&self) -> Option<usize> {
        None
    }
    /// Whether the tool is advertised to the provider (TS `metadata.providerVisible`; false for
    /// compat aliases such as `Task`, which stay callable but unlisted).
    fn provider_visible(&self) -> bool {
        true
    }
    /// Plan-mode allow-list: `Some(true)` known side-effect free, `Some(false)` refuse in plan
    /// mode, `None` leave it to the engine (which fails closed for `mcp__*` and send-class tools).
    fn plan_safe(&self) -> Option<bool> {
        None
    }
    /// CONTRACT DEVIATION (owner decision, cron/off-peak hardening): the reference's `alwaysAsk`
    /// beats even the yolo passthrough. Tools returning true prompt in EVERY mode: the registry
    /// downgrades a yolo-mode Allow to Ask, so the engine must obtain approval and then register
    /// it (`ToolCtx::allow_for_session`) before the retried call passes.
    /// Provider-side tool (TS `metadata.providerNative`): never deferred, never via DeferredToolCall.
    fn provider_native(&self) -> bool {
        false
    }
    fn always_ask(&self) -> bool {
        false
    }
    /// TS `permission.askOptions.allowAlways` (`false | "session" | undefined`): what "always
    /// allow" choice the ask dialog offers. Folded into the permission request by
    /// `approval::resolve_tool_approval`.
    fn ask_allow_always(&self) -> Option<approval::AskAllowAlways> {
        None
    }
    /// TS `prepareApproval`: the tool's last word on an engine `ask` — narrow it to `proceed`
    /// or enrich it with a preview (`display`); never turns an allow into an ask. Synchronous
    /// and I/O-free like the reference hook: it inspects only the input the executor already
    /// holds. `None` = no hook (the ask is unchanged). A panic degrades to ask-without-preview
    /// (see `approval::resolve_tool_approval`).
    fn prepare_approval(&self, _input: &Value) -> Option<approval::ToolApprovalGate> {
        None
    }
    /// TS `validateInput`: checks the MODEL's input (before normalisation). Default: accept.
    fn validate_input(&self, _ctx: &ToolCtx, _input: &Value) -> Result<(), workflow_support::HandlerFailure> {
        Ok(())
    }
    /// TS `resolveInput`: normalises the input once, before the permission hook, the approval
    /// preview and the handler all read it (the only disk read of the lifecycle). Default: identity.
    fn resolve_input(&self, _ctx: &ToolCtx, input: &Value) -> Result<Value, workflow_support::HandlerFailure> {
        Ok(input.clone())
    }
    /// TS `applyInputAdjustments`: fold the user's confirmation-window edits into the resolved
    /// input. Default: no adjustments.
    fn apply_input_adjustments(
        &self,
        _ctx: &ToolCtx,
        input: &Value,
        _adjustments: &Value,
    ) -> Result<workflow_support::AdjustedInput, workflow_support::HandlerFailure> {
        Ok(workflow_support::AdjustedInput { input: input.clone(), applied: None })
    }
    /// Handler entry for tools that read the applied adjustments (TS `context.inputAdjustments`).
    /// Default: ignore them and run `call`.
    fn call_with_adjustments(&self, ctx: &ToolCtx, input: Value, _applied: Option<&Value>) -> ToolResult {
        self.call(ctx, input)
    }
}


/// Enforce the parts of a tool's own `input_schema` that the runtime can check cheaply and that the
/// model can act on: unknown keys where `additionalProperties` is false, missing required keys, and
/// obvious type mismatches. Every tool gets this from the schema it already declares, so a new tool
/// is correct the day it is registered rather than the day someone remembers to validate.
fn check_against_schema(schema: &Value, input: &Value) -> Result<(), String> {
    let Some(obj) = input.as_object() else { return Ok(()) };
    if let Some(props) = schema.get("properties").and_then(Value::as_object) {
        if schema.get("additionalProperties").and_then(Value::as_bool) == Some(false) {
            let mut unknown: Vec<&str> = obj.keys().filter(|k| !props.contains_key(*k)).map(String::as_str).collect();
            if !unknown.is_empty() {
                unknown.sort_unstable();
                return Err(format!(
                    "unknown argument(s) {}: this tool accepts {}",
                    unknown.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", "),
                    props.keys().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")
                ));
            }
        }
        for (k, spec) in props {
            let Some(v) = obj.get(k) else { continue };
            let want = spec.get("type").and_then(Value::as_str).unwrap_or("");
            let ok = match want {
                "string" => v.is_string(),
                "boolean" => v.is_boolean(),
                "number" => v.is_number(),
                "integer" => v.as_i64().is_some() || v.as_u64().is_some(),
                "array" => v.is_array(),
                "object" => v.is_object(),
                "null" => v.is_null(),
                _ => true,
            };
            if !ok {
                return Err(format!("`{k}` must be a {want}, got {}", json_type_name(v)));
            }
            if let Some(allowed) = spec.get("enum").and_then(Value::as_array) {
                if !allowed.contains(v) {
                    return Err(format!(
                        "`{k}` must be one of {}",
                        allowed.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")
                    ));
                }
            }
        }
    }
    if let Some(req) = schema.get("required").and_then(Value::as_array) {
        let missing: Vec<String> = req
            .iter()
            .filter_map(Value::as_str)
            .filter(|k| !obj.contains_key(*k))
            .map(|k| format!("`{k}`"))
            .collect();
        if !missing.is_empty() {
            return Err(format!("missing required argument(s) {}", missing.join(", ")));
        }
    }
    Ok(())
}

fn json_type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub struct Registry {
    tools: BTreeMap<String, Arc<dyn Tool>>,
    pub default_max_tokens: usize,
    /// When true the model sees the simplified two-layer surface (`model_definitions`): core tools
    /// only, simple schemas; `execute` maps simple input onto the canonical contract. Canonical
    /// `definitions()`/history/UI/permissions are untouched.
    pub simple_surface: bool,
    /// Deferred-loading context (ToolSearch phase 2): the live catalog + resolved mode. Set by
    /// `set_tool_search`. With it, `execute` resolves `DeferredToolCall` at the boundary
    /// (`deferred::resolve_deferred_tool_call`) and dispatches the unwrapped call.
    tool_search: Option<(std::sync::Arc<dyn crate::ports::ToolSearchCatalog>, deferred::ResolvedMode)>,
}

impl Default for Registry {
    fn default() -> Self {
        Self { tools: BTreeMap::new(), default_max_tokens: 8000, simple_surface: true, tool_search: None }
    }
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }
    /// All local tools (no network, no MCP): the set that is always safe to expose on Android.
    pub fn with_builtin() -> Self {
        let mut r = Self::new();
        for t in fs_tools::tools() {
            r.register(t);
        }
        for t in search_tools::tools() {
            r.register(t);
        }
        for t in repo_map::tools() {
            r.register(t);
        }
        let b = bash::Bash::default();
        for t in b.task_tools() {
            r.register(t);
        }
        r.register(Arc::new(b));
        r.register(Arc::new(patch::ApplyPatch));
        // AskUserQuestion: the agent's way to ask the person a question mid-run. Registered here
        // because the tool is the handler the input adapter was waiting for - without it the name
        // answered "Unknown tool" and the model could not ask at all.
        r.register(Arc::new(ask_user::AskUserQuestion));
        for t in todo::tools() {
            r.register(t);
        }
        // The `js` (Code-Act REPL) tool ships only with the embedded QuickJS runtime
        // (reference: registered only when includeNodeRepl is true).
        #[cfg(feature = "quickjs")]
        r.register(Arc::new(jsrepl::tool::JsTool::new()));
        r
    }
    pub fn register(&mut self, t: Arc<dyn Tool>) {
        self.tools.insert(t.name().to_string(), t);
    }
    /// Tell every tool that the session behind `ctx` is over.
    pub fn session_closed(&self, ctx: &ToolCtx) {
        for t in self.tools.values() {
            t.on_session_close(ctx);
        }
    }
    pub fn unregister(&mut self, name: &str) {
        self.tools.remove(name);
    }
    pub fn get(&self, name: &str) -> Option<&Arc<dyn Tool>> {
        self.tools.get(name)
    }
    pub fn names(&self) -> Vec<String> {
        self.tools.keys().cloned().collect()
    }
    /// Tool definitions for the model request (`[{name, description, input_schema}]`).
    pub fn definitions(&self) -> Vec<Value> {
        self.tools
            .values()
            .map(|t| json!({"name": t.name(), "description": t.description(), "input_schema": t.input_schema()}))
            .collect()
    }

    /// What the model is offered: with the simple surface on, the core tools with their simple
    /// schemas and short descriptions; everything else stays callable and is discovered through
    /// ToolSearch. With it off, the canonical `definitions()`.
    pub fn model_definitions(&self) -> Vec<Value> {
        // Contract tools outside the core set are only reachable through ToolSearch. A host that never registered
        // ToolSearch (the on-device build) would hide them for good while the Agent text still tells the model to
        // call SendMessage / CreateWorkflow, so without ToolSearch every registered tool is advertised.
        let deferred_reachable = self.tools.contains_key(deferred::TOOL_SEARCH_NAME);
        self.model_definitions_where(|t| !deferred_reachable || simple::visible(t.name()))
    }

    /// The tool block for an explicit deferral set: every registered tool the ToolSearch catalog
    /// does not call deferred, in the same two-layer shape `model_definitions` uses. The caller
    /// owns the set (`tool_search_host`), so the advertised surface and the discoverable one are
    /// one decision instead of two that can drift.
    pub fn model_definitions_excluding(&self, deferred: &std::collections::HashSet<String>) -> Vec<Value> {
        self.model_definitions_where(|t| !deferred.contains(t.name()))
    }

    fn model_definitions_where(&self, keep: impl Fn(&Arc<dyn Tool>) -> bool) -> Vec<Value> {
        self.tools
            .values()
            .filter(|t| keep(t))
            .map(|t| match simple::find(t.name()) {
                Some(st) if self.simple_surface => {
                    json!({"name": st.name, "description": st.description, "input_schema": (st.schema)()})
                }
                _ => json!({"name": t.name(), "description": t.description(), "input_schema": t.input_schema()}),
            })
            .collect()
    }

    /// Definitions of the provider-visible tools only (drops compat aliases such as `Task`).
    pub fn provider_definitions(&self) -> Vec<Value> {
        self.tools
            .values()
            .filter(|t| t.provider_visible())
            .map(|t| json!({"name": t.name(), "description": t.description(), "input_schema": t.input_schema()}))
            .collect()
    }

    /// Point the registry at the live tool-search catalog (or `None` to turn resolution off).
    pub fn set_tool_search(&mut self, catalog: Option<(std::sync::Arc<dyn crate::ports::ToolSearchCatalog>, deferred::ResolvedMode)>) {
        self.tool_search = catalog;
    }

    /// Permission check + sandbox + call + output trimming. Never panics; errors become `is_error` outputs
    /// so the model can read them.
    pub fn execute(&self, ctx: &ToolCtx, name: &str, input: Value) -> ToolOutput {
        self.execute_inner(ctx, name, input, true, None)
    }

    /// TS `validateInput` + `resolveInput` for the model's input of `name`: the normalised input
    /// the approval preview (`Tool::prepare_approval`) and the handler must both see, or the
    /// tool's business-failure output. Engines that run the approval hook themselves call this
    /// once, then hand the result to [`Registry::execute_resolved`] so the disk read happens once.
    pub fn prepare_input(&self, ctx: &ToolCtx, name: &str, input: &Value) -> Result<Value, ToolOutput> {
        let Some(tool) = self.tools.get(name) else { return Err(ToolOutput::err(format!("Unknown tool: {name}"))) };
        let input = simple::adapt_input(name, input).map_err(|msg| ToolOutput::err(scrub::scrub(&msg)))?;
        // Same schema check as the direct path: engines that prepare the input themselves (the
        // approval flow) then call `execute_resolved`, which skips `execute_inner`'s prepare block,
        // so the check has to live here too or those calls would be unchecked.
        check_against_schema(&tool.input_schema(), &input).map_err(|msg| ToolOutput::err(scrub::scrub(&msg)))?;
        tool.validate_input(ctx, &input).map_err(|f| workflow_create::handler_failure_output(&f))?;
        tool.resolve_input(ctx, &input).map_err(|f| workflow_create::handler_failure_output(&f))
    }

    /// Like [`Registry::execute`] for an input already normalised by [`Registry::prepare_input`]
    /// (optionally with the user's applied confirmation-window adjustments); skips validate/resolve.
    pub fn execute_resolved(&self, ctx: &ToolCtx, name: &str, input: Value, applied: Option<&Value>) -> ToolOutput {
        self.execute_inner(ctx, name, input, false, applied)
    }

    /// TS browser-permission path: prepare the model's input, fold the permission answer's
    /// `content` adjustments into it ([`Tool::apply_input_adjustments`]), then execute the
    /// adjusted input, so the handler, run-start and the journal need no change. Adjustment
    /// failures map to the tool's business-failure output, like validation failures.
    pub fn execute_with_adjustments(&self, ctx: &ToolCtx, name: &str, input: Value, adjustments: &Value) -> ToolOutput {
        let prepared = match self.prepare_input(ctx, name, &input) {
            Ok(p) => p,
            Err(o) => return o,
        };
        let Some(tool) = self.tools.get(name) else { return ToolOutput::err(format!("Unknown tool: {name}")) };
        let adjusted = match tool.apply_input_adjustments(ctx, &prepared, adjustments) {
            Ok(a) => a,
            Err(f) => return workflow_create::handler_failure_output(&f),
        };
        self.execute_inner(ctx, name, adjusted.input, false, adjusted.applied.as_ref())
    }

    fn execute_inner(&self, ctx: &ToolCtx, name: &str, input: Value, prepare: bool, applied: Option<&Value>) -> ToolOutput {
        // DeferredToolCall resolves at the dispatch boundary (TS `resolveDeferredToolCall`):
        // failures keep the wrapper identity and never touch the target's lifecycle.
        if name == deferred::DEFERRED_TOOL_CALL_NAME {
            let Some((catalog, mode)) = &self.tool_search else {
                return ToolOutput::err("DeferredToolCall is not available for this request.");
            };
            let cat = catalog.catalog();
            match deferred::resolve_deferred_tool_call(
                &input,
                catalog.enabled(),
                *mode,
                &cat,
                |n| self.tools.contains_key(n),
                |n| self.tools.get(n).map(|t| t.provider_native()).unwrap_or(false),
            ) {
                Ok(resolved) => {
                    // Loaded: it leaves the catalog, so a second discovery in this turn cannot hand
                    // the model the same tool again (see `ToolSearchCatalog::mark_loaded`).
                    catalog.mark_loaded(&resolved.name);
                    let mut out = self.execute(ctx, &resolved.name, resolved.input);
                    out.meta["modelCallWrapper"] = serde_json::json!(resolved.model_call_wrapper);
                    return out;
                }
                Err(msg) => return ToolOutput::err(scrub::scrub(&msg)),
            }
        }
        let Some(tool) = self.tools.get(name) else {
            return ToolOutput::err(format!("Unknown tool: {name}"));
        };
        if ctx.cancelled() {
            return ToolOutput::err("cancelled");
        }
        // Two-layer contract: map the model's simple input onto the canonical schema BEFORE
        // permission checks, so authorize/paths/targets see the canonical shape.
        // (skipped for an input `prepare_input` already normalised: the resolved shape is not a
        // model-facing shape, e.g. `script` together with `path`).
        let input = if prepare {
            match simple::adapt_input(name, &input) {
                Ok(v) => v,
                Err(msg) => return ToolOutput::err(scrub::scrub(&msg)),
            }
        } else {
            input
        };
        // Lifecycle: validateInput on the model's input, then resolveInput, both BEFORE the
        // permission check so authorize/targets/paths see the normalised shape.
        let input = if prepare {
            // The schema is the contract: a key the tool does not declare is not silently accepted
            // (the model then believes it set something), and a required key is not silently missing.
            if let Err(msg) = check_against_schema(&tool.input_schema(), &input) {
                return ToolOutput::err(scrub::scrub(&msg));
            }
            if let Err(f) = tool.validate_input(ctx, &input) {
                return workflow_create::handler_failure_output(&f);
            }
            match tool.resolve_input(ctx, &input) {
                Ok(v) => v,
                Err(f) => return workflow_create::handler_failure_output(&f),
            }
        } else {
            input
        };
        match self.authorize(ctx, tool.as_ref(), &input) {
            Ok(()) => {}
            Err(e) => return ToolOutput::err(e.to_string()),
        }
        let max = tool.max_output_tokens().unwrap_or(self.default_max_tokens);
        // A `.env`-style file is masked by filename, not by content - decided before the input is
        // moved into the call.
        let secret_file = name == "Read"
            && tool.permission_target(&input).map(|p| scrub::is_secret_file(&p)).unwrap_or(false);
        match tool.call_with_adjustments(ctx, input, applied) {
            Ok(mut o) => {
                // Which scrubbing policy this result gets. File content the model has to edit
                // against is not run through the `key=value` rule: that rule redacts by key name,
                // and source code is full of names like `max_output_tokens`.
                let policy: &dyn Fn(&str) -> (String, usize) = if secret_file {
                    &scrub::mask_env_values
                } else if matches!(name, "Read" | "Grep" | "Glob") {
                    &scrub::scrub_file_content
                } else {
                    &scrub::scrub_counted
                };
                let (scrubbed, n_text) = policy(&o.text);
                // What the tool produced, before the pipeline's own two stages run. The tool built
                // its meta from this text, so it cannot report what the next two lines take away.
                let produced = scrubbed.len();
                // The store sees the scrubbed text and runs before either cut, so an artifact can
                // never hold a secret and the count is what the tool produced. For an artifact tool
                // the trim and the result budget are off the path: one cut, one vocabulary, one
                // place the model reads the rest from.
                let budget = result_budget::Budget::for_tool(name);
                let stored = tool_store::serialize(ctx, name, &scrubbed, budget.max_model_bytes);
                if let Some(env) = &stored {
                    o.text = env.text.clone();
                    let add = tool_store::meta_for(env);
                    match o.meta.as_object_mut() {
                        Some(m) => {
                            if let Some(add) = add.as_object() {
                                for (k, v) in add {
                                    m.insert(k.clone(), v.clone());
                                }
                            }
                        }
                        None => o.meta = add,
                    }
                } else {
                    o.text = if name == "Bash" { reev_context::trim_command_output(&scrubbed, max) } else { trim_output(&scrubbed, max) };
                }
                // Meta is scrubbed with the same policy (it can reach artifacts and the UI), but the
                // count the model is told is the count in the text it can see: Read's meta carries a
                // copy of the file, and reporting both would double every number.
                let _ = scrub::scrub_value_with(&mut o.meta, policy);
                // TS `serializeOutput`: the contract resultBudget is the final serialization stage
                // (empty placeholder + byte budget with the reference truncation suffix).
                // Errors get the budget too: an MCP transport error or a failing command can be
                // longer than any result, and "it failed" does not need ten thousand bytes of stack.
                if stored.is_none() {
                    o.text = result_budget::apply(name, &o.text, &budget);
                }
                // The cut a tool cannot see. Grep and Glob compute `truncated` from their own match
                // caps, and every tool builds its meta before the trim and the budget run, so a
                // result the pipeline shortened still arrives saying it is whole. `truncated` is the
                // field a reader and the app both use for "not all of it", so it is stamped here,
                // after the last stage that loses text, with the sizes so the pipeline's cut can be
                // told from the tool's own.
                if o.text.len() < produced {
                    let cut = json!({"producedBytes": produced, "deliveredBytes": o.text.len()});
                    match o.meta.as_object_mut() {
                        Some(m) => {
                            m.insert("truncated".to_string(), json!(true));
                            m.insert("pipelineCut".to_string(), cut);
                        }
                        None => o.meta = json!({"truncated": true, "pipelineCut": cut}),
                    }
                }
                // Say so. A redaction the model cannot see is indistinguishable from a file that
                // really contains [REDACTED], which is how a Write puts one into source.
                if n_text > 0 {
                    o.text.push_str(&format!("\n[scrub: {n_text} value(s) redacted]"));
                }
                o
            }
            Err(e) => {
                // Errors are not file content, so the full policy applies (a failing command can
                // echo a key it was given), and the model is told when something was taken out.
                let (msg, n) = scrub::scrub_counted(&e.to_string());
                let mut o = ToolOutput::err(trim_output(&msg, max));
                if n > 0 {
                    o.text.push_str(&format!("\n[scrub: {n} value(s) redacted]"));
                }
                o
            }
        }
    }

    fn authorize(&self, ctx: &ToolCtx, tool: &dyn Tool, input: &Value) -> Result<(), ToolError> {
        let target = tool.permission_target(input);
        let paths = tool.paths(ctx, input);
        let mut dec = ctx.perms.decide(tool.name(), tool.kind_for(input), target.as_deref(), &paths);
        // always_ask (contract deviation): a yolo-mode default Allow becomes Ask; explicit allow
        // rules and session approvals still pass (they are checked inside the Ask arm).
        if tool.always_ask() && dec == Decision::Allow && ctx.perms.mode() == Mode::Yolo {
            dec = Decision::Ask;
        }
        if dec == Decision::Ask {
            let key = format!("{}:{}", tool.name(), target.clone().unwrap_or_default());
            if crate::lock_recover(&ctx.session_allow).contains(&key) {
                dec = Decision::Allow;
            } else {
                let summary = target.clone().unwrap_or_else(|| input.to_string());
                match ctx.asker.ask(tool.name(), &summary) {
                    perm::Answer::Allow => dec = Decision::Allow,
                    perm::Answer::AllowAlways => {
                        crate::lock_recover(&ctx.session_allow).insert(key);
                        dec = Decision::Allow;
                    }
                    // An answer only names the user when a person was there to give it. The tools
                    // layer's own asker is `DenyAsker` (nobody to ask: the engine already obtained
                    // the approval), so its deny is an absence and used to be reported as the
                    // user's own refusal - telling the model, and through it the user, that he had
                    // denied a call he was never shown.
                    perm::Answer::Deny if ctx.asker.can_ask() => dec = Decision::Deny("denied by user".into()),
                    perm::Answer::Deny => dec = Decision::Deny(
                        "not approved: no approver is wired at this layer, so an always-ask tool runs only with the engine's approval for this call, and retrying will not change that.".into(),
                    ),
                }
            }
        }
        match dec {
            Decision::Allow => Ok(()),
            Decision::Deny(why) => Err(ToolError::PermissionDenied(format!("{}: {why}", tool.name()))),
            Decision::Ask => Err(ToolError::PermissionDenied(format!("{}: not approved", tool.name()))),
        }
    }
}

/// Head+tail trimming that never splits a UTF-8 (Arabic) character and keeps terminal output clean.
pub fn trim_output(text: &str, max_tokens: usize) -> String {
    reev_context::trim_tool_output(text, max_tokens, 0.6)
}

/// Poison-tolerant locking for the tools layer: a panic while a tools lock is held must not
/// make every later tool call panic too (on Android the whole app shares the process). Tool
/// state is self-healing on the next call, so recovering is strictly better than cascading.
pub(crate) fn lock_recover<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn read_recover<T>(m: &std::sync::RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    m.read().unwrap_or_else(|e| e.into_inner())
}
pub(crate) fn write_recover<T>(m: &std::sync::RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    m.write().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn str_arg<'a>(v: &'a Value, k: &str) -> Result<&'a str, ToolError> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| ToolError::InvalidInput(format!("`{k}` (string) is required")))
}

/// Accept numbers and numeric strings ("semanticNumber" in the CLI contract).
pub(crate) fn num_arg(v: &Value, k: &str) -> Option<i64> {
    match v.get(k)? {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Accept bools and "true"/"1"/"yes" strings ("semanticBoolean" in the CLI contract).
pub(crate) fn bool_arg(v: &Value, k: &str) -> Option<bool> {
    match v.get(k)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" | "y" | "on" => Some(true),
            "false" | "0" | "no" | "n" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn hash64(s: &str) -> u64 {
    // FNV-1a
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Test/embedding helper: a context that allows everything inside `root`.
pub fn ctx_for_tests(root: &Path) -> ToolCtx {
    // A test context stands in for a person who answered: tests that assert "denied by user" mean a
    // real denial, not the absence of an approver (`DenyAsker` is that absence, and says so).
    ToolCtx::new(root, Permissions::yolo(vec![root.to_path_buf()]), Arc::new(perm::FixedAsker(perm::Answer::Deny)))
}

#[cfg(test)]
mod schema_enforcement_tests {
    /// The approval flow calls `prepare_input` and then `execute_resolved`, which skips
    /// `execute_inner`'s prepare block. This pins the check in `prepare_input` so a later refactor of
    /// that flow cannot quietly drop schema enforcement for every write-capable plugin tool.
    #[test]
    fn the_approval_path_also_refuses_an_unknown_key() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("a.txt");
        std::fs::write(&p, "hello\n").unwrap();
        let e = r.prepare_input(&ctx, "Read", &json!({"file_path": p.to_str().unwrap(), "nope": 1}));
        assert!(e.is_err(), "prepare_input must refuse an unknown key");
        assert!(e.unwrap_err().text.contains("unknown argument(s) `nope`"));
        assert!(r.prepare_input(&ctx, "Read", &json!({"file_path": p.to_str().unwrap()})).is_ok());
    }

    /// A call naming a tool that does not exist is refused at dispatch: the model must be told it
    /// asked for something that is not there, not handed an empty success that reads as "ran".
    #[test]
    fn a_call_naming_a_tool_that_does_not_exist_is_refused_at_dispatch() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let o = r.execute(&ctx, "NoSuchTool", json!({}));
        assert!(o.is_error, "an unknown tool must not report success: {:?}", o.text);
        assert!(o.text.contains("Unknown tool") && o.text.contains("NoSuchTool"), "and it names the tool that was asked for: {}", o.text);
    }

    use super::*;
    use serde_json::json;

    /// The schema is the contract, so the runtime reads it: a key the tool does not declare, a
    /// missing required key, a wrong type and a value outside the enum are refused before the
    /// handler runs, with a message that names the argument and what the tool does accept.
    #[test]
    fn the_runtime_enforces_each_tool_s_own_schema() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        let p = d.path().join("a.txt");
        std::fs::write(&p, "hello\n").unwrap();
        let ps = p.to_str().unwrap();

        // unknown key where the schema says additionalProperties: false
        let o = r.execute(&ctx, "Read", json!({"file_path": ps, "nope": 1}));
        assert!(o.is_error && o.text.contains("unknown argument(s) `nope`"), "{}", o.text);
        assert!(o.text.contains("`file_path`"), "and it says what is accepted: {}", o.text);

        // missing required key
        let o = r.execute(&ctx, "Read", json!({}));
        assert!(o.is_error && o.text.contains("missing required argument"), "{}", o.text);

        // wrong type: a model sending a number as a string
        let o = r.execute(&ctx, "Read", json!({"file_path": ps, "offset": "3"}));
        assert!(o.is_error && o.text.contains("`offset` must be a"), "{}", o.text);

        // value outside the declared enum
        let o = r.execute(&ctx, "Grep", json!({"pattern": "x", "output_mode": "everything"}));
        assert!(o.is_error && o.text.contains("`output_mode` must be one of"), "{}", o.text);

        // and a well-formed call still works
        let o = r.execute(&ctx, "Read", json!({"file_path": ps}));
        assert!(!o.is_error && o.text.contains("hello"), "{}", o.text);
    }
}

#[cfg(test)]
mod shape_sweep;

#[cfg(test)]
mod surface_tests {
    use super::*;

    fn names(v: Vec<Value>) -> std::collections::BTreeSet<String> {
        v.iter().filter_map(|d| d["name"].as_str().map(str::to_string)).collect()
    }

    /// A registered contract tool that is not in the core set (what SendMessage / CreateWorkflow are on device).
    struct Stub(&'static str);
    impl Tool for Stub {
        fn name(&self) -> &str {
            self.0
        }
        fn description(&self) -> String {
            "stub".into()
        }
        fn input_schema(&self) -> Value {
            json!({"type": "object"})
        }
        fn kind(&self) -> ToolKind {
            ToolKind::Session
        }
        fn call(&self, _ctx: &ToolCtx, _input: Value) -> ToolResult {
            Ok(ToolOutput { text: "ok".into(), is_error: false, meta: Value::Null })
        }
    }

    // Device report: the Agent text says "call CreateWorkflow / SendMessage" but neither was in the tool block, and
    // there was no ToolSearch to find them. Without ToolSearch a deferred tool is unreachable, so advertise it.
    #[test]
    fn without_tool_search_every_registered_tool_is_advertised() {
        assert!(!simple::visible("SendMessage"), "premise: SendMessage is a deferred contract tool");
        let mut r = Registry::with_builtin();
        r.register(Arc::new(Stub("SendMessage")));
        r.register(Arc::new(Stub("CreateWorkflow")));
        let got = names(r.model_definitions());
        assert!(got.contains("SendMessage") && got.contains("CreateWorkflow"), "{got:?}");
    }

    #[test]
    fn with_tool_search_deferred_tools_stay_deferred() {
        struct Cat;
        impl crate::ports::ToolSearchCatalog for Cat {
            fn enabled(&self) -> bool {
                true
            }
            fn catalog(&self) -> Vec<crate::ports::ToolSearchCandidate> {
                vec![]
            }
        }
        let mut r = Registry::with_builtin();
        r.register(Arc::new(Stub("SendMessage")));
        r.register(Arc::new(catalog::ToolSearch::new(Arc::new(Cat))));
        let got = names(r.model_definitions());
        assert!(got.contains("ToolSearch") && !got.contains("SendMessage"), "{got:?}");
    }
}

#[cfg(test)]
mod pipeline_cut_tests {
    use super::*;
    use std::fs;

    /// A result the pipeline shortened must say so. The tool builds its meta before the trim and
    /// the byte budget run, so it cannot see the cut it is about to take; `truncated` is the field a
    /// reader and the app both read for "not all of it", and before this it stayed absent/false on a
    /// result the pipeline had cut.
    #[test]
    fn a_pipeline_cut_is_reported_on_the_meta_the_reader_gets() {
        let d = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(d.path());
        let reg = Registry::with_builtin();
        let out = reg.execute(&ctx, "Bash", json!({"command": "seq 1 20000"}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.len() < 30_000, "the pipeline did not cut: {} bytes", out.text.len());
        assert_eq!(out.meta.get("truncated"), Some(&json!(true)), "meta: {}", out.meta);
        let cut = out.meta.get("pipelineCut").expect("pipelineCut is on the meta");
        let produced = cut["producedBytes"].as_u64().unwrap();
        let delivered = cut["deliveredBytes"].as_u64().unwrap();
        assert!(delivered < produced, "cut says {delivered} of {produced}");
        assert!((delivered as i64 - out.text.len() as i64).abs() < 200, "delivered {delivered} does not match the text {}", out.text.len());
    }

    /// A result the pipeline left alone keeps the tool's own flag, so the stamp cannot be mistaken
    /// for "every Grep result is truncated".
    #[test]
    fn a_result_the_pipeline_left_alone_keeps_its_own_flag() {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join("a.txt"), "needle once\n").unwrap();
        let ctx = ctx_for_tests(d.path());
        let reg = Registry::with_builtin();
        let out = reg.execute(&ctx, "Grep", json!({"pattern": "needle", "path": d.path().to_string_lossy()}));
        assert!(!out.is_error, "{}", out.text);
        assert!(out.meta.get("pipelineCut").is_none(), "meta: {}", out.meta);
        assert_eq!(out.meta.get("truncated"), Some(&json!(false)), "meta: {}", out.meta);
    }
}
