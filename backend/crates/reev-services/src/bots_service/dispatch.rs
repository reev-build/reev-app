//! Command dispatcher (botsService.ts handleInboundMessage processInbound
//! 8771-9752): parse, pending-selection resolution, weixin first activation,
//! the command switch, plus getContextTaskBlockReason (7964-8031) and the
//! /new case. Cases owned by later slices route through
//! RemainingCommandHandlers (no stubs: the RPC surface implements it).

use serde_json::{json, Value};
#[cfg(test)] use serde_json::Map;

use crate::bots_core::{parse_bot_command, BotCommand};

use super::commands::{
    build_help_text, msg, Authorized, AuthorizedContext, GroupInfoPort, ReconnectPort,
    RemoteConnectivityPort, StatusRuntimePort, TaskServicePort, TypingPort,
};
use super::context::WorkspaceRuntimePort;
use super::inbound::create_outbound;
use super::selections::PendingSelections;
use super::BotsOrchestration;

/// Everything dispatch_command needs beyond the orchestration itself.
pub struct DispatchPorts<'a> {
    pub ws: &'a dyn WorkspaceRuntimePort,
    pub remote: &'a dyn RemoteConnectivityPort,
    pub typing: Option<&'a dyn TypingPort>,
    pub tasks: &'a dyn TaskServicePort,
    pub status_rt: Option<&'a dyn StatusRuntimePort>,
    pub reconnect: Option<&'a dyn ReconnectPort>,
    pub group_info: Option<&'a dyn GroupInfoPort>,
    pub selections: &'a PendingSelections,
    /// TS submitPendingElicitation (slice f fills this).
    pub submit_elicitation:
        &'a dyn Fn(&AuthorizedContext, &Value, &str) -> Result<Vec<Value>, String>,
    /// Long-running typing lifecycle (TS startTyping/stopTyping) for the
    /// prompt-submission flow; None = typing not wired (tests).
    pub typing_manager: Option<&'a super::typing::TypingManager>,
}

/// Command cases delivered by later slices (workspace/model/mode/task/reply
/// selection flows, stop/topic.leave, permission + elicitation, the task
/// submission pipeline). The RPC surface implements this; the dispatcher
/// never approximates them.
pub trait RemainingCommandHandlers {
    fn workspace_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn workspace_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn model_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn model_provider_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn model_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn mode_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn thought_level_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn mode_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn thought_level_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn task_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn task_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn reply_list(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn reply_set(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn topic_leave(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn stop(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn permission_respond(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn elicitation_respond(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    fn elicitation_submit(&self, message: &Value) -> Result<Vec<Value>, String>;
    fn approve(&self, message: &Value, request_id: &str, option_id: &str)
        -> Result<Vec<Value>, String>;
    fn deny(&self, message: &Value, value: &str) -> Result<Vec<Value>, String>;
    /// TS handleStructuredElicitationResponse.
    fn structured_elicitation(&self, message: &Value) -> Result<Vec<Value>, String>;
    /// TS handleMessage (the task submission pipeline, slice f).
    fn message(&self, message: &Value) -> Result<Vec<Value>, String>;
}

impl BotsOrchestration {
    /// TS getContextTaskBlockReason.
    pub fn get_context_task_block_reason(
        &self,
        context: &Value,
        remote: &dyn RemoteConnectivityPort,
        tasks: &dyn TaskServicePort,
    ) -> Result<Option<&'static str>, String> {
        let Some(task_id) = context.get("activeTaskId").and_then(Value::as_str) else {
            return Ok(None);
        };
        let is_remote =
            context.get("workspaceIdentity").is_some_and(|i| !i.is_null());
        if context.get("group").is_some_and(|g| !g.is_null()) {
            if is_remote && !remote.is_remote_workspace_connected(context) {
                return Ok(Some("groupTaskDisconnected"));
            }
            let reason = match tasks.bot_group_task_block_reason(context, task_id) {
                Some(r) => r?,
                None => return Err("Runtime cannot verify group queue state".into()),
            };
            if let Some(reason) = reason {
                return Ok(Some(match reason.as_str() {
                    "queued" => "groupTaskQueued",
                    "interaction" => "groupTaskInteraction",
                    _ => "taskRunning",
                }));
            }
            // Card caches may outlive the interaction they mirror; a clean
            // CLI idle state clears them, never blocks on them.
            let has_pending = context.get("pendingElicitation").is_some_and(|e| !e.is_null())
                || context
                    .get("pendingPermissionOptions")
                    .and_then(Value::as_array)
                    .is_some_and(|p| !p.is_empty());
            if has_pending {
                if let Some(elicitation) = context.get("pendingElicitation").filter(|e| !e.is_null())
                {
                    if let Some(hook) = &self.clear_elicitation_selection {
                        hook(elicitation);
                    }
                }
                let mut cleared = super::obj(context).clone();
                cleared.remove("pendingElicitation");
                cleared.remove("pendingPermissionOptions");
                self.write_context(&Value::Object(cleared), false, Some(Some(task_id)))?;
            }
            return Ok(None);
        }
        if !crate::lock_recover(&self.running_tasks).contains(task_id) {
            return Ok(None);
        }
        if is_remote && !remote.is_remote_workspace_connected(context) {
            // Local-only commands must not spawn a remote runtime to confirm
            // the old task; treat in-memory running state as unverifiable.
            return Ok(None);
        }
        let snapshot = tasks.task_snapshot(context, task_id).ok();
        let status = snapshot
            .as_ref()
            .and_then(|s| s.pointer("/meta/status"))
            .and_then(Value::as_str);
        if status == Some("completed") || status == Some("error") {
            // In-memory running state can disagree with persisted history
            // after restarts or lost terminal events.
            crate::lock_recover(&self.running_tasks).remove(task_id);
            if let Some(hook) = &self.stop_typing {
                hook(task_id);
            }
            return Ok(None);
        }
        Ok(Some("taskRunning"))
    }

    /// TS handleWeixinFirstActivation: the first inbound weixin message only
    /// establishes the delivery target; it is never treated as a task prompt.
    pub fn handle_weixin_first_activation(
        &self,
        message: &Value,
        command: &BotCommand,
        ports: &DispatchPorts,
    ) -> Result<Option<Vec<Value>>, String> {
        if message.pointer("/actor/provider").and_then(Value::as_str) != Some("weixin")
            || !matches!(command, BotCommand::Message(_))
        {
            return Ok(None);
        }
        let state = self.repo.read_state()?;
        let bot_id = message.get("botId").and_then(Value::as_str).unwrap_or("");
        let existing =
            super::obj(state.get("bots").unwrap_or(&Value::Null)).get(bot_id).cloned();
        let activated = existing.as_ref().is_some_and(|e| {
            e.get("weixinActivatedAt").is_some_and(|v| !v.is_null())
                || e.get("draftOptions").is_some_and(|v| !v.is_null())
                || e.get("activeTaskId").is_some_and(|v| !v.is_null())
                || e.get("pendingPermissionOptions").is_some_and(|v| !v.is_null())
                || e.get("pendingElicitation").is_some_and(|v| !v.is_null())
        });
        if activated {
            return Ok(None);
        }
        let auth =
            self.with_authorized_context(message, "help", ports.ws, ports.remote, ports.typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(Some(reply));
        };
        if auth.context.get("weixinActivatedAt").is_some_and(|v| !v.is_null()) {
            return Ok(None);
        }
        let mut context = super::obj(&auth.context).clone();
        context.insert("weixinActivatedAt".into(), json!((self.now)()));
        self.write_context(&Value::Object(context), false, None)?;
        Ok(Some(vec![create_outbound(
            &message["actor"],
            &format!(
                "{}\n\n{}",
                msg("weixinActivatedWelcome", &[]),
                build_help_text(auth.locale.as_deref(), &auth.bot, None)
            ),
        )]))
    }

    /// TS processInbound: capture token, structured elicitation, command
    /// parsing with pending-selection resolution, weixin activation, switch.
    pub fn dispatch_command(
        &self,
        message: &Value,
        ports: &DispatchPorts,
        handlers: &dyn RemainingCommandHandlers,
    ) -> Result<Vec<Value>, String> {
        self.capture_private_context_token(message)?;
        if message.get("elicitationResponse").is_some_and(|e| !e.is_null()) {
            return handlers.structured_elicitation(message);
        }
        let command_source = message
            .get("commandText")
            .and_then(Value::as_str)
            .or_else(|| message.get("text").and_then(Value::as_str))
            .unwrap_or("");
        let parsed = parse_bot_command(command_source);
        // Bot-authored text is input material only; it never enters the
        // control branch or numeric selection.
        let sender_app =
            message.get("senderType").and_then(Value::as_str) == Some("app");
        let command = if sender_app {
            BotCommand::Message(
                message.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
            )
        } else {
            match parsed {
                BotCommand::Message(text) => ports
                    .selections
                    .resolve_command(&message["actor"], &text)
                    .unwrap_or(BotCommand::Message(text)),
                BotCommand::SelectionCancel
                    if message.pointer("/actor/provider").and_then(Value::as_str)
                        != Some("weixin")
                        && command_source.trim() == "0" =>
                {
                    ports.selections.clear(&message["actor"]);
                    BotCommand::Message(
                        message.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
                    )
                }
                other => other,
            }
        };
        if let Some(reply) = self.handle_weixin_first_activation(message, &command, ports)? {
            self.capture_private_context_token(message)?;
            return Ok(reply);
        }
        let actor = &message["actor"];
        match command {
            BotCommand::QueueCancel(command_id) => {
                self.cancel_group_input(message, &command_id, ports.ws, ports.remote, ports.typing, ports.tasks)
            }
            BotCommand::GroupEnable => {
                self.handle_group_activation(message, true, ports.ws, ports.group_info)
            }
            BotCommand::GroupDisable => {
                self.handle_group_activation(message, false, ports.ws, ports.group_info)
            }
            BotCommand::GroupHistory(enabled) => {
                self.handle_group_history(message, enabled, ports.ws, ports.remote, ports.typing)
            }
            BotCommand::SelectionCancel => self.handle_selection_cancel(
                message,
                ports.selections,
                ports.ws,
                ports.remote,
                ports.typing,
                Some(ports.tasks),
                ports.status_rt,
                ports.submit_elicitation,
            ),
            BotCommand::Bind(code) => self.handle_bind(message, &code),
            BotCommand::Help => self.handle_help(message, ports.ws, ports.remote, ports.typing),
            BotCommand::Status => self.handle_status(
                message,
                ports.ws,
                ports.remote,
                ports.typing,
                Some(ports.tasks),
                ports.status_rt,
            ),
            BotCommand::Reconnect => self.handle_reconnect(
                message,
                ports.ws,
                ports.remote,
                ports.typing,
                ports.reconnect,
                None,
            ),
            BotCommand::New => {
                let auth = self.with_authorized_context(
                    message,
                    "new",
                    ports.ws,
                    ports.remote,
                    ports.typing,
                )?;
                let Authorized::Ok(auth) = auth else {
                    let Authorized::Reply(reply) = auth else { unreachable!() };
                    return Ok(reply);
                };
                let en = auth.locale.as_deref() == Some("en-US");
                if actor.get("threadId").is_some_and(|t| !t.is_null()) {
                    return Ok(vec![create_outbound(
                        actor,
                        if en {
                            "Open another topic to start a new task."
                        } else {
                            "请另开一个话题开始新任务。"
                        },
                    )]);
                }
                if let Some(reason) = self.get_context_task_block_reason(
                    &auth.context,
                    ports.remote,
                    ports.tasks,
                )? {
                    return Ok(vec![create_outbound(actor, &msg(reason, &[]))]);
                }
                let draft = ports.ws.build_active_task_draft_options(&auth.context)?;
                let context =
                    self.write_draft_context(&auth.context, Some(draft), ports.selections)?;
                self.create_status_reply(
                    actor,
                    &context,
                    auth.locale.as_deref(),
                    ports.ws,
                    ports.remote,
                    Some(ports.tasks),
                    ports.status_rt,
                )
            }
            BotCommand::WorkspaceList => handlers.workspace_list(message),
            BotCommand::WorkspaceSet(v) => handlers.workspace_set(message, &v),
            BotCommand::ModelList => handlers.model_list(message),
            BotCommand::ModelProviderSet(v) => handlers.model_provider_set(message, &v),
            BotCommand::ModelSet(v) => handlers.model_set(message, &v),
            BotCommand::ModeList => handlers.mode_list(message),
            BotCommand::ThoughtLevelList => handlers.thought_level_list(message),
            BotCommand::ModeSet(v) => handlers.mode_set(message, &v),
            BotCommand::ThoughtLevelSet(v) => handlers.thought_level_set(message, &v),
            BotCommand::TaskList => handlers.task_list(message),
            BotCommand::TaskSet(v) => handlers.task_set(message, &v),
            BotCommand::ReplyList => handlers.reply_list(message),
            BotCommand::ReplySet(v) => handlers.reply_set(message, &v),
            BotCommand::TopicLeave => handlers.topic_leave(message),
            BotCommand::Stop => handlers.stop(message),
            BotCommand::PermissionRespond(v) => handlers.permission_respond(message, &v),
            BotCommand::ElicitationRespond(v) => handlers.elicitation_respond(message, &v),
            BotCommand::ElicitationSubmit => handlers.elicitation_submit(message),
            BotCommand::Approve { request_id, option_id } => {
                handlers.approve(message, &request_id, &option_id)
            }
            BotCommand::Deny(v) => handlers.deny(message, &v),
            BotCommand::Unknown { name, .. } => {
                let locale = self.read_locale();
                let _ = locale;
                Ok(vec![create_outbound(actor, &msg("unknownCommand", &[("command", &name)]))])
            }
            BotCommand::Message(_) => handlers.message(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;
    use std::sync::Mutex;

    struct FakeWs;
    impl WorkspaceRuntimePort for FakeWs {
        fn ensure_storage_migrated(&self) -> Result<(), String> {
            Ok(())
        }
        fn normalize_workspace_ref(&self, r: &Value) -> Result<Value, String> {
            Ok(r.clone())
        }
        fn upgrade_legacy_context(&self, c: &Value) -> Result<Value, String> {
            Ok(c.clone())
        }
        fn list_workspace_refs(&self) -> Result<Vec<Value>, String> {
            Ok(vec![json!({"id": "ws-a", "path": "/w"})])
        }
        fn bind_project(&self, w: &Value) -> Result<Value, String> {
            Ok(json!({
                "workspacePath": w["path"], "workspaceIdentity": Value::Null,
                "workspaceId": w["id"],
            }))
        }
        fn build_initialized_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(json!({}))
        }
        fn build_active_task_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(json!({"mode": "draft"}))
        }
        fn resolve_topic(&self, _: &Value, _: &Value) -> Result<Map<String, Value>, String> {
            Ok(Map::new())
        }
        fn normalize_bot_workspace_config(
            &self,
            config: &Value,
            bot: &Value,
            _: &Value,
        ) -> Result<Value, String> {
            Ok(json!({"config": config, "bot": bot, "user": bot}))
        }
    }

    struct Local;
    impl RemoteConnectivityPort for Local {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool {
            false
        }
    }

    #[derive(Default)]
    struct FakeTasks {
        reason: Option<String>,
        reason_missing: bool,
        snapshot_status: Option<String>,
    }
    impl TaskServicePort for FakeTasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            Ok(json!({"meta": {"status": self.snapshot_status}}))
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> {
            unimplemented!()
        }
        fn bot_group_task_block_reason(
            &self,
            _: &Value,
            _: &str,
        ) -> Option<Result<Option<String>, String>> {
            if self.reason_missing {
                None
            } else {
                Some(Ok(self.reason.clone()))
            }
        }
    }

    struct FakeStatus;
    impl StatusRuntimePort for FakeStatus {
        fn ensure_draft_options(&self, c: &Value) -> Result<Value, String> {
            Ok(c.clone())
        }
        fn read_model_selection_view(&self, _: &Value, _: &Value) -> Result<Value, String> {
            Ok(json!({}))
        }
        fn list_model_selection_provider_options(&self, _: &Value) -> Vec<Value> {
            vec![]
        }
    }

    #[derive(Default)]
    struct Recording {
        hits: Mutex<Vec<String>>,
    }
    impl Recording {
        fn hit(&self, name: &str) -> Result<Vec<Value>, String> {
            self.hits.lock().unwrap().push(name.to_string());
            Ok(vec![json!({"handled": name})])
        }
    }
    impl RemainingCommandHandlers for Recording {
        fn workspace_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("workspace_list") }
        fn workspace_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("workspace_set") }
        fn model_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("model_list") }
        fn model_provider_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("model_provider_set") }
        fn model_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("model_set") }
        fn mode_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("mode_list") }
        fn thought_level_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("thought_level_list") }
        fn mode_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("mode_set") }
        fn thought_level_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("thought_level_set") }
        fn task_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("task_list") }
        fn task_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("task_set") }
        fn reply_list(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("reply_list") }
        fn reply_set(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("reply_set") }
        fn topic_leave(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("topic_leave") }
        fn stop(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("stop") }
        fn permission_respond(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("permission_respond") }
        fn elicitation_respond(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("elicitation_respond") }
        fn elicitation_submit(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("elicitation_submit") }
        fn approve(&self, _: &Value, _: &str, _: &str) -> Result<Vec<Value>, String> { self.hit("approve") }
        fn deny(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { self.hit("deny") }
        fn structured_elicitation(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("structured_elicitation") }
        fn message(&self, _: &Value) -> Result<Vec<Value>, String> { self.hit("message") }
    }

    fn weixin_bot() -> Value {
        json!({
            "id": "b1", "provider": "weixin", "enabled": true,
            "providerUserId": "owner", "allowedCommands": {},
        })
    }

    fn private_message(provider: &str, user: &str, text: &str) -> Value {
        json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": provider, "chatType": "private",
                "chatId": "c1", "providerUserId": user,
            },
            "text": text,
        })
    }

    struct Fixture {
        handlers: Recording,
        selections: PendingSelections,
        ws: FakeWs,
        remote: Local,
        tasks: FakeTasks,
        status: FakeStatus,
    }
    impl Fixture {
        fn new() -> Self {
            Self {
                handlers: Recording::default(),
                selections: PendingSelections::new(),
                ws: FakeWs,
                remote: Local,
                tasks: FakeTasks::default(),
                status: FakeStatus,
            }
        }
        fn ports(&self) -> DispatchPorts<'_> {
            DispatchPorts {
                ws: &self.ws,
                remote: &self.remote,
                typing: None,
                tasks: &self.tasks,
                status_rt: Some(&self.status),
                reconnect: None,
                group_info: None,
                selections: &self.selections,
                submit_elicitation: &|_, _, _| Ok(vec![]),
                typing_manager: None,
            }
        }
    }

    #[test]
    fn unknown_command_replies_with_command_name() {
        let (o, _, _) = orchestration(json!({"bots": [weixin_bot()]}), json!({"bots": {}}));
        let f = Fixture::new();
        let out = o
            .dispatch_command(&private_message("weixin", "owner", "/frobnicate"), &f.ports(), &f.handlers)
            .unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0]["text"].as_str().unwrap().contains("frobnicate"));
        assert!(f.handlers.hits.lock().unwrap().is_empty());
    }

    #[test]
    fn plain_text_routes_to_message_handler() {
        let (o, _, _) = orchestration(json!({"bots": [weixin_bot()]}), json!({"bots": {}}));
        let f = Fixture::new();
        let out = o
            .dispatch_command(&private_message("telegram", "owner", "just a prompt"), &f.ports(), &f.handlers)
            .unwrap();
        assert_eq!(f.handlers.hits.lock().unwrap().as_slice(), ["message"]);
        assert_eq!(out[0]["handled"], "message");
    }

    #[test]
    fn app_sender_text_never_enters_control_branch() {
        let (o, _, _) = orchestration(json!({"bots": [weixin_bot()]}), json!({"bots": {}}));
        let f = Fixture::new();
        let mut m = private_message("telegram", "owner", "/help");
        m.as_object_mut().unwrap().insert("senderType".into(), json!("app"));
        o.dispatch_command(&m, &f.ports(), &f.handlers).unwrap();
        assert_eq!(f.handlers.hits.lock().unwrap().as_slice(), ["message"]);
    }

    #[test]
    fn weixin_numeric_pick_resolves_pending_selection() {
        let (o, _, _) = orchestration(json!({"bots": [weixin_bot()]}), json!({"bots": {}}));
        let f = Fixture::new();
        // First message activates weixin (a non-numeric message also clears
        // pending selections, so seed after activation); the numeric pick
        // then routes.
        o.dispatch_command(&private_message("weixin", "owner", "hi"), &f.ports(), &f.handlers)
            .unwrap();
        let actor = private_message("weixin", "owner", "").get("actor").unwrap().clone();
        f.selections.set(
            &actor,
            json!({"action": "model.set", "options": [{"id": "fast"}, {"id": "slow"}]}),
        );
        o.dispatch_command(&private_message("weixin", "owner", "2"), &f.ports(), &f.handlers)
            .unwrap();
        assert_eq!(f.handlers.hits.lock().unwrap().as_slice(), ["model_set"]);
    }

    #[test]
    fn weixin_first_message_replies_activation_and_marks_context() {
        let (o, repo, _) = orchestration(json!({"bots": [weixin_bot()]}), json!({"bots": {}}));
        let f = Fixture::new();
        let out = o
            .dispatch_command(&private_message("weixin", "owner", "你好"), &f.ports(), &f.handlers)
            .unwrap();
        assert_eq!(out.len(), 1);
        let text = out[0]["text"].as_str().unwrap();
        assert!(text.contains(&msg("weixinActivatedWelcome", &[])));
        assert!(f.handlers.hits.lock().unwrap().is_empty());
        let state = repo.state();
        let ctx = state["bots"].as_object().unwrap().values().next().unwrap().clone();
        assert!(ctx.get("weixinActivatedAt").is_some_and(|v| !v.is_null()));
        // Second message passes through as a normal prompt.
        o.dispatch_command(&private_message("weixin", "owner", "real task"), &f.ports(), &f.handlers)
            .unwrap();
        assert_eq!(f.handlers.hits.lock().unwrap().as_slice(), ["message"]);
    }

    #[test]
    fn group_queued_maps_to_group_task_queued() {
        let (o, _, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let f = Fixture {
            tasks: FakeTasks { reason: Some("queued".into()), ..Default::default() },
            ..Fixture::new()
        };
        let context = json!({
            "activeTaskId": "t1", "workspacePath": "/w",
            "group": {"chatId": "c1"},
        });
        let reason = o.get_context_task_block_reason(&context, &f.remote, &f.tasks).unwrap();
        assert_eq!(reason, Some("groupTaskQueued"));
    }

    #[test]
    fn group_block_reason_unverifiable_is_an_error() {
        let (o, _, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let f = Fixture {
            tasks: FakeTasks { reason_missing: true, ..Default::default() },
            ..Fixture::new()
        };
        let context = json!({
            "activeTaskId": "t1", "workspacePath": "/w",
            "group": {"chatId": "c1"},
        });
        assert!(o.get_context_task_block_reason(&context, &f.remote, &f.tasks).is_err());
    }

    #[test]
    fn private_running_task_blocks_until_snapshot_terminal() {
        let (o, _, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let context = json!({"activeTaskId": "t1", "workspacePath": "/w"});
        let f = Fixture {
            tasks: FakeTasks { snapshot_status: Some("running".into()), ..Default::default() },
            ..Fixture::new()
        };
        o.running_tasks.lock().unwrap().insert("t1".into());
        assert_eq!(
            o.get_context_task_block_reason(&context, &f.remote, &f.tasks).unwrap(),
            Some("taskRunning")
        );
        let f2 = Fixture {
            tasks: FakeTasks { snapshot_status: Some("completed".into()), ..Default::default() },
            ..Fixture::new()
        };
        assert_eq!(
            o.get_context_task_block_reason(&context, &f2.remote, &f2.tasks).unwrap(),
            None
        );
        assert!(!o.running_tasks.lock().unwrap().contains("t1"));
    }

    #[test]
    fn no_active_task_and_unknown_task_pass() {
        let (o, _, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let f = Fixture::new();
        assert_eq!(
            o.get_context_task_block_reason(&json!({"workspacePath": "/w"}), &f.remote, &f.tasks)
                .unwrap(),
            None
        );
        assert_eq!(
            o.get_context_task_block_reason(
                &json!({"activeTaskId": "t9", "workspacePath": "/w"}),
                &f.remote,
                &f.tasks,
            )
            .unwrap(),
            None
        );
    }
}
