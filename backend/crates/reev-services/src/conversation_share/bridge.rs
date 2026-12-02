//! Agent rows port (`conversationShareConnectionScope.ts`): the read surface
//! the share pipeline needs from the resident CLI agent. Implemented by the WS
//! v4_bridge (delta-24: `v4/conversation/rowsRange` etc.); the share
//! orchestration talks only to this trait, never to the bridge directly.
//!
//! Wire correspondence: every type maps 1:1 onto the zod schemas in
//! `zcode-protocol-v4/transport.ts` and `workflow-artifacts.ts` (camelCase
//! field names, int-valued numbers as u64, timestamps as f64 ms). Errors from
//! the bridge arrive as the original `fault.*` code in `ShareError.code`; the
//! service normalizes the connection-unavailable set
//! (`fault.conversation.rowsRangeConnectionUntrusted`,
//! `fault.connection.handshakeRequired`, `fault.connection.closed`).

use super::formatter::ShareError;
use super::rows::ConversationRow;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowTarget {
    pub row_id: u64,
    pub entity_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsRangeParams {
    pub session_id: String,
    /// Rows with rowId < beforeRowId; absent = from the current tail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before_row_id: Option<u64>,
    /// 1..=200 (`PROTOCOL_V4_LIMITS.rowsRangeMaxLimit`).
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RowsRangeResult {
    /// Ascending by rowId.
    pub rows: Vec<ConversationRow>,
    pub at_seq: f64,
    pub at_revision: u64,
    pub at_log_epoch: String,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChangesParams {
    pub session_id: String,
    pub target: RowTarget,
    pub base_revision: u64,
    pub base_log_epoch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub old_start: u64,
    pub old_lines: u64,
    pub new_start: u64,
    pub new_lines: u64,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChangeItem {
    pub path: String,
    pub additions: u64,
    pub deletions: u64,
    pub write_count: u64,
    pub tool_names: Vec<String>,
    pub patches: Vec<DiffHunk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChangesResult {
    pub files: u64,
    pub additions: u64,
    pub deletions: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    pub items: Vec<FileChangeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentReadParams {
    pub session_id: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub target: RowTarget,
    pub attachment_index: u64,
    pub offset: u64,
    /// 1..=`PROTOCOL_V4_LIMITS.attachmentChunkMaxBytes` (512 KiB).
    pub limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentReadResult {
    pub data_base64: String,
    pub media_type: String,
    pub total_bytes: u64,
    /// Offset of the next chunk; null when this chunk reached the end.
    pub next_offset: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentStatParams {
    pub session_id: String,
    #[serde(rename = "ref")]
    pub ref_: String,
    pub target: RowTarget,
    pub attachment_index: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentStatResult {
    pub media_type: String,
    pub total_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtime_ms: Option<f64>,
}

// ── workflow reads (ShareWorkflowReader) ──

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunsParams {
    pub session_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunSummary {
    pub run_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
    /// completed | errored | pending | running | stopped
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resumed_from: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_message: Option<String>,
    pub resumable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunsResult {
    /// Most recently updated first.
    pub runs: Vec<WorkflowRunSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunEventsParams {
    pub session_id: String,
    pub run_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunEvent {
    pub sequence: u64,
    #[serde(rename = "type")]
    pub type_: String,
    pub payload: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunEventsResult {
    pub events: Vec<WorkflowRunEvent>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactsParams {
    pub session_id: String,
    pub run_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifact {
    pub id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<Value>,
    pub version: u64,
    /// Version metadata, ascending; payloads stay `Value` (the share pipeline
    /// only forwards them).
    pub versions: Vec<Value>,
    pub item_count: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactsResult {
    pub artifacts: Vec<WorkflowRunArtifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactDataParams {
    pub session_id: String,
    pub run_id: String,
    pub artifact_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactDataItem {
    pub sequence: u64,
    pub site_id: String,
    pub ordinal: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fields: Option<Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactDataResult {
    pub items: Vec<WorkflowRunArtifactDataItem>,
    pub has_more: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactReadParams {
    pub session_id: String,
    pub run_id: String,
    pub artifact_id: String,
    pub version: u64,
    pub offset: u64,
    pub limit: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunArtifactReadResult {
    pub data_base64: String,
    pub media_type: String,
    pub total_bytes: u64,
    pub next_offset: Option<u64>,
}

/// The read port the WS v4_bridge implements. All calls are read-only,
/// stateless and safe to retry on timeout (the original query family's
/// contract). Synchronous: hub services are sync; the bridge implementation
/// blocks on its own transport.
pub trait ConversationRowsBridge: Send + Sync {
    fn rows_range(&self, params: &RowsRangeParams) -> Result<RowsRangeResult, ShareError>;
    fn file_changes(&self, params: &FileChangesParams) -> Result<FileChangesResult, ShareError>;
    fn attachment_read(
        &self,
        params: &AttachmentReadParams,
    ) -> Result<AttachmentReadResult, ShareError>;
    fn attachment_stat(
        &self,
        params: &AttachmentStatParams,
    ) -> Result<AttachmentStatResult, ShareError>;
    fn workflow_runs(&self, params: &WorkflowRunsParams)
        -> Result<WorkflowRunsResult, ShareError>;
    fn workflow_run_events(
        &self,
        params: &WorkflowRunEventsParams,
    ) -> Result<WorkflowRunEventsResult, ShareError>;
    fn workflow_run_artifacts(
        &self,
        params: &WorkflowRunArtifactsParams,
    ) -> Result<WorkflowRunArtifactsResult, ShareError>;
    fn workflow_run_artifact_data(
        &self,
        params: &WorkflowRunArtifactDataParams,
    ) -> Result<WorkflowRunArtifactDataResult, ShareError>;
    fn workflow_run_artifact_read(
        &self,
        params: &WorkflowRunArtifactReadParams,
    ) -> Result<WorkflowRunArtifactReadResult, ShareError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn wire_names_match_the_v4_schemas() {
        let p = RowsRangeParams {
            session_id: "s1".into(),
            before_row_id: Some(40),
            limit: 100,
        };
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            json!({"sessionId": "s1", "beforeRowId": 40, "limit": 100})
        );
        let t = RowTarget {
            row_id: 3,
            entity_id: "e1".into(),
        };
        let p = AttachmentStatParams {
            session_id: "s1".into(),
            ref_: "r".into(),
            target: t,
            attachment_index: 0,
        };
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            json!({"sessionId": "s1", "ref": "r", "target": {"rowId": 3, "entityId": "e1"}, "attachmentIndex": 0})
        );
        let r: WorkflowRunEventsResult = serde_json::from_value(json!({
            "events": [{"sequence": 1, "type": "run.started", "payload": {}}],
            "hasMore": true
        }))
        .unwrap();
        assert_eq!(r.events[0].type_, "run.started");
        assert!(r.has_more);
    }
}
