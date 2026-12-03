//! Command handlers (botsService.ts slice c part 2, chunk 2):
//! groupAdminAttention, administratorReply, withAuthorizedContext
//! (6233-6454), handleGroupActivation (1566-1671), handleGroupHistory
//! (1672-1728), handleHelp + buildHelpText (6659-6716),
//! requiresRemoteWorkspaceRuntime (2066-2074), helpMessageByCommand (266).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
#[cfg(test)] use serde_json::Map;

use crate::bots_core::{
    find_authorized_bot, find_bot, is_feishu_provider, is_user_command_allowed,
    is_workspace_allowed, workspace_key, workspace_label,
};
use crate::bots_messages::format_bot_message;
use crate::bots_repo::{can_answer_group_question, is_group_owner_command, BOT_MENU_COMMAND_ORDER};

use super::context::WorkspaceRuntimePort;
use super::inbound::create_outbound;
use super::{get_bot_conversation_key, get_bot_state_key, obj, obj_mut, BotsOrchestration};

/// TS msg(): locale resolves to en-US templates (normalizeBotMessageLocale).
pub fn msg(id: &str, values: &[(&str, &str)]) -> String {
    format_bot_message(id, values)
}

fn toast(mut reply: Value) -> Value {
    obj_mut(&mut reply).insert("callbackToastOnly".into(), json!(true));
    reply
}

/// TS createGroupAdminAttention: deduped admin escalation notices.
pub struct GroupAdminAttention {
    sent: Mutex<std::collections::HashSet<String>>,
}

impl Default for GroupAdminAttention {
    fn default() -> Self {
        Self::new()
    }
}

impl GroupAdminAttention {
    pub fn new() -> Self {
        Self { sent: Mutex::new(std::collections::HashSet::new()) }
    }

    fn scope(actor: &Value, owner: &str) -> String {
        json!([
            actor.get("botId").cloned().unwrap_or(Value::Null),
            actor.get("chatId").cloned().unwrap_or(Value::Null),
            actor.get("threadId").cloned().unwrap_or(Value::Null),
            owner,
        ])
        .to_string()
    }

    /// Returns the mention list: [owner] on first send, [] when already sent,
    /// None when the actor is not a mentionable group.
    pub fn mention(&self, actor: &Value, owner: Option<&str>, reason: &str) -> Option<Vec<String>> {
        if actor.get("chatType").and_then(Value::as_str) != Some("group") {
            return None;
        }
        actor.get("chatId").and_then(Value::as_str)?;
        let owner = owner?;
        let key = format!("{}:{}", Self::scope(actor, owner), reason);
        let mut sent = crate::lock_recover(&self.sent);
        if sent.contains(&key) {
            return Some(vec![]);
        }
        sent.insert(key);
        if sent.len() > 1000 {
            // TS deletes the oldest Map entry; HashSet has no order, so
            // evict an arbitrary entry. Notification dedupe never affects
            // delivery, authorization or execution.
            if let Some(first) = sent.iter().next().cloned() {
                sent.remove(&first);
            }
        }
        Some(vec![owner.to_string()])
    }

    pub fn clear(&self, actor: Option<&Value>, owner: Option<&str>, reason: Option<&str>) {
        let mut sent = crate::lock_recover(&self.sent);
        let Some(actor) = actor else {
            sent.clear();
            return;
        };
        let Some(owner) = owner else { return };
        let prefix = format!("{}:", Self::scope(actor, owner));
        sent.retain(|key| {
            if !key.starts_with(&prefix) {
                return true;
            }
            match reason {
                Some(r) => key != &format!("{prefix}{r}"),
                None => {
                    let rest = &key[prefix.len()..];
                    rest.starts_with("permission:") || rest.starts_with("plan:")
                }
            }
        });
    }
}

/// TS administratorReply.
pub fn administrator_reply(
    actor: &Value,
    bot_provider_user_id: Option<&str>,
    reason: &str,
    reply: Value,
    attention: &GroupAdminAttention,
) -> Value {
    if actor.get("chatType").and_then(Value::as_str) != Some("group") {
        return reply;
    }
    let mentioned = attention.mention(actor, bot_provider_user_id, reason);
    let mut out = obj(&reply).clone();
    match &mentioned {
        Some(ids) => {
            out.insert("mentionedUserIds".into(), json!(ids));
            out.insert("administratorAttention".into(), json!(!ids.is_empty()));
        }
        None => {
            out.insert("administratorAttention".into(), json!(false));
        }
    }
    Value::Object(out)
}

/// TS requiresRemoteWorkspaceRuntime.
pub fn requires_remote_workspace_runtime(command: &str) -> bool {
    !matches!(command, "help" | "status" | "workspace" | "reconnect" | "reply")
}

/// Remote workspace connectivity (isRemoteWorkspaceConnected).
pub trait RemoteConnectivityPort: Send + Sync {
    fn is_remote_workspace_connected(&self, context: &Value) -> bool;
}

/// Provider typing indicators (adapter.sendTyping; failures swallowed).
pub trait TypingPort: Send + Sync {
    fn send_typing(&self, bot: &Value, actor: &Value);
}

/// Provider getGroupInfo (feishu/lark only; returns {chatMode, name}).
pub trait GroupInfoPort: Send + Sync {
    fn get_group_info(&self, bot: &Value, chat_id: &str) -> Option<Value>;
}

/// withAuthorizedContext success payload.
pub struct AuthorizedContext {
    pub config: Value,
    pub bot: Value,
    pub user: Value,
    pub context: Value,
    pub locale: Option<String>,
}

pub enum Authorized {
    Ok(Box<AuthorizedContext>),
    Reply(Vec<Value>),
}

const HELP_MESSAGE_BY_COMMAND: [(&str, &str); 9] = [
    ("help", "helpHelp"),
    ("bind", "helpBind"),
    ("status", "helpStatus"),
    ("new", "helpNew"),
    ("workspace", "helpWorkspace"),
    ("model", "helpModel"),
    ("mode", "helpMode"),
    ("thoughtLevel", "helpThoughtLevel"),
    ("reply", "helpReply"),
];

/// TS buildHelpText.
pub fn build_help_text(locale: Option<&str>, bot: &Value, group_role: Option<&str>) -> String {
    let en = locale == Some("en-US");
    let mut lines = vec![msg("helpTitle", &[])];
    if let Some(role) = group_role {
        lines.push(
            if en {
                "Mention this bot to submit a request. /answer answers your active question."
            } else {
                "@当前机器人提交需求；/answer 回答自己发起请求中的问题。"
            }
            .to_string(),
        );
        if role == "owner" {
            lines.push("/enable · /disable · /task · /stop · /approve · /deny · /reconnect".into());
            let allowed = bot.get("allowedCommands").cloned().unwrap_or(Value::Null);
            if allowed.get("workspace").and_then(Value::as_bool) != Some(false) {
                lines.push("/history on|off".into());
            }
        }
    }
    for (command, message_id) in HELP_MESSAGE_BY_COMMAND {
        if let Some(role) = group_role {
            if command == "bind"
                || command == "reply"
                || (role == "member" && command != "help" && command != "status")
            {
                continue;
            }
        }
        if command == "help" || command == "bind" {
            lines.push(msg(message_id, &[]));
            continue;
        }
        let allowed = bot.get("allowedCommands").cloned().unwrap_or(Value::Null);
        if allowed.get(command).and_then(Value::as_bool) == Some(false) {
            continue;
        }
        lines.push(msg(message_id, &[]));
    }
    lines.join("\n")
}

impl BotsOrchestration {
    /// TS readMessageLocale (settingsService.get().locale, cached).
    pub fn read_locale(&self) -> Option<String> {
        if let Some(f) = &self.read_locale {
            if let Some(v) = f() {
                *crate::lock_recover(&self.cached_locale) = Some(v.clone());
                return Some(v);
            }
        }
        crate::lock_recover(&self.cached_locale).clone()
    }

    /// TS blockDisconnectedRemoteWorkspace.
    fn block_disconnected_remote(
        &self,
        message: &Value,
        context: &Value,
        requested_command: &str,
        remote: &dyn RemoteConnectivityPort,
    ) -> Option<Vec<Value>> {
        if context.get("workspaceIdentity").is_none_or(Value::is_null)
            || !requires_remote_workspace_runtime(requested_command)
        {
            return None;
        }
        if remote.is_remote_workspace_connected(context) {
            self.admin_attention.clear(
                Some(&message["actor"]),
                context.pointer("/group/ownerId").and_then(Value::as_str),
                Some("remote"),
            );
            return None;
        }
        // Only an explicit /reconnect may restore the remote; ordinary
        // messages, config changes and permission responses never do.
        let workspace_path =
            context.get("workspacePath").and_then(Value::as_str).unwrap_or("").to_string();
        Some(vec![administrator_reply(
            &message["actor"],
            context.pointer("/group/ownerId").and_then(Value::as_str),
            "remote",
            create_outbound(
                &message["actor"],
                &msg("remoteDisconnected", &[("workspacePath", &workspace_path)]),
            ),
            &self.admin_attention,
        )])
    }

    /// TS withAuthorizedContext.
    pub fn with_authorized_context(
        &self,
        message: &Value,
        requested_command: &str,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
    ) -> Result<Authorized, String> {
        let locale = self.read_locale();
        let actor = &message["actor"];
        let config = self.repo.read_config()?;
        let bot = find_authorized_bot(&config, actor);
        let bot_id = message.get("botId").and_then(Value::as_str).unwrap_or("");
        let Some(bot) = bot.filter(|b| b.get("id").and_then(Value::as_str) == Some(bot_id))
        else {
            return Ok(Authorized::Reply(vec![create_outbound(actor, &msg("botDisabled", &[]))]));
        };
        let chat_type = actor.get("chatType").and_then(Value::as_str).unwrap_or("");
        if chat_type != "private" && !is_feishu_provider(bot.get("provider").and_then(Value::as_str).unwrap_or("")) {
            return Ok(Authorized::Reply(vec![create_outbound(
                actor,
                &msg("privateChatOnly", &[]),
            )]));
        }

        let group_context = if chat_type == "group" {
            self.read_context(actor, &bot, ws)?
        } else {
            None
        };
        if chat_type == "group" {
            let group = group_context.as_ref().and_then(|c| c.get("group")).cloned();
            let group_ok = group.as_ref().is_some_and(|g| {
                g.get("enabled").and_then(Value::as_bool) == Some(true)
                    && g.get("ownerId").and_then(Value::as_str)
                        == bot.get("providerUserId").and_then(Value::as_str)
            });
            if !group_ok {
                return Ok(Authorized::Reply(vec![toast(administrator_reply(
                    actor,
                    bot.get("providerUserId").and_then(Value::as_str),
                    "group-disabled",
                    create_outbound(actor, &msg("groupNotEnabled", &[])),
                    &self.admin_attention,
                ))]));
            }
            let group = group.unwrap();
            let card = message.get("groupCard");
            if message.get("groupCard").is_some_and(|c| !c.is_null())
                || message.get("groupCardAction").is_some_and(|c| !c.is_null())
            {
                let valid = card.is_some_and(|card| {
                    !card.is_null()
                        && card.get("chatId") == group.get("chatId")
                        && card.get("threadId") == actor.get("threadId")
                        && get_bot_conversation_key(&json!({
                            "botId": bot.get("id").cloned().unwrap_or(Value::Null),
                            "chatType": "group",
                            "chatId": card.get("chatId").cloned().unwrap_or(Value::Null),
                            "threadId": card.get("threadId").cloned().unwrap_or(Value::Null),
                        }))
                        .ok()
                        .as_deref()
                            == get_bot_state_key(group_context.as_ref().unwrap()).ok().as_deref()
                        && Some(card.get("taskId").cloned().unwrap_or(Value::Null))
                            == group_context
                                .as_ref()
                                .and_then(|c| c.get("activeTaskId"))
                                .cloned()
                        && card.get("authorizationId") == group.get("authorizationId")
                });
                if !valid {
                    return Ok(Authorized::Reply(vec![toast(create_outbound(
                        actor,
                        &msg("elicitationExpired", &[]),
                    ))]));
                }
            }
            self.admin_attention.clear(
                Some(actor),
                bot.get("providerUserId").and_then(Value::as_str),
                Some("group-disabled"),
            );
            let is_owner = actor.get("providerUserId").and_then(Value::as_str)
                == bot.get("providerUserId").and_then(Value::as_str);
            if requested_command == "reply" || (is_group_owner_command(requested_command) && !is_owner)
            {
                let reason = if requested_command == "approve" {
                    group_context
                        .as_ref()
                        .and_then(|c| c.pointer("/pendingPermissionOptions/0/requestId"))
                        .and_then(Value::as_str)
                        .map(|rid| {
                            format!(
                                "permission:{}:{rid}",
                                group_context
                                    .as_ref()
                                    .and_then(|c| c.get("activeTaskId"))
                                    .and_then(Value::as_str)
                                    .unwrap_or("")
                            )
                        })
                        .unwrap_or_else(|| "owner-command".to_string())
                } else {
                    "owner-command".to_string()
                };
                let reply = create_outbound(actor, &msg("groupOwnerOnly", &[]));
                let reply = if requested_command == "reply" {
                    reply
                } else {
                    administrator_reply(
                        actor,
                        bot.get("providerUserId").and_then(Value::as_str),
                        &reason,
                        reply,
                        &self.admin_attention,
                    )
                };
                return Ok(Authorized::Reply(vec![toast(reply)]));
            }
            if is_owner && is_group_owner_command(requested_command) {
                self.admin_attention.clear(
                    Some(actor),
                    bot.get("providerUserId").and_then(Value::as_str),
                    Some("owner-command"),
                );
            }
        }

        let user = if let Some(gc) = &group_context {
            let mut u = obj(&bot).clone();
            u.insert(
                "currentOptions".into(),
                gc.pointer("/group/currentOptions").cloned().unwrap_or(Value::Null),
            );
            u.insert("replyMode".into(), json!("summary_changes"));
            Some(Value::Object(u))
        } else {
            crate::bots_core::find_bound_user(&bot, actor)
        };
        let Some(user) = user else {
            return Ok(Authorized::Reply(vec![create_outbound(
                actor,
                &msg("userNotBound", &[]),
            )]));
        };
        if !is_user_command_allowed(&user, requested_command) {
            return Ok(Authorized::Reply(vec![create_outbound(
                actor,
                &msg("commandNotAllowed", &[]),
            )]));
        }

        if group_context.as_ref().and_then(|c| c.get("group")).is_some() {
            let parsed =
                crate::bots_core::parse_bot_command(message.get("commandText").and_then(Value::as_str).unwrap_or_else(|| message.get("text").and_then(Value::as_str).unwrap_or("")));
            let is_answer = message.get("senderType").and_then(Value::as_str) != Some("app")
                && (message.get("elicitationResponse").is_some_and(|e| !e.is_null())
                    || matches!(
                        parsed,
                        crate::bots_core::BotCommand::ElicitationRespond(_)
                            | crate::bots_core::BotCommand::ElicitationSubmit
                    ));
            if is_answer {
                let gc = group_context.as_ref().unwrap();
                let is_plan = gc.pointer("/pendingElicitation/renderContext/kind")
                    .and_then(Value::as_str)
                    == Some("plan_approval");
                let allowed = can_answer_group_question(
                    actor.get("providerUserId").and_then(Value::as_str).unwrap_or(""),
                    gc.pointer("/group/ownerId").and_then(Value::as_str).unwrap_or(""),
                    gc.pointer("/group/initiatorId").and_then(Value::as_str),
                    is_plan,
                );
                if !allowed {
                    let reply = create_outbound(actor, &msg("groupOwnerOnly", &[]));
                    let reply = if is_plan {
                        let reason = format!(
                            "plan:{}:{}",
                            gc.get("activeTaskId").and_then(Value::as_str).unwrap_or(""),
                            gc.pointer("/pendingElicitation/requestId")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                        );
                        administrator_reply(
                            actor,
                            bot.get("providerUserId").and_then(Value::as_str),
                            &reason,
                            reply,
                            &self.admin_attention,
                        )
                    } else {
                        reply
                    };
                    return Ok(Authorized::Reply(vec![toast(reply)]));
                }
            }
        }

        let context = match group_context {
            Some(c) => Some(c),
            None => self.read_context(actor, &bot, ws)?,
        };
        let Some(context) = context else {
            return Ok(Authorized::Reply(vec![administrator_reply(
                actor,
                bot.get("providerUserId").and_then(Value::as_str),
                "workspace",
                create_outbound(actor, &msg("noWorkspaceAllowed", &[])),
                &self.admin_attention,
            )]));
        };

        let synced = if context.get("group").is_some() {
            json!({"config": config, "bot": bot, "user": user})
        } else {
            ws.normalize_bot_workspace_config(
                &config,
                &bot,
                &json!({
                    "id": context.get("workspaceId").cloned().unwrap_or_else(|| json!(workspace_key(
                        context.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
                        context.get("workspaceIdentity").and_then(Value::as_str),
                    ))),
                    "label": workspace_label(context.get("workspacePath").and_then(Value::as_str).unwrap_or("")),
                    "workspacePath": context.get("workspacePath").cloned().unwrap_or(Value::Null),
                    "workspaceIdentity": context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
                }),
            )?
        };
        let synced_user_allowed = synced
            .pointer("/user/allowedWorkspaces")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect::<Vec<_>>();
        if let Some(workspace_id) = context.get("workspaceId").and_then(Value::as_str) {
            if !is_workspace_allowed(workspace_id, &synced_user_allowed) {
                return Ok(Authorized::Reply(vec![administrator_reply(
                    actor,
                    bot.get("providerUserId").and_then(Value::as_str),
                    "workspace",
                    create_outbound(actor, &msg("workspaceOutOfScope", &[])),
                    &self.admin_attention,
                )]));
            }
        }

        if let Some(reply) =
            self.block_disconnected_remote(message, &context, requested_command, remote)
        {
            return Ok(Authorized::Reply(reply));
        }

        if context.get("group").is_none() {
            if let Some(t) = typing {
                t.send_typing(&bot, actor);
            }
        }

        Ok(Authorized::Ok(Box::new(AuthorizedContext {
            config: synced.get("config").cloned().unwrap_or(Value::Null),
            bot: synced.get("bot").cloned().unwrap_or(Value::Null),
            user: if group_context_user_overridden(&context) {
                user
            } else {
                synced.get("user").cloned().unwrap_or(user)
            },
            context,
            locale,
        })))
    }

    /// TS handleGroupActivation (group.enable / group.disable).
    pub fn handle_group_activation(
        &self,
        message: &Value,
        enabled: bool,
        ws: &dyn WorkspaceRuntimePort,
        group_info: Option<&dyn GroupInfoPort>,
    ) -> Result<Vec<Value>, String> {
        let locale = self.read_locale();
        let actor = &message["actor"];
        let config = self.repo.read_config()?;
        let bot_id = message.get("botId").and_then(Value::as_str).unwrap_or("");
        let bot = find_bot(&config, bot_id);
        let chat_id = actor.get("chatId").and_then(Value::as_str).map(str::to_string);
        let provider = bot
            .as_ref()
            .and_then(|b| b.get("provider"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if bot.as_ref().and_then(|b| b.get("enabled")).and_then(Value::as_bool) != Some(true)
            || !is_feishu_provider(&provider)
            || actor.get("chatType").and_then(Value::as_str) != Some("group")
            || chat_id.is_none()
        {
            return Ok(vec![create_outbound(actor, &msg("privateChatOnly", &[]))]);
        }
        let bot = bot.unwrap();
        if bot.get("providerUserId").and_then(Value::as_str)
            != actor.get("providerUserId").and_then(Value::as_str)
        {
            return Ok(vec![toast(administrator_reply(
                actor,
                bot.get("providerUserId").and_then(Value::as_str),
                "owner-command",
                create_outbound(actor, &msg("groupOwnerOnly", &[])),
                &self.admin_attention,
            ))]);
        }
        // Enabling a group is not platform authorization; the same
        // permissions entry point ships with first and repeat enables.
        let permissions_url = if provider == "lark" {
            "https://open.larksuite.com/app"
        } else {
            "https://open.feishu.cn/app"
        };
        let mut key_actor = obj(actor).clone();
        key_actor.remove("threadId");
        key_actor.remove("conversationThreadId");
        let key = get_bot_conversation_key(&Value::Object(key_actor))?;
        let state = self.repo.read_state()?;
        let existing = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
        if existing
            .as_ref()
            .and_then(|e| e.pointer("/group/ownerId"))
            .and_then(Value::as_str)
            == bot.get("providerUserId").and_then(Value::as_str)
            && existing.as_ref().and_then(|e| e.get("group")).is_some()
        {
            let existing = existing.unwrap();
            if existing.pointer("/group/enabled").and_then(Value::as_bool) != Some(enabled) {
                if let Some(hook) = &self.stop_group_sync {
                    hook(&existing);
                }
                let mut updated = obj(&existing).clone();
                let mut g = obj(updated.get("group").unwrap_or(&Value::Null)).clone();
                g.insert("enabled".into(), json!(enabled));
                g.insert("authorizationId".into(), json!((self.new_uuid)()));
                updated.insert("group".into(), Value::Object(g));
                self.write_context(&Value::Object(updated), true, None)?;
                if !enabled {
                    if let Some(hook) = &self.cancel_topic_inputs {
                        hook(actor);
                    }
                }
                if enabled {
                    let state = self.repo.read_state()?;
                    for candidate in obj(state.get("bots").unwrap_or(&Value::Null)).values() {
                        if candidate.get("botId").and_then(Value::as_str)
                            == bot.get("id").and_then(Value::as_str)
                            && candidate.pointer("/group/chatId").and_then(Value::as_str)
                                == chat_id.as_deref()
                        {
                            if let Some(hook) = &self.restore_group_sync {
                                hook(candidate);
                            }
                        }
                    }
                }
            }
            let id = if enabled { "groupEnabled" } else { "groupDisabled" };
            return Ok(vec![create_outbound(
                actor,
                &msg(id, &[("permissionsUrl", permissions_url)]),
            )]);
        }
        if !enabled {
            return Ok(vec![create_outbound(actor, &msg("groupDisabled", &[]))]);
        }
        let mut private_actor = obj(actor).clone();
        private_actor.insert("chatType".into(), json!("private"));
        private_actor.remove("chatId");
        let private_context =
            self.read_context(&Value::Object(private_actor), &bot, ws)?;
        let Some(private_context) = private_context else {
            return Ok(vec![administrator_reply(
                actor,
                bot.get("providerUserId").and_then(Value::as_str),
                "workspace",
                create_outbound(actor, &msg("noWorkspaceAllowed", &[])),
                &self.admin_attention,
            )]);
        };
        let mut inherited = ws.build_active_task_draft_options(&private_context)?;
        obj_mut(&mut inherited).insert("mode".into(), json!("default"));
        let info = group_info.and_then(|g| g.get_group_info(&bot, chat_id.as_deref().unwrap_or("")));
        let context = json!({
            "botId": bot.get("id").cloned().unwrap_or(Value::Null),
            "workspacePath": private_context.get("workspacePath").cloned().unwrap_or(Value::Null),
            "workspaceIdentity": private_context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
            "workspaceId": private_context.get("workspaceId").cloned().unwrap_or(Value::Null),
            "mode": "draft",
            "activeTaskId": Value::Null,
            "updatedAt": (self.now)(),
            "draftOptions": inherited,
            "group": {
                "chatId": chat_id.clone().unwrap_or_default(),
                "chatMode": info.as_ref().and_then(|i| i.get("chatMode")).cloned().unwrap_or(Value::Null),
                "name": info
                    .as_ref()
                    .and_then(|i| i.get("name"))
                    .cloned()
                    .unwrap_or_else(|| json!(chat_id.clone().unwrap_or_default())),
                "ownerId": bot.get("providerUserId").cloned().unwrap_or(Value::Null),
                "enabled": true,
                "authorizationId": (self.new_uuid)(),
                "taskIds": [],
                "currentOptions": {
                    "modelSelection": bot.pointer("/currentOptions/modelSelection").cloned().unwrap_or(Value::Null),
                    "mode": "default",
                },
            },
        });
        self.write_context(&context, true, None)?;
        Ok(vec![create_outbound(
            actor,
            &msg("groupEnabled", &[("permissionsUrl", permissions_url)]),
        )])
    }

    /// TS handleGroupHistory.
    pub fn handle_group_history(
        &self,
        message: &Value,
        enabled: Option<bool>,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
    ) -> Result<Vec<Value>, String> {
        let auth = self.with_authorized_context(message, "workspace", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        let locale = auth.locale.as_deref();
        let en = locale == Some("en-US");
        let actor = &message["actor"];
        if auth.context.get("group").is_none_or(Value::is_null) {
            return Ok(vec![create_outbound(
                actor,
                if en {
                    "Topic history is configured in a group."
                } else {
                    "请在群里配置话题历史读取。"
                },
            )]);
        }
        let mut key_actor = obj(actor).clone();
        key_actor.remove("threadId");
        key_actor.remove("conversationThreadId");
        let key = get_bot_conversation_key(&Value::Object(key_actor))?;
        let active;
        {
            let _g = crate::lock_recover(&self.state_write_lock);
            let mut state = self.repo.read_state()?;
            let bots = obj_mut(state.get_mut("bots").unwrap());
            let parent = bots
                .get_mut(&key)
                .filter(|p| {
                    p.pointer("/group/enabled").and_then(Value::as_bool) == Some(true)
                        && p.pointer("/group/ownerId").and_then(Value::as_str)
                            == actor.get("providerUserId").and_then(Value::as_str)
                })
                .ok_or("Group authorization changed")?;
            if let Some(enabled) = enabled {
                obj_mut(parent.get_mut("group").unwrap())
                    .insert("historyEnabled".into(), json!(enabled));
            }
            active = parent.pointer("/group/historyEnabled").and_then(Value::as_bool)
                != Some(false);
            if enabled.is_some() {
                let chat_id = parent
                    .pointer("/group/chatId")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                let epoch_key = json!([
                    message.get("botId").cloned().unwrap_or(Value::Null),
                    chat_id,
                ])
                .to_string();
                let mut epochs = crate::lock_recover(&self.group_history_epoch);
                *epochs.entry(epoch_key).or_insert(0) += 1;
            }
            if enabled.is_some() {
                self.repo.write_state(state)?;
            }
        }
        if enabled == Some(false) {
            if let Some(hook) = &self.cancel_topic_inputs {
                hook(actor);
            }
        }
        let text = match (en, active) {
            (true, true) => {
                "Topic history enabled. The next topic input reconciles discussion history."
            }
            (true, false) => "Topic history is off. Topic input is paused.",
            (false, true) => "已开启话题历史读取。下次话题输入会补齐讨论历史。",
            (false, false) => "话题历史读取已关闭，话题输入已暂停。",
        };
        Ok(vec![create_outbound(actor, text)])
    }

    /// TS handleHelp.
    pub fn handle_help(
        &self,
        message: &Value,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
    ) -> Result<Vec<Value>, String> {
        let auth = self.with_authorized_context(message, "help", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        let role = auth.context.get("group").filter(|g| !g.is_null()).map(|g| {
            if message["actor"].get("providerUserId") == g.get("ownerId") {
                "owner"
            } else {
                "member"
            }
        });
        Ok(vec![create_outbound(
            &message["actor"],
            &build_help_text(auth.locale.as_deref(), &auth.bot, role),
        )])
    }

    /// TS historyGeneration (botHistoryEpoch:groupHistoryEpoch:backgroundRevision).
    pub fn history_generation(&self, context: &Value) -> String {
        let bot_id = context.get("botId").and_then(Value::as_str).unwrap_or("");
        let group_key = json!([
            bot_id,
            context.pointer("/group/chatId").cloned().unwrap_or(Value::Null),
        ])
        .to_string();
        let bot_epoch = crate::lock_recover(&self.bot_history_epoch).get(bot_id).copied().unwrap_or(0);
        let group_epoch = self
            .group_history_epoch
            .lock()
            .unwrap()
            .get(&group_key)
            .copied()
            .unwrap_or(0);
        let revision = context
            .pointer("/group/backgroundHistory/revision")
            .and_then(Value::as_str)
            .unwrap_or("");
        format!("{bot_epoch}:{group_epoch}:{revision}")
    }
}

fn group_context_user_overridden(context: &Value) -> bool {
    context.get("group").is_some_and(|g| !g.is_null())
}

/// History epoch stores shared with the topic-history reader.
pub type EpochMap = Mutex<HashMap<String, u64>>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;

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
            Ok(json!({}))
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

    struct Connected;
    impl RemoteConnectivityPort for Connected {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool {
            true
        }
    }

    fn feishu_bot() -> Value {
        json!({
            "id": "b1", "provider": "feishu", "enabled": true,
            "providerUserId": "owner", "allowedCommands": {},
        })
    }

    fn group_actor(user: &str) -> Value {
        json!({
            "botId": "b1", "provider": "feishu", "chatType": "group",
            "chatId": "c1", "providerUserId": user,
        })
    }

    fn group_message(user: &str) -> Value {
        json!({"botId": "b1", "actor": group_actor(user), "text": "/help"})
    }

    #[test]
    fn admin_attention_dedupes_and_clear_preserves_permission_keys() {
        let a = GroupAdminAttention::new();
        let actor = group_actor("u1");
        assert_eq!(a.mention(&actor, Some("owner"), "remote"), Some(vec!["owner".into()]));
        assert_eq!(a.mention(&actor, Some("owner"), "remote"), Some(vec![]));
        a.mention(&actor, Some("owner"), "permission:t1:r1");
        a.clear(Some(&actor), Some("owner"), None);
        // permission: keys survive a reasonless clear.
        assert_eq!(a.mention(&actor, Some("owner"), "permission:t1:r1"), Some(vec![]));
        assert_eq!(a.mention(&actor, Some("owner"), "remote"), Some(vec!["owner".into()]));
        a.clear(Some(&actor), Some("owner"), Some("remote"));
        assert_eq!(a.mention(&actor, Some("owner"), "remote"), Some(vec!["owner".into()]));
        // Private actor never mentions.
        let private = json!({"botId": "b1", "chatType": "private"});
        assert_eq!(a.mention(&private, Some("owner"), "remote"), None);
    }

    #[test]
    fn help_text_skips_disallowed_and_member_commands() {
        let bot = json!({"allowedCommands": {"model": false}});
        let private = build_help_text(None, &bot, None);
        assert!(private.contains(&msg("helpHelp", &[])));
        assert!(private.contains(&msg("helpWorkspace", &[])));
        assert!(!private.contains(&msg("helpModel", &[])));
        let member = build_help_text(None, &bot, Some("member"));
        assert!(member.contains(&msg("helpStatus", &[])));
        assert!(!member.contains(&msg("helpWorkspace", &[])));
        let owner = build_help_text(None, &bot, Some("owner"));
        assert!(owner.contains("/history on|off"));
    }

    #[test]
    fn auth_rejects_disabled_bot_and_non_feishu_group() {
        let (o, _, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let Authorized::Reply(r) = o
            .with_authorized_context(&group_message("owner"), "help", &FakeWs, &Connected, None)
            .unwrap()
        else {
            panic!("expected reply")
        };
        assert_eq!(r[0]["text"], msg("botDisabled", &[]));

        let config = json!({"bots": [{
            "id": "b1", "provider": "telegram", "enabled": true,
            "providerUserId": "owner",
        }]});
        let (o, _, _) = orchestration(config, json!({"bots": {}}));
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "telegram", "chatType": "group",
            "chatId": "c1", "providerUserId": "owner",
        }, "text": "/help"});
        let Authorized::Reply(r) = o
            .with_authorized_context(&m, "help", &FakeWs, &Connected, None)
            .unwrap()
        else {
            panic!("expected reply")
        };
        assert_eq!(r[0]["text"], msg("privateChatOnly", &[]));
    }

    #[test]
    fn auth_group_owner_command_rejects_member_with_toast() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "hostId": "local",
            "group": {"chatId": "c1", "enabled": true, "ownerId": "owner",
                "authorizationId": "A", "currentOptions": {}},
        }}});
        let config = json!({"bots": [feishu_bot()]});
        let (o, _, _) = orchestration(config, state);
        let Authorized::Reply(r) = o
            .with_authorized_context(&group_message("member"), "workspace", &FakeWs, &Connected, None)
            .unwrap()
        else {
            panic!("expected reply")
        };
        assert_eq!(r[0]["text"], msg("groupOwnerOnly", &[]));
        assert_eq!(r[0]["callbackToastOnly"], true);
        assert_eq!(r[0]["mentionedUserIds"], json!(["owner"]));
        assert_eq!(r[0]["administratorAttention"], true);
    }

    #[test]
    fn auth_group_owner_passes_and_gets_group_user() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "group": {"chatId": "c1", "enabled": true, "ownerId": "owner",
                "authorizationId": "A", "currentOptions": {"mode": "plan"}},
        }}});
        let config = json!({"bots": [feishu_bot()]});
        let (o, _, _) = orchestration(config, state);
        let Authorized::Ok(auth) = o
            .with_authorized_context(&group_message("owner"), "workspace", &FakeWs, &Connected, None)
            .unwrap()
        else {
            panic!("expected ok")
        };
        assert_eq!(auth.user["currentOptions"]["mode"], "plan");
        assert_eq!(auth.user["replyMode"], "summary_changes");
        assert_eq!(auth.context["activeTaskId"], "t1");
    }

    #[test]
    fn group_activation_enables_new_group() {
        let config = json!({"bots": [feishu_bot()]});
        let (o, repo, _) = orchestration(config, json!({"bots": {}}));
        let replies = o
            .handle_group_activation(&group_message("owner"), true, &FakeWs, None)
            .unwrap();
        assert_eq!(replies.len(), 1);
        assert!(replies[0]["text"].as_str().unwrap().contains("open.feishu.cn"));
        let state = repo.state();
        let ctx = &state["bots"]["[\"b1\",\"c1\"]"];
        assert_eq!(ctx["group"]["enabled"], true);
        assert_eq!(ctx["group"]["ownerId"], "owner");
        assert_eq!(ctx["group"]["name"], "c1");
        assert_eq!(ctx["workspacePath"], "/w");
    }

    #[test]
    fn group_activation_rejects_non_owner_with_mention() {
        let config = json!({"bots": [feishu_bot()]});
        let (o, _, _) = orchestration(config, json!({"bots": {}}));
        let replies = o
            .handle_group_activation(&group_message("intruder"), true, &FakeWs, None)
            .unwrap();
        assert_eq!(replies[0]["text"], msg("groupOwnerOnly", &[]));
        assert_eq!(replies[0]["callbackToastOnly"], true);
    }

    #[test]
    fn group_activation_telegram_is_private_only() {
        let config = json!({"bots": [{
            "id": "b1", "provider": "telegram", "enabled": true, "providerUserId": "owner",
        }]});
        let (o, _, _) = orchestration(config, json!({"bots": {}}));
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "telegram", "chatType": "group",
            "chatId": "c1", "providerUserId": "owner",
        }});
        let replies = o.handle_group_activation(&m, true, &FakeWs, None).unwrap();
        assert_eq!(replies[0]["text"], msg("privateChatOnly", &[]));
    }

    #[test]
    fn group_history_toggles_and_bumps_epoch() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "hostId": "local",
            "group": {"chatId": "c1", "enabled": true, "ownerId": "owner",
                "authorizationId": "A", "currentOptions": {}},
        }}});
        let config = json!({"bots": [feishu_bot()]});
        let (mut o, repo, _) = orchestration(config, state);
        let cancelled = Arc::new(Mutex::new(0u32));
        let c = cancelled.clone();
        o.cancel_topic_inputs = Some(Arc::new(move |_: &Value| {
            *c.lock().unwrap() += 1;
        }));
        let replies = o
            .handle_group_history(&group_message("owner"), Some(true), &FakeWs, &Connected, None)
            .unwrap();
        assert!(replies[0]["text"].as_str().unwrap().contains("话题历史"));
        assert_eq!(
            repo.state()["bots"]["[\"b1\",\"c1\"]"]["group"]["historyEnabled"],
            true
        );
        assert_eq!(*o.group_history_epoch.lock().unwrap().get("[\"b1\",\"c1\"]").unwrap(), 1);
        let replies = o
            .handle_group_history(&group_message("owner"), Some(false), &FakeWs, &Connected, None)
            .unwrap();
        assert!(replies[0]["text"].as_str().unwrap().contains("已关闭"));
        assert_eq!(*cancelled.lock().unwrap(), 1);
        assert_eq!(*o.group_history_epoch.lock().unwrap().get("[\"b1\",\"c1\"]").unwrap(), 2);
    }
}

// ==================== chunk 3: bind, reconnect, status, selection-cancel, queue-cancel ====================

/// shared/bots.ts.
pub const ALL_BOT_WORKSPACES: &str = "*";
pub const BOT_BIND_CODE_TTL_MS: i64 = 30_000;
/// zcode-agent-policy.ts.
pub const ZCODE_AGENT_PROVIDER: &str = "glm";
const BOT_EXCLUSIVE_CREDENTIAL_PROVIDERS: [&str; 3] = ["telegram", "feishu", "lark"];

fn config_bots(config: &Value) -> &[Value] {
    config.get("bots").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}

/// TS BindCodeRecord.
#[derive(Clone)]
pub struct BindCodeRecord {
    pub bot_id: String,
    pub code: String,
    pub allowed_workspaces: Vec<String>,
    pub expires_at: i64,
}

/// TS validateBotConfig.
pub fn validate_bot_config(config: &Value, candidate: &Value) -> Result<(), String> {
    let id = candidate.get("id").and_then(Value::as_str).unwrap_or("").trim();
    if id.is_empty() {
        return Err("Bot id is required.".into());
    }
    let enabled = candidate.get("enabled").and_then(Value::as_bool) == Some(true);
    let provider_user = candidate.get("providerUserId").and_then(Value::as_str).unwrap_or("").trim();
    let provider = candidate.get("provider").and_then(Value::as_str).unwrap_or("");
    if enabled && !provider_user.is_empty() {
        let dup = config_bots(config).iter().any(|b| {
            b.get("id").and_then(Value::as_str) != Some(id)
                && b.get("enabled").and_then(Value::as_bool) == Some(true)
                && b.get("provider").and_then(Value::as_str) == Some(provider)
                && b.get("providerUserId").and_then(Value::as_str) == Some(provider_user)
        });
        if dup {
            return Err("An enabled bot with this provider user already exists.".into());
        }
    }
    let credential = candidate.get("credentialRef").and_then(Value::as_str).unwrap_or("").trim();
    if enabled && !credential.is_empty() && BOT_EXCLUSIVE_CREDENTIAL_PROVIDERS.contains(&provider) {
        let dup = config_bots(config).iter().any(|b| {
            b.get("id").and_then(Value::as_str) != Some(id)
                && b.get("enabled").and_then(Value::as_bool) == Some(true)
                && b.get("provider").and_then(Value::as_str) == Some(provider)
                && b.get("credentialRef").and_then(Value::as_str) == Some(credential)
        });
        if dup {
            return Err("Enabled polling bots cannot share the same credential.".into());
        }
    }
    Ok(())
}

const REMOTE_RECONNECT_DEDUPE_TTL_MS: i64 = 3_000;
const REMOTE_RECONNECT_DELIVERY_DEDUPE_TTL_MS: i64 = 2 * 60_000;

/// TS pendingRemoteReconnectsByKey + recentRemoteReconnectAtByKey +
/// recentRemoteReconnectDeliveryAtByKey.
pub struct RemoteReconnectState {
    pending: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    recent: Mutex<HashMap<String, i64>>,
    deliveries: Mutex<HashMap<String, i64>>,
}

impl Default for RemoteReconnectState {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteReconnectState {
    pub fn new() -> Self {
        Self {
            pending: Mutex::new(HashMap::new()),
            recent: Mutex::new(HashMap::new()),
            deliveries: Mutex::new(HashMap::new()),
        }
    }

    /// True when this /reconnect delivery is new (provider-message idempotency).
    pub fn mark_delivery(&self, message: &Value, now: i64) -> bool {
        let actor = &message["actor"];
        let provider_message_id = actor
            .get("providerMessageId")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let Some(provider_message_id) = provider_message_id else { return true };
        let target = actor
            .get("chatId")
            .and_then(Value::as_str)
            .or_else(|| actor.get("providerUserId").and_then(Value::as_str))
            .unwrap_or("");
        let key = format!(
            "{}::{provider}::{target}::{provider_message_id}",
            actor.get("botId").and_then(Value::as_str).unwrap_or(""),
            provider = actor.get("provider").and_then(Value::as_str).unwrap_or(""),
        );
        let mut deliveries = self.deliveries.lock().unwrap();
        deliveries.retain(|_, at| now - *at < REMOTE_RECONNECT_DELIVERY_TTL_MS);
        if deliveries.contains_key(&key) {
            return false;
        }
        deliveries.insert(key, now);
        true
    }

    fn command_key(actor: &Value, context: &Value) -> String {
        [
            actor.get("botId").and_then(Value::as_str).unwrap_or(""),
            actor.get("provider").and_then(Value::as_str).unwrap_or(""),
            actor
                .get("chatId")
                .and_then(Value::as_str)
                .or_else(|| actor.get("providerUserId").and_then(Value::as_str))
                .unwrap_or(""),
            "",
        ]
        .join("::")
        .replace(
            "::",
            "::",
        ) + &workspace_key(
            context.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
            context.get("workspaceIdentity").and_then(Value::as_str),
        )
    }
}

const REMOTE_RECONNECT_DELIVERY_TTL_MS: i64 = REMOTE_RECONNECT_DELIVERY_DEDUPE_TTL_MS;

/// TS remoteWorkspaceService.ensureConnected.
pub trait ReconnectPort: Send + Sync {
    /// Ok(()) = connected; Err(message) = failed.
    fn reconnect(&self, context: &Value) -> Result<(), String>;
}

/// ZCode task service seams used by status + queue cancel.
pub trait TaskServicePort: Send + Sync {
    fn list_tasks(&self, context: &Value) -> Result<Vec<Value>, String>;
    fn task_snapshot(&self, context: &Value, task_id: &str) -> Result<Value, String>;
    fn task_config_options(&self, context: &Value, task_id: &str) -> Result<Vec<Value>, String>;
    /// `context` routes only (resolveZCodeTaskServiceForContext); the request
    /// mirrors the TS params verbatim (no workspace keys on the wire).
    fn cancel_bot_group_input(&self, context: &Value, request: &Value) -> Result<Value, String>;
    /// TS IZCodeTaskService.readBotTopicSummaries (optional; None = method
    /// absent on the runtime, summaries fall back to []).
    fn read_bot_topic_summaries(
        &self,
        _task_id: &str,
        _workspace_path: &str,
        _workspace_identity: Option<&str>,
    ) -> Result<Option<Vec<Value>>, String> {
        Ok(None)
    }
    /// TS IZCodeTaskService.submitBotGroupInput. None = the runtime has no
    /// such method ("Runtime does not support group input admission").
    /// Implementors decide support without inspecting the request: callers
    /// probe with Value::Null before building the real one.
    fn submit_bot_group_input(&self, context: &Value, request: &Value) -> Option<Result<Value, String>> {
        let _ = (context, request);
        None
    }
    /// TS IZCodeTaskService.renameTask; None = unsupported. Errors are
    /// swallowed by the caller (title writes must not release dedupe).
    fn rename_task(&self, request: &Value) -> Option<Result<(), String>> {
        let _ = request;
        None
    }
    /// TS IZCodeTaskService.setMode (applyDraftConfigOptions' forced-mode
    /// choke point).
    fn set_mode(&self, context: &Value, request: &Value) -> Result<(), String> {
        let _ = (context, request);
        Err("runtime does not support setMode".into())
    }
    /// TS IZCodeTaskService.listDeletedTaskIds (tombstones only; list
    /// filtering or archive state never counts as deleted).
    fn list_deleted_task_ids(&self, context: &Value) -> Result<Vec<String>, String> {
        let _ = context;
        Err("runtime does not support listDeletedTaskIds".into())
    }
    /// TS IZCodeTaskService.createTask (v4Create).
    fn create_task(&self, context: &Value, request: &Value) -> Result<Value, String> {
        let _ = (context, request);
        Err("runtime does not support createTask".into())
    }
    /// TS IZCodeTaskService.deleteTask.
    fn delete_task(&self, context: &Value, request: &Value) -> Result<(), String> {
        let _ = (context, request);
        Err("runtime does not support deleteTask".into())
    }
    /// TS IZCodeTaskService.resumeTask.
    fn resume_task(&self, context: &Value, request: &Value) -> Result<(), String> {
        let _ = (context, request);
        Err("runtime does not support resumeTask".into())
    }
    /// TS IZCodeTaskService.getTaskModelSelection; Ok(None) = unknown.
    /// TS IZCodeTaskService.respondElicitation. Ok(false) = the runtime had
    /// no such pending request (already handled); the caller answers
    /// "elicitationHandled" instead of the result card.
    fn respond_elicitation(&self, context: &Value, request: &Value) -> Result<bool, String> {
        let _ = (context, request);
        Err("runtime does not support respondElicitation".into())
    }
    /// TS IZCodeTaskService.sendPrompt. The request mirrors the TS call:
    /// {taskId, traceId, content, attachments? (non-empty only),
    /// botDeliveryTarget?, modelSelection?} — undefined keys dropped.
    fn send_prompt(&self, context: &Value, request: &Value) -> Result<(), String> {
        let _ = (context, request);
        Err("runtime does not support sendPrompt".into())
    }
    /// `context` routes only; the request mirrors the TS params verbatim.
    fn get_task_model_selection(&self, context: &Value, request: &Value) -> Result<Option<Value>, String> {
        let _ = (context, request);
        Err("runtime does not support getTaskModelSelection".into())
    }
    /// TS taskService.getBotGroupTaskBlockReason; None = runtime cannot
    /// verify group queue state (method missing).
    fn bot_group_task_block_reason(&self, context: &Value, task_id: &str)
        -> Option<Result<Option<String>, String>>;
}

/// Status-text runtime seams (model selection service + draft builders).
pub trait StatusRuntimePort: Send + Sync {
    /// TS ensureDraftOptions (may persist normalized options through
    /// writeContext; the RPC surface wires the closure to the orchestration).
    fn ensure_draft_options(&self, context: &Value) -> Result<Value, String>;
    /// TS readModelSelectionView: {effectiveSelection, preferredSelection}.
    fn read_model_selection_view(&self, context: &Value, selection: &Value)
        -> Result<Value, String>;
    /// TS listModelSelectionProviderOptions: [{id, label}].
    fn list_model_selection_provider_options(&self, context: &Value) -> Vec<Value>;
}

/// TS formatBotModelSelectionValue.
pub fn format_bot_model_selection_value(selection: &Value) -> Option<String> {
    if selection.is_null() || !selection.is_object() {
        return None;
    }
    let provider = selection.get("providerId").and_then(Value::as_str)?;
    let model = selection.get("modelId").and_then(Value::as_str);
    if provider == ZCODE_AGENT_PROVIDER {
        model.map(str::to_string)
    } else {
        Some(crate::bots_repo::encode_custom_model_value(provider, model))
    }
}

/// TS findSelectConfigOption + readConfigSelectCurrentValue.
pub fn read_config_select_current_value(options: &[Value], config_id: &str) -> Option<String> {
    let category = if config_id == "thoughtLevel" { "thought_level" } else { config_id };
    let option = options.iter().find(|item| {
        item.get("type").and_then(Value::as_str) == Some("select")
            && (item.get("category").and_then(Value::as_str) == Some(category)
                || item.get("id").and_then(Value::as_str) == Some(category))
    })?;
    option.get("currentValue").and_then(Value::as_str).map(str::to_string)
}

/// TS formatStatusModelLabel.
pub fn format_status_model_label(model: Option<&str>, provider_options: &[Value]) -> String {
    let Some(model) = model else { return "-".into() };
    if let Some((provider_id, model_name)) =
        crate::bots_repo::decode_custom_model_value(model).filter(|(p, _)| !p.is_empty())
    {
        let label = provider_options
            .iter()
            .find(|item| item.get("id").and_then(Value::as_str) == Some(provider_id.as_str()))
            .and_then(|item| item.get("label"))
            .and_then(Value::as_str);
        if let (Some(label), Some(name)) = (label, model_name) {
            return format!("{label}/{name}");
        }
        if let Some(label) = label {
            return label.to_string();
        }
        return model.to_string();
    }
    let Some(sep) = model.find('/') else { return model.to_string() };
    if sep == 0 || sep == model.len() - 1 {
        return model.to_string();
    }
    let (provider_id, model_name) = (&model[..sep], &model[sep + 1..]);
    let label = provider_options
        .iter()
        .find(|item| item.get("id").and_then(Value::as_str) == Some(provider_id))
        .and_then(|item| item.get("label"))
        .and_then(Value::as_str);
    // /status only ever shows user-recognizable provider labels.
    match label {
        Some(l) => format!("{l}/{model_name}"),
        None => model.to_string(),
    }
}

fn format_status_line(label_id: &str, value: &str) -> String {
    format!("{}: {value}", msg(label_id, &[]))
}

fn format_status_state_value(locale: Option<&str>, state: &str) -> String {
    if locale == Some("en-US") {
        return state.to_string();
    }
    match state {
        "draft" => msg("statusDraft", &[]),
        "remote disconnected" => msg("statusRemoteDisconnected", &[]),
        "running" => msg("streamingStatusRunning", &[]),
        "completed" => msg("streamingStatusCompleted", &[]),
        "error" | "failed" => msg("streamingStatusFailed", &[]),
        "cancelled" => msg("statusCancelled", &[]),
        "stopped" => msg("statusStopped", &[]),
        _ => state.to_string(),
    }
}

impl BotsOrchestration {
    /// TS createBindCode.
    pub fn create_bind_code(
        &self,
        bot_id: Option<&str>,
        allowed_workspaces: Option<Vec<String>>,
        ttl_ms: Option<i64>,
    ) -> Result<Value, String> {
        let bot_id = bot_id.ok_or("Bot id is required.")?;
        let config = self.repo.read_config()?;
        if find_bot(&config, bot_id).is_none() {
            return Err(format!("Bot not found: {bot_id}"));
        }
        let code: String = (self.new_uuid)()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(6)
            .collect::<String>()
            .to_uppercase();
        let expires_at = (self.now)() + ttl_ms.unwrap_or(BOT_BIND_CODE_TTL_MS);
        let allowed = crate::bots_core::normalize_allowed_workspaces(
            &allowed_workspaces.unwrap_or_else(|| vec![ALL_BOT_WORKSPACES.to_string()]),
        );
        self.bind_codes.lock().unwrap().insert(
            code.clone(),
            BindCodeRecord {
                bot_id: bot_id.to_string(),
                code: code.clone(),
                allowed_workspaces: allowed,
                expires_at,
            },
        );
        Ok(json!({"code": code, "expiresAt": expires_at}))
    }

    /// TS handleBind: /bind only binds the current bot; re-binding overwrites
    /// providerUserId so a bot has exactly one conversation target.
    pub fn handle_bind(&self, message: &Value, code: &str) -> Result<Vec<Value>, String> {
        let locale = self.read_locale();
        let actor = &message["actor"];
        if actor.get("chatType").and_then(Value::as_str) != Some("private") {
            return Ok(vec![create_outbound(actor, &msg("bindPrivateOnly", &[]))]);
        }
        let key = code.trim().to_uppercase();
        let record = self.bind_codes.lock().unwrap().get(&key).cloned();
        let bot_id = message.get("botId").and_then(Value::as_str).unwrap_or("");
        let Some(record) = record.filter(|r| {
            r.expires_at > (self.now)() && r.bot_id == bot_id
        }) else {
            return Ok(vec![create_outbound(actor, &msg("bindCodeInvalid", &[]))]);
        };
        let config = self.repo.read_config()?;
        let Some(bot) = find_bot(&config, &record.bot_id) else {
            return Ok(vec![create_outbound(actor, &msg("bindBotMissing", &[]))]);
        };
        let mut next_bot = obj(&bot).clone();
        next_bot.insert(
            "providerUserId".into(),
            actor.get("providerUserId").cloned().unwrap_or(Value::Null),
        );
        if let Some(name) = actor.get("displayName") {
            next_bot.insert("displayName".into(), name.clone());
        }
        next_bot.insert("allowedWorkspaces".into(), json!(record.allowed_workspaces));
        next_bot.insert(
            "allowedCommands".into(),
            crate::bots_core::normalize_command_policy(
                next_bot.get("allowedCommands").unwrap_or(&Value::Null),
            ),
        );
        let provider = bot.get("provider").and_then(Value::as_str).unwrap_or("");
        next_bot.insert(
            "replyMode".into(),
            json!(crate::bots_core::normalize_reply_granularity(
                provider,
                next_bot.get("replyMode").and_then(Value::as_str),
            )),
        );
        let next_bot = Value::Object(next_bot);
        validate_bot_config(&config, &next_bot)?;
        let mut next_config = obj(&config).clone();
        let bots: Vec<Value> = config_bots(&config)
            .iter()
            .map(|item| {
                if item.get("id") == next_bot.get("id") {
                    next_bot.clone()
                } else {
                    item.clone()
                }
            })
            .collect();
        next_config.insert("bots".into(), Value::Array(bots));
        self.write_bot_config(Value::Object(next_config))?;
        self.bind_codes.lock().unwrap().remove(&record.code);
        Ok(vec![create_outbound(
            actor,
            &format!(
                "{}\n\n{}",
                msg("bindSuccess", &[]),
                build_help_text(locale.as_deref(), &next_bot, None)
            ),
        )])
    }

    /// TS handleReconnect: idempotent by provider message, per
    /// bot+user+workspace in-flight sharing and a 3s success debounce.
    pub fn handle_reconnect(
        &self,
        message: &Value,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
        reconnect: Option<&dyn ReconnectPort>,
        on_reconnect_start: Option<&dyn Fn(&AuthorizedContext)>,
    ) -> Result<Vec<Value>, String> {
        let auth = self.with_authorized_context(message, "workspace", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        let actor = &message["actor"];
        if auth.context.get("workspaceIdentity").is_none_or(Value::is_null) {
            return Ok(vec![create_outbound(actor, &msg("remoteReconnectLocal", &[]))]);
        }
        let Some(reconnect) = reconnect else {
            let workspace_path =
                auth.context.get("workspacePath").and_then(Value::as_str).unwrap_or("").to_string();
            return Ok(vec![create_outbound(
                actor,
                &msg("remoteReconnectUnavailable", &[("workspacePath", &workspace_path)]),
            )]);
        };
        let now = (self.now)();
        if !self.reconnect_state.mark_delivery(message, now) {
            return Ok(vec![]);
        }
        let reconnect_key = RemoteReconnectState::command_key(actor, &auth.context);
        {
            let recent = self.reconnect_state.recent.lock().unwrap();
            if let Some(at) = recent.get(&reconnect_key) {
                if now - *at < REMOTE_RECONNECT_DEDUPE_TTL_MS {
                    return Ok(vec![]);
                }
            }
        }
        // In-flight sharing: waiters block on the per-key mutex, then return
        // empty (TS awaits the shared promise and returns []).
        let (performer, guard) = {
            let mut pending = self.reconnect_state.pending.lock().unwrap();
            match pending.get(&reconnect_key) {
                Some(existing) => (false, Some(existing.clone())),
                None => {
                    let lock = Arc::new(Mutex::new(()));
                    pending.insert(reconnect_key.clone(), lock.clone());
                    (true, Some(lock))
                }
            }
        };
        let guard = guard.unwrap();
        if !performer {
            let _g = guard.lock().unwrap();
            return Ok(vec![]);
        }
        let _g = guard.lock().unwrap();
        if remote.is_remote_workspace_connected(&auth.context) {
            self.reconnect_state.pending.lock().unwrap().remove(&reconnect_key);
            drop(_g);
            return self.create_status_reply(
                actor,
                &auth.context,
                auth.locale.as_deref(),
                ws,
                remote,
                None,
                None,
            );
        }
        if let Some(on_start) = on_reconnect_start {
            // A failed "reconnecting" notice never interrupts the reconnect.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| on_start(&auth)));
        }
        let result = self.perform_remote_reconnect(message, &auth, ws, reconnect);
        self.reconnect_state
            .recent
            .lock()
            .unwrap()
            .insert(reconnect_key.clone(), (self.now)());
        self.reconnect_state.pending.lock().unwrap().remove(&reconnect_key);
        result
    }

    /// TS performRemoteReconnect.
    fn perform_remote_reconnect(
        &self,
        message: &Value,
        auth: &AuthorizedContext,
        ws: &dyn WorkspaceRuntimePort,
        reconnect: &dyn ReconnectPort,
    ) -> Result<Vec<Value>, String> {
        let actor = &message["actor"];
        if let Err(error) = reconnect.reconnect(&auth.context) {
            let workspace_path =
                auth.context.get("workspacePath").and_then(Value::as_str).unwrap_or("").to_string();
            return Ok(vec![administrator_reply(
                actor,
                auth.bot.get("providerUserId").and_then(Value::as_str),
                "remote",
                create_outbound(
                    actor,
                    &msg(
                        "remoteReconnectFailed",
                        &[("workspacePath", &workspace_path), ("message", &error)],
                    ),
                ),
                &self.admin_attention,
            )]);
        }
        self.admin_attention.clear(
            Some(actor),
            auth.bot.get("providerUserId").and_then(Value::as_str),
            Some("remote"),
        );
        let mut context = auth.context.clone();
        if context.get("mode").and_then(Value::as_str) == Some("draft")
            || context.get("activeTaskId").is_none_or(Value::is_null)
        {
            let draft = ws.build_initialized_draft_options(&context)?;
            obj_mut(&mut context).insert("draftOptions".into(), draft);
            context = self.write_context(&context, false, None)?;
        }
        if let Some(hook) = &self.reconcile_private {
            hook(context.get("botId").and_then(Value::as_str).unwrap_or(""));
        }
        // After a successful reconnect the reply is the full status, so the
        // completion text and /status never diverge. The caller wraps this
        // with the status runtime when available; here the minimal variant.
        Ok(vec![create_outbound(
            actor,
            &msg("remoteReconnectAlreadyConnected", &[(
                "workspacePath",
                context.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
            )]),
        )])
    }

    /// TS buildStatusText + createStatusReply. `tasks`/`status_rt` are
    /// optional only so reconnect can reuse the reply without the runtime.
    pub fn create_status_reply(
        &self,
        actor: &Value,
        context: &Value,
        locale: Option<&str>,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        tasks: Option<&dyn TaskServicePort>,
        status_rt: Option<&dyn StatusRuntimePort>,
    ) -> Result<Vec<Value>, String> {
        let text = self.build_status_text(context, locale, ws, remote, tasks, status_rt)?;
        let text = if context.get("group").is_some_and(|g| !g.is_null()) {
            // Group /status shares the redaction entry point: never leak the
            // absolute workspace path.
            let path = context.get("workspacePath").and_then(Value::as_str).unwrap_or("");
            text.replace(path, &crate::bots_core::workspace_label(path))
        } else {
            text
        };
        Ok(vec![create_outbound(actor, &text)])
    }

    fn build_status_text(
        &self,
        context: &Value,
        locale: Option<&str>,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        tasks: Option<&dyn TaskServicePort>,
        status_rt: Option<&dyn StatusRuntimePort>,
    ) -> Result<String, String> {
        let workspaces = ws.list_workspace_refs().unwrap_or_default();
        let workspace_label = workspaces
            .iter()
            .find(|item| item.get("id") == context.get("workspaceId"))
            .and_then(|w| w.get("label"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                context.get("workspacePath").and_then(Value::as_str).unwrap_or("").to_string()
            });
        let provider_options =
            status_rt.map(|s| s.list_model_selection_provider_options(context)).unwrap_or_default();
        if !remote.is_remote_workspace_connected(context) {
            let draft_model = context
                .pointer("/draftOptions/modelSelection")
                .and_then(format_bot_model_selection_value);
            let model_label = format_status_model_label(draft_model.as_deref(), &provider_options);
            let workspace_path =
                context.get("workspacePath").and_then(Value::as_str).unwrap_or("").to_string();
            let task = context
                .get("activeTaskId")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| msg("statusDraft", &[]));
            return Ok([
                format_status_line("statusWorkspace", &workspace_label),
                format_status_line("statusModel", &model_label),
                "------".into(),
                format_status_line("statusTask", &task),
                format_status_line("statusState", &format_status_state_value(locale, "remote disconnected")),
                msg("remoteDisconnectedStatus", &[("workspacePath", &workspace_path)]),
            ]
            .join("\n"));
        }
        let active_task_id = context.get("activeTaskId").and_then(Value::as_str);
        let task_list = match (tasks, active_task_id) {
            (Some(t), _) => t.list_tasks(context).unwrap_or_default(),
            (None, _) => vec![],
        };
        let active_task = active_task_id
            .and_then(|id| task_list.iter().find(|t| t.get("taskId").and_then(Value::as_str) == Some(id)))
            .cloned();
        let snapshot = match (tasks, active_task_id) {
            (Some(t), Some(id)) => t.task_snapshot(context, id).ok(),
            _ => None,
        };
        let status_task = active_task
            .or_else(|| snapshot.as_ref().and_then(|s| s.get("meta")).cloned())
            .unwrap_or(Value::Null);
        let has_task = status_task.is_object();
        // After the task ends /status keeps only the final state; live
        // progress of a finished task must not read as still running.
        let latest_progress = if let Some(id) = active_task_id {
            if !has_task || crate::bots_status::task_status(&status_task) == "running" {
                self.live_status_progress
                    .lock()
                    .unwrap()
                    .get(id)
                    .map(|(_, text)| text.clone())
                    .or_else(|| snapshot.as_ref().and_then(crate::bots_status::latest_task_progress))
            } else {
                None
            }
        } else {
            None
        };
        let worked = if has_task {
            crate::bots_status::task_worked_duration_ms(
                snapshot.as_ref().unwrap_or(&Value::Null),
                &status_task,
                (self.now)(),
            )
        } else {
            None
        };
        let config_options = match (tasks, active_task_id) {
            (Some(t), Some(id)) => t.task_config_options(context, id).unwrap_or_default(),
            _ => vec![],
        };
        let is_draft =
            context.get("mode").and_then(Value::as_str) == Some("draft") || active_task_id.is_none();
        let draft_options = if !has_task && is_draft {
            match status_rt {
                Some(s) => Some(s.ensure_draft_options(context)?),
                None => context.get("draftOptions").cloned().filter(|d| !d.is_null()),
            }
        } else {
            None
        };
        // Bot drafts are Selects: without an explicit pin only the target
        // host's current preferred model is shown; nothing is written back.
        let draft_effective = match (&draft_options, status_rt) {
            (Some(d), Some(s)) => {
                let selection = d.get("modelSelection").cloned().unwrap_or(Value::Null);
                let view = s.read_model_selection_view(context, &selection).ok();
                if selection.is_null() || !selection.is_object() {
                    view.as_ref().and_then(|v| v.get("preferredSelection")).cloned()
                } else {
                    view.as_ref().and_then(|v| v.get("effectiveSelection")).cloned()
                }
            }
            (Some(d), None) => d.get("modelSelection").cloned(),
            (None, _) => None,
        };
        let status_model = read_config_select_current_value(&config_options, "model")
            .or_else(|| status_task.get("model").and_then(Value::as_str).map(str::to_string))
            .or_else(|| draft_effective.as_ref().and_then(format_bot_model_selection_value))
            .unwrap_or_else(|| "-".into());
        let model_label = format_status_model_label(Some(&status_model), &provider_options);
        let mut lines = vec![
            format_status_line("statusWorkspace", &workspace_label),
            format_status_line("statusModel", &model_label),
            "------".into(),
        ];
        if has_task {
            lines.push(crate::bots_status::format_status_task_line(&status_task, &msg("statusTask", &[])));
            lines.push(format_status_line(
                "statusState",
                &format_status_state_value(locale, crate::bots_status::task_status(&status_task)),
            ));
        } else {
            lines.push(format_status_line("statusTask", &msg("statusDraft", &[])));
            lines.push(format_status_line("statusState", &format_status_state_value(locale, "draft")));
        }
        if let Some(ms) = worked {
            lines.push(format_status_line(
                "statusWorked",
                &crate::bots_status::format_running_duration(ms),
            ));
        }
        if let Some(p) = latest_progress {
            lines.push(format_status_line("statusProgress", &p));
        }
        Ok(lines.join("\n"))
    }

    /// TS handleStatus.
    pub fn handle_status(
        &self,
        message: &Value,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
        tasks: Option<&dyn TaskServicePort>,
        status_rt: Option<&dyn StatusRuntimePort>,
    ) -> Result<Vec<Value>, String> {
        let auth = self.with_authorized_context(message, "status", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        self.create_status_reply(
            &message["actor"],
            &auth.context,
            auth.locale.as_deref(),
            ws,
            remote,
            tasks,
            status_rt,
        )
    }

    /// TS handleSelectionCancel.
    pub fn handle_selection_cancel(
        &self,
        message: &Value,
        selections: &super::selections::PendingSelections,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
        tasks: Option<&dyn TaskServicePort>,
        status_rt: Option<&dyn StatusRuntimePort>,
        submit_elicitation: &dyn Fn(&AuthorizedContext, &Value, &str) -> Result<Vec<Value>, String>,
    ) -> Result<Vec<Value>, String> {
        let locale = self.read_locale();
        let actor = &message["actor"];
        let actor_key = super::selections::get_actor_context_key(actor);
        let pending_action = selections.peek_action(&actor_key);
        if actor.get("chatType").and_then(Value::as_str) == Some("group") {
            let auth = self.with_authorized_context(message, "message", ws, remote, typing)?;
            let Authorized::Ok(auth) = auth else {
                let Authorized::Reply(reply) = auth else { unreachable!() };
                return Ok(reply);
            };
            selections.clear(actor);
            return self.create_status_reply(
                actor,
                &auth.context,
                auth.locale.as_deref(),
                ws,
                remote,
                tasks,
                status_rt,
            );
        }
        if pending_action.as_deref() == Some("elicitation.respond") {
            let auth = self.with_authorized_context(message, "message", ws, remote, typing)?;
            let Authorized::Ok(auth) = auth else {
                let Authorized::Reply(reply) = auth else { unreachable!() };
                return Ok(reply);
            };
            let pending = auth.context.get("pendingElicitation").cloned().filter(|p| !p.is_null());
            let Some(pending) = pending else {
                selections.clear(actor);
                return Ok(vec![create_outbound(actor, &msg("elicitationExpired", &[]))]);
            };
            selections.clear(actor);
            return submit_elicitation(&auth, &pending, "cancel");
        }
        if pending_action.is_none() {
            let auth = self.with_authorized_context(message, "message", ws, remote, typing)?;
            if let Authorized::Ok(auth) = &auth {
                if let Some(pending) =
                    auth.context.get("pendingElicitation").cloned().filter(|p| !p.is_null())
                {
                    return submit_elicitation(auth, &pending, "cancel");
                }
            }
            return Ok(vec![create_outbound(
                actor,
                &msg("unknownCommand", &[("command", "0")]),
            )]);
        }
        selections.clear(actor);
        let auth = self.with_authorized_context(message, "message", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        self.create_status_reply(
            actor,
            &auth.context,
            auth.locale.as_deref(),
            ws,
            remote,
            tasks,
            status_rt,
        )
    }

    /// TS cancelGroupInput (queue.cancel).
    pub fn cancel_group_input(
        &self,
        message: &Value,
        source_command_id: &str,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing: Option<&dyn TypingPort>,
        tasks: &dyn TaskServicePort,
    ) -> Result<Vec<Value>, String> {
        let auth = self.with_authorized_context(message, "message", ws, remote, typing)?;
        let Authorized::Ok(auth) = auth else {
            let Authorized::Reply(reply) = auth else { unreachable!() };
            return Ok(reply);
        };
        let en = auth.locale.as_deref() == Some("en-US");
        let actor = &message["actor"];
        let group = auth.context.get("group").cloned().filter(|g| !g.is_null());
        let input = group
            .as_ref()
            .and_then(|g| g.pointer(&format!("/inputs/{source_command_id}")))
            .cloned()
            .filter(|i| !i.is_null());
        // Stale topic queue cards must not act on the new topic's queued
        // stop-continuation input.
        if group.as_ref().and_then(|g| g.get("threadId")).is_some_and(|t| !t.is_null()) {
            return Ok(vec![toast(create_outbound(
                actor,
                if en {
                    "This topic queue card has expired. Use /stop to stop the topic."
                } else {
                    "该话题排队卡已失效，请使用 /stop 停止话题。"
                },
            ))]);
        }
        let sender_id = actor.get("providerUserId").and_then(Value::as_str).unwrap_or("");
        let input_task = input.as_ref().and_then(|i| i.get("taskId")).and_then(Value::as_str);
        let valid = group.is_some()
            && input.is_some()
            && input_task == auth.context.get("activeTaskId").and_then(Value::as_str)
            && (sender_id
                == group
                    .as_ref()
                    .and_then(|g| g.get("ownerId"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                || input
                    .as_ref()
                    .and_then(|i| i.pointer("/source/senderId"))
                    .and_then(Value::as_str)
                    == Some(sender_id));
        if !valid {
            let reply = create_outbound(actor, &msg("groupOwnerOnly", &[]));
            let same_task = group.is_some()
                && input.is_some()
                && input_task == auth.context.get("activeTaskId").and_then(Value::as_str);
            let reply = if same_task {
                administrator_reply(
                    actor,
                    auth.bot.get("providerUserId").and_then(Value::as_str),
                    &format!("queue-cancel:{source_command_id}"),
                    reply,
                    &self.admin_attention,
                )
            } else {
                reply
            };
            return Ok(vec![toast(reply)]);
        }
        let group = group.unwrap();
        let input = input.unwrap();
        let request = json!({
            "taskId": input.get("taskId").cloned().unwrap_or(Value::Null),
            "commandId": format!(
                "cancel-{source_command_id}-{}",
                actor.get("providerMessageId").and_then(Value::as_str).unwrap_or("")
            ),
            "sourceCommandId": source_command_id,
            "actorId": sender_id,
            "ownerId": group.get("ownerId").cloned().unwrap_or(Value::Null),
            "botId": auth.bot.get("id").cloned().unwrap_or(Value::Null),
            "chatId": group.get("chatId").cloned().unwrap_or(Value::Null),
        });
        let ack = tasks.cancel_bot_group_input(&auth.context, &request)?;
        let status = ack.get("status").and_then(Value::as_str).unwrap_or("");
        let accepted = status == "accepted" || status == "duplicate";
        if accepted {
            if let (Some(hook), Some(message_id)) = (
                &self.update_input_reaction,
                input.pointer("/source/messageId").and_then(Value::as_str),
            ) {
                hook(&auth.bot, &auth.context, message_id, "cancelled");
            }
        }
        let text = match (en, accepted) {
            (true, true) => "Queued input cancelled.",
            (false, true) => "已取消该排队输入。",
            (true, false) => "Input changed or started; cancellation was not applied.",
            (false, false) => "输入已变化或开始执行，未取消。",
        };
        Ok(vec![create_outbound(actor, text)])
    }
}

#[cfg(test)]
mod chunk3_tests {
    use super::*;
    use crate::bots_service::tests_support::*;

    #[test]
    fn validate_config_rejects_duplicate_binding_and_credential() {
        let config = json!({"bots": [{
            "id": "a", "provider": "telegram", "enabled": true,
            "providerUserId": "u1", "credentialRef": "cr",
        }]});
        let dup_binding = json!({
            "id": "b", "provider": "telegram", "enabled": true, "providerUserId": "u1",
        });
        assert!(validate_bot_config(&config, &dup_binding).unwrap_err().contains("provider user"));
        let dup_cred = json!({
            "id": "b", "provider": "telegram", "enabled": true, "credentialRef": "cr",
        });
        assert!(validate_bot_config(&config, &dup_cred).unwrap_err().contains("credential"));
        let ok = json!({
            "id": "b", "provider": "telegram", "enabled": true,
            "providerUserId": "u2", "credentialRef": "cr2",
        });
        assert!(validate_bot_config(&config, &ok).is_ok());
        assert!(validate_bot_config(&config, &json!({"id": "  "})).unwrap_err().contains("Bot id"));
    }

    #[test]
    fn model_label_decodes_custom_and_plain_provider() {
        let options = vec![json!({"id": "zai-api", "label": "Z.AI"})];
        let custom = crate::bots_repo::encode_custom_model_value("zai-api", Some("GLM-5"));
        assert_eq!(format_status_model_label(Some(&custom), &options), "Z.AI/GLM-5");
        assert_eq!(format_status_model_label(Some("zai-api/GLM-5"), &options), "Z.AI/GLM-5");
        assert_eq!(format_status_model_label(Some("unknown/m"), &options), "unknown/m");
        assert_eq!(format_status_model_label(Some("glm-5"), &options), "glm-5");
        assert_eq!(format_status_model_label(None, &options), "-");
        let sel = json!({"providerId": "glm", "modelId": "GLM-5"});
        assert_eq!(format_bot_model_selection_value(&sel).as_deref(), Some("GLM-5"));
        let sel = json!({"providerId": "zai-api", "modelId": "GLM-5"});
        assert_eq!(
            format_bot_model_selection_value(&sel).as_deref(),
            Some(crate::bots_repo::encode_custom_model_value("zai-api", Some("GLM-5")).as_str())
        );
    }

    #[test]
    fn reconnect_delivery_dedupe_and_recent_debounce() {
        let st = RemoteReconnectState::new();
        let m = json!({"actor": {
            "botId": "b1", "provider": "telegram", "chatType": "private",
            "providerUserId": "u1", "providerMessageId": "m1",
        }});
        assert!(st.mark_delivery(&m, 1000));
        assert!(!st.mark_delivery(&m, 1001));
        assert!(st.mark_delivery(&m, 1000 + REMOTE_RECONNECT_DELIVERY_TTL_MS + 1));
        // No provider message id: always allowed.
        let m2 = json!({"actor": {"botId": "b1", "provider": "telegram",
            "chatType": "private", "providerUserId": "u1"}});
        assert!(st.mark_delivery(&m2, 1000));
    }

    struct FakeTasks {
        ack: Value,
        last_request: Mutex<Option<Value>>,
    }
    impl TaskServicePort for FakeTasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            Err("none".into())
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn cancel_bot_group_input(&self, _context: &Value, request: &Value) -> Result<Value, String> {
            *self.last_request.lock().unwrap() = Some(request.clone());
            Ok(self.ack.clone())
        }
        fn bot_group_task_block_reason(
            &self,
            _: &Value,
            _: &str,
        ) -> Option<Result<Option<String>, String>> {
            Some(Ok(None))
        }
    }

    struct FakeWs;
    impl WorkspaceRuntimePort for FakeWs {
        fn ensure_storage_migrated(&self) -> Result<(), String> { Ok(()) }
        fn normalize_workspace_ref(&self, r: &Value) -> Result<Value, String> { Ok(r.clone()) }
        fn upgrade_legacy_context(&self, c: &Value) -> Result<Value, String> { Ok(c.clone()) }
        fn list_workspace_refs(&self) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn bind_project(&self, w: &Value) -> Result<Value, String> { Ok(w.clone()) }
        fn build_initialized_draft_options(&self, _: &Value) -> Result<Value, String> { Ok(json!({})) }
        fn build_active_task_draft_options(&self, _: &Value) -> Result<Value, String> { Ok(json!({})) }
        fn resolve_topic(&self, _: &Value, _: &Value) -> Result<Map<String, Value>, String> { Ok(Map::new()) }
        fn normalize_bot_workspace_config(&self, c: &Value, b: &Value, _: &Value) -> Result<Value, String> {
            Ok(json!({"config": c, "bot": b, "user": b}))
        }
    }

    struct Connected;
    impl RemoteConnectivityPort for Connected {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool { true }
    }

    fn group_state_with_input() -> Value {
        json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "group": {
                "chatId": "c1", "enabled": true, "ownerId": "owner",
                "authorizationId": "A", "currentOptions": {},
                "inputs": {"cmd-1": {
                    "taskId": "t1",
                    "source": {"messageId": "src-1", "senderId": "member"},
                }},
            },
        }}})
    }

    #[test]
    fn queue_cancel_owner_cancels_and_marks_reaction() {
        let config = json!({"bots": [{
            "id": "b1", "provider": "feishu", "enabled": true, "providerUserId": "owner",
        }]});
        let (mut o, _, _) = orchestration(config, group_state_with_input());
        let reactions = Arc::new(Mutex::new(vec![]));
        let r = reactions.clone();
        o.update_input_reaction = Some(Arc::new(move |_: &Value, _: &Value, mid: &str, st: &str| {
            r.lock().unwrap().push((mid.to_string(), st.to_string()));
        }));
        let tasks = FakeTasks { ack: json!({"status": "accepted"}), last_request: Mutex::new(None) };
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "feishu", "chatType": "group",
            "chatId": "c1", "providerUserId": "owner", "providerMessageId": "pm-1",
        }});
        let replies = o
            .cancel_group_input(&m, "cmd-1", &FakeWs, &Connected, None, &tasks)
            .unwrap();
        assert!(replies[0]["text"].as_str().unwrap().contains("已取消"));
        let req = tasks.last_request.lock().unwrap().clone().unwrap();
        assert_eq!(req["taskId"], "t1");
        assert_eq!(req["commandId"], "cancel-cmd-1-pm-1");
        assert_eq!(reactions.lock().unwrap().as_slice(), &[("src-1".into(), "cancelled".into())]);
    }

    #[test]
    fn queue_cancel_rejects_other_member_for_member_input() {
        let config = json!({"bots": [{
            "id": "b1", "provider": "feishu", "enabled": true, "providerUserId": "owner",
        }]});
        let (o, _, _) = orchestration(config, group_state_with_input());
        let tasks = FakeTasks { ack: json!({"status": "accepted"}), last_request: Mutex::new(None) };
        // A third member (not owner, not the input's sender) cannot cancel.
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "feishu", "chatType": "group",
            "chatId": "c1", "providerUserId": "third",
        }});
        let replies = o
            .cancel_group_input(&m, "cmd-1", &FakeWs, &Connected, None, &tasks)
            .unwrap();
        assert_eq!(replies[0]["text"], msg("groupOwnerOnly", &[]));
        assert_eq!(replies[0]["callbackToastOnly"], true);
        assert_eq!(replies[0]["mentionedUserIds"], json!(["owner"]));
    }

    #[test]
    fn queue_cancel_stale_topic_card() {
        let mut state = group_state_with_input();
        state["bots"]["[\"b1\",\"c1\"]"]["group"]["threadId"] = json!("t9");
        let config = json!({"bots": [{
            "id": "b1", "provider": "feishu", "enabled": true, "providerUserId": "owner",
        }]});
        let (o, _, _) = orchestration(config, state);
        let tasks = FakeTasks { ack: json!({"status": "accepted"}), last_request: Mutex::new(None) };
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "feishu", "chatType": "group",
            "chatId": "c1", "providerUserId": "owner",
        }});
        let replies = o
            .cancel_group_input(&m, "cmd-1", &FakeWs, &Connected, None, &tasks)
            .unwrap();
        assert!(replies[0]["text"].as_str().unwrap().contains("排队卡已失效"));
        assert_eq!(replies[0]["callbackToastOnly"], true);
    }

    #[test]
    fn bind_flow_rebinds_owner_and_consumes_code() {
        let config = json!({"bots": [{
            "id": "b1", "provider": "telegram", "enabled": true,
            "providerUserId": "old-user", "allowedCommands": {}, "replyMode": "full",
        }]});
        let (o, _, _) = orchestration(config, json!({"bots": {}}));
        let created = o.create_bind_code(Some("b1"), None, None).unwrap();
        let code = created["code"].as_str().unwrap().to_string();
        let m = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "telegram", "chatType": "private",
            "providerUserId": "new-user", "displayName": "New User",
        }});
        let replies = o.handle_bind(&m, &code).unwrap();
        assert!(replies[0]["text"].as_str().unwrap().contains(&msg("bindSuccess", &[])));
        let cfg = o.repo.read_config().unwrap();
        let bot = &cfg["bots"][0];
        assert_eq!(bot["providerUserId"], "new-user");
        assert_eq!(bot["displayName"], "New User");
        assert_eq!(bot["allowedWorkspaces"], json!(["*"]));
        // Code is consumed.
        let replies = o.handle_bind(&m, &code).unwrap();
        assert_eq!(replies[0]["text"], msg("bindCodeInvalid", &[]));
        // Non-private bind is rejected.
        let created = o.create_bind_code(Some("b1"), None, None).unwrap();
        let m2 = json!({"botId": "b1", "actor": {
            "botId": "b1", "provider": "telegram", "chatType": "group",
            "chatId": "c1", "providerUserId": "new-user",
        }});
        let replies = o.handle_bind(&m2, created["code"].as_str().unwrap()).unwrap();
        assert_eq!(replies[0]["text"], msg("bindPrivateOnly", &[]));
    }
}
