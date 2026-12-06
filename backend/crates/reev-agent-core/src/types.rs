use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Shared todo list a tool can edit (the engine persists and announces changes).
pub type TodoHandle = Arc<std::sync::Mutex<Vec<Value>>>;

/// Cooperative cancel flag shared by model streaming and tool execution.
pub type Cancel = Arc<AtomicBool>;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{prefix}_{:x}{:04x}{:x}", t, n & 0xffff, std::process::id())
}

/// The id of a permission request. It has to be unique across process restarts, not just within one: a
/// notification outlives the process that posted it, so a per-process counter hands the next process's
/// first request the same id the stale notification is holding, and a tap on that notification answers a
/// request it was never about. `new_id` carries the mint instant and the pid, so two processes cannot
/// mint the same one even if both start from an empty counter.
pub fn perm_id() -> String {
    new_id("perm")
}

/// The id of a user-input request. Same rule as `perm_id`, for the same reason: the answer can arrive
/// after the process that asked is gone.
pub fn input_id() -> String {
    new_id("input")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Part {
    Text { text: String },
    /// `signature` is the provider's own signature for this block (Anthropic thinking), replayed verbatim in history.
    /// Absent for providers that sign nothing; old persisted history deserialises with None.
    Reasoning { text: String, #[serde(default, skip_serializing_if = "Option::is_none")] signature: Option<String> },
    ToolCall { id: String, name: String, input: Value },
    ToolResult { id: String, name: String, output: String, is_error: bool },
    /// Images a tool returned next to its text result (same message, after the `ToolResult` with the same id). Validated and
    /// sniffed by the engine; the model sees them as image blocks BEFORE the text. Microcompact empties them with the result.
    ToolMedia { id: String, images: Vec<ToolImage> },
}

/// One validated tool image: raw standard-alphabet base64 (never a data URL) and the media type sniffed from the bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolImage {
    pub media_type: String,
    pub base64: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    User,
    Assistant,
    Tool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub role: Role,
    pub parts: Vec<Part>,
    pub ts: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_id: Option<String>,
    /// `compactSummary` for compaction boundary messages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// On a compaction summary: id of the first retained message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_from: Option<String>,
}

impl Message {
    pub fn user(text: &str, turn_id: Option<String>) -> Self {
        Self { id: new_id("msg"), role: Role::User, parts: vec![Part::Text { text: text.into() }], ts: now_ms(), turn_id, kind: None, keep_from: None }
    }
    pub fn text(&self) -> String {
        self.parts
            .iter()
            .filter_map(|p| if let Part::Text { text } = p { Some(text.as_str()) } else { None })
            .collect::<Vec<_>>()
            .join("")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub reasoning_tokens: u64,
    #[serde(default)]
    pub cache_creation: u64,
}

impl Usage {
    pub fn add(&mut self, o: &Usage) {
        self.input_tokens += o.input_tokens;
        self.output_tokens += o.output_tokens;
        self.cache_read_tokens += o.cache_read_tokens;
        self.reasoning_tokens += o.reasoning_tokens;
        self.cache_creation += o.cache_creation;
    }
}

/// Session mode: the protocol's `ZCodeSessionMode` names.
/// plan = read-only; yolo = never ask; edit/auto = auto-allow file edits; build/guarded/twop = ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Plan,
    Build,
    Edit,
    Yolo,
    Guarded,
    Auto,
    Twop,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "plan" => Mode::Plan,
            "build" | "default" => Mode::Build,
            "edit" | "acceptEdits" => Mode::Edit,
            "yolo" | "bypassPermissions" | "bypass" | "fullAccess" => Mode::Yolo,
            "guarded" => Mode::Guarded,
            "auto" => Mode::Auto,
            "twop" => Mode::Twop,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Plan => "plan",
            Mode::Build => "build",
            Mode::Edit => "edit",
            Mode::Yolo => "yolo",
            Mode::Guarded => "guarded",
            Mode::Auto => "auto",
            Mode::Twop => "twop",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Idle,
    Running,
    WaitingPermission,
    Closed,
}

/// Mirrors `TurnPhase` of core/agent/turn-state.ts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TurnPhase {
    Idle,
    ProcessingInput,
    AwaitingModelResponse,
    Streaming,
    SchedulingTools,
    ExecutingTools,
    AwaitingPermission,
    AggregatingResults,
    Completing,
    Error,
}

impl TurnPhase {
    pub fn can_transition_to(self, next: TurnPhase) -> bool {
        use TurnPhase::*;
        let ok: &[TurnPhase] = match self {
            Idle => &[ProcessingInput],
            ProcessingInput => &[AwaitingModelResponse, Completing, Error],
            AwaitingModelResponse => &[Streaming, Completing, Error],
            Streaming => &[SchedulingTools, AggregatingResults, Completing, Error],
            SchedulingTools => &[ExecutingTools, AwaitingPermission, Completing, Error],
            ExecutingTools => &[AggregatingResults, AwaitingPermission, Completing, Error],
            AggregatingResults => &[AwaitingModelResponse, SchedulingTools, Completing, Error],
            AwaitingPermission => &[ExecutingTools, SchedulingTools, Completing, Error],
            Completing => &[Idle],
            Error => &[Idle],
        };
        ok.contains(&next)
    }
}

/// What a session is, as the tools layer sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    #[default]
    Main,
    /// A child session of the `Agent` tool.
    Subagent,
    /// A dynamic-workflow actor.
    WorkflowActor,
}
impl SessionKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SessionKind::Main => "main",
            SessionKind::Subagent => "subagent",
            SessionKind::WorkflowActor => "workflow_actor",
        }
    }
    /// The reference's `runtimeScope`: actors run in the subagent scope.
    pub fn runtime_scope(&self) -> &'static str {
        match self {
            SessionKind::Main => "main",
            SessionKind::Subagent | SessionKind::WorkflowActor => "subagent",
        }
    }
}

/// Tools only a workflow actor session may see (omitted from the model's specs elsewhere) and call (the tools layer
/// re-gates on `ToolContext::session_kind` and fails closed).
pub const ACTOR_ONLY_TOOLS: [&str; 2] = ["submit_result", "escalate"];
/// 2P mode (spec §34) database tools: surfaced only when the session mode is `twop` (the
/// reference does not register them otherwise; our registry is shared, so the engine filters
/// the surface per session mode). The handlers re-check mode + profile at call time.
pub const TWOP_DB_TOOLS: [&str; 8] = ["DbQuery", "DbSchema", "DbSearch", "DbProfile", "DbRules", "DbLookup", "DbRelation", "DbStatus"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMeta {
    pub session_id: String,
    pub title: String,
    pub cwd: String,
    pub model: Option<String>,
    /// Verbatim protocol `modelSelection` ({providerId, modelId, options}).
    #[serde(default)]
    pub model_selection: Option<Value>,
    /// Verbatim protocol workspace ref ({workspacePath, workspaceKey, ...}).
    #[serde(default)]
    pub workspace: Option<Value>,
    pub thought_level: Option<String>,
    pub mode: Mode,
    pub created_at: u64,
    pub updated_at: u64,
    pub message_count: usize,
    pub turn_count: u64,
    pub usage: Usage,
    #[serde(default)]
    pub parent_session_id: Option<String>,
    /// What this session is, written when it is created and persisted with the meta so it survives a restart.
    /// None on a meta saved before the field existed: `kind()` then answers what this type answered before there
    /// was a field, so an old row is never relabelled by a default. Lineage (`parent_session_id`) is not kind - a
    /// fork has a parent and is a root the user owns.
    #[serde(default)]
    pub kind: Option<SessionKind>,
    /// A dynamic-workflow actor session (created by `Engine::create_actor_session`): the only kind that sees and may call
    /// `submit_result` / `escalate`.
    #[serde(default)]
    pub workflow_actor: bool,
    /// Appended to this session's system prompt (a workflow persona's `system`). Fixed at creation so the cached prefix
    /// never moves.
    #[serde(default)]
    pub system_suffix: Option<String>,
    /// Replaces the CONFIGURED base system prompt for this session only (the host's own prompt, not the project
    /// instructions block: those still append, and `system_suffix` still follows). Fixed at creation so the cached
    /// prefix never moves. None = the configured prompt stands.
    #[serde(default)]
    pub system_override: Option<String>,
    #[serde(default)]
    pub title_is_auto: bool,
    /// Sidebar pin / archive flags (persisted with the meta).
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub todos: Vec<Value>,
    /// CLI `planEnabled`: read-only planning overlay, independent of the access mode.
    #[serde(default)]
    pub plan_enabled: bool,
    /// background shell tasks (`ZCodeBackgroundTaskInfo`); running ones become `lost` after a restart
    #[serde(default)]
    pub background_tasks: Vec<Value>,
    /// "queue" holds follow-ups until the turn ends; "" / "guide" injects them into the running turn.
    #[serde(default)]
    pub followup_mode: String,
    /// true = queued messages are not started automatically (held queue).
    #[serde(default)]
    pub auto_drain_off: bool,
    /// `ZCodeSessionGoal` (strict protocol shape) or null.
    #[serde(default)]
    pub goal: Option<Value>,
    #[serde(default)]
    pub goal_iterations: u32,
    /// assistant message id -> "like" | "dislike"
    #[serde(default)]
    pub feedback: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub discarded_contexts: Vec<String>,
    /// user message id -> highspeed metrics reported by the client (setHighspeedMetrics)
    #[serde(default)]
    pub highspeed_metrics: std::collections::BTreeMap<String, Value>,
    /// user message id -> editUserQuery intent metadata (attachment refs, quotes, highspeed card)
    #[serde(default)]
    pub intents: std::collections::BTreeMap<String, Value>,
    /// Model change waiting for the next response boundary (persisted: survives restarts and disconnects).
    #[serde(default)]
    pub pending_switch: Option<PendingSwitch>,
    /// Bumped on every accepted switch request; lets a reconnecting client detect missed changes.
    #[serde(default)]
    pub switch_seq: u64,
    /// Recent client switch ids already handled (idempotent resend after a drop).
    #[serde(default)]
    pub applied_switch_client_ids: Vec<String>,
    /// One past the last event `seq` this session ever assigned, deltas included. `events.jsonl` keeps
    /// only non-delta events, so its tail cannot rebuild the counter (`Engine::emit`): without this a
    /// restart resumes below sequence numbers the client already saw.
    #[serde(default)]
    pub next_seq: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingSwitch {
    pub switch_id: String,
    pub model: Option<String>,
    pub model_selection: Option<Value>,
    pub queued_at: u64,
    pub client_id: Option<String>,
    /// "user" or "parent" (propagated from the parent session)
    pub origin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    pub seq: u64,
    pub ts: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub data: Value,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("rpc error {code}: {message}")]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL: i64 = -32603;
    pub const NOT_FOUND: i64 = -32004;
    pub const BUSY: i64 = -32005;
    /// CAS mismatch on expectedRevision (original: server-types.ts assertExpectedRevision).
    pub const REVISION_CONFLICT: i64 = -32009;
    pub fn new(code: i64, m: impl Into<String>) -> Self {
        Self { code, message: m.into(), data: None }
    }
    pub fn invalid(m: impl Into<String>) -> Self {
        Self::new(Self::INVALID_PARAMS, m)
    }
}

impl SessionMeta {
    /// What this session is. The field wins; a meta saved before it existed falls back to the derivation this
    /// type used before the field, which is the answer those rows already had.
    pub fn kind(&self) -> SessionKind {
        self.kind.unwrap_or_else(|| self.derived_kind())
    }
    /// The label the protocol calls this: a child run and a workflow actor are both "subagent" to a reader
    /// (something to open, not a root), a fork keeps the parent that shows where it came from, and a root is
    /// "interactive". One function for every surface that prints it, so the row and the pane cannot disagree.
    pub fn kind_label(&self) -> &'static str {
        // `kind()`, not the raw field: a meta written before the field existed is derived there, and a
        // label that read the field instead answered "fork" for the same session `kind()` and the
        // engine's own subagent listing call a child. The label is also what the sessions index reads to
        // decide whether a session is a conversation of its own: "subagent" is auxiliary and gets no row
        // (hub.rs index_sync_locked), a fork keeps the row it owns. One function answers both, so the row and
        // the pane cannot disagree.
        match self.kind() {
            SessionKind::Subagent | SessionKind::WorkflowActor => "subagent",
            // A fork carries the field (fork_session stamps Main) and keeps the parent that shows where
            // it came from: it is a root the user owns, so it stays "fork" and keeps its row.
            SessionKind::Main => {
                if self.parent_session_id.is_some() {
                    "fork"
                } else {
                    "interactive"
                }
            }
        }
    }
    fn derived_kind(&self) -> SessionKind {
        if self.workflow_actor {
            SessionKind::WorkflowActor
        } else if self.parent_session_id.is_some() {
            SessionKind::Subagent
        } else {
            SessionKind::Main
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The property, not the format: a permission id has to be unique across process restarts, because a
    /// notification outlives the process that posted it. Two mints never collide, and the id carries the
    /// instant it was minted at and the pid - so a fresh process starting from an empty counter mints from
    /// a new instant and a different pid, which is exactly the collision a per-process counter allowed.
    #[test]
    fn a_perm_id_is_unique_and_carries_its_mint_instant() {
        let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
        let a = perm_id();
        let b = perm_id();
        let after = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
        assert_ne!(a, b, "two mints are never the same id");
        let pid = format!("{:x}", std::process::id());
        for id in [&a, &b] {
            let rest = id.strip_prefix("perm_").expect("a permission id carries its own prefix");
            assert!(rest.ends_with(&pid), "the pid is part of the id, so two processes cannot share one: {id}");
            // the leading run is the mint instant in hex; it is a real instant, not a counter from zero
            let t = u64::from_str_radix(&rest[..rest.len() - pid.len() - 4], 16).expect("the instant is hex");
            assert!(t >= before && t <= after, "the instant leads the id and is the mint time: {id}");
        }
    }

    /// A thousand in one process: the counter alone would pass this, which is why the test above pins the
    /// instant and the pid. Together they are the property that survives a restart.
    #[test]
    fn a_thousand_perm_ids_are_all_distinct() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..1000 {
            assert!(seen.insert(perm_id()), "duplicate permission id");
        }
        assert_eq!(seen.len(), 1000);
        assert!(input_id().starts_with("input_"), "the user-input ids carry their own prefix");
    }
}
