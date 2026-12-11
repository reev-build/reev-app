//! Seams between tracks. Track B (providers) implements `ModelClient`; track C (tools) implements
//! `ToolRuntime`; the host (hub) talks to the engine through `AgentClient`.
use crate::types::*;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq)]
pub struct ModelRequest {
    pub model: Option<String>,
    /// The session this request belongs to, when the caller knows it. Session-scope usage budgets
    /// key on this: without it the recorder fell back to the first message id, which changes when
    /// compaction replaces the head of the view and silently reset the session meter mid-session.
    pub session_id: Option<String>,
    /// Full protocol modelSelection ({providerId, modelId, options:{reasoningLevel}}) when known.
    pub model_selection: Option<Value>,
    pub thought_level: Option<String>,
    pub system: Option<String>,
    /// Shared, append-friendly history: the engine reuses one allocation across steps (see `engine::ViewCache`).
    pub messages: std::sync::Arc<Vec<Message>>,
    pub tools: Vec<ToolSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelEvent {
    Text(String),
    Reasoning(String),
    /// The provider's signature for the thinking block that just streamed, to be stored with it and replayed exactly.
    ReasoningSignature(String),
    /// A fully assembled tool call (providers assemble streamed argument fragments).
    ToolCall(ToolCall),
    /// Streaming tool-input preview. `name` is set on the opening event (empty `fragment`); later events carry raw
    /// JSON argument fragments. Display only: never stored in history, the assembled `ToolCall` stays the truth.
    ToolInput { id: String, name: Option<String>, fragment: String },
    Usage(Usage),
    /// The provider refused the request in a way that is worth another attempt, and the client is about to
    /// wait before it sends it. Emitted before the sleep, so a caller can say "retrying in Ns" instead of
    /// looking at a turn that produces nothing for as long as the provider's hint allows (up to 300 s).
    ///
    /// Only the fields the emit site actually has. `status_code` is the HTTP status when the failure came
    /// with one and `retry_after_ms` is the provider's own hint when it sent one; both are absent rather
    /// than zero when the client does not know, because a zero reads as "wait none".
    RetryScheduled {
        /// Milliseconds the client will wait before attempt `next_attempt`.
        delay_ms: u64,
        /// The attempt number the wait leads to, 1-based: the first retry is 2.
        next_attempt: u32,
        /// Why the previous attempt failed, as the client reported it.
        reason: String,
        status_code: Option<u16>,
        retry_after_ms: Option<u64>,
        /// The policy's total attempt budget (attempts, not retries). Carried, never derived: the client
        /// draws "attempt of max", and a denominator guessed at any layer would be a number we invented.
        max_attempts: u32,
    },
    /// The transport gave up on a read: no byte arrived within the read timeout that request was running
    /// under. `idle_ms` is measured from the last byte this client received and `timeout_ms` is the
    /// transport's own effective value, never a configured default. Reporting only: the failure that
    /// follows travels its own path, and a caller that ignores this event loses nothing but the report.
    Stalled { idle_ms: u64, timeout_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    /// The provider stopped on a content filter or a refusal. Not a finished answer: the turn carries
    /// whatever was streamed before it, and the engine must say so instead of reporting a clean end.
    Refusal,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("model error ({kind}): {message}")]
pub struct ModelError {
    pub kind: String,
    pub message: String,
    pub retryable: bool,
}

/// `ModelError::kind` values that no retry can fix: the caller must change something (key, plan, model, config).
pub const PERMANENT_ERROR_KINDS: [&str; 6] = ["auth", "gate", "config", "billing", "model_not_found", "quota"];

impl ModelError {
    /// Structured permanent-provider-error flag (401/403 `auth`, refused client `gate`, `config`, 402 `billing`,
    /// 404 `model_not_found`, plan `quota`, or a non-retryable `rate_limited` plan limit). Decided from the typed kind
    /// the models layer sets, never from the message text.
    pub fn is_permanent(&self) -> bool {
        PERMANENT_ERROR_KINDS.contains(&self.kind.as_str()) || (self.kind == "rate_limited" && !self.retryable)
    }
}

pub trait ModelClient: Send + Sync {
    /// Stream one model step. Must poll `cancel` and return `StopReason::Cancelled` when set.
    /// Retry / failover belong to the implementation.
    fn stream(
        &self,
        req: &ModelRequest,
        cancel: &Cancel,
        emit: &mut dyn FnMut(ModelEvent),
    ) -> Result<StopReason, ModelError>;
    /// `(connect_ms, ttfb_ms)` of the most recent real call, when the client measures it (feeds the usage recorder).
    fn last_call_timings(&self) -> Option<(u64, u64)> { None }
    /// Output-token cap (tokens) the model a request with this model/selection would use accepts, resolved
    /// live like `context_window`. None = unknown. Read by the turn notice so a cut-off answer can say at
    /// what limit it was cut off.
    fn output_limit(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { let _ = (model, selection); None }
    /// Context window (tokens) of the model a request with this model/selection would use, resolved
    /// live so a mid-session switch reports the new model's window. None = unknown; the engine falls
    /// back to `EngineConfig.context_window`. Wrappers must delegate so the window survives the stack.
    fn context_window(&self, model: Option<&str>, selection: Option<&Value>) -> Option<u64> { let _ = (model, selection); None }
    /// Effective read timeout (max silence between body chunks) in force for the request currently
    /// streaming, after any per-host adaptive adjustment the transport made. `None` = this client cannot
    /// state one for the transport it will use. No default: a wrapper that forgets to delegate must fail
    /// to compile, because a default here would swallow the number mid-stack and the engine would report
    /// absent over a client that knows it.
    fn stream_timeout_ms(&self) -> Option<u64>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum PermissionNeed {
    Allow,
    /// `edit`: a file mutation (auto-allowed in edit mode). `dangerous`: still asks in guarded/auto
    /// (Autonomous) modes; yolo and twop never ask. Plan mode denies `is_mutating` calls.
    Ask { title: String, detail: String, edit: bool, dangerous: bool },
    Deny(String),
}

/// Question a tool asks the user mid-turn (AskUserQuestion-style). Mirrors the CLI's
/// `interaction/requestUserInput` params.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UserInputRequest {
    pub tool_call_id: Option<String>,
    pub tool_name: Option<String>,
    pub prompt: String,
    /// CLI `questions` array, passed through verbatim.
    pub questions: Option<Value>,
}

/// Host answer: `accept` (with `content`), `decline` or `cancel`.
#[derive(Debug, Clone, PartialEq)]
pub struct UserInputResponse {
    pub action: String,
    pub content: Option<Value>,
    pub reason: Option<String>,
}

type InputFn = std::sync::Arc<dyn Fn(UserInputRequest) -> UserInputResponse + Send + Sync>;

/// Handle a tool uses to block on the user's answer (the engine owns the host round trip).
#[derive(Clone)]
pub struct InputBroker(pub InputFn);
impl std::fmt::Debug for InputBroker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InputBroker")
    }
}

/// Run a child agent (the `Agent` tool): own history, same workspace, parent's mode.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubagentRequest {
    pub description: String,
    pub prompt: String,
    pub agent_type: String,
    /// The parent's tool call that launched this child, so a client can pair the Agent row it is
    /// rendering with the child session it started. Empty when there is no parent call (a top-level
    /// spawn): empty is a legitimate value and every hop passes it through rather than dropping the key,
    /// because the client's pairing rule is "no id, no pairing", not "no key, guess".
    pub parent_tool_call_id: String,
}

type SubFn = std::sync::Arc<dyn Fn(SubagentRequest) -> Result<String, String> + Send + Sync>;

/// Blocks until the child finishes and returns its final text; honours the parent's interrupt.
#[derive(Clone)]
pub struct SubagentBroker(pub SubFn);
impl std::fmt::Debug for SubagentBroker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SubagentBroker")
    }
}

#[derive(Debug, Clone)]
pub struct ToolContext {
    pub subagents: Option<SubagentBroker>,
    /// `None` when no host is attached.
    pub input: Option<InputBroker>,
    pub session_id: String,
    /// User turn this call belongs to (stamped into the tools' `CallInfo`); empty outside a turn.
    pub turn_id: String,
    pub cwd: String,
    /// Live session mode at call time (the 2P database tools gate on `Mode::Twop`).
    pub mode: Mode,
    /// Session todo list; the todo tool replaces its contents.
    pub todos: TodoHandle,
    /// What the calling session is (the tools layer stamps it into its call info and re-gates actor-only tools on it).
    pub session_kind: SessionKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub content: String,
    pub is_error: bool,
}

/// Last word of a tool's own `prepareApproval` hook (approval-gate.ts), computed by the tools layer once the permission
/// service has decided `ask`. It can only narrow the ask to a pass (`proceed`) or enrich the prompt; it never creates an ask.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ApprovalPreview {
    /// The hook said `proceed`: skip the prompt. Ignored where approval is mandatory (alwaysAsk, taint-forced, ExitPlanMode).
    pub proceed: bool,
    /// Opaque preview payload (`ToolResultDisplayPayload`), carried verbatim to the host and the wire event.
    pub display: Option<Value>,
    /// optionsPolicy "no-always-allow": the prompt offers no "always allow in this session" option.
    pub no_always_allow: bool,
}

pub trait ToolRuntime: Send + Sync {
    /// The tool block for this session. `mode` is the session mode, because the advertised set
    /// depends on it (twop advertises the eight Db* contracts the catalog otherwise defers). The
    /// mode is a session fact, so the runtime that builds the block decides it there rather than a
    /// caller patching the built block afterwards.
    fn specs(&self, mode: Mode) -> Vec<ToolSpec>;
    /// alwaysAsk-style tools (e.g. cron/off-peak creation) prompt in EVERY mode, yolo/twop included, and ignore "always allow" memory.
    fn always_ask(&self, _tool: &str) -> bool { false }
    /// `always_ask` for THIS call. The name alone is enough for a normal tool, but not for a call
    /// whose target is inside its input (a deferred tool reached through `DeferredToolCall`): the
    /// wrapper's name says nothing about the tool that will run, and answering on the wrapper makes
    /// the always-ask list depend on whether a tool happened to be deferred. Defaults to the
    /// name-only answer, so a runtime that has nothing to resolve keeps its exact behaviour.
    fn always_ask_for(&self, call: &ToolCall) -> bool { self.always_ask(&call.name) }
    /// Whether THIS call sends data out of the device (the reference's send class). The name alone
    /// is enough for a normal tool, but not for a call whose target lives inside its input - a
    /// deferred tool reached through `DeferredToolCall` - and the taint rule and plan mode both key
    /// on it, so a name-only answer would let a deferred send tool skip the forced ask.
    /// Default: nothing to add beyond the name.
    fn send_class(&self, _call: &ToolCall) -> bool { false }
    /// Input-aware default critical list (destructive, spend/publish, scope change): `Some(reason)` forces the same
    /// user prompt as `always_ask`, in every mode. Deterministic rules, never model-judged. Default: none.
    fn critical_ask(&self, _call: &ToolCall) -> Option<String> { None }
    /// Reference permission rule for alwaysAsk tools whose own resolved input proves the call is safe to run without a prompt
    /// (AmendWorkflow on an owned, non-user-stopped run introducing no provider; FillWorkflowHole on an owned run). Only lifts
    /// the tool's own `always_ask` flag: critical rules, taint-forced asks and ExitPlanMode are never exempt. The engine
    /// registers the `allow_for_session` receipt itself. Default: never exempt.
    fn ask_exempt(&self, _call: &ToolCall, _ctx: &ToolContext) -> bool { false }
    /// Tool-owned approval preview (delta-18 `resolve_tool_approval`). Called only after the decision is already `ask`. Default: none.
    fn approval_preview(&self, _call: &ToolCall) -> Option<ApprovalPreview> { None }
    /// Same hook with the live call context (cwd, session, mode), so a preview can resolve path / saved-name inputs the way
    /// execution does. The engine calls this one; the default forwards to [`approval_preview`](Self::approval_preview).
    fn approval_preview_ctx(&self, call: &ToolCall, _ctx: &ToolContext) -> Option<ApprovalPreview> { self.approval_preview(call) }
    /// Receipt for an engine-obtained approval of an alwaysAsk tool (the tools layer refuses the call without it).
    /// `target` is the tool's permission target (None for cron). Default: no-op.
    fn allow_for_session(&self, _session_id: &str, _tool: &str, _target: Option<&str>) {}
    /// Does the call need user permission? `mutating` calls are denied in plan mode.
    fn permission(&self, call: &ToolCall, ctx: &ToolContext) -> PermissionNeed;
    fn is_mutating(&self, call: &ToolCall) -> bool;
    /// Plan-mode allow-list hook. `Some(true)`: known side-effect free (for example an MCP tool annotated readOnly);
    /// `Some(false)`: refuse in plan mode; `None` (default): the engine decides (`is_mutating`, send-class names and
    /// unannotated `mcp__*` tools are refused). Fail closed: an unknown tool never gets to act in plan mode.
    fn plan_safe(&self, _call: &ToolCall) -> Option<bool> {
        None
    }
    /// UI descriptor of a finished call (MCP Apps), already normalized and validated by the tool layer:
    /// `{"serverName": .., "ui": ..}`. Called once per successful result; the tool layer drops its stash on take.
    /// Default: none.
    fn take_result_ui(&self, _call: &ToolCall) -> Option<Value> {
        None
    }
    /// The tool's structured result (`ToolOutput.meta`) for a finished call, taken once. The core's
    /// own ToolOutput carries text and an error flag only, so without this the structured result -
    /// including flags a UI must act on, such as "nothing changed yet, pending approval" - stops at
    /// the tool boundary and every consumer downstream sees an ordinary success.
    fn take_result_meta(&self, _call: &ToolCall) -> Option<Value> {
        None
    }
    /// Images a finished call returned (js tool `meta.images`: `[{base64, mimeType}]`, raw base64, never a data URL).
    /// Called once per successful result right after `execute`; the tool layer drops its stash on take. The engine validates
    /// and sniffs every item. Default: none.
    fn output_media(&self, _call: &ToolCall) -> Vec<Value> {
        Vec::new()
    }
    /// Read-only, side-effect-free calls that may run concurrently with their neighbours.
    fn is_parallel_safe(&self, _call: &ToolCall) -> bool {
        false
    }
    /// Paths the tool layer predicts the model will read next, mined from a completed call
    /// (speculative prefetch, delta L). Default: no hints.
    fn prefetch_hints(&self, _call: &ToolCall, _out: &ToolOutput) -> Vec<String> {
        vec![]
    }
    /// Warm the read cache for these paths; best-effort and off the turn's critical path.
    /// Default: no-op.
    fn prefetch(&self, _paths: Vec<String>, _ctx: &ToolContext) {}
    /// Scheduling/prefetch counters for benchmarks; shape is implementation-defined.
    /// Default: null.
    fn sched_stats(&self, _session_id: &str) -> Value {
        Value::Null
    }
    fn execute(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput;
    /// TS `applyInputAdjustments` + adjusted handler: the permission answer's `content` map
    /// (confirmation-window settings, e.g. workflow `{subagent_model, max_concurrency}`) folded
    /// into the resolved input before the handler runs. Default: the tool layer has no
    /// adjustable settings; the adjustments are ignored and the call runs as-is.
    fn execute_with_adjustments(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel, _adjustments: &Value) -> ToolOutput {
        self.execute(call, ctx, cancel)
    }
    /// The session was stopped: kill its background processes (state is kept). Default: nothing.
    fn stop_session(&self, _session_id: &str) {}
    /// The session was closed: drop per-session state and kill its processes. Default: nothing.
    fn forget(&self, _session_id: &str) {}
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AgentError {
    #[error("{0}")]
    Rpc(RpcError),
    #[error("closed: {0}")]
    Closed(String),
}

pub type NotifyFn = std::sync::Arc<dyn Fn(&str, Value) + Send + Sync>;
/// `(request id, method, params)`, same shape as `CliClient`'s `on_request`.
pub type HostRequestFn = std::sync::Arc<dyn Fn(Value, &str, Value) + Send + Sync>;

/// What the hub depends on. Both the stdio `CliClient` (via a thin adapter) and the in-process
/// engine satisfy it, so the Node CLI can be switched off without touching callers.
pub trait AgentClient: Send + Sync {
    fn request(&self, method: &str, params: Value) -> Result<Value, AgentError>;
    fn respond(&self, id: &Value, result: Value);
    fn respond_error(&self, id: &Value, code: i64, message: &str);
    fn set_notification_handler(&self, f: NotifyFn);
    fn set_request_handler(&self, f: HostRequestFn);
    fn close(&self);
}

#[derive(Debug, Clone, PartialEq)]
pub enum HookEvent {
    UserPromptSubmit { prompt: String },
    PreToolUse { call: ToolCall },
    PostToolUse { call: ToolCall, output: String, is_error: bool },
    /// The tool call failed (error result), before the error goes back to the model. Runs instead of `PostToolUse`.
    PostToolUseFailure { call: ToolCall, error: String, is_interrupt: bool },
    /// The permission check wants to ask the user. A hook may answer instead (see `HookOutcome::permission`).
    PermissionRequest { call: ToolCall, reason: String },
    /// The model finished with no tool calls.
    Stop,
    SessionStart { source: String },
    SessionEnd { reason: String },
    PreCompact { trigger: String },
    Notification { message: String },
    SubagentStop { description: String },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct HookOutcome {
    /// PreToolUse: refuse the call with this reason. Stop: keep going, feeding this to the model.
    pub block: Option<String>,
    /// Extra text for the model (prompt context / appended to the tool result).
    pub context: Option<String>,
    /// PermissionRequest: the hook's own answer. `None` = no opinion, the user is asked as usual.
    pub permission: Option<PermissionHookDecision>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PermissionHookDecision {
    /// Approve; `updated_input` replaces the call's input (executed form only, history keeps the model's call).
    Allow { updated_input: Option<Value> },
    Deny(String),
}

/// Hooks run in every mode with NO approval/admission gate (user decision). `read_only` is true in
/// plan mode: the runner must skip hooks that mutate.
pub trait HookRunner: Send + Sync {
    fn run(&self, ev: &HookEvent, mode: Mode, read_only: bool, session_id: &str, cwd: &str) -> HookOutcome;
}

/// Background compaction handle (implemented by `reev_agent_models::compaction::BackgroundCompactor`).
/// When configured on the engine it replaces the blocking threshold compaction: the summary is
/// precomputed at a soft threshold and applied only at the hard threshold or when the provider
/// cache is cold, so the cache-miss a compaction always costs is paid once, off the critical path.
pub trait TurnCompactor: Send + Sync {
    /// Record user/model activity (called before each model request).
    fn note_activity(&self, now_ms: u64);
    /// Drive the compactor with the current model view; returns the `compactSummary` message to
    /// append when a compaction is due and its summary is ready.
    fn poll(&self, view: &[Message], prompt_tokens: u64, window: u64, now_ms: u64) -> Option<Message>;
    /// Request shape of the session's own turns (system, frozen tools, model selection, thinking level; messages empty).
    /// A background summary call reuses it so it hits the same provider cache prefix. Default: ignored.
    fn set_request_template(&self, _template: ModelRequest) {}
    /// Drop any pending job (session closed or history rewritten).
    fn reset(&self);
}

/// Handles into the model middleware stack (warming, metering) the engine can act on without
/// knowing the concrete wrappers from `reev-agent-models`.
pub trait ModelMiddleware: Send + Sync {
    /// A model request is about to be sent for a session.
    fn note_activity(&self, _now_ms: u64) {}
    /// Session closed/dropped; drop middleware state keyed by its first message id.
    fn forget_session(&self, _first_message_id: &str) {}
    /// Latest measured provider cache hit rate, for the context meter (`latestHitRate`).
    fn latest_hit_rate(&self) -> Option<f64> {
        None
    }
}

/// Brackets each turn for the snapshot store's bash-change detection (`begin_turn` / `end_turn`).
/// Calls are best-effort: an error never fails the turn.
pub trait TurnObserver: Send + Sync {
    fn turn_started(&self, session_id: &str, turn_id: &str, workspace_root: &str);
    fn turn_finished(&self, session_id: &str, turn_id: &str);
}

/// Restores workspace files recorded by the edit tools (backed by the snapshot store).
/// `from_turn_id` and every later turn of the session are rewound, newest first.
/// Returns `{applied, preview:{canApply, safeFiles, unsafeFiles, ignoredFiles}, response}`.
pub trait FileRewinder: Send + Sync {
    /// Restore the files edited from `from_turn_id` on. There is no dry-run flag: a preview is
    /// `preview`, which has no restore loop to reach. The flag was retired once every caller was on
    /// the preview path, because a boolean that turns an apply into a preview is a safety request
    /// that reads as a harmless extra argument.
    fn rewind(&self, session_id: &str, from_turn_id: &str) -> Result<serde_json::Value, String>;

    /// What `rewind` would do, without doing any of it.
    ///
    /// Required rather than defaulted to `rewind(.., true)`. A preview that shares the apply
    /// function is read-only only while an early return happens to sit above the write, and the
    /// next person who moves that write for a good local reason turns every preview into an apply
    /// with every test still green, because no test asserts that the files did not change. A
    /// separate method is a fact; a flag is a promise.
    fn preview(&self, session_id: &str, from_turn_id: &str) -> Result<serde_json::Value, String>;
}
