//! Records and vocabulary of the engine (port of `engine/types.ts`). Events stay JSON objects
//! (`{"type": ..., ...}`) so the journal and the WS progress payloads are byte-compatible with the
//! reference; typed constructors live in `ev`.

use crate::errors::WorkflowError;
use serde_json::{json, Map, Value};

pub const REPAIR_ATTEMPTS: u32 = 3;
pub const NUDGE_ATTEMPTS: u32 = 1;
pub const INSTRUCTIONS_HEAD_MAX_CHARS: usize = 240;
pub const WORLD_READ_INPUT_MAX_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InstanceRef {
    pub site_id: String,
    pub ordinal: u32,
}
pub type ActorRef = InstanceRef;

impl InstanceRef {
    pub fn new(site_id: impl Into<String>, ordinal: u32) -> Self {
        Self { site_id: site_id.into(), ordinal }
    }
    /// `refToString`: `siteId@ordinal`.
    pub fn key(&self) -> String {
        format!("{}@{}", self.site_id, self.ordinal)
    }
    pub fn to_json(&self) -> Value {
        json!({"siteId": self.site_id, "ordinal": self.ordinal})
    }
    pub fn from_json(v: &Value) -> Option<InstanceRef> {
        Some(InstanceRef { site_id: v.get("siteId")?.as_str()?.to_string(), ordinal: v.get("ordinal")?.as_u64()? as u32 })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Pending,
    Running,
    Completed,
    Errored,
    Stopped,
}
impl RunStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            RunStatus::Pending => "pending",
            RunStatus::Running => "running",
            RunStatus::Completed => "completed",
            RunStatus::Errored => "errored",
            RunStatus::Stopped => "stopped",
        }
    }
    pub fn parse(s: &str) -> Option<RunStatus> {
        Some(match s {
            "pending" => RunStatus::Pending,
            "running" => RunStatus::Running,
            "completed" => RunStatus::Completed,
            "errored" => RunStatus::Errored,
            "stopped" => RunStatus::Stopped,
            _ => return None,
        })
    }
    pub fn is_terminal(&self) -> bool {
        matches!(self, RunStatus::Completed | RunStatus::Errored | RunStatus::Stopped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    User,
    Model,
    Provider,
    Interrupted,
    Superseded,
}
impl StopReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            StopReason::User => "user",
            StopReason::Model => "model",
            StopReason::Provider => "provider",
            StopReason::Interrupted => "interrupted",
            StopReason::Superseded => "superseded",
        }
    }
    pub fn parse(s: &str) -> Option<StopReason> {
        Some(match s {
            "user" => StopReason::User,
            "model" => StopReason::Model,
            "provider" => StopReason::Provider,
            "interrupted" => StopReason::Interrupted,
            "superseded" => StopReason::Superseded,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    Ask,
    WorldRead,
    WorldRun,
    Report,
    Artifact,
}
impl NodeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            NodeKind::Ask => "ask",
            NodeKind::WorldRead => "world-read",
            NodeKind::WorldRun => "world-run",
            NodeKind::Report => "report",
            NodeKind::Artifact => "artifact",
        }
    }
}
pub const NODE_KINDS: [NodeKind; 5] = [NodeKind::Ask, NodeKind::WorldRead, NodeKind::WorldRun, NodeKind::Report, NodeKind::Artifact];
/// Kinds a resume replays through the scheduler (everything but reports and artifacts).
pub const REPLAY_WORK_KINDS: [NodeKind; 3] = [NodeKind::Ask, NodeKind::WorldRead, NodeKind::WorldRun];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeStatus {
    Running,
    Completed,
    Failed,
}
impl NodeStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            NodeStatus::Running => "running",
            NodeStatus::Completed => "completed",
            NodeStatus::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub max_concurrency: u32,
}
impl Caps {
    pub fn to_json(&self) -> Value {
        json!({"maxConcurrency": self.max_concurrency})
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Persona {
    pub name: Option<String>,
    pub system: Option<String>,
    pub model: Option<String>,
}
impl Persona {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(n) = &self.name {
            m.insert("name".into(), json!(n));
        }
        if let Some(s) = &self.system {
            m.insert("system".into(), json!(s));
        }
        if let Some(x) = &self.model {
            m.insert("model".into(), json!(x));
        }
        Value::Object(m)
    }
}
/// `normalizePersona(name, persona)`: a string persona is the system prompt; persona.name beats `name`.
pub fn normalize_persona(name: Option<&str>, persona: Option<&Value>) -> Persona {
    let mut p = Persona::default();
    match persona {
        Some(Value::String(s)) => p.system = Some(s.clone()),
        Some(Value::Object(o)) => {
            p.name = o.get("name").and_then(Value::as_str).map(str::to_string);
            p.system = o.get("system").and_then(Value::as_str).map(str::to_string);
            p.model = o.get("model").and_then(Value::as_str).map(str::to_string);
        }
        _ => {}
    }
    if p.name.is_none() {
        p.name = name.map(str::to_string);
    }
    p
}

#[derive(Debug, Clone, PartialEq)]
pub struct AskSpec {
    pub typed: bool,
    pub schema: Option<Value>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AskMessage {
    pub instructions: String,
    pub typed: bool,
    pub schema: Option<Value>,
}
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct AskStats {
    pub tokens: u64,
    pub tool_calls: u64,
    pub turns: u64,
    pub world_tool_calls: Option<u64>,
}
impl AskStats {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("tokens".into(), json!(self.tokens));
        m.insert("toolCalls".into(), json!(self.tool_calls));
        m.insert("turns".into(), json!(self.turns));
        if let Some(w) = self.world_tool_calls {
            m.insert("worldToolCalls".into(), json!(w));
        }
        Value::Object(m)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionRef {
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SubmitVerdict {
    Accept,
    Reject(Vec<crate::errors::Violation>),
    Nudge,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RunRecord {
    pub run_id: String,
    pub parent_session_id: Option<String>,
    pub cwd: Option<String>,
    pub name: Option<String>,
    pub tool_call_id: Option<String>,
    pub script_text: Option<String>,
    pub script_hash: Option<String>,
    pub args: Option<Value>,
    pub resumed_from: Option<String>,
    pub caps: Option<Caps>,
    pub spent_tokens: u64,
    pub status: Option<RunStatus>,
    pub stop_reason: Option<StopReason>,
    pub superseded_by: Option<String>,
    pub failure: Option<Value>,
    pub result: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ActorRecord {
    pub run_id: String,
    pub site_id: String,
    pub ordinal: u32,
    pub name: Option<String>,
    pub persona: Option<Persona>,
    pub session_id: Option<String>,
    pub resolved_model: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NodeRecord {
    pub run_id: String,
    pub site_id: String,
    pub ordinal: u32,
    pub kind: NodeKind,
    pub actor_site_id: Option<String>,
    pub actor_ordinal: Option<u32>,
    pub actor_seq: Option<u32>,
    pub input_hash: String,
    pub status: NodeStatus,
    pub result: Option<Value>,
    pub error: Option<Value>,
    pub stats: Option<AskStats>,
    pub artifact_id: Option<String>,
    pub input: Option<Value>,
    pub message_boundary: Option<u32>,
}
impl NodeRecord {
    pub fn new(run_id: &str, instance: &InstanceRef, kind: NodeKind, input_hash: &str, status: NodeStatus) -> Self {
        Self {
            run_id: run_id.to_string(),
            site_id: instance.site_id.clone(),
            ordinal: instance.ordinal,
            kind,
            actor_site_id: None,
            actor_ordinal: None,
            actor_seq: None,
            input_hash: input_hash.to_string(),
            status,
            result: None,
            error: None,
            stats: None,
            artifact_id: None,
            input: None,
            message_boundary: None,
        }
    }
    pub fn instance(&self) -> InstanceRef {
        InstanceRef::new(self.site_id.clone(), self.ordinal)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredEvent {
    pub sequence: u64,
    pub event: Value,
    pub time_created: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunSettlementRecord {
    pub stop_reason: Option<StopReason>,
    pub superseded_by: Option<String>,
    pub failure: Option<Value>,
    pub result: Option<Value>,
}

/// How a run ended (the `settled` promise value of the reference engine).
#[derive(Debug, Clone, PartialEq)]
pub enum RunSettlement {
    Completed { artifact: Value },
    Stopped { reason: StopReason, superseded_by: Option<String>, error: Option<WorkflowError> },
    Errored { error: WorkflowError },
}

/// Event constructors. An event is `{"type": <kind>, ...fields}`.
pub fn ev(kind: &str, fields: Value) -> Value {
    let mut m = Map::new();
    m.insert("type".into(), json!(kind));
    if let Value::Object(f) = fields {
        for (k, v) in f {
            m.insert(k, v);
        }
    }
    Value::Object(m)
}
pub fn ev_type(e: &Value) -> &str {
    e.get("type").and_then(Value::as_str).unwrap_or("")
}
