//! Wire types. Field names/optionality match sessions-index.ts (zod objects, non-strict on read:
//! unknown keys are ignored, as zod strips them). `strict` params use deny_unknown_fields.
use serde::{Deserialize, Serialize, Serializer};

/// `timestampSchema = z.number()`. Serialises integral values as JSON integers (JS `JSON.stringify` parity).
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(pub f64);
impl Serialize for Timestamp {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0.fract() == 0.0 && self.0.abs() < 9.007_199_254_740_992e15 {
            s.serialize_i64(self.0 as i64)
        } else {
            s.serialize_f64(self.0)
        }
    }
}
impl From<i64> for Timestamp {
    fn from(v: i64) -> Self {
        Timestamp(v as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SessionPhase {
    Draft,
    Prewarming,
    Running,
    CompletedSuccess,
    CompletedInterrupted,
    Error,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TitleSource {
    Default,
    Generated,
    Custom,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LastOutcome {
    Completed,
    Error,
    Interrupted,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GoalStatus {
    Active,
    Paused,
    Verifying,
    Verified,
    NotSatisfied,
    Failed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionKind {
    Permission,
    UserInput,
}

/// interactionAutoResolutionSchema (discriminated union on `state`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum AutoResolution {
    HiddenGrace(AutoWindow),
    VisibleCountdown(AutoWindow),
    #[serde(rename_all = "camelCase")]
    Snoozed {
        started_at: Timestamp,
        snoozed_at: Timestamp,
    },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoWindow {
    pub started_at: Timestamp,
    pub visible_at: Timestamp,
    pub deadline_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingInteractionHead {
    pub interaction_id: String,
    pub kind: InteractionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_resolution: Option<AutoResolution>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingInteractionSummary {
    pub permission_count: u32,
    pub user_input_count: u32,
}

/// A session's file-change totals, as the change recorder persists them next to the transcript
/// (`<sessions_root>/<session_id>/changes.json`). The field names follow the reference's `changeSummary`
/// and the legacy store's `summary_additions` / `summary_deletions` / `summary_files` columns.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    pub file_count: usize,
    pub added: usize,
    pub removed: usize,
    /// Per-file detail, passed through as the recorder wrote it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<serde_json::Value>,
    /// Files that changed but were too large to diff: counted in `file_count`, absent from `files`, so a
    /// surface can say why there is no diff instead of drawing an empty one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub over_cap: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub session_id: String,
    pub workspace_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_source: Option<TitleSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<LastOutcome>,
    pub phase: SessionPhase,
    pub session_ended: bool,
    pub has_background_work: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_activity: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_interaction: Option<PendingInteractionHead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_interaction_summary: Option<PendingInteractionSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal_status: Option<GoalStatus>,
    /// The session's file-change totals. Absent when the session recorded no edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_summary: Option<ChangeSummary>,
    pub last_activity_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_assistant_preview: Option<String>,
    pub created_at: Timestamp,
    #[serde(default, skip_serializing_if = "is_false")]
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub archived: bool,
    /// The session's transcript file on disk: `<sessions root>/<session id>/messages.jsonl`.
    ///
    /// Derived, never stored. The whole input is the session id and the sessions root the host already owns, so
    /// there is no state here to keep in sync and nothing to migrate. The host fills it so a surface that shows
    /// the path never has to rebuild the directory rule itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_file_path: Option<String>,
    /// The session's own event log: `<sessions root>/<session id>/events.jsonl`. Same derivation, same rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_log_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionsIndexSnapshot {
    pub protocol_version: u8, // literal 1
    pub workspace_id: String,
    pub log_epoch: String,
    pub sessions: Vec<SessionSummary>,
}

#[allow(clippy::large_enum_variant)] // TS-mirrored wire shape; deltas are low-frequency
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum SessionsIndexDelta {
    #[serde(rename = "session.upserted")]
    Upserted { session: SessionSummary },
    #[serde(rename = "session.removed", rename_all = "camelCase")]
    Removed { session_id: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FramePayload {
    Snapshot { snapshot: SessionsIndexSnapshot },
    Deltas { deltas: Vec<SessionsIndexDelta> },
}

/// sessionsIndexTopicFrameSchema: (fromSeq, toSeq] accounting; snapshot frames have fromSeq 0.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionsIndexTopicFrame {
    pub topic: String,
    pub subscription_id: String,
    pub from_seq: u64,
    pub to_seq: u64,
    pub sent_at: Timestamp,
    pub payload: FramePayload,
}
impl SessionsIndexTopicFrame {
    /// Mirror of the zod `superRefine` on topic.
    pub fn validate(&self) -> Result<(), &'static str> {
        match parse_sessions_index_topic(&self.topic) {
            Some(_) => Ok(()),
            None => Err("invalid sessions-index topic"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeliveryKind {
    Initial,
    Online,
    Recovery,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileParams {
    pub workspace_id: String,
    pub session_ids: Vec<String>,
}
impl ReconcileParams {
    /// `.min(1)` on strings, `.max(256)` on the array.
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.workspace_id.is_empty() || self.session_ids.len() > 256 || self.session_ids.iter().any(|s| s.is_empty()) {
            return Err("invalid sessions-index reconcile params");
        }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ReconcileEntry {
    Existing(ReconcileExisting),
    Missing(ReconcileMissing),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileExisting {
    pub session_id: String,
    pub exists: bool, // literal true
    pub deleted: bool,
    pub title: String,
    pub title_source: TitleSource,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<LastOutcome>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileMissing {
    pub session_id: String,
    pub exists: bool,  // literal false
    pub deleted: bool, // literal false
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReconcileResult {
    pub sessions: Vec<ReconcileEntry>,
}

pub fn sessions_index_topic(workspace_id: &str) -> String {
    format!("sessions-index/{workspace_id}")
}
pub fn parse_sessions_index_topic(topic: &str) -> Option<&str> {
    let id = topic.strip_prefix("sessions-index/")?;
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}
