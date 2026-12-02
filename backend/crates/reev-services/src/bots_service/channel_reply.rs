//! TS channelReply.ts replyToBotChannel: host-side channel reply with
//! binding authorization, idempotent delivery, and mention resolution.
//! Consumes the services lane's typed bots_channel_reply module.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::bots_channel_reply::{
    channel_content_text, resolve_channel_mention_names, resolve_channel_reply_parts,
    ChannelMentionResolution, ChannelReplyHostRequest, ChannelReplyPart, ChannelReplyResult,
};
use crate::bots_types::ChannelContentPart;

use super::outbound::{obj_pub as obj, OutboundService};

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn sha256_hex(text: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn trimmed_or<'a>(identity: Option<&'a str>, path: &'a str) -> String {
    identity
        .map(str::trim)
        .filter(|i| !i.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// readBinding's trusted payload.
struct Binding {
    key: String,
    group: Value,
    bot: Value,
    source: Value,
    source_command_id: String,
    trusted: Vec<ChannelContentPart>,
    name_candidates: Vec<ChannelContentPart>,
    scope: String,
}

fn receipt(saved: Option<&Value>, id: &str) -> Value {
    let status = match saved.and_then(|s| str_field(s, "status")) {
        Some(s @ ("sent" | "failed" | "invalidated")) => s,
        _ => "unknown",
    };
    let mut out = Map::new();
    out.insert("status".into(), Value::String(status.to_string()));
    out.insert("deliveryId".into(), Value::String(id.to_string()));
    if let Some(p) = saved.and_then(|s| str_field(s, "providerMessageId")) {
        out.insert("providerMessageId".into(), Value::String(p.to_string()));
    }
    if let Some(e) = saved.and_then(|s| str_field(s, "lastError")) {
        out.insert("error".into(), Value::String(e.to_string()));
    }
    Value::Object(out)
}

fn parse_content_parts(value: Option<&Value>) -> Vec<ChannelContentPart> {
    value
        .and_then(Value::as_array)
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| serde_json::from_value::<ChannelContentPart>(p.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

impl OutboundService {
    fn read_channel_binding(&self, request: &ChannelReplyHostRequest) -> Result<Binding, String> {
        let state = self.repo().read_state()?;
        let config = self.repo().read_config()?;
        let matches: Vec<(String, Value)> = state
            .get("bots")
            .and_then(Value::as_object)
            .map(|bots| {
                bots.iter()
                    .filter(|(_, context)| {
                        str_field(context, "activeTaskId") == Some(request.task_id.as_str())
                            && str_field(context, "workspacePath")
                                == Some(request.workspace_path.as_str())
                            && trimmed_or(
                                str_field(context, "workspaceIdentity"),
                                str_field(context, "workspacePath").unwrap_or(""),
                            ) == trimmed_or(
                                request.workspace_identity.as_deref(),
                                &request.workspace_path,
                            )
                            && context.get("group").is_some_and(|g| !g.is_null())
                    })
                    .map(|(k, c)| (k.clone(), c.clone()))
                    .collect()
            })
            .unwrap_or_default();
        if matches.len() != 1 {
            return Err(
                "Channel reply requires exactly one active task channel binding; do not retry without restoring the binding".into(),
            );
        }
        let (key, context) = matches.into_iter().next().unwrap();
        let group = context.get("group").cloned().unwrap_or(Value::Null);
        let bot = config
            .get("bots")
            .and_then(Value::as_array)
            .and_then(|bots| {
                bots.iter()
                    .find(|b| str_field(b, "id") == str_field(&context, "botId"))
                    .cloned()
            });
        let Some(bot) = bot else {
            return Err("Channel reply authorization changed".into());
        };
        let bot_enabled = bot.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        let group_enabled = group.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        let owner_ok = str_field(&group, "ownerId") == str_field(&bot, "providerUserId")
            && str_field(&group, "ownerId").is_some();
        let authorization = str_field(&group, "authorizationId");
        let authorization_ok = authorization.is_some()
            && (request.authorization_id.is_none()
                || authorization == request.authorization_id.as_deref());
        let topic_ok = group.get("topicActive").and_then(Value::as_bool) != Some(false);
        if !bot_enabled || !group_enabled || !owner_ok || !authorization_ok || !topic_ok {
            return Err("Channel reply authorization changed".into());
        }
        // The input source is not send authorization: the trusted target is
        // resolved from the task's unique binding.
        let inputs = group.get("inputs").and_then(Value::as_object).cloned().unwrap_or_default();
        let native_inputs: Vec<(String, Value)> = inputs
            .iter()
            .filter(|(_, input)| {
                let source = input.get("source").cloned().unwrap_or(Value::Null);
                input.get("admission").and_then(Value::as_str) == Some("accepted")
                    && str_field(&source, "appId").is_some()
                    && str_field(&source, "appId") == str_field(&bot, "feishuAppId")
                    && str_field(&source, "botId") == str_field(&bot, "id")
                    && str_field(&source, "provider") == str_field(&bot, "provider")
                    && str_field(&source, "chatId") == str_field(&group, "chatId")
                    && str_field(&source, "threadId") == str_field(&group, "threadId")
                    && str_field(&source, "authorizationId") == authorization
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let eligible: Vec<(String, Value)> = native_inputs
            .iter()
            .filter(|(_, input)| {
                str_field(input, "taskId") == Some(request.task_id.as_str())
                    && !["cancelled", "discarded", "stopped"].contains(
                        &input.pointer("/progress/status").and_then(Value::as_str).unwrap_or(""),
                    )
            })
            .cloned()
            .collect();
        let parts_of = |input: &Value| -> Vec<ChannelContentPart> {
            let source = input.get("source").cloned().unwrap_or(Value::Null);
            let from_messages = source.get("messages").and_then(Value::as_array).map(|ms| {
                ms.iter()
                    .flat_map(|m| m.get("contentParts").and_then(Value::as_array).cloned().unwrap_or_default())
                    .collect::<Vec<Value>>()
            });
            match from_messages {
                Some(parts) => parse_content_parts(Some(&Value::Array(parts))),
                None => parse_content_parts(source.get("contentParts")),
            }
        };
        // Native identity does not expire with the task; history nodes only
        // supply names, never widen the current send ref's authorization.
        let name_candidates: Vec<ChannelContentPart> =
            native_inputs.iter().flat_map(|(_, input)| parts_of(input)).collect();
        if let Some(current) = inputs.get(&request.input_id) {
            if !eligible.iter().any(|(id, _)| id == &request.input_id) {
                let _ = current;
                return Err("Channel reply execution input is no longer authorized".into());
            }
        }
        let anchor = eligible
            .iter()
            .find(|(id, _)| id == &request.input_id)
            .or_else(|| eligible.last());
        let Some((source_command_id, anchor_input)) = anchor else {
            return Err(
                "Channel reply has no valid native conversation context; do not retry unchanged".into(),
            );
        };
        let source = anchor_input.get("source").cloned().unwrap_or(Value::Null);
        let trusted: Vec<ChannelContentPart> =
            eligible.iter().flat_map(|(_, input)| parts_of(input)).collect();
        let scope = json!([
            key,
            request.task_id,
            trimmed_or(str_field(&context, "workspaceIdentity"), str_field(&context, "workspacePath").unwrap_or("")),
            str_field(&bot, "id"),
            str_field(&bot, "provider"),
            str_field(&bot, "feishuAppId"),
            str_field(&bot, "credentialRef"),
            str_field(&bot, "providerUserId"),
            authorization,
        ])
        .to_string();
        Ok(Binding {
            key,
            group,
            bot,
            source,
            source_command_id: source_command_id.clone(),
            trusted,
            name_candidates,
            scope,
        })
    }

    /// TS replyToBotChannel. Returns the ChannelReplyResult as a Value.
    pub fn reply_to_bot_channel(&self, value: &Value) -> Result<Value, String> {
        let request: ChannelReplyHostRequest =
            serde_json::from_value(value.clone()).map_err(|e| e.to_string())?;
        request.validate()?;
        let mut binding = self.read_channel_binding(&request)?;
        let id = sha256_hex(
            &json!([
                "channel-reply",
                str_field(&binding.bot, "id").unwrap_or(""),
                request.task_id,
                request.input_id,
                request.tool_call_id,
            ])
            .to_string(),
        );
        let request_hash = sha256_hex(
            &json!(request
                .parts
                .iter()
                .map(|part| match part {
                    ChannelReplyPart::Text { text } => json!(["text", text]),
                    ChannelReplyPart::Mention { ref_id } => json!(["mention", ref_id]),
                    ChannelReplyPart::MentionName { name, candidate_ref } =>
                        json!(["mentionName", name, candidate_ref]),
                })
                .collect::<Vec<_>>())
            .to_string(),
        );
        let saved_delivery = |key: &str| -> Result<Option<Value>, String> {
            let state = self.repo().read_state()?;
            Ok(state
                .get("bots")
                .and_then(|b| obj(b).get(key))
                .and_then(|c| c.pointer("/group/deliveries").and_then(|d| obj(d).get(&id).cloned())))
        };
        let mut replay = |binding: &Binding| -> Result<Option<Value>, String> {
            let saved = binding.group.pointer("/group/deliveries").cloned();
            let _ = saved;
            let saved = binding
                .group
                .get("deliveries")
                .and_then(|d| obj(d).get(&id).cloned());
            let Some(saved) = saved else { return Ok(None) };
            if str_field(&saved, "channelReplyRequestHash").is_none() {
                return Ok(None);
            }
            if str_field(&saved, "channelReplyRequestHash") != Some(request_hash.as_str()) {
                return Err("Channel reply idempotency conflict".into());
            }
            // unknown is a crash-recovery marker, not an active send: reuse
            // the delivery owner and wait, never build a second retry queue.
            let status = str_field(&saved, "status").unwrap_or("");
            if status != "sent" && status != "invalidated" {
                self.group_delivery_sender_pub(
                    &binding.bot,
                    str_field(&binding.group, "chatId").unwrap_or(""),
                    str_field(&binding.group, "threadId"),
                )?
                .deliver(&saved, false)?;
                let saved = saved_delivery(&binding.key)?;
                return Ok(Some(receipt(saved.as_ref(), &id)));
            }
            Ok(Some(receipt(Some(&saved), &id)))
        };
        if let Some(previous) = replay(&binding)? {
            return Ok(previous);
        }
        let parts: Vec<ChannelContentPart>;
        if request.parts.iter().any(|p| matches!(p, ChannelReplyPart::MentionName { .. })) {
            let provider = str_field(&binding.bot, "provider").unwrap_or("").to_string();
            if provider != "feishu" && provider != "lark" {
                return Err("Unsupported mention channel".into());
            }
            let chat_id = str_field(&binding.group, "chatId").unwrap_or("").to_string();
            // Directory failure reads as an explainable clarification, never
            // an incomplete member list.
            let members: Option<BTreeMap<String, String>> = self
                .list_group_members(&binding.bot, &chat_id)
                .ok()
                .flatten();
            // The lookup can outlive the binding: never extend old
            // authorization with fresh directory data.
            let fresh = self.read_channel_binding(&request)?;
            if fresh.scope != binding.scope
                || fresh.source_command_id != binding.source_command_id
                || str_field(&fresh.source, "messageId") != str_field(&binding.source, "messageId")
            {
                return Err("Channel reply authorization changed during lookup".into());
            }
            binding = fresh;
            if let Some(concurrent) = replay(&binding)? {
                return Ok(concurrent);
            }
            match resolve_channel_mention_names(
                &request.parts,
                &binding.trusted,
                members.as_ref(),
                &binding.scope,
                &provider,
                &binding.name_candidates,
            )? {
                ChannelMentionResolution::Clarification(clarification) => {
                    return serde_json::to_value(ChannelReplyResult::Clarification(clarification))
                        .map_err(|e| e.to_string());
                }
                ChannelMentionResolution::Parts(resolved) => parts = resolved,
            }
        } else {
            parts = resolve_channel_reply_parts(&request.parts, &binding.trusted)?;
        }
        if parts.iter().any(|p| match p {
            ChannelContentPart::Mention(m) => m.channel != str_field(&binding.bot, "provider").unwrap_or(""),
            _ => false,
        }) {
            return Err("Channel mention provider mismatch".into());
        }
        let text = channel_content_text(&parts);
        if text.trim().is_empty() || text.encode_utf16().count() > 2000 {
            return Err("Channel reply must contain 1–2000 characters".into());
        }
        let parts_value = serde_json::to_value(&parts).map_err(|e| e.to_string())?;
        let existing = binding
            .group
            .get("deliveries")
            .and_then(|d| obj(d).get(&id).cloned());
        if let Some(existing) = &existing {
            if existing.get("contentParts").cloned().unwrap_or(Value::Null) != parts_value {
                return Err("Channel reply idempotency conflict".into());
            }
        }
        let mut delivery = Map::new();
        delivery.insert("id".into(), Value::String(id.clone()));
        delivery.insert("channelReplyRequestHash".into(), Value::String(request_hash));
        if let Some(a) = str_field(&binding.source, "appId") {
            delivery.insert("appId".into(), Value::String(a.to_string()));
        }
        if let Some(trace) = &request.trace {
            delivery.insert(
                "trace".into(),
                serde_json::to_value(trace).map_err(|e| e.to_string())?,
            );
        }
        delivery.insert(
            "authorizationId".into(),
            binding.group.get("authorizationId").cloned().unwrap_or(Value::Null),
        );
        delivery.insert("taskId".into(), Value::String(request.task_id.clone()));
        delivery.insert("sourceCommandId".into(), Value::String(binding.source_command_id.clone()));
        delivery.insert("text".into(), Value::String(text));
        delivery.insert("contentParts".into(), parts_value.clone());
        if let Some(m) = str_field(&binding.source, "messageId") {
            delivery.insert("replyToMessageId".into(), Value::String(m.to_string()));
        }
        for key in ["threadId", "rootMessageId"] {
            if let Some(v) = obj(&binding.source).get(key) {
                delivery.insert(key.into(), v.clone());
            }
        }
        delivery.insert("status".into(), Value::String("pending".into()));
        delivery.insert("updatedAt".into(), Value::from(self.now_ms()));
        self.group_delivery_sender_pub(
            &binding.bot,
            str_field(&binding.group, "chatId").unwrap_or(""),
            str_field(&binding.group, "threadId"),
        )?
        .deliver(&Value::Object(delivery), false)?;
        let saved = saved_delivery(&binding.key)?;
        if let Some(saved) = &saved {
            if saved.get("contentParts").cloned().unwrap_or(Value::Null) != parts_value {
                return Err("Channel reply idempotency conflict".into());
            }
        }
        Ok(receipt(saved.as_ref(), &id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_providers::{BotProviderAdapter, ProviderError};
    use crate::bots_service::delivery::{GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync};
    use crate::bots_service::tests_support::*;
    use crate::bots_types::{BotConfig, BotOutboundMessage};
    use std::sync::Mutex;

    struct RecordingAdapter {
        sent: Mutex<Vec<String>>,
    }
    impl BotProviderAdapter for RecordingAdapter {
        fn parse_callback(&self, _: &Value) -> Vec<crate::bots_types::BotInboundMessage> {
            vec![]
        }
        fn test(&self, _: &BotConfig) -> Result<crate::bots_providers::BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(
            &self,
            _: &BotConfig,
            message: &BotOutboundMessage,
        ) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            self.sent.lock().unwrap().push(message.text.clone());
            Ok(Some(crate::bots_providers::BotCardHandle { provider_message_id: "pm-1".into() }))
        }
    }

    struct NoopCards;
    impl GroupQueueCardStore for NoopCards {
        fn read(&self, _: &str) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn mutate(&self, _: &str, _: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn render(&self, _: &str, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    fn feishu_bot() -> Value {
        json!({
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "providerUserId": "owner", "feishuAppId": "app-1",
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        })
    }

    fn bound_state() -> Value {
        json!({
            "version": 3,
            "bots": {
                "[\"b1\",\"oc_1\"]": {
                    "botId": "b1", "hostId": "local",
                    "activeTaskId": "task-1", "workspacePath": "/w",
                    "group": {
                        "chatId": "oc_1", "enabled": true, "ownerId": "owner",
                        "authorizationId": "A", "currentOptions": {},
                        "inputs": {
                            "in-1": {
                                "taskId": "task-1", "admission": "accepted",
                                "source": {"messageId": "m-1", "appId": "app-1",
                                    "botId": "b1", "provider": "feishu",
                                    "chatId": "oc_1", "authorizationId": "A"},
                                "progress": {"status": "working"},
                            },
                        },
                    },
                },
            },
        })
    }

    fn service(state: Value, adapter: Arc<RecordingAdapter>) -> (OutboundService, Arc<FakeRepo>) {
        let repo = Arc::new(FakeRepo::new(json!({"version": 3, "bots": [feishu_bot()]}), state));
        let resolve: super::super::typing::AdapterResolver =
            Arc::new(move |_: &str| Some(adapter.clone()));
        let svc = OutboundService::new(
            repo.clone(),
            resolve,
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(Arc::new(NoopCards))),
            None,
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        (svc, repo)
    }

    fn request(parts: Value) -> Value {
        json!({
            "taskId": "task-1", "inputId": "in-1", "toolCallId": "tc-1",
            "workspacePath": "/w", "parts": parts,
        })
    }

    #[test]
    fn requires_exactly_one_binding() {
        let adapter = Arc::new(RecordingAdapter { sent: Mutex::new(vec![]) });
        let (svc, _) = service(json!({"bots": {}}), adapter);
        let error = svc
            .reply_to_bot_channel(&request(json!([{"type": "text", "text": "hi"}])))
            .unwrap_err();
        assert!(error.contains("exactly one active task channel binding"), "{error}");
    }

    #[test]
    fn text_reply_delivers_and_replays_idempotently() {
        let adapter = Arc::new(RecordingAdapter { sent: Mutex::new(vec![]) });
        let (svc, _) = service(bound_state(), adapter.clone());
        let result = svc
            .reply_to_bot_channel(&request(json!([{"type": "text", "text": "hello channel"}])))
            .unwrap();
        assert_eq!(result["status"], "sent");
        assert_eq!(result["providerMessageId"], "pm-1");
        assert_eq!(adapter.sent.lock().unwrap().as_slice(), ["hello channel"]);
        // Same request replays the receipt without resending.
        let again = svc
            .reply_to_bot_channel(&request(json!([{"type": "text", "text": "hello channel"}])))
            .unwrap();
        assert_eq!(again["status"], "sent");
        assert_eq!(adapter.sent.lock().unwrap().len(), 1);
        // Same identity, different content: idempotency conflict.
        let conflict = svc
            .reply_to_bot_channel(&request(json!([{"type": "text", "text": "changed"}])))
            .unwrap_err();
        assert!(conflict.contains("idempotency conflict"), "{conflict}");
    }

    #[test]
    fn unknown_mention_ref_is_rejected() {
        let adapter = Arc::new(RecordingAdapter { sent: Mutex::new(vec![]) });
        let (svc, _) = service(bound_state(), adapter);
        let error = svc
            .reply_to_bot_channel(&request(json!([
                {"type": "text", "text": "hi "},
                {"type": "mention", "refId": "r-unknown"},
            ])))
            .unwrap_err();
        assert!(error.contains("Unknown channel mention reference"), "{error}");
    }

    #[test]
    fn mention_name_without_directory_needs_clarification() {
        let adapter = Arc::new(RecordingAdapter { sent: Mutex::new(vec![]) });
        let (svc, _) = service(bound_state(), adapter.clone());
        let result = svc
            .reply_to_bot_channel(&request(json!([
                {"type": "text", "text": "ping "},
                {"type": "mentionName", "name": "Nobody"},
            ])))
            .unwrap();
        assert_eq!(result["status"], "needs_clarification");
        assert!(adapter.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn authorization_change_blocks_reply() {
        let adapter = Arc::new(RecordingAdapter { sent: Mutex::new(vec![]) });
        let mut state = bound_state();
        state["bots"]["[\"b1\",\"oc_1\"]"]["group"]
            .as_object_mut()
            .unwrap()
            .insert("authorizationId".into(), json!("B"));
        let (svc, _) = service(state, adapter);
        let mut req = request(json!([{"type": "text", "text": "hi"}]));
        req.as_object_mut().unwrap().insert("authorizationId".into(), json!("A"));
        let error = svc.reply_to_bot_channel(&req).unwrap_err();
        assert!(error.contains("authorization changed"), "{error}");
    }
}
