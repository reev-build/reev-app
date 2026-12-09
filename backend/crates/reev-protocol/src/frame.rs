//! Logical topic frames, conversation snapshot, rows, delta ops.
//!
//! Typing policy: identity, ordering and row-window fields are fully typed. The large nested
//! state objects (control, availability, config, usage, queue, ...) are kept as JSON values
//! because the client replaces them whole by key and never deep-merges. Their presence and JSON
//! type are validated (see [`ConversationSnapshot::validate`]); field-level typing of those
//! objects belongs to the state layer, which owns the UI model.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const STREAMABLE_PATHS: [&str; 4] = ["text", "inputText", "output.text", "summaryText"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StreamPath {
    #[serde(rename = "text")]
    Text,
    #[serde(rename = "inputText")]
    InputText,
    #[serde(rename = "output.text")]
    OutputText,
    #[serde(rename = "summaryText")]
    SummaryText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RowKind {
    TurnHeader,
    UserInput,
    AssistantText,
    Reasoning,
    ToolCall,
    Artifact,
    Subagent,
    HookInvocation,
    TimelineMarker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub row_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    pub kind: RowKind,
    /// Kind-specific fields (text, toolName, status, input, output, ...), preserved verbatim.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsWindow {
    pub window: Vec<Row>,
    pub total_count: u64,
    pub first_row_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSnapshot {
    pub protocol_version: u32,
    pub session_id: String,
    pub log_epoch: String,
    pub seq: u64,
    pub revision: u64,
    pub rows: RowsWindow,
    /// All other state keys, replaced whole by `state.updated`.
    #[serde(flatten)]
    pub state: Map<String, Value>,
}

/// Required state keys and the JSON kind each must have.
const REQUIRED_STATE: &[(&str, &str)] = &[
    ("control", "object"),
    ("availability", "object"),
    ("inputRouting", "object"),
    ("meta", "object"),
    ("config", "object"),
    ("usage", "object"),
    ("queue", "object"),
    ("pendingInteractions", "array"),
    ("pendingCommands", "array"),
    ("backgroundWorks", "array"),
];
/// Required but nullable.
const NULLABLE_STATE: &[&str] = &["modelTransition", "goal", "plan", "workspaceHookAdmission"];
pub const STATE_PATCH_KEYS: &[&str] = &[
    "runtimeInitialization",
    "revision",
    "control",
    "sharedContextImport",
    "availability",
    "inputRouting",
    "meta",
    "config",
    "modelTransition",
    "usage",
    "queue",
    "pendingInteractions",
    /// The last interaction's outcome, when the engine said why it ended (an auto-resolved question).
    /// Null for an answer a person gave, so a reason cannot outlive the resolution it describes.
    "resolvedInteraction",
    "pendingCommands",
    "backgroundWorks",
    "subagents",
    "workflowRuns",
    "goal",
    "plan",
    "workspaceHookAdmission",
];

fn kind_ok(v: &Value, k: &str) -> bool {
    match k {
        "object" => v.is_object(),
        "array" => v.is_array(),
        _ => false,
    }
}

impl ConversationSnapshot {
    pub fn validate(&self) -> Result<(), String> {
        if self.protocol_version != 1 {
            return Err("snapshot protocolVersion".into());
        }
        for (k, kind) in REQUIRED_STATE {
            match self.state.get(*k) {
                Some(v) if kind_ok(v, kind) => {}
                _ => return Err(format!("snapshot.{k} missing or not {kind}")),
            }
        }
        for k in NULLABLE_STATE {
            // Normalised form: absent is treated as null by consumers; wrong type is rejected.
            if let Some(v) = self.state.get(*k) {
                if !(v.is_null() || v.is_object()) {
                    return Err(format!("snapshot.{k} type"));
                }
            }
        }
        let title_source = self.state["meta"]
            .get("titleSource")
            .and_then(Value::as_str);
        if !matches!(title_source, Some("default" | "generated" | "custom"))
            || !self.state["meta"]
                .get("title")
                .map_or(false, Value::is_string)
        {
            return Err("snapshot.meta".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum Delta {
    #[serde(rename = "row.appended")]
    RowAppended { row: Row },
    #[serde(rename = "row.upserted")]
    RowUpserted { row: Row },
    #[serde(rename = "row.removed", rename_all = "camelCase")]
    RowRemoved { from_row_id: u64 },
    #[serde(rename = "row.delta", rename_all = "camelCase")]
    RowDelta {
        row_id: u64,
        path: StreamPath,
        append: String,
    },
    #[serde(rename = "state.updated")]
    StateUpdated { patch: Map<String, Value> },
    #[serde(rename = "pluginUi.resourceUpdated")]
    PluginResourceUpdated {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
    #[serde(rename = "pluginUi.resourceListChanged")]
    PluginResourceListChanged {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
    #[serde(rename = "pluginUi.instanceClosed")]
    PluginInstanceClosed {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
    #[serde(rename = "pluginUi.appToolCall")]
    PluginAppToolCall {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
    #[serde(rename = "workflowRun.updated")]
    WorkflowRunUpdated {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
    #[serde(rename = "workflowRun.removed")]
    WorkflowRunRemoved {
        #[serde(flatten)]
        data: Map<String, Value>,
    },
}

impl Delta {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Delta::StateUpdated { patch } => {
                for k in patch.keys() {
                    if !STATE_PATCH_KEYS.contains(&k.as_str()) {
                        return Err(format!("unknown state patch key {k}"));
                    }
                }
                if let Some(r) = patch.get("revision") {
                    if !r.is_u64() {
                        return Err("patch.revision".into());
                    }
                }
                Ok(())
            }
            Delta::WorkflowRunUpdated { data: m } | Delta::WorkflowRunRemoved { data: m } => {
                if m.get("runId").map_or(false, Value::is_string)
                    && m.get("revision").map_or(false, Value::is_number)
                {
                    Ok(())
                } else {
                    Err("workflowRun op needs runId and revision".into())
                }
            }
            _ => Ok(()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Payload {
    Snapshot { snapshot: ConversationSnapshot },
    Deltas { deltas: Vec<Delta> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicFrame {
    pub topic: String,
    pub subscription_id: String,
    pub from_seq: u64,
    pub to_seq: u64,
    pub sent_at: serde_json::Number,
    pub payload: Payload,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttft: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttft_related: Option<Vec<Value>>,
}

impl TopicFrame {
    pub fn validate(&self) -> Result<(), String> {
        let rest = self.topic.strip_prefix("conversation/").unwrap_or("");
        if rest.is_empty() {
            return Err("invalid conversation topic".into());
        }
        if self.ttft_related.as_ref().map_or(false, |v| v.len() > 16) {
            return Err("ttftRelated".into());
        }
        match &self.payload {
            Payload::Snapshot { snapshot } => snapshot.validate(),
            Payload::Deltas { deltas } => deltas.iter().try_for_each(Delta::validate),
        }
    }
    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).expect("frame serializes")
    }
}

/// Validator for the assembler: true iff `v` parses and validates as a conversation frame.
pub fn is_valid_conversation_frame(v: &Value) -> bool {
    serde_json::from_value::<TopicFrame>(v.clone()).map_or(false, |f| f.validate().is_ok())
}
