//! Bots wire contract and persisted-file validation. Ports shared/src/bots.ts (+ the schemas it pulls
//! from channel-mention / model-selection). Every zod `.strict()` object is `deny_unknown_fields`;
//! refinements (min length, ranges, url, cross-field superRefine) run in `validate()`.
//! Unknown-shape sub-schemas owned elsewhere (protocol trace, permission response, quotes) stay `Value`.
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub type R = Result<(), String>;
pub const BOT_PROVIDERS: [&str; 7] = ["telegram", "webhook", "feishu", "lark", "weixin", "discord", "wecom"];
pub const REPLY_MODES: [&str; 4] = ["assistant_changes", "assistant_toolcalls_changes", "summary_changes", "streaming_card"];
pub const BOT_TASK_BROADCAST_CHANNEL: &str = "bots:task";
pub const BOT_TASK_STREAM_BROADCAST_CHANNEL: &str = "bots:task-stream";
/// Historic agent providers all normalize to the single current one.
pub const AGENT_PROVIDER: &str = "glm";
const LEGACY_PROVIDERS: [&str; 5] = ["codex", "claude", "opencode", "gemini", "glm"];

fn nz(s: &str, p: &str) -> R { if s.is_empty() { Err(format!("{p}: must not be empty")) } else { Ok(()) } }
fn nz_opt(s: &Option<String>, p: &str) -> R { s.as_deref().map_or(Ok(()), |v| nz(v, p)) }
fn trimmed_nz(s: &str, p: &str) -> R { if s.trim().is_empty() { Err(format!("{p}: must not be empty")) } else { Ok(()) } }
fn url_ok(s: &str, p: &str) -> R {
    match s.split_once("://") {
        Some((sch, rest)) if !sch.is_empty() && sch.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)) && !rest.is_empty() && !s.contains(char::is_whitespace) => Ok(()),
        _ => Err(format!("{p}: invalid url")),
    }
}
fn is_hex64(s: &str) -> bool { s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) }
fn double_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> { Option::<T>::deserialize(d).map(Some) }

// ---- model selection / options ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModelOptions { #[serde(default, skip_serializing_if = "Option::is_none")] pub reasoning_level: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ModelSelection { pub provider_id: String, pub model_id: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub options: Option<ModelOptions> }
impl ModelSelection {
    pub fn validate(&self) -> R {
        trimmed_nz(&self.provider_id, "modelSelection.providerId")?;
        trimmed_nz(&self.model_id, "modelSelection.modelId")?;
        if let Some(l) = self.options.as_ref().and_then(|o| o.reasoning_level.as_deref()) { trimmed_nz(l, "modelSelection.options.reasoningLevel")?; }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotAllowedCommands {
    pub status: bool, pub new: bool, pub workspace: bool, pub model: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mode: Option<bool>,
    pub thought_level: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub sandbox_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub approval_policy: Option<bool>,
    /// Legacy /cli flag: accepted on read, never written back.
    #[serde(default, skip_serializing)] pub cli: Option<bool>,
    pub reply: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotCurrentOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub model_selection: Option<ModelSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub sandbox_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub approval_policy: Option<String>,
    #[serde(default, skip_serializing)] pub cli: Option<String>,
}
impl BotCurrentOptions {
    pub fn validate(&self) -> R {
        if let Some(m) = &self.model_selection { m.validate()?; }
        for (v, p) in [(&self.mode, "mode"), (&self.sandbox_mode, "sandboxMode"), (&self.approval_policy, "approvalPolicy")] { nz_opt(v, &format!("currentOptions.{p}"))?; }
        if let Some(c) = &self.cli { if !LEGACY_PROVIDERS.contains(&c.as_str()) { return Err("currentOptions.cli: invalid".into()); } }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotDraftOptions {
    /// Any historic provider value is accepted and rewritten to `glm`.
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub model_selection: Option<ModelSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mode: Option<String>,
}
impl BotDraftOptions {
    pub fn validate(&self) -> R {
        if !LEGACY_PROVIDERS.contains(&self.provider.as_str()) { return Err("draftOptions.provider: invalid".into()); }
        if let Some(m) = &self.model_selection { m.validate()?; }
        nz_opt(&self.mode, "draftOptions.mode")
    }
    fn normalize(&mut self) { self.provider = AGENT_PROVIDER.into(); }
}

// ---- config file ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotConfig {
    pub id: String, pub name: String, pub provider: String, pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub credential_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub webhook_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub webhook_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub webhook_auth_header_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub feishu_app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_user_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub display_name: Option<String>,
    pub allowed_workspaces: Vec<String>,
    pub allowed_commands: BotAllowedCommands,
    pub current_options: BotCurrentOptions,
    pub reply_mode: String,
}
impl BotConfig {
    pub fn validate(&self) -> R {
        nz(&self.id, "bot.id")?;
        if !BOT_PROVIDERS.contains(&self.provider.as_str()) { return Err(format!("bot.provider: unknown `{}`", self.provider)); }
        if !REPLY_MODES.contains(&self.reply_mode.as_str()) { return Err("bot.replyMode: invalid".into()); }
        for (v, p) in [(&self.credential_ref, "credentialRef"), (&self.webhook_secret_ref, "webhookSecretRef"), (&self.webhook_auth_header_name, "webhookAuthHeaderName"), (&self.feishu_app_id, "feishuAppId"), (&self.provider_user_id, "providerUserId")] { nz_opt(v, p)?; }
        if let Some(u) = &self.webhook_url { url_ok(u, "webhookUrl")?; }
        self.allowed_workspaces.iter().try_for_each(|w| nz(w, "allowedWorkspaces[]"))?;
        self.current_options.validate()
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotsConfigFile { pub version: u8, pub bots: Vec<BotConfig> }
impl BotsConfigFile {
    pub fn validate(&self) -> R {
        if self.version != 3 { return Err("version must be 3".into()); }
        self.bots.iter().try_for_each(BotConfig::validate)
    }
}
pub fn parse_config_file(text: &str) -> Result<BotsConfigFile, String> {
    let f: BotsConfigFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    f.validate()?;
    Ok(f)
}

// ---- channel content ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ChannelContentPart {
    #[serde(rename = "text")] Text(TextPart),
    #[serde(rename = "channelMention", rename_all = "camelCase")] Mention(MentionPart),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextPart { pub text: String }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MentionPart { pub ref_id: String, pub name: String, pub channel: String, pub target_id: String, pub id_type: String, pub entity_type: String }
pub fn validate_content_parts(parts: &[ChannelContentPart]) -> R {
    if parts.len() > 200 { return Err("contentParts: max 200".into()); }
    for p in parts {
        match p {
            ChannelContentPart::Text(t) => if t.text.encode_utf16().count() > 100_000 { return Err("text part too long".into()) },
            ChannelContentPart::Mention(m) => {
                let len = |s: &str| s.encode_utf16().count();
                if m.ref_id.is_empty() || len(&m.ref_id) > 200 || m.name.is_empty() || len(&m.name) > 200 { return Err("mention ref/name invalid".into()); }
                if m.channel != "feishu" && m.channel != "lark" { return Err("mention channel invalid".into()); }
                let ok = m.target_id.len() <= 128 && m.target_id.strip_prefix("ou_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'));
                if !ok { return Err("mention targetId must be an open_id".into()); }
                if m.id_type != "open_id" || !["user", "bot", "unknown"].contains(&m.entity_type.as_str()) { return Err("mention idType/entityType invalid".into()); }
            }
        }
    }
    Ok(())
}
fn parts_ok(p: &Option<Vec<ChannelContentPart>>) -> R { p.as_deref().map_or(Ok(()), validate_content_parts) }

// ---- group delivery / card / topic ----
const DELIVERY_STATUS: [&str; 5] = ["pending", "sent", "failed", "unknown", "invalidated"];
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotGroupDelivery {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub channel_reply_request_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub trace: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub authorization_id: Option<String>,
    pub id: String, pub task_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub source_command_id: Option<String>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub reply_to_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_user_ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub root_message_id: Option<String>,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub last_error: Option<String>,
    pub updated_at: f64,
}
impl BotGroupDelivery {
    pub fn validate(&self) -> R {
        if let Some(h) = &self.channel_reply_request_hash { if !is_hex64(h) { return Err("delivery.channelReplyRequestHash invalid".into()); } }
        nz(&self.id, "delivery.id")?; nz(&self.task_id, "delivery.taskId")?;
        nz_opt(&self.source_command_id, "delivery.sourceCommandId")?; nz_opt(&self.thread_id, "delivery.threadId")?;
        if let Some(m) = &self.mentioned_user_ids { if m.len() > 200 || m.iter().any(String::is_empty) { return Err("delivery.mentionedUserIds invalid".into()); } }
        parts_ok(&self.content_parts)?;
        if !DELIVERY_STATUS.contains(&self.status.as_str()) { return Err("delivery.status invalid".into()); }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotGroupCard {
    pub chat_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, deserialize_with = "double_option", skip_serializing_if = "Option::is_none")] pub conversation_thread_id: Option<Option<String>>,
    pub task_id: Option<String>,
    pub authorization_id: String,
}
impl BotGroupCard {
    pub fn validate(&self) -> R {
        nz(&self.chat_id, "card.chatId")?; nz_opt(&self.thread_id, "card.threadId")?; nz(&self.authorization_id, "card.authorizationId")?;
        if let Some(Some(c)) = &self.conversation_thread_id { nz(c, "card.conversationThreadId")?; }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TopicAttachmentRef { pub name: String, pub kind: String }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTopicMessage {
    pub id: String, pub chat_id: String, pub thread_id: String, pub sender_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub sender_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub attachments: Option<Vec<TopicAttachmentRef>>,
    pub sender_type: String, pub text: String, pub created_at: f64, pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub control_card: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub deleted: Option<bool>,
}
impl BotTopicMessage {
    pub fn validate(&self) -> R {
        nz(&self.id, "topicMessage.id")?; nz(&self.chat_id, "topicMessage.chatId")?; nz(&self.thread_id, "topicMessage.threadId")?;
        if self.sender_type != "user" && self.sender_type != "app" { return Err("topicMessage.senderType invalid".into()); }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTopicContext { pub messages: Vec<BotTopicMessage>, pub checkpoint: String, pub has_gap: bool }
impl BotTopicContext {
    pub fn validate(&self) -> R {
        if self.messages.len() > 201 { return Err("topicContext.messages: max 201".into()); }
        nz(&self.checkpoint, "topicContext.checkpoint")?;
        self.messages.iter().try_for_each(BotTopicMessage::validate)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotIdentity { pub name: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub open_id: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotBackgroundHistory { pub revision: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub checkpoint: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotAutoReplyGuard { pub consecutive: i64, pub message_ids: Vec<String> }
impl BotAutoReplyGuard { pub fn validate(&self) -> R { if !(0..=5).contains(&self.consecutive) || self.message_ids.iter().any(String::is_empty) { Err("autoReplyGuard invalid".into()) } else { Ok(()) } } }

const INPUT_STATUS: [&str; 7] = ["waiting", "working", "done", "failed", "stopped", "cancelled", "discarded"];
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTopicPreparation {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    pub message_id: String, pub sender_name: String, pub text: String, pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub error: Option<String>,
}
impl BotTopicPreparation {
    pub fn validate(&self) -> R {
        parts_ok(&self.content_parts)?; nz(&self.message_id, "preparation.messageId")?;
        if !["preparing", "waitingStop", "failed"].contains(&self.status.as_str()) { return Err("preparation.status invalid".into()); }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotGroupInputProgress {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub interruption_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub card_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub card_status: Option<String>,
}
impl BotGroupInputProgress {
    pub fn validate(&self) -> R {
        if !INPUT_STATUS.contains(&self.status.as_str()) { return Err("progress.status invalid".into()); }
        if self.card_status.as_deref().is_some_and(|s| !INPUT_STATUS.contains(&s)) { return Err("progress.cardStatus invalid".into()); }
        if self.interruption_reason.as_deref().is_some_and(|r| r != "newMessage") { return Err("progress.interruptionReason invalid".into()); }
        nz_opt(&self.card_message_id, "progress.cardMessageId")
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TopicResourceMessage { pub message_id: String, pub count: i64 }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTopicHistorySource { pub checkpoint: String, pub has_gap: bool, pub message_count: i64, pub resource_messages: Vec<TopicResourceMessage> }
impl BotTopicHistorySource {
    pub fn validate(&self) -> R {
        if self.checkpoint.is_empty() || self.checkpoint.len() > 256 { return Err("topicHistory.checkpoint invalid".into()); }
        if !(0..=201).contains(&self.message_count) || self.resource_messages.len() > 201 { return Err("topicHistory counts invalid".into()); }
        if self.resource_messages.iter().any(|r| r.message_id.is_empty() || r.message_id.len() > 256 || !(1..=1000).contains(&r.count)) { return Err("topicHistory.resourceMessages invalid".into()); }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotTopicInputMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    pub message_id: String, pub sender_id: String, pub sender_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_bot: Option<bool>,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub conversation_quotes: Option<Vec<Value>>,
    pub attachment_indexes: Vec<u64>,
}
impl BotTopicInputMessage { pub fn validate(&self) -> R { parts_ok(&self.content_parts)?; nz(&self.message_id, "input.messageId")?; nz(&self.sender_id, "input.senderId") } }

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotGroupInputSource {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub bot_identity: Option<BotIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub authorization_id: Option<String>,
    pub bot_id: String, pub provider: String, pub chat_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub root_message_id: Option<String>,
    pub sender_id: String, pub sender_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_bot: Option<bool>,
    pub message_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub messages: Option<Vec<BotTopicInputMessage>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_context: Option<BotTopicContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_history: Option<BotTopicHistorySource>,
}
impl BotGroupInputSource {
    /// Field checks + the three scope refinements (topic batch, history, context).
    pub fn validate(&self) -> R {
        if let Some(i) = &self.bot_identity { nz(&i.name, "botIdentity.name")?; nz_opt(&i.open_id, "botIdentity.openId")?; }
        nz_opt(&self.app_id, "source.appId")?; nz_opt(&self.authorization_id, "source.authorizationId")?;
        parts_ok(&self.content_parts)?;
        nz(&self.bot_id, "source.botId")?; nz(&self.chat_id, "source.chatId")?; nz(&self.sender_id, "source.senderId")?; nz(&self.message_id, "source.messageId")?; nz_opt(&self.thread_id, "source.threadId")?;
        if self.provider != "feishu" && self.provider != "lark" { return Err("source.provider invalid".into()); }
        if let Some(ms) = &self.messages {
            if ms.is_empty() || ms.len() > 200 { return Err("source.messages: 1..=200".into()); }
            ms.iter().try_for_each(BotTopicInputMessage::validate)?;
            let mut ids: Vec<&str> = ms.iter().map(|m| m.message_id.as_str()).collect();
            ids.sort(); ids.dedup();
            if self.thread_id.is_none() || ms.last().map(|m| m.message_id.as_str()) != Some(self.message_id.as_str()) || ids.len() != ms.len() { return Err("messages: Topic batch boundary mismatch".into()); }
        }
        if let Some(h) = &self.topic_history {
            h.validate()?;
            if self.thread_id.is_none() || h.checkpoint != self.message_id { return Err("topicHistory: Topic history scope mismatch".into()); }
        }
        if let Some(c) = &self.topic_context {
            c.validate()?;
            if self.thread_id.is_none() || c.checkpoint != self.message_id || c.messages.iter().any(|m| m.chat_id != self.chat_id || Some(&m.thread_id) != self.thread_id.as_ref()) { return Err("topicContext: Topic context scope mismatch".into()); }
        }
        Ok(())
    }
}

// ---- state file ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TopicAlias { pub task_id: String, pub root_message_id: String }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TaskWorkspace { pub workspace_path: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub workspace_identity: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GroupInputEntry {
    pub task_id: String, pub source: BotGroupInputSource,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub admission: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub progress: Option<BotGroupInputProgress>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotGroupSession {
    pub chat_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub chat_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub root_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub history_enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_active: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub preparation: Option<Vec<BotTopicPreparation>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_aliases: Option<BTreeMap<String, TopicAlias>>,
    pub name: String, pub owner_id: String, pub enabled: bool, pub task_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub task_workspaces: Option<BTreeMap<String, TaskWorkspace>>,
    pub current_options: BotCurrentOptions,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub initiator_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub authorization_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub deliveries: Option<BTreeMap<String, BotGroupDelivery>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub auto_reply_guard: Option<BotAutoReplyGuard>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub background_history: Option<BotBackgroundHistory>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub inputs: Option<BTreeMap<String, GroupInputEntry>>,
}
impl BotGroupSession {
    pub fn validate(&self) -> R {
        trimmed_nz(&self.chat_id, "group.chatId")?;
        if self.chat_mode.as_deref().is_some_and(|m| m != "group" && m != "topic") { return Err("group.chatMode invalid".into()); }
        if self.thread_id.as_deref().is_some_and(|t| t.trim().is_empty()) { return Err("group.threadId empty".into()); }
        nz_opt(&self.root_message_id, "group.rootMessageId")?;
        if let Some(u) = &self.topic_url { url_ok(u, "group.topicUrl")?; }
        if let Some(p) = &self.preparation { p.iter().try_for_each(BotTopicPreparation::validate)?; }
        if let Some(a) = &self.topic_aliases { if a.values().any(|x| x.task_id.is_empty() || x.root_message_id.is_empty()) { return Err("group.topicAliases invalid".into()); } }
        nz(&self.owner_id, "group.ownerId")?;
        if self.task_ids.iter().any(String::is_empty) { return Err("group.taskIds invalid".into()); }
        if let Some(w) = &self.task_workspaces { if w.values().any(|x| x.workspace_path.is_empty()) { return Err("group.taskWorkspaces invalid".into()); } }
        self.current_options.validate()?;
        if let Some(d) = &self.deliveries { d.values().try_for_each(BotGroupDelivery::validate)?; }
        if let Some(g) = &self.auto_reply_guard { g.validate()?; }
        if let Some(b) = &self.background_history { nz(&b.revision, "backgroundHistory.revision")?; nz_opt(&b.checkpoint, "backgroundHistory.checkpoint")?; }
        if let Some(i) = &self.inputs {
            for e in i.values() {
                nz(&e.task_id, "input.taskId")?; e.source.validate()?;
                if e.admission.as_deref().is_some_and(|a| !["pending", "accepted", "rejected"].contains(&a)) { return Err("input.admission invalid".into()); }
                if let Some(p) = &e.progress { p.validate()?; }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct PendingPermissionOption {
    pub request_id: String, pub option_id: String, pub command: String, pub label: String, pub response: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub handled_at: Option<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElicitationOption { pub value: String, pub label: String, #[serde(default, skip_serializing_if = "Option::is_none")] pub description: Option<String> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ElicitationQuestion { pub question: String, pub header: String, pub options: Vec<ElicitationOption>, #[serde(default, skip_serializing_if = "Option::is_none")] pub multi_select: Option<bool> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderContext { pub kind: String, pub plan: String }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotPendingElicitation {
    pub task_id: String, pub request_id: String, pub run_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub origin: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub actor_key: Option<String>,
    pub current_question_index: i64,
    pub questions: Vec<ElicitationQuestion>,
    pub answers: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub render_context: Option<RenderContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub expanded_custom_answer_question_indexes: Option<Vec<i64>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub handled_at: Option<f64>,
}
impl BotPendingElicitation {
    pub fn validate(&self) -> R {
        nz(&self.task_id, "elicitation.taskId")?; nz(&self.request_id, "elicitation.requestId")?; nz(&self.run_id, "elicitation.runId")?; nz_opt(&self.actor_key, "elicitation.actorKey")?;
        if self.current_question_index < 0 || self.expanded_custom_answer_question_indexes.as_ref().is_some_and(|v| v.iter().any(|i| *i < 0)) { return Err("elicitation index negative".into()); }
        if let Some(r) = &self.render_context { if r.kind != "plan_approval" || r.plan.is_empty() { return Err("elicitation.renderContext invalid".into()); } }
        if let Some(o) = &self.origin { validate_origin(o)?; }
        Ok(())
    }
}
fn validate_origin(o: &Value) -> R {
    let m = o.as_object().ok_or("origin must be an object")?;
    let allowed = ["kind", "agentId", "agentType", "childSessionId", "childTurnId", "description", "parentSessionId", "parentToolCallId", "parentTurnId"];
    if m.keys().any(|k| !allowed.contains(&k.as_str())) { return Err("origin: unknown field".into()); }
    if m.get("kind").and_then(Value::as_str) != Some("subagent") { return Err("origin.kind invalid".into()); }
    for k in ["agentId", "agentType", "childSessionId", "parentSessionId"] { if m.get(k).and_then(Value::as_str).map_or(true, str::is_empty) { return Err(format!("origin.{k} required")); } }
    for k in ["childTurnId", "parentToolCallId", "parentTurnId"] { if m.get(k).is_some_and(|v| v.as_str().map_or(true, str::is_empty)) { return Err(format!("origin.{k} invalid")); } }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BotState {
    pub bot_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group: Option<BotGroupSession>,
    pub workspace_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub workspace_identity: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub workspace_id: Option<String>,
    /// absent = legacy pending handoff, null = explicit no project.
    #[serde(default, deserialize_with = "double_option", skip_serializing_if = "Option::is_none")] pub project_id: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub host_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub additional_directories: Option<Vec<String>>,
    pub mode: String,
    pub active_task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub draft_options: Option<BotDraftOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub pending_permission_options: Option<Vec<PendingPermissionOption>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub pending_elicitation: Option<BotPendingElicitation>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub telegram_offset: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub weixin_get_updates_buf: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub weixin_activated_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub private_binding_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub private_recipient_id: Option<String>,
    pub updated_at: f64,
}
impl BotState {
    pub fn validate(&self) -> R {
        nz(&self.bot_id, "state.botId")?;
        if let Some(g) = &self.group { g.validate()?; }
        nz(&self.workspace_path, "state.workspacePath")?;
        for (v, p) in [(&self.workspace_identity, "workspaceIdentity"), (&self.workspace_id, "workspaceId"), (&self.host_id, "hostId"), (&self.private_binding_id, "privateBindingId"), (&self.private_recipient_id, "privateRecipientId")] { nz_opt(v, p)?; }
        if let Some(Some(p)) = &self.project_id { nz(p, "state.projectId")?; }
        if let Some(d) = &self.additional_directories { if d.len() > 256 || d.iter().any(String::is_empty) { return Err("state.additionalDirectories invalid".into()); } }
        if self.mode != "draft" && self.mode != "task" { return Err("state.mode invalid".into()); }
        if self.active_task_id.as_deref() == Some("") { return Err("state.activeTaskId empty".into()); }
        if let Some(d) = &self.draft_options { d.validate()?; }
        if let Some(p) = &self.pending_permission_options {
            for o in p {
                nz(&o.request_id, "perm.requestId")?; nz(&o.option_id, "perm.optionId")?; nz(&o.label, "perm.label")?;
                if o.command != "approve" && o.command != "deny" { return Err("perm.command invalid".into()); }
                if !o.response.is_object() { return Err("perm.response invalid".into()); }
            }
        }
        if let Some(e) = &self.pending_elicitation { e.validate()?; }
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotsStateFile { pub version: u8, pub bots: BTreeMap<String, BotState> }
impl BotsStateFile {
    pub fn validate(&self) -> R {
        if self.version != 3 { return Err("version must be 3".into()); }
        self.bots.values().try_for_each(BotState::validate)
    }
    /// Legacy provider values become `glm` after a successful parse.
    fn normalize(&mut self) { for b in self.bots.values_mut() { if let Some(d) = &mut b.draft_options { d.normalize(); } } }
}
pub fn parse_state_file(text: &str) -> Result<BotsStateFile, String> {
    let mut f: BotsStateFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    f.validate()?;
    f.normalize();
    Ok(f)
}
pub fn parse_group_input_source(v: &Value) -> Result<BotGroupInputSource, String> {
    let s: BotGroupInputSource = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    s.validate()?;
    Ok(s)
}
pub fn parse_group_delivery(v: &Value) -> Result<BotGroupDelivery, String> {
    let d: BotGroupDelivery = serde_json::from_value(v.clone()).map_err(|e| e.to_string())?;
    d.validate()?;
    Ok(d)
}

// ---- runtime / wire (non-persisted, lenient like the TS interfaces) ----
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotActor {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_bot: Option<bool>,
    pub provider: String, pub bot_id: String, pub provider_user_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub display_name: Option<String>,
    pub chat_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub chat_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, deserialize_with = "double_option", skip_serializing_if = "Option::is_none")] pub conversation_thread_id: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub root_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_context_token: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotInboundAttachment {
    pub id: String, pub kind: String, pub filename: String, pub mime_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub size_bytes: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_file_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub download_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub data_base64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub local_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_metadata: Option<BTreeMap<String, String>>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotInboundMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub command_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub bot_open_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub sender_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_bot: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub topic_root_is_current_bot: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub referenced_message: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group_card: Option<BotGroupCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group_card_action: Option<bool>,
    pub bot_id: String, pub actor: BotActor, pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub attachments: Option<Vec<BotInboundAttachment>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub elicitation_response: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub received_at: Option<f64>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotOutboundMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub trace: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub content_parts: Option<Vec<ChannelContentPart>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group_card: Option<BotGroupCard>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub thread_id: Option<String>,
    #[serde(default, deserialize_with = "double_option", skip_serializing_if = "Option::is_none")] pub conversation_thread_id: Option<Option<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub root_message_id: Option<String>,
    pub bot_id: String, pub provider: String, pub provider_user_id: String, pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub locale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub selection: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub elicitation: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub provider_context_token: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub callback_toast_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub administrator_attention: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub reply_to_message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub mentioned_user_ids: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub delivery_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group_task_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub group_source_command_id: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotRuntimeInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub delivery_error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub delivery_retry_id: Option<String>,
    pub bot_id: String, pub provider: String,
    /// disabled | idle | polling | connected | error
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub message_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub last_update_at: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub offset: Option<f64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotServiceStatus { pub bots_count: u32, pub enabled_bots_count: u32, pub contexts_count: u32, pub bot_runtime: Vec<BotRuntimeInfo> }
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotProviderCallbackResult {
    pub ok: bool, pub replies: Vec<BotOutboundMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub response_body: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub status: Option<u16>,
}
/// Selection prompt actions the original defines.
pub const SELECTION_ACTIONS: [&str; 10] = ["queue.cancel", "workspace.set", "model.provider.set", "model.set", "mode.set", "thoughtLevel.set", "task.set", "reply.set", "permission.respond", "elicitation.respond"];
