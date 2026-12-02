//! Command envelope, CAS rules, ack. Commands are admitted by the session owner; the envelope
//! is validated here (shape + the base-revision / base-logEpoch rules) before it is sent.
use serde::{Deserialize, Serialize};
use serde_json::Value;

macro_rules! command_types {
    ($($variant:ident => $name:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum CommandType { $( #[serde(rename = $name)] $variant ),* }
        impl CommandType {
            pub const ALL: &'static [CommandType] = &[ $( CommandType::$variant ),* ];
            pub fn as_str(&self) -> &'static str { match self { $( CommandType::$variant => $name ),* } }
        }
    };
}

command_types! {
    CreateSession => "createSession", CreateSelectionSideSession => "createSelectionSideSession",
    SendText => "sendText", SendGoalCommand => "sendGoalCommand", Stop => "stop", Compact => "compact",
    ForkAssistant => "forkAssistant", ApplyFileRewind => "applyFileRewind", EditUserQuery => "editUserQuery",
    RetryTurn => "retryTurn", SetAssistantFeedback => "setAssistantFeedback", SetHighspeedMetrics => "setHighspeedMetrics",
    SendQueuedNow => "sendQueuedNow", EditQueueItem => "editQueueItem", ReorderQueueItem => "reorderQueueItem",
    DeleteQueueItem => "deleteQueueItem", SetAutoDrain => "setAutoDrain", ResolveInteraction => "resolveInteraction",
    RespondWorkspaceHookReview => "respondWorkspaceHookReview", ToggleWorkspaceHookReviewItem => "toggleWorkspaceHookReviewItem",
    RevokeWorkspaceHookTrust => "revokeWorkspaceHookTrust", RequestWorkspaceHookReview => "requestWorkspaceHookReview",
    SnoozeInteractionAutoResolution => "snoozeInteractionAutoResolution", SwitchModelConfig => "switchModelConfig",
    SwitchCollaborationMode => "switchCollaborationMode", SetFollowupMode => "setFollowupMode",
    PauseGoal => "pauseGoal", ResumeGoal => "resumeGoal", CancelBackgroundWork => "cancelBackgroundWork",
    ResumeWorkflowRun => "resumeWorkflowRun", StartSavedWorkflow => "startSavedWorkflow",
    AmendWorkflowRunSettings => "amendWorkflowRunSettings", RenameSession => "renameSession",
    DeleteSession => "deleteSession", DiscardSharedContext => "discardSharedContext",
}

impl CommandType {
    /// CAS commands: the envelope must carry `baseRevision`.
    pub fn requires_base_revision(&self) -> bool {
        use CommandType::*;
        matches!(
            self,
            ApplyFileRewind
                | ForkAssistant
                | EditUserQuery
                | RetryTurn
                | SetAssistantFeedback
                | SendQueuedNow
                | EditQueueItem
                | ReorderQueueItem
                | DeleteQueueItem
                | SetAutoDrain
                | SwitchModelConfig
                | SwitchCollaborationMode
                | SetFollowupMode
                | PauseGoal
                | ResumeGoal
        )
    }
    /// Row-targeting commands: need `baseLogEpoch` and `payload.target {rowId, entityId}`.
    pub fn is_row_targeting(&self) -> bool {
        use CommandType::*;
        matches!(
            self,
            ApplyFileRewind
                | ForkAssistant
                | EditUserQuery
                | RetryTurn
                | SetAssistantFeedback
                | SetHighspeedMetrics
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommandEnvelope {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttft: Option<Value>,
    pub command_id: String,
    pub client_id: String,
    /// `null` only for createSession.
    pub session_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_revision: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_log_epoch: Option<String>,
    #[serde(rename = "type")]
    pub kind: CommandType,
    pub payload: Value,
    pub issued_at: serde_json::Number,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CommandError {
    #[error("invalid envelope: {0}")]
    Invalid(String),
    #[error("proto.missingBaseRevision")]
    MissingBaseRevision,
    #[error("CAS commands require baseRevision and baseLogEpoch")]
    MissingBaseLogEpoch,
    #[error("row targeting commands need payload.target {{rowId, entityId}}")]
    MissingTarget,
}

impl CommandError {
    pub fn reason_code(&self) -> &'static str {
        match self {
            Self::MissingBaseRevision
            | Self::MissingBaseLogEpoch
            | Self::MissingTarget
            | Self::Invalid(_) => "proto.invalidPayload",
        }
    }
}

/// Parse and check an envelope from untrusted JSON (reference `parseCommandEnvelope`).
pub fn parse_command_envelope(v: &Value) -> Result<CommandEnvelope, CommandError> {
    let env: CommandEnvelope =
        serde_json::from_value(v.clone()).map_err(|e| CommandError::Invalid(e.to_string()))?;
    if env.command_id.is_empty() || env.client_id.is_empty() {
        return Err(CommandError::Invalid("empty id".into()));
    }
    if env.kind.requires_base_revision() && env.base_revision.is_none() {
        return Err(CommandError::MissingBaseRevision);
    }
    if env.kind.is_row_targeting()
        && env
            .base_log_epoch
            .as_deref()
            .map_or(true, |s| s.trim().is_empty())
    {
        return Err(CommandError::MissingBaseLogEpoch);
    }
    if env.kind.is_row_targeting() {
        let t = env.payload.get("target");
        let ok = t.map_or(false, |t| {
            t.get("rowId").map_or(false, Value::is_u64)
                && t.get("entityId")
                    .and_then(Value::as_str)
                    .map_or(false, |s| !s.trim().is_empty())
        });
        if !ok {
            return Err(CommandError::MissingTarget);
        }
    }
    if env.session_id.is_none()
        && !matches!(
            env.kind,
            CommandType::CreateSession | CommandType::CreateSelectionSideSession
        )
    {
        return Err(CommandError::Invalid("sessionId required".into()));
    }
    Ok(env)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AckStatus {
    Accepted,
    Rejected,
    Stale,
    Duplicate,
    Noop,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandAck {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttft_excluded: Option<String>,
    pub command_id: String,
    pub status: AckStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub revision_at_decision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
}

impl CommandAck {
    /// `accepted` means admitted, not completed: effects arrive as topic frames.
    pub fn is_admitted(&self) -> bool {
        matches!(self.status, AckStatus::Accepted | AckStatus::Duplicate)
    }
    /// stale: client must refresh from the snapshot and re-issue explicitly (no auto-resend).
    pub fn needs_refresh(&self) -> bool {
        self.status == AckStatus::Stale
    }
}
