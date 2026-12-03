//! TS prepareGroupTopicHistory (6722-6794) + submitGroupMessage
//! (6795-7007): group topic history preparation and input admission.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::bots_core::{find_bot, is_feishu_provider};
use crate::bots_providers::BotProviderAdapter;
use crate::bots_topic::BotTopicHistoryRequest;
use crate::bots_types::BotTopicContext;

use super::commands::TaskServicePort;
use super::inbound::create_outbound_full;
use super::prepare::PreparedBotMessageContent;
use super::{get_bot_conversation_key, get_bot_state_key, obj, obj_mut, BotsOrchestration};

/// TS PreparedTopicMessage: one original message plus its prepared content.
pub struct PreparedTopicMessage {
    pub message: Value,
    pub prepared: PreparedBotMessageContent,
}

/// Awaited<ReturnType<typeof prepareGroupTopicHistory>>.
#[derive(Debug, Clone, Default)]
pub struct PreparedTopicHistory {
    pub topic_context: Option<BotTopicContext>,
    pub history_error: Option<String>,
    pub history_disabled: bool,
    pub generation: Option<String>,
    pub background_revision: Option<Value>,
}

/// TS `historyError instanceof TopicHistoryPermissionError`: the services
/// feishu adapter prefixes permission failures (topicHistory.ts class).
pub fn is_topic_history_permission_error(message: &str) -> bool {
    message.starts_with(crate::bots_feishu_adapter::FEISHU_TOPIC_HISTORY_PERMISSION_PREFIX)
}

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

impl BotsOrchestration {
    /// TS prepareGroupTopicHistory. Repo failures propagate; history read
    /// failures are captured (they must block submission, not crash it).
    pub fn prepare_group_topic_history(
        &self,
        bot: &Value,
        message: &Value,
        context: &Value,
        adapter: Option<&Arc<dyn BotProviderAdapter + Send + Sync>>,
    ) -> Result<PreparedTopicHistory, String> {
        let mut out = PreparedTopicHistory::default();
        let group = context.get("group").filter(|g| g.is_object());
        let Some(group) = group else { return Ok(out) };
        let message_id = s(&message["actor"], "providerMessageId").unwrap_or("").to_string();
        let generation = self.history_generation(context);
        out.generation = Some(generation.clone());
        // Pin the revision BEFORE the history read: background arriving
        // during the wait must not count as read this round.
        out.background_revision = group.pointer("/backgroundHistory/revision").cloned();
        let input_thread_id = s(&message["actor"], "threadId").or_else(|| s(group, "threadId"));
        let input_root_message_id = s(&message["actor"], "rootMessageId")
            .or_else(|| s(group, "rootMessageId"))
            .map(str::to_string);
        let Some(thread_id) = input_thread_id else { return Ok(out) };
        let parent_key = get_bot_conversation_key(&json!({
            "botId": context.get("botId").cloned().unwrap_or(Value::Null),
            "chatType": "group",
            "chatId": group.get("chatId").cloned().unwrap_or(Value::Null),
        }))?;
        let state = self.repo.read_state()?;
        let parent = state.pointer(&format!("/bots/{parent_key}"));
        out.history_disabled = parent
            .and_then(|p| p.pointer("/group/historyEnabled"))
            .and_then(Value::as_bool)
            == Some(false);
        if out.history_disabled {
            return Ok(out);
        }
        let state_key = get_bot_state_key(context)?;
        if crate::lock_recover(&self.topic_history_ready).get(&state_key) == Some(&generation) {
            return Ok(out);
        }
        let inputs = group.get("inputs").and_then(Value::as_object);
        let accepted: Vec<&Value> = inputs
            .map(|m| m.values().collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter(|i| {
                s(i, "admission") == Some("accepted")
                    && i.pointer("/source/threadId").and_then(Value::as_str) == Some(thread_id)
            })
            .collect();
        let checkpoint = if group.get("backgroundHistory").is_some_and(|b| b.is_object()) {
            group.pointer("/backgroundHistory/checkpoint").and_then(Value::as_str)
        } else {
            accepted.last().and_then(|i| i.pointer("/source/messageId")).and_then(Value::as_str)
        }
        .map(str::to_string);
        let read = || -> Result<BotTopicContext, String> {
            let root = input_root_message_id.clone();
            let (Some(adapter), Some(root_message_id)) = (adapter, root) else {
                return Err("Topic history reader unavailable".into());
            };
            let typed_bot = serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
            let request = BotTopicHistoryRequest {
                chat_id: s(group, "chatId").unwrap_or("").to_string(),
                thread_id: thread_id.to_string(),
                root_message_id,
                message_id,
                checkpoint,
            };
            adapter
                .read_topic_history(&typed_bot, &request)
                .map_err(|e| e.message)?
                .ok_or_else(|| "Topic history reader unavailable".to_string())
        };
        match read() {
            Ok(mut batch) => {
                let mut ingested: HashSet<&str> = HashSet::new();
                for input in &accepted {
                    let source = &input["source"];
                    match source.get("messages").and_then(Value::as_array) {
                        Some(originals) => {
                            for original in originals {
                                if let Some(id) = s(original, "messageId") {
                                    ingested.insert(id);
                                }
                            }
                        }
                        None => {
                            if let Some(id) = s(source, "messageId") {
                                ingested.insert(id);
                            }
                        }
                    }
                }
                let referenced = message.pointer("/referencedMessage/messageId").and_then(Value::as_str);
                batch.messages.retain(|item| {
                    !ingested.contains(item.id.as_str()) && Some(item.id.as_str()) != referenced
                });
                out.topic_context = Some(batch);
            }
            Err(error) => {
                // A failed read must block submission; a gap attachment
                // cannot replace required history.
                out.history_error = Some(error);
            }
        }
        Ok(out)
    }

    /// TS submitGroupMessage.
    #[allow(clippy::too_many_arguments)]
    pub fn submit_group_message(
        &self,
        tasks: &dyn TaskServicePort,
        bot: &Value,
        message: &Value,
        context: &mut Value,
        prepared: &PreparedBotMessageContent,
        locale: Option<&str>,
        history: &PreparedTopicHistory,
        topic_batch: Option<&[PreparedTopicMessage]>,
        is_current: &dyn Fn() -> bool,
    ) -> Result<Vec<Value>, String> {
        let group_present = context.get("group").is_some_and(Value::is_object);
        let active_task_id = s(context, "activeTaskId").map(str::to_string);
        let provider = s(bot, "provider").unwrap_or("");
        if !group_present || active_task_id.is_none() || !is_feishu_provider(provider) {
            return Err("Group context is missing".into());
        }
        let active_task_id = active_task_id.unwrap();
        if tasks.submit_bot_group_input(context, &Value::Null).is_none() {
            return Err("Runtime does not support group input admission".into());
        }
        let message_id = s(&message["actor"], "providerMessageId")
            .ok_or_else(|| "Group message ID is required".to_string())?
            .to_string();
        let chat_id = context.pointer("/group/chatId").and_then(Value::as_str).unwrap_or("").to_string();
        let command_id = crate::bots_topic::bot_group_command_id(
            s(bot, "id").unwrap_or(""),
            &chat_id,
            &message_id,
        );
        let input_thread_id = s(&message["actor"], "threadId")
            .or_else(|| context.pointer("/group/threadId").and_then(Value::as_str))
            .map(str::to_string);
        let input_root_message_id = s(&message["actor"], "rootMessageId")
            .or_else(|| context.pointer("/group/rootMessageId").and_then(Value::as_str))
            .map(str::to_string);
        // History/attachment prep may span a control channel that disabled
        // the group; pre-prep authorization cannot carry the submission.
        let state_key = get_bot_state_key(context)?;
        let admission_state = self.repo.read_state()?;
        let admission_context = admission_state.pointer(&format!("/bots/{state_key}")).cloned();
        let config = self.repo.read_config()?;
        let admission_bot = find_bot(&config, s(bot, "id").unwrap_or(""));
        let unchanged = admission_context
            .as_ref()
            .and_then(|c| c.pointer("/group/enabled"))
            .and_then(Value::as_bool)
            == Some(true)
            && admission_bot.as_ref().and_then(|b| b.get("enabled")).and_then(Value::as_bool) == Some(true)
            && admission_context
                .as_ref()
                .and_then(|c| c.pointer("/group/ownerId"))
                .and_then(Value::as_str)
                == admission_bot.as_ref().and_then(|b| s(b, "providerUserId"))
            && admission_context
                .as_ref()
                .and_then(|c| c.pointer("/group/authorizationId"))
                .and_then(Value::as_str)
                == context.pointer("/group/authorizationId").and_then(Value::as_str)
            && admission_context
                .as_ref()
                .and_then(|c| s(c, "activeTaskId"))
                == Some(active_task_id.as_str());
        if !unchanged {
            return Err("Group authorization changed before input admission".into());
        }
        let admission_inputs = admission_context
            .as_ref()
            .and_then(|c| c.pointer("/group/inputs"))
            .and_then(Value::as_object);
        // Multiple callbacks may each have prepared the root reference
        // before the first admission; dedupe against the authoritative record.
        let mut root_included = admission_inputs
            .map(|m| m.values().any(|i| s(i, "admission") == Some("accepted")))
            .unwrap_or(false);
        let mut admitted_attachments: Vec<Value> = vec![];
        let mut attachment_offset = 0usize;
        let messages: Option<Vec<Value>> = topic_batch.map(|batch| {
            batch
                .iter()
                .map(|entry| {
                    let original = &entry.message;
                    let quote = original.get("referencedMessage").filter(|q| q.is_object());
                    let is_root = input_root_message_id.is_some()
                        && quote.and_then(|q| s(q, "messageId"))
                            == input_root_message_id.as_deref();
                    let include_quote = quote.is_some() && !(is_root && root_included);
                    let mut attachment_indexes: Vec<Value> = vec![];
                    let mut has_root_attachment = false;
                    for (index, attachment) in entry.prepared.zcode_attachments.iter().enumerate() {
                        let resource_message_id = original
                            .get("attachments")
                            .and_then(Value::as_array)
                            .and_then(|a| a.get(index))
                            .and_then(|a| a.pointer("/providerMetadata/resourceMessageId"))
                            .and_then(Value::as_str);
                        let root_attachment = input_root_message_id.is_some()
                            && resource_message_id == input_root_message_id.as_deref();
                        has_root_attachment |= root_attachment;
                        // The root resource may already be downloaded from a
                        // previous round; hide the attachment too, not just
                        // the quote text.
                        if root_attachment && root_included {
                            continue;
                        }
                        attachment_indexes.push(json!(admitted_attachments.len()));
                        admitted_attachments.push(attachment.clone());
                    }
                    attachment_offset += entry.prepared.zcode_attachments.len();
                    if (is_root && include_quote) || has_root_attachment {
                        root_included = true;
                    }
                    let mut out = Map::new();
                    out.insert("messageId".into(), original.pointer("/actor/providerMessageId").cloned().unwrap_or(Value::Null));
                    out.insert("senderId".into(), original.pointer("/actor/providerUserId").cloned().unwrap_or(Value::Null));
                    out.insert("mentionedBot".into(), json!(original.get("mentionedBot").and_then(Value::as_bool) == Some(true)));
                    out.insert("contentParts".into(), original.get("contentParts").cloned().unwrap_or(Value::Null));
                    out.insert("senderName".into(), json!(
                        original.pointer("/actor/displayName").and_then(Value::as_str)
                            .or_else(|| original.pointer("/actor/providerUserId").and_then(Value::as_str))
                            .unwrap_or("")
                    ));
                    out.insert("text".into(), original.get("text").cloned().unwrap_or(Value::Null));
                    if include_quote {
                        out.insert("conversationQuotes".into(), json!([quote.cloned().unwrap_or(Value::Null)]));
                    }
                    out.insert("attachmentIndexes".into(), Value::Array(attachment_indexes));
                    Value::Object(out)
                })
                .collect()
        });
        // The history text attachment is appended after every original's
        // attachments and stays unattributed.
        if topic_batch.is_some() {
            for attachment in prepared.zcode_attachments.iter().skip(attachment_offset) {
                admitted_attachments.push(attachment.clone());
            }
        }

        // The stored source keeps the full topic history archive; the
        // runtime frame below strips it into a summary.
        let mut source = Map::new();
        source.insert("authorizationId".into(), context.pointer("/group/authorizationId").cloned().unwrap_or(Value::Null));
        let mut identity = Map::new();
        identity.insert("name".into(), bot.get("name").cloned().unwrap_or(Value::Null));
        if let Some(open_id) = s(message, "botOpenId") {
            identity.insert("openId".into(), json!(open_id));
        }
        source.insert("botIdentity".into(), Value::Object(identity));
        source.insert("provider".into(), bot.get("provider").cloned().unwrap_or(Value::Null));
        source.insert("botId".into(), bot.get("id").cloned().unwrap_or(Value::Null));
        source.insert("chatId".into(), json!(chat_id));
        // TS object literals keep `key: undefined`, which JSON.stringify
        // drops: absent keys, never null.
        if let Some(t) = &input_thread_id {
            source.insert("threadId".into(), json!(t));
        }
        if let Some(r) = &input_root_message_id {
            source.insert("rootMessageId".into(), json!(r));
        }
        if let Some(app_id) = bot.get("feishuAppId").filter(|a| !a.is_null()) {
            source.insert("appId".into(), app_id.clone());
        }
        if let Some(parts) = message.get("contentParts").filter(|p| !p.is_null()) {
            source.insert("contentParts".into(), parts.clone());
        }
        source.insert("senderId".into(), message.pointer("/actor/providerUserId").cloned().unwrap_or(Value::Null));
        source.insert("mentionedBot".into(), json!(message.get("mentionedBot").and_then(Value::as_bool) == Some(true)));
        source.insert("senderName".into(), json!(
            message.pointer("/actor/displayName").and_then(Value::as_str)
                .or_else(|| message.pointer("/actor/providerUserId").and_then(Value::as_str))
                .unwrap_or("")
        ));
        source.insert("messageId".into(), json!(message_id));
        if let Some(messages) = &messages {
            source.insert("messages".into(), Value::Array(messages.clone()));
        }
        if let Some(archive) = &history.topic_context {
            source.insert("topicContext".into(), serde_json::to_value(archive).unwrap_or(Value::Null));
        }
        let source = Value::Object(source);

        let is_first_task_input = !context
            .pointer("/group/inputs")
            .and_then(Value::as_object)
            .map(|m| m.values().any(|i| s(i, "taskId") == Some(active_task_id.as_str())))
            .unwrap_or(false);
        {
            let group = obj_mut(context.get_mut("group").unwrap());
            let inputs = obj_mut(group.entry("inputs").or_insert(Value::Null));
            let mut record = Map::new();
            record.insert("taskId".into(), json!(active_task_id));
            record.insert("source".into(), source.clone());
            record.insert("admission".into(), json!("pending"));
            inputs.insert(command_id.clone(), Value::Object(record));
        }
        self.write_context(context, false, None)?;
        {
            // TS watchTaskStream(bot, actor, context, user) with the group
            // granularity pinned on the user override.
            let mut watch_bot = obj(bot).clone();
            watch_bot.insert("replyMode".into(), json!("summary_changes"));
            let _ = self.watch_task_stream(
                tasks, None, None, bot, &message["actor"], context, &Value::Object(watch_bot),
                &Value::Bool(false),
            );
        }
        // The original text is already banked as a text attachment; the
        // command frame must not re-carry the whole history in metadata.
        let mut runtime_source = obj(&source).clone();
        let archive = history.topic_context.as_ref().map(|a| {
            runtime_source.remove("topicContext");
            a
        });
        if !is_current() {
            return Ok(vec![]);
        }
        let mut runtime_source = Value::Object(runtime_source);
        if let Some(archive) = archive {
            let resource_messages: Vec<Value> = archive
                .messages
                .iter()
                .filter(|record| record.attachments.as_ref().is_some_and(|a| !a.is_empty()))
                .map(|record| {
                    json!({
                        "messageId": record.id,
                        "count": record.attachments.as_ref().map(|a| a.len()).unwrap_or(0),
                    })
                })
                .collect();
            obj_mut(&mut runtime_source).insert(
                "topicHistory".into(),
                json!({
                    "checkpoint": archive.checkpoint,
                    "hasGap": archive.has_gap,
                    "messageCount": archive.messages.len(),
                    "resourceMessages": resource_messages,
                }),
            );
        }
        let conversation_quotes: Option<Vec<Value>> = if topic_batch.is_some() {
            Some(
                messages
                    .as_ref()
                    .map(|entries| {
                        entries
                            .iter()
                            .flat_map(|entry| {
                                entry
                                    .get("conversationQuotes")
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default()
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            )
        } else {
            message.get("referencedMessage").filter(|r| r.is_object()).map(|r| vec![r.clone()])
        };
        let mut request = Map::new();
        request.insert("taskId".into(), json!(active_task_id));
        request.insert("commandId".into(), json!(command_id));
        request.insert("content".into(), json!(prepared.content));
        if let Some(quotes) = conversation_quotes {
            request.insert("conversationQuotes".into(), Value::Array(quotes));
        }
        request.insert(
            "attachments".into(),
            Value::Array(if topic_batch.is_some() {
                admitted_attachments
            } else {
                prepared.zcode_attachments.clone()
            }),
        );
        request.insert("source".into(), runtime_source);
        let ack = tasks
            .submit_bot_group_input(context, &Value::Object(request))
            .expect("support checked above")?;
        let status = s(&ack, "status").unwrap_or("");
        if status != "accepted" && status != "duplicate" {
            if let Some(record) = context
                .pointer_mut(&format!("/group/inputs/{command_id}"))
            {
                obj_mut(record).insert("admission".into(), json!("rejected"));
            }
            self.write_context(context, false, Some(Some(&active_task_id)))?;
            return Err(s(&ack, "message")
                .or_else(|| s(&ack, "reasonCode"))
                .unwrap_or("Input rejected")
                .to_string());
        }
        if ack.pointer("/result/type").and_then(Value::as_str) != Some("inputAccepted") {
            return Err("Input admission outcome is unknown".into());
        }
        self.admin_attention.clear(
            Some(&message["actor"]),
            s(bot, "providerUserId"),
            None,
        );
        {
            if let Some(record) = context.pointer_mut(&format!("/group/inputs/{command_id}")) {
                obj_mut(record).insert("admission".into(), json!("accepted"));
            }
            if context.pointer("/group/threadId").is_some_and(|t| t.is_string()) {
                obj_mut(context.get_mut("group").unwrap()).insert("topicActive".into(), json!(true));
            }
        }
        self.write_context(context, false, Some(Some(&active_task_id)))?;
        if input_thread_id.is_some() && is_current() {
            if let Some(generation) = &history.generation {
                self.topic_history_ready
                    .lock()
                    .unwrap()
                    .insert(state_key.clone(), generation.clone());
            }
        }
        if input_thread_id.is_some() && is_current() {
            // serializeStateWrite: one writer at a time, in order.
            let _guard = crate::lock_recover(&self.state_write_lock);
            let mut state = self.repo.read_state()?;
            let current_key = format!("/bots/{state_key}");
            if let Some(current) = state.pointer_mut(&current_key) {
                if current.get("group").is_some_and(Value::is_object) && is_current() {
                    obj_mut(current.get_mut("group").unwrap()).insert("topicActive".into(), json!(true));
                    // Only clear the checkpoint this round backfilled and no
                    // new background replaced; keep background that arrived
                    // during preparation for the next round.
                    let revision_matches = history.background_revision.is_some()
                        && current.pointer("/group/backgroundHistory/revision")
                            == history.background_revision.as_ref();
                    if history.topic_context.is_some()
                        && history.background_revision.is_some()
                        && revision_matches
                    {
                        obj_mut(current.get_mut("group").unwrap()).remove("backgroundHistory");
                        let generation = self.history_generation(current);
                        let key = get_bot_state_key(current)?;
                        crate::lock_recover(&self.topic_history_ready).insert(key, generation);
                    }
                }
            }
            if let Some(thread) = &input_thread_id {
                let bot_id = s(bot, "id").unwrap_or("");
                if let Some(bots) = state.get_mut("bots").and_then(Value::as_object_mut) {
                    for candidate in bots.values_mut() {
                        if s(candidate, "botId") == Some(bot_id)
                            && candidate.pointer("/group/chatId").and_then(Value::as_str)
                                == Some(chat_id.as_str())
                        {
                            if let Some(aliases) = candidate
                                .pointer_mut("/group/topicAliases")
                                .and_then(Value::as_object_mut)
                            {
                                aliases.remove(thread);
                            }
                        }
                    }
                }
            }
            self.repo.write_state(state)?;
        }
        if is_first_task_input {
            let title = format!(
                "{} · {}{}",
                if provider == "lark" { "Lark" } else { "飞书" },
                context.pointer("/group/name").and_then(Value::as_str).unwrap_or(""),
                match &input_thread_id {
                    Some(thread) => format!(
                        " · {}",
                        context.pointer("/group/topicTitle").and_then(Value::as_str).unwrap_or(thread)
                    ),
                    None => String::new(),
                }
            );
            // The input is already accepted; a failed title write must not
            // release dedupe and re-execute the input. None = unsupported.
            let _ = tasks.rename_task(&json!({
                "taskId": active_task_id,
                "workspacePath": context.get("workspacePath").cloned().unwrap_or(Value::Null),
                "workspaceIdentity": context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
                "title": title,
            }));
        }
        let delivery = ack.pointer("/result/delivery").and_then(Value::as_str);
        if let Some(hook) = &self.update_input_reaction {
            hook(
                bot,
                context,
                &message_id,
                if delivery == Some("queue") { "waiting" } else { "working" },
            );
        }
        let en = locale == Some("en-US");
        let replies = if delivery == Some("queue") && input_thread_id.is_none() {
            vec![create_outbound_full(
                &message["actor"],
                if en { "Waiting to run" } else { "等待执行" },
                Some(&json!({
                    "id": format!("queue-{command_id}"),
                    "title": if en { "Queued" } else { "已排队" },
                    "action": "queue.cancel",
                    "showCancel": false,
                    "options": [{
                        "id": format!("/queue-cancel {command_id}"),
                        "label": if en { "Cancel" } else { "取消" },
                    }],
                })),
                &json!({
                    "locale": locale,
                    "groupSourceCommandId": command_id,
                    "groupTaskId": active_task_id,
                }),
            )]
        } else {
            vec![]
        };
        Ok(replies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_providers::ProviderError;
    use crate::bots_service::tests_support::*;
    use crate::bots_topic::BotTopicHistoryRequest;
    use crate::bots_types::{BotInboundMessage, BotOutboundMessage, BotTopicMessage};
    use std::sync::Mutex;

    fn bot() -> Value {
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

    fn config() -> Value {
        json!({ "bots": [bot()] })
    }

    fn group_context(thread: bool) -> Value {
        let mut group = json!({
            "chatId": "c1", "enabled": true, "ownerId": "owner",
            "authorizationId": "auth-1", "name": "Team", "inputs": {},
            "backgroundHistory": { "checkpoint": "cp-0", "revision": "rev-1" },
        });
        if thread {
            group["threadId"] = json!("th1");
            group["rootMessageId"] = json!("root-1");
            group["topicTitle"] = json!("Topic");
        }
        json!({
            "botId": "b1", "activeTaskId": "t1", "workspacePath": "/w",
            "group": group,
        })
    }

    fn state_with(context: &Value, extra: Vec<(String, Value)>) -> Value {
        let mut bots = Map::new();
        let key = get_bot_state_key(context).unwrap();
        bots.insert(key, context.clone());
        for (k, v) in extra {
            bots.insert(k, v);
        }
        json!({ "bots": Value::Object(bots) })
    }

    fn inbound_message() -> Value {
        json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "u1",
                "chatType": "group", "chatId": "c1", "providerMessageId": "m-new",
                "threadId": "th1", "rootMessageId": "root-1", "displayName": "User One",
            },
            "text": "hello",
            "referencedMessage": { "messageId": "m2" },
        })
    }

    fn topic_message(id: &str) -> BotTopicMessage {
        serde_json::from_value(json!({
            "id": id, "chatId": "c1", "threadId": "th1", "senderId": "u1",
            "senderType": "user", "text": "t", "createdAt": 1.5, "kind": "text",
        }))
        .unwrap()
    }

    struct FakeAdapter {
        batch: Option<BotTopicContext>,
        error: Option<String>,
        requests: Mutex<Vec<BotTopicHistoryRequest>>,
    }

    impl BotProviderAdapter for FakeAdapter {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> {
            vec![]
        }
        fn test(&self, _: &crate::bots_types::BotConfig) -> Result<crate::bots_providers::BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(&self, _: &crate::bots_types::BotConfig, _: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            unimplemented!()
        }
        fn read_topic_history(&self, _: &crate::bots_types::BotConfig, request: &BotTopicHistoryRequest) -> Result<Option<BotTopicContext>, ProviderError> {
            self.requests.lock().unwrap().push(request.clone());
            if let Some(e) = &self.error {
                return Err(ProviderError::msg(e.clone()));
            }
            Ok(self.batch.clone())
        }
    }

    struct ScriptedTasks {
        ack: Value,
        submitted: Mutex<Vec<Value>>,
        renamed: Mutex<Vec<Value>>,
        supported: bool,
    }

    impl TaskServicePort for ScriptedTasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            unimplemented!()
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            unimplemented!()
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            unimplemented!()
        }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> {
            unimplemented!()
        }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            None
        }
        fn submit_bot_group_input(&self, _: &Value, request: &Value) -> Option<Result<Value, String>> {
            if !self.supported {
                return None;
            }
            if request.is_null() {
                return Some(Ok(Value::Null)); // support probe
            }
            self.submitted.lock().unwrap().push(request.clone());
            Some(Ok(self.ack.clone()))
        }
        fn rename_task(&self, request: &Value) -> Option<Result<(), String>> {
            self.renamed.lock().unwrap().push(request.clone());
            Some(Ok(()))
        }
    }

    fn tasks(ack: Value) -> ScriptedTasks {
        ScriptedTasks { ack, submitted: Mutex::new(vec![]), renamed: Mutex::new(vec![]), supported: true }
    }

    fn accepted_ack(delivery: &str) -> Value {
        json!({"status": "accepted", "result": {"type": "inputAccepted", "delivery": delivery}})
    }

    fn prepared() -> PreparedBotMessageContent {
        PreparedBotMessageContent { content: "hello".into(), zcode_attachments: vec![] }
    }

    #[test]
    fn prepare_filters_ingested_and_referenced() {
        let context = group_context(true);
        let mut with_input = context.clone();
        with_input["group"]["inputs"]["cmd-old"] = json!({
            "taskId": "t0", "admission": "accepted",
            "source": { "threadId": "th1", "messageId": "m1" },
        });
        let state = state_with(&with_input, vec![]);
        let (o, _r, _b) = orchestration(config(), state);
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(FakeAdapter {
            batch: Some(BotTopicContext {
                messages: vec![topic_message("m1"), topic_message("m2"), topic_message("m3")],
                checkpoint: "cp-1".into(),
                has_gap: false,
            }),
            error: None,
            requests: Mutex::new(vec![]),
        });
        let out = o
            .prepare_group_topic_history(&bot(), &inbound_message(), &with_input, Some(&adapter))
            .unwrap();
        assert!(out.history_error.is_none());
        let batch = out.topic_context.unwrap();
        assert_eq!(batch.messages.len(), 1);
        assert_eq!(batch.messages[0].id, "m3");
        assert_eq!(out.background_revision, Some(json!("rev-1")));
        assert!(out.generation.is_some());
    }

    #[test]
    fn prepare_captures_read_failure_and_missing_reader() {
        let context = group_context(true);
        let state = state_with(&context, vec![]);
        let (o, _r, _b) = orchestration(config(), state);
        let failing: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(FakeAdapter {
            batch: None,
            error: Some("boom".into()),
            requests: Mutex::new(vec![]),
        });
        let out = o
            .prepare_group_topic_history(&bot(), &inbound_message(), &context, Some(&failing))
            .unwrap();
        assert_eq!(out.history_error.as_deref(), Some("boom"));
        assert!(out.topic_context.is_none());
        let out = o
            .prepare_group_topic_history(&bot(), &inbound_message(), &context, None)
            .unwrap();
        assert_eq!(out.history_error.as_deref(), Some("Topic history reader unavailable"));
    }

    #[test]
    fn prepare_skips_when_ready_or_disabled() {
        let context = group_context(true);
        let parent_key = get_bot_conversation_key(&json!({
            "botId": "b1", "chatType": "group", "chatId": "c1",
        }))
        .unwrap();
        let parent = json!({"botId": "b1", "group": {"chatId": "c1", "historyEnabled": false}});
        let state = state_with(&context, vec![(parent_key, parent)]);
        let (o, _r, _b) = orchestration(config(), state);
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = Arc::new(FakeAdapter {
            batch: None,
            error: None,
            requests: Mutex::new(vec![]),
        });
        let out = o
            .prepare_group_topic_history(&bot(), &inbound_message(), &context, Some(&adapter))
            .unwrap();
        assert!(out.history_disabled);
        // Ready generation: no read, not disabled.
        let (o2, _r2, _b2) = orchestration(config(), state_with(&context, vec![]));
        let key = get_bot_state_key(&context).unwrap();
        let generation = o2.history_generation(&context);
        o2.topic_history_ready.lock().unwrap().insert(key, generation);
        let out = o2
            .prepare_group_topic_history(&bot(), &inbound_message(), &context, None)
            .unwrap();
        assert!(!out.history_disabled);
        assert!(out.history_error.is_none());
        assert!(out.topic_context.is_none());
    }

    #[test]
    fn submit_happy_path_thread_clears_background_and_aliases() {
        let context = group_context(true);
        let sibling = json!({
            "botId": "b1", "activeTaskId": "t9",
            "group": { "chatId": "c1", "threadId": "th2", "topicAliases": { "th1": "old", "th2": "keep" } },
        });
        let sibling_key = get_bot_conversation_key(&json!({
            "botId": "b1", "chatType": "group", "chatId": "c1", "threadId": "th2",
        }))
        .unwrap();
        let state = state_with(&context, vec![(sibling_key.clone(), sibling)]);
        let (mut o, repo, _b) = orchestration(config(), state);
        let reactions = Arc::new(Mutex::new(vec![]));
        let r2 = reactions.clone();
        o.update_input_reaction = Some(Arc::new(move |_, _, mid, st| {
            r2.lock().unwrap().push((mid.to_string(), st.to_string()));
        }));
        let hub = Arc::new(crate::bots_service::tests_support::FakeHub::default());
        o.task_stream_hub = Some(hub.clone());
        let history = PreparedTopicHistory {
            topic_context: Some(BotTopicContext {
                messages: vec![topic_message("m3")],
                checkpoint: "cp-1".into(),
                has_gap: false,
            }),
            history_error: None,
            history_disabled: false,
            generation: Some("0:0:rev-1".into()),
            background_revision: Some(json!("rev-1")),
        };
        let t = tasks(accepted_ack("immediate"));
        let mut ctx = context;
        let replies = o
            .submit_group_message(
                &t, &bot(), &inbound_message(), &mut ctx, &prepared(),
                Some("zh-CN"), &history, None, &|| true,
            )
            .unwrap();
        assert!(replies.is_empty()); // thread: no queue reply
        let state = repo.state();
        let key = get_bot_state_key(&ctx).unwrap();
        let stored = &state["bots"][&key];
        assert_eq!(stored["group"]["inputs"].as_object().unwrap().len(), 1);
        let record = stored["group"]["inputs"].as_object().unwrap().values().next().unwrap();
        assert_eq!(record["admission"], "accepted");
        assert_eq!(stored["group"]["topicActive"], true);
        // Background this round backfilled is cleared; aliases for th1 removed everywhere.
        assert!(stored["group"].get("backgroundHistory").is_none());
        assert!(state["bots"][&sibling_key]["group"]["topicAliases"].get("th1").is_none());
        assert_eq!(state["bots"][&sibling_key]["group"]["topicAliases"]["th2"], "keep");
        // Ready generation recorded.
        assert!(o.topic_history_ready.lock().unwrap().contains_key(&key));
        // Stream watcher got replyMode summary_changes.
        let watch_key = BotsOrchestration::task_stream_key(&ctx, &inbound_message()["actor"]);
        let watch = o
            .stream_subscriptions
            .lock()
            .unwrap()
            .get(&watch_key)
            .and_then(|entry| entry.test_watch().cloned())
            .expect("watch installed");
        assert_eq!(watch.user["replyMode"], "summary_changes");
        assert_eq!(hub.subscribed.lock().unwrap().len(), 1);
        // First task input renamed: 飞书 · Team · Topic.
        let renamed = t.renamed.lock().unwrap();
        assert_eq!(renamed.len(), 1);
        assert_eq!(renamed[0]["title"], "飞书 · Team · Topic");
        assert_eq!(renamed[0]["taskId"], "t1");
        // Reaction "working" for non-queue delivery.
        assert_eq!(reactions.lock().unwrap()[0].1, "working");
        // The runtime frame carries a topicHistory summary, not the archive.
        let submitted = t.submitted.lock().unwrap();
        let source = &submitted[0]["source"];
        assert!(source.get("topicContext").is_none());
        assert_eq!(source["topicHistory"]["messageCount"], 1);
        assert_eq!(source["topicHistory"]["checkpoint"], "cp-1");
        assert_eq!(source["topicHistory"]["resourceMessages"], json!([]));
        // The stored record keeps the full archive.
        assert_eq!(record["source"]["topicContext"]["checkpoint"], "cp-1");
    }

    #[test]
    fn submit_queue_reply_without_thread() {
        let mut context = group_context(false);
        context["group"].as_object_mut().unwrap().remove("backgroundHistory");
        let state = state_with(&context, vec![]);
        let (mut o, _r, _b) = orchestration(config(), state);
        let reactions = Arc::new(Mutex::new(vec![]));
        let r2 = reactions.clone();
        o.update_input_reaction = Some(Arc::new(move |_, _, _, st| {
            r2.lock().unwrap().push(st.to_string());
        }));
        let message = json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "u1",
                "chatType": "group", "chatId": "c1", "providerMessageId": "m-new",
            },
            "text": "hello",
        });
        let history = PreparedTopicHistory::default();
        let t = tasks(accepted_ack("queue"));
        let mut ctx = context;
        let replies = o
            .submit_group_message(
                &t, &bot(), &message, &mut ctx, &prepared(),
                None, &history, None, &|| true,
            )
            .unwrap();
        assert_eq!(replies.len(), 1);
        let reply = &replies[0];
        assert_eq!(reply["text"], "等待执行");
        let command_id = crate::bots_topic::bot_group_command_id("b1", "c1", "m-new");
        assert_eq!(reply["selection"]["id"], format!("queue-{command_id}"));
        assert_eq!(reply["selection"]["action"], "queue.cancel");
        assert_eq!(reply["selection"]["options"][0]["id"], format!("/queue-cancel {command_id}"));
        assert_eq!(reply["groupSourceCommandId"], json!(command_id));
        assert_eq!(reply["groupTaskId"], "t1");
        assert_eq!(reactions.lock().unwrap()[0].as_str(), "waiting");
    }

    #[test]
    fn submit_rejection_marks_record_and_errors() {
        let context = group_context(true);
        let state = state_with(&context, vec![]);
        let (o, repo, _b) = orchestration(config(), state);
        let t = tasks(json!({"status": "rejected", "reasonCode": "busy"}));
        let mut ctx = context;
        let err = o
            .submit_group_message(
                &t, &bot(), &inbound_message(), &mut ctx, &prepared(),
                None, &PreparedTopicHistory::default(), None, &|| true,
            )
            .unwrap_err();
        assert_eq!(err, "busy");
        let state = repo.state();
        let key = get_bot_state_key(&ctx).unwrap();
        let record = state["bots"][&key]["group"]["inputs"].as_object().unwrap().values().next().unwrap().clone();
        assert_eq!(record["admission"], "rejected");
    }

    #[test]
    fn submit_rechecks_authorization_before_admission() {
        let context = group_context(true);
        let mut changed = context.clone();
        changed["group"]["authorizationId"] = json!("auth-2");
        let state = state_with(&changed, vec![]);
        let (o, _r, _b) = orchestration(config(), state);
        let t = tasks(accepted_ack("immediate"));
        let mut ctx = context;
        let err = o
            .submit_group_message(
                &t, &bot(), &inbound_message(), &mut ctx, &prepared(),
                None, &PreparedTopicHistory::default(), None, &|| true,
            )
            .unwrap_err();
        assert_eq!(err, "Group authorization changed before input admission");
        assert!(t.submitted.lock().unwrap().is_empty());
    }

    #[test]
    fn submit_topic_batch_dedupes_root_and_appends_history_attachment() {
        let mut context = group_context(true);
        // A previous accepted input => root already included.
        context["group"]["inputs"]["cmd-old"] = json!({
            "taskId": "t1", "admission": "accepted",
            "source": { "threadId": "th1", "messageId": "m0" },
        });
        let state = state_with(&context, vec![]);
        let (o, _r, _b) = orchestration(config(), state);
        let original = json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "u2",
                "chatType": "group", "chatId": "c1", "providerMessageId": "m-a",
                "displayName": "A",
            },
            "text": "batch text",
            "mentionedBot": true,
            "referencedMessage": { "messageId": "root-1" },
            "attachments": [
                { "providerMetadata": { "resourceMessageId": "root-1" } },
                { "providerMetadata": { "resourceMessageId": "other" } },
            ],
        });
        let batch = vec![PreparedTopicMessage {
            message: original,
            prepared: PreparedBotMessageContent {
                content: "batch".into(),
                zcode_attachments: vec![json!({"kind": "root-att"}), json!({"kind": "other-att"})],
            },
        }];
        let mut prepared = prepared();
        prepared.zcode_attachments = vec![
            json!({"kind": "root-att"}),
            json!({"kind": "other-att"}),
            json!({"kind": "history-att"}),
        ];
        let t = tasks(accepted_ack("immediate"));
        let mut ctx = context;
        o.submit_group_message(
            &t, &bot(), &inbound_message(), &mut ctx, &prepared,
            None, &PreparedTopicHistory::default(), Some(&batch), &|| true,
        )
        .unwrap();
        let submitted = t.submitted.lock().unwrap();
        let request = &submitted[0];
        // Root quote hidden and its attachment deduped; history attachment appended unattributed.
        assert_eq!(
            request["attachments"],
            json!([{"kind": "other-att"}, {"kind": "history-att"}])
        );
        assert_eq!(request["conversationQuotes"], json!([]));
        let entry = &request["source"]["messages"][0];
        assert!(entry.get("conversationQuotes").is_none());
        assert_eq!(entry["attachmentIndexes"], json!([0]));
        assert_eq!(entry["mentionedBot"], true);
    }
}
