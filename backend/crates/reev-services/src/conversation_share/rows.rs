//! `ConversationRow` v4 wire model (`zcode-protocol-v4/rows.ts`), scoped to the
//! fields the share pipeline reads and writes. Row kinds stay a closed set on
//! deserialize (unknown kinds fail, like the zod discriminated union); nested
//! decorative payloads the share layers never inspect stay `Value`.
//!
//! Structural rules from the original: rows are self-contained, structural
//! change replaces the whole row, text growth uses deltas, a turn is a label
//! on the row, not a container.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub type Timestamp = f64;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowBase {
    pub row_id: f64,
    pub turn_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_turn_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<String>,
    pub created_at: Timestamp,
    pub created_at_seq: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actions: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentRef {
    #[serde(rename = "ref")]
    pub ref_: String,
    pub file_name: String,
    pub mime: String,
    pub bytes: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_count: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnHeaderRow {
    #[serde(flatten)]
    pub base: RowBase,
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub history_round_count: Option<f64>,
    pub state: String,
    pub started_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_duration_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_duration_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_duration_ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_segments: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_meta: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_launch: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_changes: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserInputRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_group_source: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_quotes: Option<Value>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epilogue_start: Option<f64>,
    pub origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin_meta: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_launch: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guided: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_source_command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highspeed: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<AttachmentRef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantTextRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_response_id: Option<String>,
    pub text: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feedback: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_response_id: Option<String>,
    pub text: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolOutput {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assistant_response_id: Option<String>,
    pub tool_call_id: String,
    pub tool_name: String,
    pub status: String,
    pub input_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cua_app: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<ToolOutput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_preview: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval_interaction_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backgrounded: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactRow {
    #[serde(flatten)]
    pub base: RowBase,
    pub artifact_version_id: String,
    pub logical_artifact_key: String,
    pub display_name: String,
    pub artifact_type: String,
    pub mime_type: String,
    pub size_bytes: f64,
    pub sha256: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubagentRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_tool_call_id: Option<String>,
    pub subagent_type: String,
    pub status: String,
    pub summary_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub child_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backgrounded: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HookInvocationRow {
    #[serde(flatten)]
    pub base: RowBase,
    pub hook_invocation_id: String,
    pub hook_event_name: String,
    pub hook_count: f64,
    pub state: String,
    pub started_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<f64>,
    pub lane: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_tool_call_id: Option<String>,
    pub executions: Vec<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineMarkerRow {
    #[serde(flatten)]
    pub base: RowBase,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_command_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lane: Option<String>,
    pub marker: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConversationRow {
    TurnHeader(TurnHeaderRow),
    UserInput(UserInputRow),
    AssistantText(AssistantTextRow),
    Reasoning(ReasoningRow),
    ToolCall(ToolCallRow),
    Artifact(ArtifactRow),
    Subagent(SubagentRow),
    HookInvocation(HookInvocationRow),
    TimelineMarker(TimelineMarkerRow),
}

impl ConversationRow {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::TurnHeader(_) => "turnHeader",
            Self::UserInput(_) => "userInput",
            Self::AssistantText(_) => "assistantText",
            Self::Reasoning(_) => "reasoning",
            Self::ToolCall(_) => "toolCall",
            Self::Artifact(_) => "artifact",
            Self::Subagent(_) => "subagent",
            Self::HookInvocation(_) => "hookInvocation",
            Self::TimelineMarker(_) => "timelineMarker",
        }
    }

    pub fn base(&self) -> &RowBase {
        match self {
            Self::TurnHeader(r) => &r.base,
            Self::UserInput(r) => &r.base,
            Self::AssistantText(r) => &r.base,
            Self::Reasoning(r) => &r.base,
            Self::ToolCall(r) => &r.base,
            Self::Artifact(r) => &r.base,
            Self::Subagent(r) => &r.base,
            Self::HookInvocation(r) => &r.base,
            Self::TimelineMarker(r) => &r.base,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn merge_base(extra: Value) -> Value {
        let mut m = serde_json::Map::new();
        m.insert("rowId".into(), 1.into());
        m.insert("turnId".into(), "t1".into());
        m.insert("createdAt".into(), 1.0.into());
        m.insert("createdAtSeq".into(), 1.into());
        if let Value::Object(o) = extra {
            m.extend(o);
        }
        Value::Object(m)
    }

    fn base_json() -> Value {
        serde_json::json!({
            "rowId": 1, "turnId": "t1", "createdAt": 1700000000000.0, "createdAtSeq": 1
        })
    }

    #[test]
    fn roundtrip_all_kinds() {
        let samples = vec![
            merge_base(serde_json::json!({"kind": "turnHeader", "origin": "userInput", "state": "completedSuccess", "startedAt": 1.0})),
            merge_base(serde_json::json!({"kind": "userInput", "text": "hi", "origin": "realUser"})),
            merge_base(serde_json::json!({"kind": "assistantText", "text": "ok", "state": "complete"})),
            merge_base(serde_json::json!({"kind": "reasoning", "text": "thinking", "state": "complete"})),
            merge_base(serde_json::json!({"kind": "toolCall", "toolCallId": "c1", "toolName": "bash", "status": "success", "inputText": "ls"})),
            merge_base(serde_json::json!({"kind": "artifact", "artifactVersionId": "v1", "logicalArtifactKey": "k", "displayName": "a.pdf", "artifactType": "pdf", "mimeType": "application/pdf", "sizeBytes": 10, "sha256": "a".repeat(64), "ref": "zcode-artifact://share/v1", "state": "current"})),
            merge_base(serde_json::json!({"kind": "subagent", "subagentType": "explore", "status": "running", "summaryText": "s"})),
            merge_base(serde_json::json!({"kind": "hookInvocation", "hookInvocationId": "h1", "hookEventName": "Stop", "hookCount": 1, "state": "completed", "startedAt": 1.0, "lane": "assistantWork", "executions": []})),
            merge_base(serde_json::json!({"kind": "timelineMarker", "marker": {"type": "goalSet", "objective": "ship"}})),
        ];
        for s in samples {
            let row: ConversationRow = serde_json::from_value(s.clone()).expect("parse");
            assert_eq!(row.kind(), s["kind"].as_str().unwrap());
            let out = serde_json::to_value(&row).unwrap();
            assert_eq!(out["kind"], s["kind"]);
        }
    }

    #[test]
    fn unknown_kind_fails_closed() {
        let v = merge_base(serde_json::json!({"kind": "futureKind"}));
        assert!(serde_json::from_value::<ConversationRow>(v).is_err());
    }

    #[test]
    fn user_input_attachments_parse() {
        let v = merge_base(serde_json::json!({"kind": "userInput", "text": "see file", "origin": "realUser",
            "attachments": [{"ref": "zcode-artifact://share/av1", "fileName": "a.png", "mime": "image/png", "bytes": 5}]}));
        let row: ConversationRow = serde_json::from_value(v).unwrap();
        let ConversationRow::UserInput(u) = row else { panic!() };
        let atts = u.attachments.unwrap();
        assert_eq!(atts[0].ref_, "zcode-artifact://share/av1");
    }
}
