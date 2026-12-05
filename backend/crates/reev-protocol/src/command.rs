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
    AmendWorkflowRunSettings => "amendWorkflowRunSettings", RenameSession => "renameSession", SetSessionPinned => "setSessionPinned", SetSessionArchived => "setSessionArchived",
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
    /// Session-level preference commands: CAS commands whose payload carries no row, queue item or
    /// turn reference, so an exact revision match protects nothing - and the revision moves on every
    /// streaming frame while a turn runs, which makes the match stale on nearly every call. The
    /// publisher rebases these instead of rejecting them (see `CommandInbox::admit`).
    pub fn is_session_level_preference(&self) -> bool {
        use CommandType::*;
        matches!(
            self,
            SwitchModelConfig
                | SwitchCollaborationMode
                | SetFollowupMode
                | PauseGoal
                | ResumeGoal
                | SetAutoDrain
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

/// Structured origin of a user input (reference `conversationInputSourceSchema`,
/// shared/src/zcode-protocol-v4/input-intent.ts). Rides `payload.source` on `sendText`,
/// persists on the canonical input intent, and projects onto the `userInput` row as `source`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum ConversationInputSource {
    /// Plugin UI sent the message on the user's behalf (`ui/message`).
    #[serde(rename = "pluginUi")]
    PluginUi {
        #[serde(rename = "pluginId")]
        plugin_id: String,
        #[serde(rename = "toolCallId")]
        tool_call_id: String,
    },
    /// Gen-UI card follow-up: path identifies the page, title is display metadata.
    #[serde(rename = "genUi")]
    GenUi {
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
}

/// Parse and validate a `payload.source` value (zod: strict objects, `pluginId`/`toolCallId`
/// min 1, `path` 1..=4096, `title` max 250; zod string lengths count UTF-16 code units, and
/// `.optional()` accepts absent but not `null`).
pub fn parse_input_source(v: &Value) -> Result<ConversationInputSource, CommandError> {
    if v.get("title").is_some_and(Value::is_null) {
        return Err(CommandError::Invalid(
            "payload.source.title must be a string, not null".into(),
        ));
    }
    let s: ConversationInputSource = serde_json::from_value(v.clone())
        .map_err(|e| CommandError::Invalid(format!("payload.source: {e}")))?;
    let utf16_len = |s: &str| s.encode_utf16().count();
    let ok = match &s {
        ConversationInputSource::PluginUi {
            plugin_id,
            tool_call_id,
        } => !plugin_id.is_empty() && !tool_call_id.is_empty(),
        ConversationInputSource::GenUi { path, title } => {
            (1..=4096).contains(&utf16_len(path))
                && title.as_ref().map_or(true, |t| utf16_len(t) <= 250)
        }
    };
    if !ok {
        return Err(CommandError::Invalid(
            "payload.source: field length limits violated".into(),
        ));
    }
    Ok(s)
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
    // TS admission validates the whole payload with the sendText zod schema; the hub keeps
    // payloads free-form but still validates `source`, since it persists onto rows verbatim.
    if env.kind == CommandType::SendText {
        if let Some(src) = env.payload.get("source") {
            parse_input_source(src)?;
        }
    }
    Ok(env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_level_preferences_stay_cas_commands() {
        // the predicate only narrows the guard in the publisher: it never widens the CAS set, and it must
        // never catch a row-targeting command, whose epoch and target checks run separately.
        for k in CommandType::ALL {
            if k.is_session_level_preference() {
                assert!(
                    k.requires_base_revision(),
                    "{} is exempt but not a CAS command",
                    k.as_str()
                );
                assert!(
                    !k.is_row_targeting(),
                    "{} is exempt but row-targeting",
                    k.as_str()
                );
            }
        }
        let mut exempt: Vec<&str> = CommandType::ALL
            .iter()
            .filter(|k| k.is_session_level_preference())
            .map(|k| k.as_str())
            .collect();
        exempt.sort_unstable();
        assert_eq!(
            exempt,
            [
                "pauseGoal",
                "resumeGoal",
                "setAutoDrain",
                "setFollowupMode",
                "switchCollaborationMode",
                "switchModelConfig"
            ]
        );
    }

    fn env_with_payload(payload: Value) -> Value {
        json!({
            "commandId": "c1", "clientId": "cl1", "sessionId": "s1",
            "type": "sendText", "payload": payload, "issuedAt": 1,
        })
    }

    #[test]
    fn input_source_accepts_both_variants() {
        let p = parse_input_source(&json!({"kind": "pluginUi", "pluginId": "p1", "toolCallId": "t1"})).unwrap();
        assert_eq!(
            p,
            ConversationInputSource::PluginUi {
                plugin_id: "p1".into(),
                tool_call_id: "t1".into()
            }
        );
        let g = parse_input_source(&json!({"kind": "genUi", "path": "/page"})).unwrap();
        assert_eq!(
            g,
            ConversationInputSource::GenUi {
                path: "/page".into(),
                title: None
            }
        );
        let g = parse_input_source(&json!({"kind": "genUi", "path": "/p", "title": "Tweak panel"})).unwrap();
        assert_eq!(
            g,
            ConversationInputSource::GenUi {
                path: "/p".into(),
                title: Some("Tweak panel".into())
            }
        );
        // round trip keeps the wire shape (camelCase keys, title dropped when absent)
        let v = serde_json::to_value(&g).unwrap();
        assert_eq!(v, json!({"kind": "genUi", "path": "/p", "title": "Tweak panel"}));
        let v = serde_json::to_value(&ConversationInputSource::GenUi {
            path: "/p".into(),
            title: None,
        })
        .unwrap();
        assert_eq!(v, json!({"kind": "genUi", "path": "/p"}));
    }

    #[test]
    fn input_source_rejects_bad_shapes() {
        // unknown kind
        assert!(parse_input_source(&json!({"kind": "other"})).is_err());
        // strict objects: unknown keys rejected
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "/p", "extra": 1})).is_err());
        assert!(parse_input_source(&json!({"kind": "pluginUi", "pluginId": "p", "toolCallId": "t", "x": 1})).is_err());
        // min 1 on ids and path
        assert!(parse_input_source(&json!({"kind": "pluginUi", "pluginId": "", "toolCallId": "t"})).is_err());
        assert!(parse_input_source(&json!({"kind": "genUi", "path": ""})).is_err());
        // path over 4096 UTF-16 units, title over 250
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "a".repeat(4097)})).is_err());
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "a".repeat(4096)})).is_ok());
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "/p", "title": "t".repeat(251)})).is_err());
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "/p", "title": "t".repeat(250)})).is_ok());
        // absent title ok, null title rejected (zod .optional() rejects explicit null)
        assert!(parse_input_source(&json!({"kind": "genUi", "path": "/p", "title": null})).is_err());
        // non-object / wrong types
        assert!(parse_input_source(&json!("genUi")).is_err());
        assert!(parse_input_source(&json!({"kind": "genUi", "path": 5})).is_err());
    }

    #[test]
    fn envelope_validates_send_text_source() {
        let ok = parse_command_envelope(&env_with_payload(
            json!({"text": "hi", "source": {"kind": "genUi", "path": "/p"}}),
        ));
        assert!(ok.is_ok());
        let no_source = parse_command_envelope(&env_with_payload(json!({"text": "hi"})));
        assert!(no_source.is_ok());
        let bad = parse_command_envelope(&env_with_payload(
            json!({"text": "hi", "source": {"kind": "genUi"}}),
        ));
        assert!(matches!(bad, Err(CommandError::Invalid(_))));
        // other command types are not constrained by the sendText schema
        let other = parse_command_envelope(&json!({
            "commandId": "c1", "clientId": "cl1", "sessionId": "s1",
            "type": "stop", "payload": {"source": {"kind": "genUi"}}, "issuedAt": 1,
        }));
        assert!(other.is_ok());
    }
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
