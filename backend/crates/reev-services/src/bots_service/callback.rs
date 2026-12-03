//! TS processProviderCallback (botsService.ts 3695-4093): provider webhook
//! verification, payload preparation, per-inbound admission, failure
//! notice rules, and callback acknowledgement. Logging-only payload
//! summaries (summarizeCallbackPayload) are omitted: the hub has no
//! botsLogger; behavior is unchanged.

use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::bots_core::{find_callback_bot, is_feishu_provider, parse_bot_command, BotCommand};
use crate::bots_providers::{constant_time_secret_eq, BotProviderAdapter};
use crate::bots_types::{BotConfig, BotOutboundMessage};

use super::commands::{
    msg, AuthorizedContext, GroupAdminAttention, ReconnectPort, RemoteConnectivityPort,
};
use super::context::WorkspaceRuntimePort;
use super::inbound::{create_outbound, InboundDeliveryDedupe};
use super::outbound::OutboundService;
use super::typing::TypingManager;
use super::{get_bot_conversation_key, obj, BotsOrchestration};

/// TS BOT_PROVIDER_CALLBACK_ACK_TIMEOUT_MS.
pub const BOT_PROVIDER_CALLBACK_ACK_TIMEOUT_MS: u64 = 3_000;

/// BotAdminRequiredError (groupAdminAttention.ts) rides on the String error
/// channel with a structured prefix.
pub const ADMIN_REQUIRED_PREFIX: &str = "BOT_ADMIN_REQUIRED:";

pub fn admin_required_error(reason: &str, message: &str) -> String {
    format!("{ADMIN_REQUIRED_PREFIX}{reason}\u{1f}{message}")
}

fn parse_admin_required(error: &str) -> Option<(&str, &str)> {
    let rest = error.strip_prefix(ADMIN_REQUIRED_PREFIX)?;
    let (reason, message) = rest.split_once('\u{1f}')?;
    Some((reason, message))
}

/// TS isSessionExpiredError.
pub fn is_session_expired_error(error: &str) -> bool {
    let lower = error.to_lowercase();
    for needle in ["session not found:", "session is not active:"] {
        if lower.contains(needle) {
            return true;
        }
    }
    false
}

/// TS formatUserFacingBotError: session ids are not actionable; point at
/// /new instead.
pub fn format_user_facing_bot_error(error: &str) -> String {
    if is_session_expired_error(error) {
        return msg("sessionExpiredNewTaskHint", &[]);
    }
    error.to_string()
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn read_nested_string<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a str> {
    value
        .and_then(|v| v.get(key))
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
}

fn is_record(v: &Value) -> bool {
    v.is_object()
}

/// Transient interaction card registry seam (slice f owns the cards).
pub trait TransientCardPort: Send + Sync {
    fn get(&self, actor_context_key: &str) -> Option<TransientCard>;
    fn delete(&self, actor_context_key: &str);
    /// TS upsertTransientInteractionCard.
    fn upsert(
        &self,
        bot: &Value,
        actor: &Value,
        task_id: &str,
        message: &Value,
    ) -> Result<(), String>;
    /// TS finalizeTransientInteractionCard.
    fn finalize(&self, actor: &Value, message: &Value) -> Result<(), String>;
    /// The adapter half of TS shouldUseTransientInteractionCard: whether the
    /// provider adapter implements create/update transient interaction
    /// cards. Default false, matching a missing TS adapter method.
    fn supports_transient_cards(&self, bot: &Value, user: &Value) -> bool {
        let _ = (bot, user);
        false
    }
}

#[derive(Debug, Clone)]
pub struct TransientCard {
    pub bot: Value,
    pub handle: Value,
    pub task_id: String,
}

pub struct CallbackPorts<'a> {
    pub ws: &'a dyn WorkspaceRuntimePort,
    pub remote: &'a dyn RemoteConnectivityPort,
    pub typing_manager: &'a TypingManager,
    pub outbound: &'a OutboundService,
    pub dedupe: &'a InboundDeliveryDedupe,
    pub admin_attention: &'a GroupAdminAttention,
    pub reconnect: Option<&'a dyn ReconnectPort>,
    pub transient_cards: &'a dyn TransientCardPort,
    pub credential_load: &'a dyn Fn(&str) -> Result<Option<String>, String>,
    pub read_locale: &'a dyn Fn() -> Option<String>,
    /// The full inbound pipeline (dispatch_command today; slice f's
    /// handleMessage flow plugs in behind this closure).
    pub handle_inbound: &'a dyn Fn(&Value) -> Result<Vec<Value>, String>,
}

fn find_bot<'a>(config: &'a Value, id: &str) -> Option<&'a Value> {
    config.get("bots").and_then(Value::as_array).and_then(|bots| {
        bots.iter().find(|b| str_field(b, "id") == Some(id))
    })
}

fn result(ok: bool, replies: Vec<Value>, status: Option<u16>, body: Option<Value>) -> Value {
    let mut out = Map::new();
    out.insert("ok".into(), Value::Bool(ok));
    out.insert("replies".into(), Value::Array(replies));
    if let Some(body) = body {
        out.insert("responseBody".into(), body);
    }
    if let Some(status) = status {
        out.insert("status".into(), Value::from(status));
    }
    Value::Object(out)
}

impl BotsOrchestration {
    /// TS administratorReply.
    pub fn administrator_reply(
        &self,
        actor: &Value,
        owner_id: Option<&str>,
        reason: &str,
        reply: Value,
        attention: &GroupAdminAttention,
    ) -> Value {
        if str_field(actor, "chatType") != Some("group") {
            return reply;
        }
        let mentioned = attention.mention(actor, owner_id, reason).unwrap_or_default();
        let mut out = obj(&reply).clone();
        out.insert(
            "mentionedUserIds".into(),
            Value::Array(mentioned.iter().map(|m| Value::String(m.clone())).collect()),
        );
        out.insert("administratorAttention".into(), Value::Bool(!mentioned.is_empty()));
        Value::Object(out)
    }

    /// TS administratorErrorReply.
    fn administrator_error_reply(
        &self,
        actor: &Value,
        bot: Option<&Value>,
        error: &str,
        reply: Value,
        attention: &GroupAdminAttention,
        locale: Option<&str>,
    ) -> Value {
        let Some((reason, _)) = parse_admin_required(error) else { return reply };
        if bot.is_none() || str_field(actor, "chatType") != Some("group") {
            return reply;
        }
        let hint = if reason == "model" {
            Some(if locale == Some("en-US") {
                "Please check this conversation's model configuration."
            } else {
                "请机器人管理员检查当前会话的模型配置。"
            })
        } else {
            None
        };
        let reply = match hint {
            Some(hint) => {
                let mut r = obj(&reply).clone();
                let text = str_field(&reply, "text").unwrap_or("");
                r.insert("text".into(), Value::String(format!("{text}\n\n{hint}")));
                Value::Object(r)
            }
            None => reply,
        };
        self.administrator_reply(
            actor,
            bot.and_then(|b| str_field(b, "providerUserId")),
            reason,
            reply,
            attention,
        )
    }

    /// TS processProviderCallback.
    pub fn process_provider_callback(
        &self,
        provider: &str,
        payload: &Value,
        adapter: Option<&Arc<dyn BotProviderAdapter + Send + Sync>>,
        ports: &CallbackPorts,
    ) -> Result<Value, String> {
        let Some(adapter) = adapter else {
            return Ok(result(false, vec![], Some(400), None));
        };
        let locale = (ports.read_locale)();
        let _ = &locale; // msg() normalizes to en-US (services bots_messages).
        let config = self.repo.read_config()?;
        let callback_bot = find_callback_bot(&config, provider, payload);
        // Verify the callback before referenced attachments or removal
        // events can cause read/write side effects.
        if let Some(bot) = &callback_bot {
            if is_feishu_provider(provider) && str_field(bot, "webhookSecretRef").is_some() {
                let expected = (ports.credential_load)(
                    str_field(bot, "webhookSecretRef").unwrap_or(""),
                )?;
                let header = payload.get("header").filter(|h| is_record(h));
                let inbound_token = read_nested_string(Some(payload), "token")
                    .or_else(|| read_nested_string(header, "token"));
                // Timing-safe compare (services d28). Known original gap:
                // no replay window — message-id idempotency only; keep parity.
                if expected
                    .as_deref()
                    .is_none_or(|e| !constant_time_secret_eq(e, inbound_token.unwrap_or("")))
                {
                    return Ok(result(
                        false,
                        vec![],
                        Some(401),
                        Some(json!({"error": msg("webhookSecretInvalid", &[])})),
                    ));
                }
            }
        }
        let mut material_payload = payload.clone();
        if let Some(bot) = &callback_bot {
            if is_feishu_provider(provider) && is_record(payload) {
                let event = payload.get("event").filter(|e| is_record(e)).unwrap_or(payload);
                let native = event.get("message").filter(|m| is_record(m)).cloned().unwrap_or(json!({}));
                let chat_id = read_nested_string(Some(&native), "chat_id");
                let thread_id = read_nested_string(Some(&native), "thread_id");
                let topic = match (chat_id, thread_id) {
                    (Some(chat_id), Some(thread_id)) => {
                        let key = get_bot_conversation_key(&json!({
                            "botId": str_field(bot, "id").unwrap_or(""),
                            "provider": provider,
                            "providerUserId": chat_id,
                            "chatType": "group",
                            "chatId": chat_id,
                            "threadId": thread_id,
                        }))?;
                        self.repo
                            .read_state()?
                            .get("bots")
                            .and_then(|b| obj(b).get(&key).cloned())
                    }
                    _ => None,
                };
                // Root references belong to the first input, not the active
                // state; only server records prove acceptance.
                let has_accepted = topic
                    .as_ref()
                    .and_then(|t| t.pointer("/group/inputs"))
                    .and_then(Value::as_object)
                    .is_some_and(|inputs| {
                        inputs
                            .values()
                            .any(|input| input.get("admission").and_then(Value::as_str) == Some("accepted"))
                    });
                let mut p = obj(&material_payload).clone();
                p.insert("zcodeTopicHasAcceptedInput".into(), Value::Bool(has_accepted));
                material_payload = Value::Object(p);
            }
        }
        let prepared_payload = if let Some(bot) = &callback_bot {
            let typed_bot: BotConfig =
                serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
            match adapter.prepare_callback_payload(&typed_bot, &material_payload) {
                Ok(p) => p,
                Err(error) => {
                    let mut p = obj(&material_payload).clone();
                    p.insert(
                        "zcodeCallbackPrepareError".into(),
                        Value::String(error.message.clone()),
                    );
                    Value::Object(p)
                }
            }
        } else {
            material_payload.clone()
        };
        if let Some(error) = read_nested_string(Some(&prepared_payload), "zcodeCallbackPrepareError")
        {
            return Ok(result(
                false,
                vec![],
                Some(401),
                Some(json!({"error": error})),
            ));
        }
        if let Some(bot) = &callback_bot {
            let typed_bot: BotConfig =
                serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
            if let Some(response) =
                adapter.handle_callback_response(&typed_bot, &prepared_payload).map_err(|e| e.message)?
            {
                if let Some(body) = response.response_body {
                    let status = response.status.map(|s| s as u16);
                    return Ok(result(status.unwrap_or(200) < 400, vec![], status, Some(body)));
                }
            }
        }
        if let Some(bot) = &callback_bot {
            if is_feishu_provider(provider)
                && is_record(&prepared_payload)
                && prepared_payload.get("zcodeBotRemoved").and_then(Value::as_bool) == Some(true)
            {
                let event = prepared_payload
                    .get("event")
                    .filter(|e| is_record(e))
                    .unwrap_or(&prepared_payload);
                if let Some(chat_id) = read_nested_string(Some(event), "chat_id") {
                    let key = get_bot_conversation_key(&json!({
                        "botId": str_field(bot, "id").unwrap_or(""),
                        "provider": provider,
                        "providerUserId": chat_id,
                        "chatType": "group",
                        "chatId": chat_id,
                    }))?;
                    let state = self
                        .repo
                        .read_state()?
                        .get("bots")
                        .and_then(|b| obj(b).get(&key).cloned());
                    if let Some(state) = state {
                        if state.get("group").is_some_and(|g| !g.is_null()) {
                            let mut group = obj(state.get("group").unwrap()).clone();
                            group.insert("enabled".into(), Value::Bool(false));
                            group.insert(
                                "authorizationId".into(),
                                Value::String((self.new_uuid)()),
                            );
                            let mut context = obj(&state).clone();
                            context.insert("group".into(), Value::Object(group));
                            self.write_context(&Value::Object(context), true, None)?;
                            if let Some(cancel) = &self.cancel_topic_inputs {
                                cancel(&json!({
                                    "botId": str_field(bot, "id").unwrap_or(""),
                                    "provider": str_field(bot, "provider").unwrap_or(""),
                                    "chatType": "group",
                                    "chatId": chat_id,
                                    "providerUserId": state.pointer("/group/ownerId").cloned().unwrap_or(Value::Null),
                                }));
                            }
                        }
                    }
                }
                return Ok(result(true, vec![], None, None));
            }
        }
        let mut parse_payload = if is_feishu_provider(provider) && is_record(&prepared_payload) {
            let mut p = obj(&prepared_payload).clone();
            p.insert("zcodeProvider".into(), Value::String(provider.to_string()));
            Value::Object(p)
        } else {
            prepared_payload.clone()
        };
        if let Some(bot) = &callback_bot {
            if is_feishu_provider(provider) && is_record(&parse_payload) {
                let event =
                    parse_payload.get("event").filter(|e| is_record(e)).unwrap_or(&parse_payload);
                let card_context = event.get("context").filter(|c| is_record(c));
                let card_chat_id = read_nested_string(card_context, "open_chat_id")
                    .or_else(|| read_nested_string(card_context, "chat_id"));
                if let Some(card_chat_id) = card_chat_id {
                    let key = get_bot_conversation_key(&json!({
                        "botId": str_field(bot, "id").unwrap_or(""),
                        "provider": provider,
                        "providerUserId": card_chat_id,
                        "chatType": "group",
                        "chatId": card_chat_id,
                    }))?;
                    let has_group = self
                        .repo
                        .read_state()?
                        .get("bots")
                        .and_then(|b| obj(b).get(&key).cloned())
                        .is_some_and(|c| c.get("group").is_some_and(|g| !g.is_null()));
                    if has_group {
                        let mut p = obj(&parse_payload).clone();
                        p.insert("zcodeChatType".into(), Value::String("group".into()));
                        parse_payload = Value::Object(p);
                    }
                }
            }
        }
        let parsed = adapter.parse_callback(&parse_payload);
        let mut replies: Vec<Value> = vec![];
        let mut had_business_failure = false;
        let inbound_secret = read_nested_string(Some(&prepared_payload), "webhookSecret");
        for inbound in parsed {
            let inbound_value = serde_json::to_value(&inbound).map_err(|e| e.to_string())?;
            let bot = find_bot(&config, &inbound.bot_id).cloned();
            // Per-inbound webhook secret re-check.
            if let Some(bot) = &bot {
                if str_field(bot, "provider") == Some("webhook")
                    && str_field(bot, "webhookSecretRef").is_some()
                {
                    let expected = (ports.credential_load)(
                        str_field(bot, "webhookSecretRef").unwrap_or(""),
                    )?;
                    if expected.as_deref().is_some_and(|e| {
                        !constant_time_secret_eq(e, inbound_secret.unwrap_or(""))
                    }) {
                        replies.push(create_outbound(
                            &inbound_value["actor"],
                            &msg("webhookSecretInvalid", &[]),
                        ));
                        continue;
                    }
                }
                if is_feishu_provider(str_field(bot, "provider").unwrap_or(""))
                    && str_field(bot, "webhookSecretRef").is_some()
                {
                    let expected = (ports.credential_load)(
                        str_field(bot, "webhookSecretRef").unwrap_or(""),
                    )?;
                    let header = prepared_payload.get("header").filter(|h| is_record(h));
                    let inbound_token = read_nested_string(Some(&prepared_payload), "token")
                        .or_else(|| read_nested_string(header, "token"));
                    if expected.as_deref().is_some_and(|e| {
                        !constant_time_secret_eq(e, inbound_token.unwrap_or(""))
                    }) {
                        replies.push(create_outbound(
                            &inbound_value["actor"],
                            &msg("webhookSecretInvalid", &[]),
                        ));
                        continue;
                    }
                }
            }
            let mut inbound_message = inbound_value;
            if let Some(bot) = &bot {
                if inbound_message.pointer("/actor/displayName").is_none() {
                    let typed_bot: BotConfig =
                        serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
                    let typed_actor: crate::bots_types::BotActor =
                        serde_json::from_value(inbound_message["actor"].clone())
                            .map_err(|e| e.to_string())?;
                    // A missing contacts permission must not block the
                    // message or its binding.
                    if let Ok(Some(name)) =
                        adapter.resolve_actor_display_name(&typed_bot, &typed_actor)
                    {
                        let name = name.trim().to_string();
                        if !name.is_empty() {
                            if let Some(actor) = inbound_message["actor"].as_object_mut() {
                                actor.insert("displayName".into(), Value::String(name));
                            }
                        }
                    }
                }
            }
            if !ports.dedupe.mark(&inbound_message) {
                continue;
            }
            // Provider-verified mention facts survive callback failures and
            // reconnects under the same topic rules.
            let mentioned = inbound_message.get("mentionedBot").and_then(Value::as_bool) == Some(true);
            if let Some(actor) = inbound_message["actor"].as_object_mut() {
                actor.insert("mentionedBot".into(), Value::Bool(mentioned));
            }
            let mut reconnect_starting_reply: Option<Value> = None;
            let mut inbound_business_failure = false;
            let business: Result<Vec<Value>, String> = (|| {
                let command_text = str_field(&inbound_message, "commandText")
                    .or(str_field(&inbound_message, "text"))
                    .unwrap_or("");
                let command = parse_bot_command(command_text);
                if bot.is_some()
                    && str_field(&inbound_message, "senderType") != Some("app")
                    && matches!(command, BotCommand::Reconnect)
                {
                    let bot = bot.as_ref().unwrap();
                    let starting = Arc::new(Mutex::new(None));
                    let s = starting.clone();
                    let actor = inbound_message["actor"].clone();
                    let outbound_svc = ports.outbound;
                    let bot_value = bot.clone();
                    let out = self.handle_reconnect(
                        &inbound_message,
                        ports.ws,
                        ports.remote,
                        None,
                        ports.reconnect,
                        Some(&move |auth: &AuthorizedContext| {
                            let reply = create_outbound(
                                &actor,
                                &msg(
                                    "remoteReconnectStarting",
                                    &[(
                                        "workspacePath",
                                        str_field(&auth.context, "workspacePath").unwrap_or(""),
                                    )],
                                ),
                            );
                            // The "reconnecting" notice must go out before
                            // ensureConnected starts.
                            let _ = outbound_svc.send_outbound(&bot_value, &reply, None);
                            *crate::lock_recover(&s) = Some(reply);
                        }),
                    )?;
                    reconnect_starting_reply = crate::lock_recover(&starting).clone();
                    Ok(out)
                } else {
                    (ports.handle_inbound)(&inbound_message)
                }
            })();
            let mut outbound: Vec<Value>;
            match business {
                Ok(out) => outbound = out,
                Err(error) => {
                    ports.dedupe.release(&inbound_message);
                    had_business_failure = true;
                    inbound_business_failure = true;
                    // TS error.message carries only the message part of a
                    // BotAdminRequiredError; the reason is a property. Our
                    // String encoding must strip the prefix the same way.
                    let user_facing = match parse_admin_required(&error) {
                        Some((_, message)) => message.to_string(),
                        None => format_user_facing_bot_error(&error),
                    };
                    let text = if is_session_expired_error(&error) {
                        user_facing
                    } else {
                        msg("callbackFailed", &[("message", &user_facing)])
                    };
                    let reply = create_outbound(&inbound_message["actor"], &text);
                    outbound = vec![self.administrator_error_reply(
                        &inbound_message["actor"],
                        bot.as_ref(),
                        &error,
                        reply,
                        ports.admin_attention,
                        locale.as_deref(),
                    )];
                }
            }
            if let Some(reply) = reconnect_starting_reply.take() {
                replies.push(reply);
            }
            replies.extend(outbound.iter().cloned());
            if inbound_business_failure {
                // A delivered error notice does not mean the business
                // message was consumed: no callback ACK here (feishu would
                // drop the buttons), and ok=false stops Telegram/weixin
                // cursor commits.
                if let Some(bot) = &bot {
                    for outbound_message in &outbound {
                        let _ = ports.outbound.send_outbound(bot, outbound_message, None);
                    }
                    ports.typing_manager.stop_inbound_typing(bot, &inbound_message["actor"]);
                }
                continue;
            }
            if let Some(bot) = &bot {
                let actor_key = super::selections::get_actor_context_key(&inbound_message["actor"]);
                let transient_card = ports.transient_cards.get(&actor_key);
                let sync_card_action = is_feishu_provider(provider)
                    && is_record(&prepared_payload)
                    && ((prepared_payload
                        .get("zcodeFeishuSynchronousCardAction")
                        .and_then(Value::as_bool)
                        == Some(true)
                        && prepared_payload
                            .pointer("/zcodeFeishuCardResponseState/deferred")
                            .and_then(Value::as_bool)
                            != Some(true)
                        && !outbound.is_empty())
                        || (inbound_message.get("groupCardAction").and_then(Value::as_bool)
                            == Some(true)
                            && outbound
                                .first()
                                .and_then(|o| o.get("callbackToastOnly"))
                                .and_then(Value::as_bool)
                                == Some(true)));
                // Telegram's loading spinner needs a visible result even if
                // the follow-up sendMessage fails.
                let callback_text = outbound
                    .first()
                    .and_then(|o| str_field(o, "text"))
                    .map(str::to_string)
                    .unwrap_or_else(|| msg("received", &[]));
                let skip_ack = sync_card_action
                    || (transient_card.is_some()
                        && outbound.first().and_then(|o| o.get("elicitation")).is_none());
                let mut acknowledge_handled = false;
                if !skip_ack {
                    let typed_bot: BotConfig =
                        serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
                    let typed_outbound: Option<BotOutboundMessage> = outbound
                        .first()
                        .map(|o| serde_json::to_value(o).and_then(serde_json::from_value))
                        .transpose()
                        .map_err(|e: serde_json::Error| e.to_string())?;
                    let adapter = adapter.clone();
                    let payload = prepared_payload.clone();
                    let text = callback_text.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let _ = tx.send(adapter.acknowledge_callback(
                            &typed_bot,
                            &payload,
                            Some(&text),
                            typed_outbound.as_ref(),
                        ));
                    });
                    // The main flow owns its deadline: a hanging credential
                    // or SDK step must not hold the fallback hostage.
                    match rx.recv_timeout(std::time::Duration::from_millis(
                        BOT_PROVIDER_CALLBACK_ACK_TIMEOUT_MS,
                    )) {
                        Ok(Ok(Some(ack))) => acknowledge_handled = ack.handled == Some(true),
                        _ => {}
                    }
                }
                let callback_handled_by_card_update = sync_card_action || acknowledge_handled;
                let administrator_notice = outbound.iter().find(|reply| {
                    reply.get("callbackToastOnly").and_then(Value::as_bool) == Some(true)
                        && reply.get("administratorAttention").and_then(Value::as_bool) == Some(true)
                });
                if callback_handled_by_card_update {
                    if let Some(notice) = administrator_notice {
                        let mut n = obj(notice).clone();
                        n.remove("callbackToastOnly");
                        n.remove("administratorAttention");
                        ports.outbound.send_outbound(bot, &Value::Object(n), None)?;
                    }
                }
                if !sync_card_action && callback_handled_by_card_update {
                    if let Some(card) = &transient_card {
                        if outbound.first().and_then(|o| o.get("elicitation")).is_some() {
                            // card/update can leave the client on the old
                            // question: PATCH the same message id to force
                            // the visible structure. Both writes target the
                            // same card; a failed PATCH must not retry the
                            // whole answer through the external cursor.
                            let _ = ports.transient_cards.upsert(
                                &card.bot,
                                &inbound_message["actor"],
                                &card.task_id,
                                &outbound[0],
                            );
                        }
                    }
                }
                let first = outbound.first().cloned().unwrap_or(Value::Null);
                if callback_handled_by_card_update
                    && transient_card.is_some()
                    && first.get("callbackToastOnly").and_then(Value::as_bool) != Some(true)
                    && first.pointer("/elicitation/status").and_then(Value::as_str)
                        != Some("pending")
                {
                    // card_update_token already made the same message a
                    // read-only terminal: only release the in-memory handle.
                    ports.transient_cards.delete(&actor_key);
                }
                let send_result: Result<(), String> = (|| {
                    for outbound_message in if callback_handled_by_card_update {
                        &[][..]
                    } else {
                        &outbound[..]
                    } {
                        if transient_card.is_some()
                            && outbound_message.get("callbackToastOnly")
                                .and_then(Value::as_bool)
                                != Some(true)
                        {
                            let card = transient_card.as_ref().unwrap();
                            if outbound_message.get("selection").is_some()
                                || outbound_message.pointer("/elicitation/status")
                                    .and_then(Value::as_str)
                                    == Some("pending")
                            {
                                ports.transient_cards.upsert(
                                    bot,
                                    &inbound_message["actor"],
                                    &card.task_id,
                                    outbound_message,
                                )?;
                                continue;
                            }
                            let text = str_field(&inbound_message, "text").unwrap_or("");
                            let approve_deny = {
                                let t = text.trim_start();
                                t == "/approve"
                                    || t.starts_with("/approve ")
                                    || t == "/deny"
                                    || t.starts_with("/deny ")
                            };
                            if outbound_message.get("elicitation").is_some() || approve_deny {
                                ports.transient_cards.finalize(
                                    &inbound_message["actor"],
                                    outbound_message,
                                )?;
                                continue;
                            }
                        }
                        ports.outbound.send_outbound(bot, outbound_message, None)?;
                    }
                    ports.typing_manager.stop_inbound_typing(bot, &inbound_message["actor"]);
                    Ok(())
                })();
                if let Err(error) = send_result {
                    ports.dedupe.release(&inbound_message);
                    return Err(error);
                }
            }
        }
        Ok(result(!had_business_failure, replies, had_business_failure.then_some(503), None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_providers::{
        BotCallbackResponse, BotCardHandle, BotProviderAcknowledgeResult, BotProviderTestResult,
        ProviderError,
    };
    use crate::bots_service::delivery::{
        GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync,
    };
    use crate::bots_service::tests_support::*;
    use crate::bots_types::{BotInboundMessage, BotOutboundMessage};

    fn bot(provider: &str) -> Value {
        json!({
            "id": "b1", "name": "n", "provider": provider, "enabled": true,
            "providerUserId": "owner",
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        })
    }

    fn inbound(text: &str) -> BotInboundMessage {
        serde_json::from_value(json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "owner",
                "chatType": "private", "providerMessageId": "pm-1",
            },
            "text": text,
        }))
        .unwrap()
    }

    #[derive(Default)]
    struct ScriptedAdapter {
        parsed: Mutex<Vec<BotInboundMessage>>,
        parse_calls: Mutex<usize>,
        prep_error: Mutex<Option<String>>,
        callback_response: Mutex<Option<(Option<i64>, Value)>>,
        ack_handled: Mutex<Option<bool>>,
        ack_calls: Mutex<usize>,
        sent: Mutex<Vec<String>>,
    }

    impl BotProviderAdapter for ScriptedAdapter {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> {
            *self.parse_calls.lock().unwrap() += 1;
            self.parsed.lock().unwrap().clone()
        }
        fn test(&self, _: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(
            &self,
            _: &BotConfig,
            message: &BotOutboundMessage,
        ) -> Result<Option<BotCardHandle>, ProviderError> {
            self.sent.lock().unwrap().push(message.text.clone());
            Ok(None)
        }
        fn prepare_callback_payload(
            &self,
            _: &BotConfig,
            payload: &Value,
        ) -> Result<Value, ProviderError> {
            match &*self.prep_error.lock().unwrap() {
                Some(e) => Err(ProviderError::rejected(e.clone(), false)),
                None => Ok(payload.clone()),
            }
        }
        fn handle_callback_response(
            &self,
            _: &BotConfig,
            _: &Value,
        ) -> Result<Option<BotCallbackResponse>, ProviderError> {
            Ok(self
                .callback_response
                .lock()
                .unwrap()
                .clone()
                .map(|(status, body)| BotCallbackResponse {
                    response_body: Some(body),
                    status,
                }))
        }
        fn acknowledge_callback(
            &self,
            _: &BotConfig,
            _: &Value,
            _: Option<&str>,
            _: Option<&BotOutboundMessage>,
        ) -> Result<Option<BotProviderAcknowledgeResult>, ProviderError> {
            *self.ack_calls.lock().unwrap() += 1;
            Ok(self
                .ack_handled
                .lock()
                .unwrap()
                .map(|handled| BotProviderAcknowledgeResult {
                    handled: Some(handled),
                }))
        }
    }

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
            Ok(vec![])
        }
        fn bind_project(&self, w: &Value) -> Result<Value, String> {
            Ok(w.clone())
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
            c: &Value,
            b: &Value,
            _: &Value,
        ) -> Result<Value, String> {
            Ok(json!({"config": c, "bot": b, "user": b}))
        }
    }

    struct Local;
    impl RemoteConnectivityPort for Local {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool {
            false
        }
    }

    #[derive(Default)]
    struct FakeReconnect {
        calls: Mutex<usize>,
    }
    impl ReconnectPort for FakeReconnect {
        fn reconnect(&self, _: &Value) -> Result<(), String> {
            *self.calls.lock().unwrap() += 1;
            Ok(())
        }
    }

    struct NoCards;
    impl TransientCardPort for NoCards {
        fn get(&self, _: &str) -> Option<TransientCard> {
            None
        }
        fn delete(&self, _: &str) {}
        fn upsert(&self, _: &Value, _: &Value, _: &str, _: &Value) -> Result<(), String> {
            Ok(())
        }
        fn finalize(&self, _: &Value, _: &Value) -> Result<(), String> {
            Ok(())
        }
    }

    struct NoopQueueCards;
    impl GroupQueueCardStore for NoopQueueCards {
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

    struct Env {
        orch: BotsOrchestration,
        repo: Arc<FakeRepo>,
        adapter: Arc<ScriptedAdapter>,
        outbound: OutboundService,
        typing: TypingManager,
        dedupe: InboundDeliveryDedupe,
        attention: GroupAdminAttention,
        cards: NoCards,
        ws: FakeWs,
        local: Local,
        inbound_log: Arc<Mutex<Vec<Value>>>,
        cancel_requests: Arc<Mutex<Vec<Value>>>,
    }

    fn env(config: Value, state: Value) -> Env {
        let adapter = Arc::new(ScriptedAdapter::default());
        let (mut orch, repo, broadcast) = orchestration(config, state);
        let resolve: crate::bots_service::typing::AdapterResolver = {
            let a = adapter.clone();
            Arc::new(move |_: &str| Some(a.clone()))
        };
        let outbound = OutboundService::new(
            repo.clone(),
            resolve.clone(),
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(Arc::new(NoopQueueCards))),
            Some(broadcast),
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        let cancel_requests: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
        let cr = cancel_requests.clone();
        orch.cancel_topic_inputs = Some(Arc::new(move |request: &Value| {
            cr.lock().unwrap().push(request.clone());
        }));
        Env {
            orch,
            repo,
            adapter,
            outbound,
            typing: TypingManager::new(resolve),
            dedupe: InboundDeliveryDedupe::new(Arc::new(|| 1_000)),
            attention: GroupAdminAttention::new(),
            cards: NoCards,
            ws: FakeWs,
            local: Local,
            inbound_log: Arc::new(Mutex::new(vec![])),
            cancel_requests,
        }
    }

    fn ok_inbound(log: &Arc<Mutex<Vec<Value>>>) -> impl Fn(&Value) -> Result<Vec<Value>, String> + '_ {
        move |m: &Value| {
            log.lock().unwrap().push(m.clone());
            Ok(vec![create_outbound(&m["actor"], "ok")])
        }
    }

    #[test]
    fn no_adapter_is_a_400() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), None, &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(out["status"], 400);
    }

    #[test]
    fn feishu_secret_mismatch_is_a_401_before_any_side_effect() {
        let mut b = bot("feishu");
        b["webhookSecretRef"] = json!("sec-1");
        let e = env(json!({"bots": [b]}), json!({"bots": {}}));
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(Some("expected".to_string()));
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let wrong = e
            .orch
            .process_provider_callback("feishu", &json!({"token": "wrong"}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(wrong["ok"], false);
        assert_eq!(wrong["status"], 401);
        assert_eq!(
            wrong["responseBody"]["error"],
            "Webhook secret verification failed."
        );
        assert_eq!(*e.adapter.parse_calls.lock().unwrap(), 0);
        // The matching token passes the gate.
        let right = e
            .orch
            .process_provider_callback(
                "feishu",
                &json!({"token": "expected"}),
                Some(&adapter),
                &ports,
            )
            .unwrap();
        assert_eq!(right["ok"], true);
    }

    #[test]
    fn prepare_error_is_a_401_with_the_provider_message() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        *e.adapter.prep_error.lock().unwrap() = Some("bad signature".into());
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(out["status"], 401);
        assert_eq!(out["responseBody"]["error"], "bad signature");
        assert_eq!(*e.adapter.parse_calls.lock().unwrap(), 0);
    }

    #[test]
    fn handle_callback_response_short_circuits_parsing() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        *e.adapter.callback_response.lock().unwrap() =
            Some((Some(200), json!({"challenge": "abc"})));
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], true);
        assert_eq!(out["status"], 200);
        assert_eq!(out["responseBody"]["challenge"], "abc");
        assert_eq!(*e.adapter.parse_calls.lock().unwrap(), 0);
        // A failing challenge status maps to ok=false.
        *e.adapter.callback_response.lock().unwrap() =
            Some((Some(500), json!({"error": "nope"})));
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(out["status"], 500);
    }

    #[test]
    fn zcode_bot_removed_disables_the_group_and_cancels_inputs() {
        let key = "[\"b1\",\"oc_1\"]";
        let state = json!({"bots": {key: {
            "botId": "b1",
            "group": {
                "chatId": "oc_1", "threadId": Value::Null, "enabled": true,
                "ownerId": "owner", "authorizationId": "A",
            },
        }}});
        let e = env(json!({"bots": [bot("feishu")]}), state);
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback(
                "feishu",
                &json!({"zcodeBotRemoved": true, "event": {"chat_id": "oc_1"}}),
                Some(&adapter),
                &ports,
            )
            .unwrap();
        assert_eq!(out["ok"], true);
        assert!(out.get("status").is_none());
        let group = &e.repo.state()["bots"][key]["group"];
        assert_eq!(group["enabled"], false);
        assert_eq!(group["authorizationId"], "uuid-1");
        let cancels = e.cancel_requests.lock().unwrap();
        assert_eq!(cancels.len(), 1);
        assert_eq!(cancels[0]["botId"], "b1");
        assert_eq!(cancels[0]["provider"], "feishu");
        assert_eq!(cancels[0]["chatId"], "oc_1");
        assert_eq!(cancels[0]["chatType"], "group");
    }

    #[test]
    fn duplicate_inbound_delivery_is_skipped() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let m = inbound("hello");
        *e.adapter.parsed.lock().unwrap() = vec![m.clone(), m];
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], true);
        assert_eq!(e.inbound_log.lock().unwrap().len(), 1);
        assert_eq!(out["replies"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn business_failure_sends_notice_without_ack_and_returns_503() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        *e.adapter.parsed.lock().unwrap() = vec![inbound("hello")];
        let inbound_log = e.inbound_log.clone();
        let handle_inbound = move |m: &Value| -> Result<Vec<Value>, String> {
            inbound_log.lock().unwrap().push(m.clone());
            Err("boom".into())
        };
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(out["status"], 503);
        let replies = out["replies"].as_array().unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(
            replies[0]["text"],
            "Failed to process bot callback: boom"
        );
        // The notice went out through the provider, but no callback ACK.
        assert_eq!(
            e.adapter.sent.lock().unwrap().as_slice(),
            &["Failed to process bot callback: boom".to_string()]
        );
        assert_eq!(*e.adapter.ack_calls.lock().unwrap(), 0);
        // The dedupe mark was released: a redelivery is processed again.
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert_eq!(e.inbound_log.lock().unwrap().len(), 2);
    }

    #[test]
    fn session_expired_failure_guides_to_new_task() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        *e.adapter.parsed.lock().unwrap() = vec![inbound("hello")];
        let handle_inbound =
            |_: &Value| -> Result<Vec<Value>, String> { Err("Session not found: abc".into()) };
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        assert!(out["replies"][0]["text"]
            .as_str()
            .unwrap()
            .contains("session has expired"));
    }

    #[test]
    fn group_admin_required_error_mentions_the_owner_with_the_hint() {
        let e = env(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let group_inbound: BotInboundMessage = serde_json::from_value(json!({
            "botId": "b1",
            "actor": {
                "botId": "b1", "provider": "feishu", "providerUserId": "member1",
                "chatType": "group", "chatId": "oc_1", "providerMessageId": "pm-g1",
            },
            "text": "hello",
        }))
        .unwrap();
        *e.adapter.parsed.lock().unwrap() = vec![group_inbound];
        let handle_inbound = |_: &Value| -> Result<Vec<Value>, String> {
            Err(admin_required_error("model", "pick a model"))
        };
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], false);
        let reply = &out["replies"][0];
        // Only the message part is user-facing; the encoding prefix is not.
        assert_eq!(
            reply["text"],
            "Failed to process bot callback: pick a model\n\n请机器人管理员检查当前会话的模型配置。"
        );
        assert_eq!(reply["administratorAttention"], true);
        assert_eq!(reply["mentionedUserIds"], json!(["owner"]));
    }

    #[test]
    fn reconnect_command_sends_the_starting_notice_first() {
        let state = json!({"bots": {"b1": {
            "botId": "b1", "workspacePath": "/w",
            "workspaceIdentity": {"id": "w1"},
        }}});
        let e = env(json!({"bots": [bot("feishu")]}), state);
        let mut m = inbound("/reconnect");
        m.sender_type = Some("user".into());
        *e.adapter.parsed.lock().unwrap() = vec![m];
        let reconnect = FakeReconnect::default();
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(None);
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: Some(&reconnect),
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback("feishu", &json!({}), Some(&adapter), &ports)
            .unwrap();
        assert_eq!(out["ok"], true);
        // The reconnect path handled the message, not the inbound pipeline.
        assert_eq!(e.inbound_log.lock().unwrap().len(), 0);
        assert_eq!(*reconnect.calls.lock().unwrap(), 1);
        let replies = out["replies"].as_array().unwrap();
        assert!(replies[0]["text"]
            .as_str()
            .unwrap()
            .contains("Reconnecting now"));
        // The starting notice was sent to the provider before the result.
        let sent = e.adapter.sent.lock().unwrap();
        assert!(sent[0].contains("Reconnecting now"));
    }

    #[test]
    fn webhook_per_inbound_secret_mismatch_replies_without_processing() {
        let mut b = bot("webhook");
        b["webhookSecretRef"] = json!("sec-1");
        let e = env(json!({"bots": [b]}), json!({"bots": {}}));
        let mut m = inbound("hello");
        m.actor.provider = "webhook".into();
        *e.adapter.parsed.lock().unwrap() = vec![m];
        let handle_inbound = ok_inbound(&e.inbound_log);
        let cred = |_: &str| Ok(Some("expected".to_string()));
        let ports = CallbackPorts {
            ws: &e.ws,
            remote: &e.local,
            typing_manager: &e.typing,
            outbound: &e.outbound,
            dedupe: &e.dedupe,
            admin_attention: &e.attention,
            reconnect: None,
            transient_cards: &e.cards,
            credential_load: &cred,
            read_locale: &|| None,
            handle_inbound: &handle_inbound,
        };
        let adapter: Arc<dyn BotProviderAdapter + Send + Sync> = e.adapter.clone();
        let out = e
            .orch
            .process_provider_callback(
                "webhook",
                &json!({"webhookSecret": "wrong"}),
                Some(&adapter),
                &ports,
            )
            .unwrap();
        // Not a business failure: the callback itself succeeded.
        assert_eq!(out["ok"], true);
        assert!(out.get("status").is_none());
        assert_eq!(e.inbound_log.lock().unwrap().len(), 0);
        assert_eq!(
            out["replies"][0]["text"],
            "Webhook secret verification failed."
        );
    }
}
