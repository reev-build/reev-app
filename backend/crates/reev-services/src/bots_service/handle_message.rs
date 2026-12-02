//! TS handleMessage (botsService.ts 7529-7897): the inbound message entry
//! point — dedupe, topic history gating, deleted-task replacement, draft
//! task creation with v4Create, group submission, and session resume.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use crate::bots_providers::BotProviderAdapter;

use super::callback::admin_required_error;
use super::commands::{msg, administrator_reply, Authorized, AuthorizedContext, TaskServicePort};
use super::dispatch::DispatchPorts;
use super::inbound::create_outbound;
use super::prepare::{format_attachment_rejected_reason, prepare_message_content, AttachmentPorts, PreparedBotMessageContent};
use super::submit::{is_topic_history_permission_error, PreparedTopicHistory, PreparedTopicMessage};
use super::{obj, BotsOrchestration};

/// TS sendPromptInBackground's argument set (f4 ports the body; the RPC
/// surface wires this hook).
pub struct PromptRequest {
    pub bot: Value,
    pub actor: Value,
    pub context: Value,
    pub task_id: String,
    pub trace_id: String,
    pub content: String,
    pub attachments: Vec<Value>,
    pub delivery_target: Option<Value>,
    pub model_selection: Value,
}

/// TS CONVERSATION_SELECTION_MAX_TEXT_LENGTH (shared/conversationSelection.ts).
pub const CONVERSATION_SELECTION_MAX_TEXT_LENGTH: usize = 8_000;

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn merge(base: &Value, patch: Value) -> Value {
    let mut out = obj(base).clone();
    for (k, v) in obj(&patch) {
        out.insert(k.clone(), v.clone());
    }
    Value::Object(out)
}

impl BotsOrchestration {
    /// TS handleMessage.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_message(
        &self,
        message: &Value,
        topic_batch: Option<&[PreparedTopicMessage]>,
        ports: &DispatchPorts,
        adapter: Option<&Arc<dyn BotProviderAdapter + Send + Sync>>,
        outbound: Option<&super::outbound::OutboundService>,
        fetch: &dyn super::prepare::AttachmentFetchPort,
        cache_root: &dyn Fn() -> Result<String, String>,
        is_current: &dyn Fn() -> bool,
    ) -> Result<Vec<Value>, String> {
        let actor = &message["actor"];
        let auth = match self.with_authorized_context(message, "message", ports.ws, ports.remote, ports.typing)? {
            Authorized::Reply(reply) => return Ok(reply),
            Authorized::Ok(auth) => *auth,
        };
        let AuthorizedContext { bot, user, mut context, locale, .. } = auth;
        let locale = locale.as_deref();
        let en = locale == Some("en-US");
        let is_group = context.get("group").is_some_and(Value::is_object);

        // Restart-safe dedupe: persisted admission records, not just the
        // in-memory idempotency window.
        let message_id = s(actor, "providerMessageId");
        let prior_input = if is_group && message_id.is_some() {
            context.pointer("/group/inputs").and_then(Value::as_object).and_then(|inputs| {
                inputs.values().find(|input| {
                    input.pointer("/source/messageId").and_then(Value::as_str) == message_id
                        || input
                            .pointer("/source/messages")
                            .and_then(Value::as_array)
                            .is_some_and(|items| {
                                items.iter().any(|item| {
                                    s(item, "messageId") == message_id
                                })
                            })
                })
            })
        } else {
            None
        };
        if let Some(prior) = prior_input {
            if s(prior, "taskId") != s(&context, "activeTaskId") {
                return Ok(vec![create_outbound(
                    actor,
                    if en {
                        "This message belongs to an earlier task and will not be executed again."
                    } else {
                        "这条消息已关联到此前任务，不会在新任务中重复执行。"
                    },
                )]);
            }
            if s(prior, "admission") == Some("accepted") {
                return Ok(vec![]);
            }
            return Ok(vec![create_outbound(
                actor,
                if en {
                    "This message already has an admission record. Check the task before submitting another request."
                } else {
                    "这条消息已有接收记录，请先在任务中核对执行状态，不会自动重复提交。"
                },
            )]);
        }

        let mut history: PreparedTopicHistory = if is_group {
            self.prepare_group_topic_history(&bot, message, &context, adapter)?
        } else {
            PreparedTopicHistory::default()
        };
        if let (Some(batch), Some(topic_context)) = (topic_batch, history.topic_context.as_mut()) {
            let ids: std::collections::HashSet<&str> = batch
                .iter()
                .filter_map(|entry| s(&entry.message["actor"], "providerMessageId"))
                .collect();
            topic_context.messages.retain(|entry| !ids.contains(entry.id.as_str()));
        }
        if history.history_disabled || history.history_error.is_some() {
            let permission_denied = history
                .history_error
                .as_deref()
                .is_some_and(is_topic_history_permission_error);
            let platform_url = if s(&bot, "provider") == Some("lark") {
                "https://open.larksuite.com/app"
            } else {
                "https://open.feishu.cn/app"
            };
            let text = if history.history_disabled {
                if en {
                    "Topic history is disabled. Ask the bound user to enable /history on before using topics.".to_string()
                } else {
                    "话题历史已关闭，暂时无法处理话题消息。请绑定用户发送 /history on 后重新 @。".to_string()
                }
            } else if permission_denied {
                if en {
                    format!("Topic history permission is missing. No task was submitted. Ask the app administrator to open {platform_url}, select this bot app, enable the required application-identity message permissions (including im:message.group_msg), and publish the change. Then mention the bot again.")
                } else {
                    format!("机器人缺少话题历史读取权限，未提交任务。请应用管理员打开 {platform_url}，选择当前机器人应用，在权限管理中开通应用身份的消息读取权限（包括 im:message.group_msg，获取群组中所有消息），并发布生效后重新 @。无需安装或授权 lark-cli。")
                }
            } else if en {
                "Topic history could not be read. No task was submitted. Please retry by mentioning the bot again later.".to_string()
            } else {
                "暂时无法读取话题历史，未提交任务。请稍后重新 @ 重试。".to_string()
            };
            let reply = create_outbound(actor, &text);
            return Ok(vec![if history.history_disabled {
                administrator_reply(actor, s(&bot, "providerUserId"), "history", reply, &self.admin_attention)
            } else {
                reply
            }]);
        }
        self.admin_attention.clear(Some(actor), s(&bot, "providerUserId"), Some("history"));

        // commandText belongs to a single message; a trailing bare @ must
        // not erase other members' requests from a stop-period batch.
        let has_request = topic_batch
            .map(|batch| batch.iter().map(|entry| &entry.message).collect::<Vec<_>>())
            .unwrap_or_else(|| vec![message])
            .into_iter()
            .any(|original| {
                let text = s(original, "commandText").or_else(|| s(original, "text")).unwrap_or("");
                !text.trim().is_empty()
                    || original.get("attachments").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
                    || original.get("referencedMessage").is_some_and(|r| r.is_object())
            });
        if is_group && !has_request {
            let has_background = history.topic_context.as_ref().is_some_and(|t| !t.messages.is_empty());
            if message.get("referencedMessage").is_none_or(Value::is_null) && !has_background {
                return Ok(vec![create_outbound(
                    actor,
                    if en {
                        "Please add a request, or reply to the message you want me to handle and mention me."
                    } else {
                        "请补充需求，或回复要处理的消息并 @我。"
                    },
                )]);
            }
            // A bare @ already carries its quote/history attachment; writing
            // instruction text in would disguise system copy as user text.
        }
        if let Some(quote) = message.pointer("/referencedMessage/text").and_then(Value::as_str) {
            // JS .length counts UTF-16 units.
            if quote.encode_utf16().count() > CONVERSATION_SELECTION_MAX_TEXT_LENGTH {
                return Ok(vec![create_outbound(
                    actor,
                    if en {
                        "The quoted text is too long. Please quote a shorter passage or attach it as a file."
                    } else {
                        "引用文字过长，请缩小引用范围或作为文件提交。"
                    },
                )]);
            }
        }

        let mut deleted_task_id: Option<String> = None;
        if s(&context, "mode") == Some("task") && s(&context, "activeTaskId").is_some() {
            let deleted = ports.tasks.list_deleted_task_ids(&context)?;
            if deleted.iter().any(|id| Some(id.as_str()) == s(&context, "activeTaskId")) {
                // A desktop soft delete leaves only a tombstone; the CLI can
                // still recover the old session. Clear the old interaction,
                // then reuse the current draft and V4 first-send. Only the
                // tombstone list counts as deleted.
                deleted_task_id = s(&context, "activeTaskId").map(str::to_string);
                context = self.write_draft_context(&context, None, ports.selections)?;
            }
        }
        if !is_group {
            if let Some(hook) = &self.pending_elicitation_text {
                let auth_view = AuthorizedContext {
                    config: Value::Null,
                    bot: bot.clone(),
                    user: user.clone(),
                    context: context.clone(),
                    locale: locale.map(str::to_string),
                };
                if let Some(reply) = hook(&auth_view, actor, s(message, "text").unwrap_or(""))? {
                    return Ok(reply);
                }
            }
            if s(&context, "mode") == Some("task")
                && s(&context, "activeTaskId").is_some()
                && self
                    .get_context_task_block_reason(&context, ports.remote, ports.tasks)?
                    .is_some()
            {
                return Ok(vec![create_outbound(actor, &msg("taskRunning", &[]))]);
            }
        }

        let prepared: Result<PreparedBotMessageContent, String> = (|| -> Result<PreparedBotMessageContent, String> {
            let mut prepared = match topic_batch {
                Some(batch) => PreparedBotMessageContent {
                    content: s(message, "text").unwrap_or("").to_string(),
                    zcode_attachments: batch
                        .iter()
                        .flat_map(|entry| entry.prepared.zcode_attachments.clone())
                        .collect(),
                },
                None => {
                    let typed_bot = serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
                    let typed_message = serde_json::from_value(message.clone()).map_err(|e| e.to_string())?;
                    prepare_message_content(
                        &typed_bot,
                        &typed_message,
                        locale,
                        &AttachmentPorts {
                            adapter,
                            fetch,
                            cache_root,
                            now: &*self.now,
                        },
                    )?
                }
            };
            if is_group {
                if let Some(material) = &history.topic_context {
                    let attachment = crate::bots_topic::create_topic_history_attachment(
                        material,
                        &crate::bots_topic::bot_group_command_id(
                            s(&bot, "id").unwrap_or(""),
                            context.pointer("/group/chatId").and_then(Value::as_str).unwrap_or(""),
                            message_id.unwrap_or(""),
                        ),
                        context
                            .pointer("/group/topicTitle")
                            .and_then(Value::as_str)
                            .or_else(|| context.pointer("/group/name").and_then(Value::as_str))
                            .unwrap_or(""),
                    )?;
                    if let Some(a) = attachment {
                        // ZCodePromptFileAttachment shape
                        // (topicHistoryAttachment.ts); the services type
                        // carries no serde.
                        prepared.zcode_attachments.push(json!({
                            "kind": a.kind,
                            "sourceKind": a.source_kind,
                            "messageCount": a.message_count,
                            "filename": a.filename,
                            "mimeType": a.mime_type,
                            "sizeBytes": a.size_bytes,
                            "textContent": a.text_content,
                        }));
                    }
                }
            }
            Ok(prepared)
        })();
        let prepared = match prepared {
            Ok(p) => p,
            Err(error) => {
                return Ok(vec![create_outbound(
                    actor,
                    &msg(
                        "attachmentRejected",
                        &[("message", &format_attachment_rejected_reason(&error))],
                    ),
                )]);
            }
        };
        if !is_current() {
            return Ok(vec![]);
        }

        let read_view = |context: &Value, selection: Option<&Value>| -> Option<Value> {
            let port = ports.status_rt?;
            port.read_model_selection_view(context, selection.unwrap_or(&Value::Null)).ok()
        };

        if s(&context, "mode") == Some("draft") || s(&context, "activeTaskId").is_none() {
            let draft_options = match context.get("draftOptions").filter(|d| d.is_object()) {
                Some(d) => d.clone(),
                None => ports.ws.build_initialized_draft_options(&context)?,
            };
            // Resolve the original intent only before the first create;
            // later creates/config/first-send reuse this fixed result.
            let selection_view = read_view(&context, draft_options.get("modelSelection"));
            let submission_model_selection = if draft_options.get("modelSelection").is_some_and(|m| !m.is_null()) {
                selection_view.as_ref().and_then(|v| v.get("effectiveSelection"))
            } else {
                selection_view.as_ref().and_then(|v| v.get("preferredSelection"))
            };
            let selection_issue = selection_view
                .as_ref()
                .and_then(|v| v.get("selectionIssue"))
                .is_some_and(|i| !i.is_null() && i != &Value::Bool(false));
            if submission_model_selection.is_none_or(Value::is_null)
                || (draft_options.get("modelSelection").is_some_and(|m| !m.is_null()) && selection_issue)
            {
                return Err(admin_required_error("model", "Bot 无法从目标 Host 解析 Submission 模型"));
            }
            let selection = submission_model_selection.cloned().unwrap_or(Value::Null);
            let mut submission_selection = Map::new();
            submission_selection.insert("providerId".into(), selection.get("providerId").cloned().unwrap_or(Value::Null));
            submission_selection.insert("modelId".into(), selection.get("modelId").cloned().unwrap_or(Value::Null));
            if let Some(options) = selection.get("options").filter(|o| o.is_object()) {
                submission_selection.insert("options".into(), options.clone());
            }
            let submission_draft_options = merge(
                &draft_options,
                json!({"modelSelection": Value::Object(submission_selection)}),
            );
            let mut create_request = Map::new();
            create_request.insert("workspacePath".into(), context.get("workspacePath").cloned().unwrap_or(Value::Null));
            create_request.insert("workspaceIdentity".into(), context.get("workspaceIdentity").cloned().unwrap_or(Value::Null));
            create_request.insert("projectId".into(), context.get("projectId").cloned().unwrap_or(Value::Null));
            create_request.insert(
                "additionalDirectories".into(),
                context.get("additionalDirectories").cloned().unwrap_or(json!([])),
            );
            create_request.insert("provider".into(), draft_options.get("provider").cloned().unwrap_or(Value::Null));
            create_request.insert("modelSelection".into(), submission_draft_options.get("modelSelection").cloned().unwrap_or(Value::Null));
            // Create the v4 draft first, then apply config, then first-send
            // via v4 sendText; the legacy session/create path breaks FK.
            create_request.insert("v4Create".into(), json!(true));
            if is_group {
                create_request.insert("permissionScope".into(), json!("session"));
            }
            let task = ports.tasks.create_task(&context, &Value::Object(create_request))?;
            let task_id = s(&task, "taskId").ok_or("createTask returned no taskId")?.to_string();
            let task_title = if is_group {
                let mut parts = vec![
                    if s(&bot, "provider") == Some("lark") { "Lark" } else { "飞书" }.to_string(),
                    context.pointer("/group/name").and_then(Value::as_str).unwrap_or("").to_string(),
                ];
                if let Some(thread) = context.pointer("/group/threadId").and_then(Value::as_str) {
                    parts.push(
                        context
                            .pointer("/group/topicTitle")
                            .and_then(Value::as_str)
                            .unwrap_or(thread)
                            .to_string(),
                    );
                }
                parts.join(" · ")
            } else {
                super::message::derive_session_title(&prepared.content, &prepared.zcode_attachments)
            };
            let broadcast_task = if task_title.is_empty() {
                task.clone()
            } else {
                merge(&task, json!({"title": task_title}))
            };
            let trace_id = (self.new_uuid)();
            let config_context = merge(&context, json!({"draftOptions": submission_draft_options.clone()}));
            if let Err(error) = self.apply_draft_config_options(ports.tasks, &config_context, &task_id) {
                // Config before persisting bot task state; delete the
                // temporary task so the user can fix config and retry.
                let _ = ports.tasks.delete_task(&context, &json!({
                    "taskId": task_id,
                    "workspacePath": context.get("workspacePath").cloned().unwrap_or(Value::Null),
                    "workspaceIdentity": context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
                }));
                return Err(error);
            }
            let mut next = obj(&context).clone();
            next.insert("mode".into(), json!("task"));
            next.insert("activeTaskId".into(), json!(task_id));
            next.remove("draftOptions");
            let mut context = Value::Object(next);
            self.write_context(&context, false, None)?;
            // The created broadcast must carry the title; the sidebar shows
            // "New task" until a full refresh otherwise.
            self.broadcast_task_list_change(&context, &task_id, "created", Some(json!({"task": broadcast_task})));
            if deleted_task_id.is_some() {
                // The switch is already persisted; a failed notice must not
                // release dedupe and re-run the original message.
                if let Some(outbound) = outbound {
                    let _ = outbound.send_outbound(
                        &bot,
                        &create_outbound(actor, &msg("deletedTaskReplaced", &[])),
                        None,
                    );
                }
            }
            if is_group {
                return self.submit_group_message(
                    ports.tasks,
                    &bot,
                    message,
                    &mut context,
                    &prepared,
                    locale,
                    &history,
                    topic_batch,
                    is_current,
                );
            }
            self.running_tasks.lock().unwrap().insert(task_id.clone());
            if let Some(watch) = &self.watch_task_stream {
                watch(&bot, actor, &context, &user);
            }
            let mut prompt = Map::new();
            prompt.insert("content".into(), json!(prepared.content));
            if !prepared.zcode_attachments.is_empty() {
                prompt.insert("attachments".into(), json!(prepared.zcode_attachments));
            }
            prompt.insert("messageId".into(), json!(format!("bot-{trace_id}")));
            prompt.insert("sentAt".into(), json!((self.now)()));
            self.broadcast_task_list_change(
                &context,
                &task_id,
                "prompt_sent",
                Some(json!({"task": broadcast_task, "prompt": Value::Object(prompt)})),
            );
            if let Some(hook) = &self.send_prompt_in_background {
                hook(&PromptRequest {
                    bot: bot.clone(),
                    actor: actor.clone(),
                    context: context.clone(),
                    task_id: task_id.clone(),
                    trace_id,
                    content: prepared.content.clone(),
                    attachments: prepared.zcode_attachments.clone(),
                    delivery_target: super::message::resolve_automation_bot_delivery_target(actor),
                    model_selection: submission_draft_options.get("modelSelection").cloned().unwrap_or(Value::Null),
                });
            }
            return Ok(vec![]);
        }

        if is_group {
            return self.submit_group_message(
                ports.tasks,
                &bot,
                message,
                &mut context,
                &prepared,
                locale,
                &history,
                topic_batch,
                is_current,
            );
        }
        ports.tasks.resume_task(&context, &json!({
            "taskId": s(&context, "activeTaskId").unwrap_or(""),
            "workspacePath": context.get("workspacePath").cloned().unwrap_or(Value::Null),
            "workspaceIdentity": context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
        }))?;
        // The bot is only an input end of the same Session; never re-apply
        // bot create defaults here.
        let original_selection = ports
            .tasks
            .get_task_model_selection(&json!({"taskId": s(&context, "activeTaskId").unwrap_or("")}))?;
        let selection_view = match &original_selection {
            Some(selection) => read_view(&context, Some(selection)),
            None => None,
        };
        let effective_selection = selection_view.as_ref().and_then(|v| v.get("effectiveSelection"));
        let selection_issue = selection_view
            .as_ref()
            .and_then(|v| v.get("selectionIssue"))
            .is_some_and(|i| !i.is_null() && i != &Value::Bool(false));
        if effective_selection.is_none_or(Value::is_null) || selection_issue {
            return Err(msg("sessionModelUnavailable", &[]));
        }
        let task_id = s(&context, "activeTaskId").unwrap_or("").to_string();
        self.broadcast_task_list_change(&context, &task_id, "resumed", None);
        self.running_tasks.lock().unwrap().insert(task_id.clone());
        if let Some(watch) = &self.watch_task_stream {
            watch(&bot, actor, &context, &user);
        }
        let trace_id = (self.new_uuid)();
        let mut prompt = Map::new();
        prompt.insert("content".into(), json!(prepared.content));
        if !prepared.zcode_attachments.is_empty() {
            prompt.insert("attachments".into(), json!(prepared.zcode_attachments));
        }
        prompt.insert("messageId".into(), json!(format!("bot-{trace_id}")));
        prompt.insert("sentAt".into(), json!((self.now)()));
        self.broadcast_task_list_change(
            &context,
            &task_id,
            "prompt_sent",
            Some(json!({"prompt": Value::Object(prompt)})),
        );
        if let Some(hook) = &self.send_prompt_in_background {
            hook(&PromptRequest {
                bot: bot.clone(),
                actor: actor.clone(),
                context: context.clone(),
                task_id: task_id.clone(),
                trace_id,
                content: prepared.content.clone(),
                attachments: prepared.zcode_attachments.clone(),
                delivery_target: super::message::resolve_automation_bot_delivery_target(actor),
                model_selection: effective_selection.cloned().unwrap_or(Value::Null),
            });
        }
        Ok(vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::commands::{RemoteConnectivityPort, StatusRuntimePort};
    use crate::bots_service::context::WorkspaceRuntimePort;
    use crate::bots_service::prepare::AttachmentFetchPort;
    use crate::bots_service::selections::PendingSelections;
    use crate::bots_service::tests_support::*;
    use crate::bots_service::{get_bot_conversation_key, get_bot_state_key};
    use std::sync::Mutex;

    struct FakeWs;
    impl WorkspaceRuntimePort for FakeWs {
        fn ensure_storage_migrated(&self) -> Result<(), String> { Ok(()) }
        fn normalize_workspace_ref(&self, r: &Value) -> Result<Value, String> { Ok(r.clone()) }
        fn upgrade_legacy_context(&self, c: &Value) -> Result<Value, String> { Ok(c.clone()) }
        fn list_workspace_refs(&self) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn bind_project(&self, w: &Value) -> Result<Value, String> { Ok(w.clone()) }
        fn build_initialized_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(json!({"provider": "zcode", "modelSelection": {"providerId": "p", "modelId": "m"}}))
        }
        fn build_active_task_draft_options(&self, _: &Value) -> Result<Value, String> { Ok(json!({})) }
        fn resolve_topic(&self, _: &Value, _: &Value) -> Result<Map<String, Value>, String> { Ok(Map::new()) }
        fn normalize_bot_workspace_config(&self, c: &Value, b: &Value, _: &Value) -> Result<Value, String> {
            Ok(json!({"config": c, "bot": b, "user": b}))
        }
    }

    struct Local;
    impl RemoteConnectivityPort for Local {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool { false }
    }

    struct Status {
        view: Option<Value>,
    }
    impl StatusRuntimePort for Status {
        fn ensure_draft_options(&self, c: &Value) -> Result<Value, String> { Ok(c.clone()) }
        fn read_model_selection_view(&self, _: &Value, _: &Value) -> Result<Value, String> {
            self.view.clone().ok_or_else(|| "none".to_string())
        }
        fn list_model_selection_provider_options(&self, _: &Value) -> Vec<Value> { vec![] }
    }

    struct NoFetch;
    impl AttachmentFetchPort for NoFetch {
        fn fetch(&self, _: &str, _: &str) -> Result<Vec<u8>, String> { Err("no".into()) }
    }

    #[derive(Default)]
    struct Tasks {
        deleted: Vec<String>,
        created: Mutex<Vec<Value>>,
        modes: Mutex<Vec<Value>>,
        resumed: Mutex<Vec<Value>>,
        removed: Mutex<Vec<Value>>,
        fail_mode: bool,
        stored_selection: Option<Value>,
        blocked: bool,
    }
    impl TaskServicePort for Tasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> { Ok(json!({"meta": {"status": if self.blocked { "running" } else { "idle" }}})) }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            Ok(vec![json!({"id": "mode", "category": "mode", "type": "select", "options": [{"value": "yolo"}, {"value": "default"}]})])
        }
        fn cancel_bot_group_input(&self, _: &Value) -> Result<Value, String> { unimplemented!() }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            Some(Ok(if self.blocked { Some("running".to_string()) } else { None }))
        }
        fn set_mode(&self, _: &Value, r: &Value) -> Result<(), String> {
            if self.fail_mode { return Err("mode boom".into()); }
            self.modes.lock().unwrap().push(r.clone());
            Ok(())
        }
        fn list_deleted_task_ids(&self, _: &Value) -> Result<Vec<String>, String> { Ok(self.deleted.clone()) }
        fn create_task(&self, _: &Value, r: &Value) -> Result<Value, String> {
            self.created.lock().unwrap().push(r.clone());
            Ok(json!({"taskId": "t-new", "title": ""}))
        }
        fn delete_task(&self, _: &Value, r: &Value) -> Result<(), String> {
            self.removed.lock().unwrap().push(r.clone());
            Ok(())
        }
        fn resume_task(&self, _: &Value, r: &Value) -> Result<(), String> {
            self.resumed.lock().unwrap().push(r.clone());
            Ok(())
        }
        fn get_task_model_selection(&self, _: &Value) -> Result<Option<Value>, String> {
            Ok(self.stored_selection.clone())
        }
    }

    fn config() -> Value {
        json!({"bots": [{
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "providerUserId": "owner", "allowedWorkspaces": [],
            "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
            "currentOptions": {}, "replyMode": "assistant_changes",
        }]})
    }

    fn private_actor() -> Value {
        json!({"botId": "b1", "provider": "feishu", "providerUserId": "owner", "chatType": "private", "providerMessageId": "pm-1"})
    }

    fn private_state(context: Value) -> Value {
        let key = get_bot_conversation_key(&private_actor()).unwrap();
        json!({"bots": {key: context}})
    }

    fn message(text: &str) -> Value {
        json!({"botId": "b1", "actor": private_actor(), "text": text})
    }

    fn view() -> Option<Value> {
        Some(json!({
            "effectiveSelection": {"providerId": "p", "modelId": "m"},
            "preferredSelection": {"providerId": "p", "modelId": "m", "options": {"x": 1}},
        }))
    }

    struct Rig {
        o: BotsOrchestration,
        repo: Arc<FakeRepo>,
        bc: Arc<FakeBroadcast>,
        prompts: Arc<Mutex<Vec<(String, String, Value)>>>,
        watched: Arc<Mutex<usize>>,
    }

    fn rig(context: Value) -> Rig {
        let (mut o, repo, bc) = orchestration(config(), private_state(context));
        let prompts = Arc::new(Mutex::new(vec![]));
        let p2 = prompts.clone();
        o.send_prompt_in_background = Some(Arc::new(move |r: &PromptRequest| {
            p2.lock().unwrap().push((r.task_id.clone(), r.content.clone(), r.model_selection.clone()));
        }));
        let watched = Arc::new(Mutex::new(0));
        let w2 = watched.clone();
        o.watch_task_stream = Some(Arc::new(move |_, _, _, _| { *w2.lock().unwrap() += 1; }));
        Rig { o, repo, bc, prompts, watched }
    }

    fn run(rig: &Rig, tasks: &Tasks, status: &Status, msg: &Value) -> Result<Vec<Value>, String> {
        let selections = PendingSelections::new();
        let submit = |_: &AuthorizedContext, _: &Value, _: &str| -> Result<Vec<Value>, String> { Ok(vec![]) };
        let ports = DispatchPorts {
            ws: &FakeWs,
            remote: &Local,
            typing: None,
            tasks,
            status_rt: Some(status),
            reconnect: None,
            group_info: None,
            selections: &selections,
            submit_elicitation: &submit,
        };
        let cache = || -> Result<String, String> { Ok("/tmp".into()) };
        rig.o.handle_message(msg, None, &ports, None, None, &NoFetch, &cache, &|| true)
    }

    fn draft_context() -> Value {
        json!({
            "botId": "b1", "hostId": "local", "mode": "draft", "activeTaskId": null,
            "workspacePath": "/w",
            "draftOptions": {"provider": "zcode", "modelSelection": {"providerId": "p", "modelId": "m"}},
        })
    }

    #[test]
    fn draft_creates_task_forces_yolo_and_sends_prompt() {
        let r = rig(draft_context());
        let tasks = Tasks::default();
        let out = run(&r, &tasks, &Status { view: view() }, &message("hello world")).unwrap();
        assert!(out.is_empty());
        let created = tasks.created.lock().unwrap();
        assert_eq!(created[0]["v4Create"], true);
        assert!(created[0].get("permissionScope").is_none());
        assert_eq!(created[0]["modelSelection"]["modelId"], "m");
        assert_eq!(tasks.modes.lock().unwrap()[0]["mode"], "yolo");
        let key = get_bot_conversation_key(&private_actor()).unwrap();
        let state = r.repo.state();
        assert_eq!(state["bots"][&key]["activeTaskId"], "t-new");
        assert_eq!(state["bots"][&key]["mode"], "task");
        assert!(state["bots"][&key].get("draftOptions").is_none());
        let prompts = r.prompts.lock().unwrap();
        assert_eq!(prompts[0].0, "t-new");
        assert_eq!(prompts[0].1, "hello world");
        assert_eq!(*r.watched.lock().unwrap(), 1);
        assert!(r.o.running_tasks.lock().unwrap().contains("t-new"));
        let sent = r.bc.sent.lock().unwrap();
        let events: Vec<String> = sent.iter().filter_map(|(_, p)| p.get("event").and_then(Value::as_str).map(str::to_string)).collect();
        assert!(events.contains(&"created".to_string()), "{events:?}");
        assert!(events.contains(&"prompt_sent".to_string()), "{events:?}");
    }

    #[test]
    fn draft_config_failure_deletes_temp_task_and_keeps_draft() {
        let r = rig(draft_context());
        let tasks = Tasks { fail_mode: true, ..Default::default() };
        let err = run(&r, &tasks, &Status { view: view() }, &message("hi")).unwrap_err();
        assert_eq!(err, "mode boom");
        assert_eq!(tasks.removed.lock().unwrap()[0]["taskId"], "t-new");
        let key = get_bot_conversation_key(&private_actor()).unwrap();
        assert_eq!(r.repo.state()["bots"][&key]["mode"], "draft");
        assert!(r.prompts.lock().unwrap().is_empty());
    }

    #[test]
    fn unresolvable_model_selection_is_admin_required() {
        let r = rig(draft_context());
        let tasks = Tasks::default();
        let err = run(&r, &tasks, &Status { view: None }, &message("hi")).unwrap_err();
        assert!(err.starts_with("BOT_ADMIN_REQUIRED:model"), "{err}");
        assert!(tasks.created.lock().unwrap().is_empty());
    }

    #[test]
    fn resume_path_uses_session_selection() {
        let ctx = json!({
            "botId": "b1", "hostId": "local", "mode": "task", "activeTaskId": "t1", "workspacePath": "/w",
        });
        let r = rig(ctx);
        let tasks = Tasks { stored_selection: Some(json!({"providerId": "p", "modelId": "m"})), ..Default::default() };
        let out = run(&r, &tasks, &Status { view: view() }, &message("again")).unwrap();
        assert!(out.is_empty());
        assert_eq!(tasks.resumed.lock().unwrap()[0]["taskId"], "t1");
        assert_eq!(r.prompts.lock().unwrap()[0].0, "t1");
        assert!(tasks.created.lock().unwrap().is_empty());
    }

    #[test]
    fn resume_without_session_selection_errors() {
        let ctx = json!({"botId": "b1", "hostId": "local", "mode": "task", "activeTaskId": "t1", "workspacePath": "/w"});
        let r = rig(ctx);
        let tasks = Tasks::default();
        let err = run(&r, &tasks, &Status { view: view() }, &message("again")).unwrap_err();
        assert!(err.contains("model selection"), "{err}");
        assert!(r.prompts.lock().unwrap().is_empty());
    }

    #[test]
    fn running_task_blocks_private_message() {
        let ctx = json!({"botId": "b1", "hostId": "local", "mode": "task", "activeTaskId": "t1", "workspacePath": "/w"});
        let r = rig(ctx);
        r.o.running_tasks.lock().unwrap().insert("t1".to_string());
        let tasks = Tasks { blocked: true, ..Default::default() };
        let out = run(&r, &tasks, &Status { view: view() }, &message("again")).unwrap();
        assert!(out[0]["text"].as_str().unwrap().contains("still running"));
        assert!(tasks.resumed.lock().unwrap().is_empty());
    }

    #[test]
    fn deleted_task_is_replaced_by_a_fresh_draft_flow() {
        let ctx = json!({
            "botId": "b1", "hostId": "local", "mode": "task", "activeTaskId": "t-old", "workspacePath": "/w",
            "draftOptions": {"provider": "zcode", "modelSelection": {"providerId": "p", "modelId": "m"}},
        });
        let r = rig(ctx);
        let tasks = Tasks { deleted: vec!["t-old".into()], ..Default::default() };
        run(&r, &tasks, &Status { view: view() }, &message("hello")).unwrap();
        let key = get_bot_conversation_key(&private_actor()).unwrap();
        assert_eq!(r.repo.state()["bots"][&key]["activeTaskId"], "t-new");
        assert_eq!(tasks.created.lock().unwrap().len(), 1);
    }

    #[test]
    fn quote_over_limit_is_rejected_by_utf16_length() {
        let r = rig(draft_context());
        let tasks = Tasks::default();
        let mut m = message("hi");
        // 4001 astral chars = 8002 UTF-16 units but only 4001 chars.
        m["referencedMessage"] = json!({"messageId": "q", "text": "😀".repeat(4001)});
        let out = run(&r, &tasks, &Status { view: view() }, &m).unwrap();
        assert!(out[0]["text"].as_str().unwrap().contains("too long") || out[0]["text"].as_str().unwrap().contains("过长"));
        assert!(tasks.created.lock().unwrap().is_empty());
    }

    fn group_rig(inputs: Value) -> (Rig, Value) {
        let context = json!({
            "botId": "b1", "hostId": "local", "mode": "task", "activeTaskId": "t1", "workspacePath": "/w",
            "group": {"chatId": "c1", "enabled": true, "ownerId": "owner", "authorizationId": "A", "currentOptions": {}, "inputs": inputs},
        });
        let key = get_bot_state_key(&context).unwrap();
        let (o, repo, bc) = orchestration(config(), json!({"bots": {key: context}}));
        let rig = Rig { o, repo, bc, prompts: Arc::new(Mutex::new(vec![])), watched: Arc::new(Mutex::new(0)) };
        let msg = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "feishu", "providerUserId": "owner", "chatType": "group",
            "chatId": "c1", "providerMessageId": "m-dup",
        }, "text": "hi"});
        (rig, msg)
    }

    #[test]
    fn prior_accepted_input_is_silently_deduped() {
        let (r, m) = group_rig(json!({"cmd": {"taskId": "t1", "admission": "accepted", "source": {"messageId": "m-dup"}}}));
        let out = run(&r, &Tasks::default(), &Status { view: view() }, &m).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn prior_input_from_earlier_task_or_unresolved_gets_notice() {
        let (r, m) = group_rig(json!({"cmd": {"taskId": "t0", "admission": "accepted", "source": {"messageId": "m-dup"}}}));
        let out = run(&r, &Tasks::default(), &Status { view: view() }, &m).unwrap();
        assert!(out[0]["text"].as_str().unwrap().contains("不会在新任务中重复执行"));
        let (r, m) = group_rig(json!({"cmd": {"taskId": "t1", "admission": "pending", "source": {"messages": [{"messageId": "m-dup"}]}}}));
        let out = run(&r, &Tasks::default(), &Status { view: view() }, &m).unwrap();
        assert!(out[0]["text"].as_str().unwrap().contains("已有接收记录"));
    }

    #[test]
    fn bare_group_mention_without_request_is_asked_for_one() {
        let (r, mut m) = group_rig(json!({}));
        m["text"] = json!("   ");
        let out = run(&r, &Tasks::default(), &Status { view: view() }, &m).unwrap();
        assert!(out[0]["text"].as_str().unwrap().contains("请补充需求"));
    }
}
