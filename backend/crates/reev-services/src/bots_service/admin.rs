//! TS botsService.ts service-object surface (8052-8638): the RPC-facing
//! admin/config/state methods. Channel-runtime touchpoints
//! (telegram/weixin/feishuRuntime.scheduleRefresh, stopWebSocket,
//! stopPolling, syncCommands + botsLogger.warn) sit behind
//! BotChannelRuntimePort with no-op defaults so the hub can wire the real
//! runtimes later without touching this file.

use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex};

use super::commands::{validate_bot_config, GroupInfoPort, TaskServicePort};
use super::context::WorkspaceRuntimePort;
use super::outbound::OutboundService;
use super::typing::AdapterResolver;
use super::BotsOrchestration;
use crate::bots_core::find_bot;
use crate::bots_types::BotConfig;

/// TS BOT_AUTOMATION_DELIVERY_WARNING_TTL_MS.
pub const AUTOMATION_DELIVERY_WARNING_TTL_MS: i64 = 5 * 60_000;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

fn obj_mut(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().unwrap()
}

fn is_feishu(provider: &str) -> bool {
    provider == "feishu" || provider == "lark"
}

/// TS telegram/weixin/feishu channel runtimes + botsLogger: every method is
/// fire-and-forget in the original (void promises, log lines).
pub trait BotChannelRuntimePort: Send + Sync {
    /// TS telegram/weixin/feishuRuntime.scheduleRefresh(savedConfig?).
    fn schedule_refresh(&self, _config: Option<&Value>) {}
    /// TS void telegramRuntime.syncCommands({...bot, enabled: false}).
    fn sync_commands_disabled(&self, _bot: &Value) {}
    /// TS feishuRuntime.stopWebSocket(botId).
    fn stop_feishu_websocket(&self, _bot_id: &str) {}
    /// TS weixinRuntime.stopPolling(botId).
    fn stop_weixin_polling(&self, _bot_id: &str) {}
    /// TS botsLogger.warn.
    fn warn(&self, _message: &str) {}
}

impl BotsOrchestration {
    fn schedule_refresh(&self, config: Option<&Value>) {
        if let Some(rt) = &self.channel_runtime {
            rt.schedule_refresh(config);
        }
    }

    /// The runtime-stop hooks shared by removeBotSecret/deleteBot.
    fn runtime_stop_hooks(&self, bot: &Value) {
        let Some(rt) = &self.channel_runtime else { return };
        let provider = s(bot, "provider").unwrap_or("");
        let bot_id = s(bot, "id").unwrap_or("");
        if provider == "telegram" {
            let mut disabled = bot.clone();
            obj_mut(&mut disabled).insert("enabled".into(), json!(false));
            rt.sync_commands_disabled(&disabled);
        }
        if is_feishu(provider) {
            rt.stop_feishu_websocket(bot_id);
        }
        if provider == "weixin" {
            rt.stop_weixin_polling(bot_id);
        }
    }

    /// TS warnAutomationDeliveryOnce.
    fn warn_automation_delivery_once(&self, target: &Value, reason: &str) {
        let provider = s(target, "provider").unwrap_or("");
        let bot_id = s(target, "botId").unwrap_or("");
        let key = format!("{provider}:{bot_id}:{reason}");
        let now = (self.now)();
        {
            let mut seen = crate::lock_recover(&self.automation_delivery_warnings);
            let previous = seen.get(&key).copied().unwrap_or(0);
            if now - previous < AUTOMATION_DELIVERY_WARNING_TTL_MS {
                return;
            }
            seen.insert(key, now);
        }
        if let Some(rt) = &self.channel_runtime {
            rt.warn(&format!(
                "automation Bot delivery skipped provider={provider} bot={bot_id} reason={reason}"
            ));
        }
    }

    /// TS getStatus (8123).
    pub fn get_status(&self) -> Result<Value, String> {
        let config = self.repo.read_config()?;
        let state = self.repo.read_state()?;
        let bots = config.get("bots").and_then(Value::as_array).cloned().unwrap_or_default();
        let enabled = bots
            .iter()
            .filter(|b| b.get("enabled").and_then(Value::as_bool) == Some(true))
            .count();
        let contexts = state
            .get("bots")
            .and_then(Value::as_object)
            .map(|m| m.len())
            .unwrap_or(0);
        let runtimes = crate::lock_recover(&self.runtime_by_bot_id);
        let bot_runtime: Vec<Value> = bots
            .iter()
            .map(|bot| {
                let id = s(bot, "id").unwrap_or("");
                if let Some(rt) = runtimes.get(id) {
                    return rt.clone();
                }
                let enabled = bot.get("enabled").and_then(Value::as_bool) == Some(true);
                let mut entry = json!({
                    "botId": id,
                    "provider": s(bot, "provider"),
                    "status": if enabled { "idle" } else { "disabled" },
                    "message": if enabled { "Bot is configured." } else { "Bot is disabled." },
                });
                // TS `offset: state.bots[bot.id]?.telegramOffset`: undefined drops the key.
                if let Some(offset) = state.pointer(&format!("/bots/{}/telegramOffset", id.replace('~', "~0").replace('/', "~1"))) {
                    obj_mut(&mut entry).insert("offset".into(), offset.clone());
                }
                entry
            })
            .collect();
        Ok(json!({
            "botsCount": bots.len(),
            "enabledBotsCount": enabled,
            "contextsCount": contexts,
            "botRuntime": bot_runtime,
        }))
    }

    /// TS saveConfig (8159).
    pub fn save_config(&self, config: &Value) -> Result<Value, String> {
        let saved = self.write_bot_config(crate::bots_core::normalize_config_bots(config))?;
        self.schedule_refresh(Some(&saved));
        Ok(saved)
    }

    /// TS saveBot (8169).
    pub fn save_bot(&self, params: &Value, resolve: &AdapterResolver) -> Result<Value, String> {
        let config = self.repo.read_config()?;
        let mut bot = params.get("bot").cloned().unwrap_or(Value::Null);
        if !bot.is_object() {
            return Err("bot is required".to_string());
        }
        let trimmed_id = s(&bot, "id").unwrap_or("").trim().to_string();
        let trimmed_name = s(&bot, "name").unwrap_or("").trim().to_string();
        {
            let b = obj_mut(&mut bot);
            b.insert("id".into(), json!(trimmed_id));
            b.insert("name".into(), json!(trimmed_name));
        }
        if let Some(arr) = bot.get("allowedWorkspaces").and_then(Value::as_array) {
            let raw: Vec<String> = arr.iter().filter_map(Value::as_str).map(str::to_string).collect();
            let normalized = crate::bots_core::normalize_allowed_workspaces(&raw);
            obj_mut(&mut bot).insert(
                "allowedWorkspaces".into(),
                json!(normalized),
            );
        }
        let provider = s(&bot, "provider").unwrap_or("").to_string();
        let commands = crate::bots_core::normalize_command_policy(bot.get("allowedCommands").unwrap_or(&Value::Null));
        let options = crate::bots_core::normalize_current_options(bot.get("currentOptions").unwrap_or(&Value::Null));
        let reply_mode = crate::bots_core::normalize_reply_granularity(&provider, s(&bot, "replyMode"));
        {
            let b = obj_mut(&mut bot);
            b.insert("allowedCommands".into(), commands);
            b.insert("currentOptions".into(), options);
            b.insert("replyMode".into(), json!(reply_mode));
        }
        let bot_id = s(&bot, "id").unwrap_or("").to_string();
        let credential_value = s(params, "credentialValue").map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
        if let Some(value) = &credential_value {
            let key = crate::bots_core::credential_key(&bot_id);
            let save = self
                .credential_save
                .as_ref()
                .ok_or_else(|| "credential service unavailable".to_string())?;
            save(&key, value);
            obj_mut(&mut bot).insert("credentialRef".into(), json!(key));
        }
        if let Some(value) = s(params, "webhookSecretValue").map(str::trim).filter(|v| !v.is_empty()) {
            let key = crate::bots_core::webhook_secret_key(&bot_id);
            let save = self
                .credential_save
                .as_ref()
                .ok_or_else(|| "credential service unavailable".to_string())?;
            save(&key, value);
            obj_mut(&mut bot).insert("webhookSecretRef".into(), json!(key));
        }
        bot = crate::bots_core::normalize_bot_config(&bot);
        if credential_value.is_some() || s(&bot, "name").unwrap_or("").trim().is_empty() {
            let provider = s(&bot, "provider").unwrap_or("").to_string();
            let adapter = resolve(&provider);
            // TS resolveRetryDelaysMs: feishu/lark [0, 800, 1800], others [0];
            // the sync port sleeps in place of the async delay.
            let delays: &[u64] = if is_feishu(&provider) { &[0, 800, 1_800] } else { &[0] };
            let mut resolved_name: Option<String> = None;
            let mut last_error: Option<String> = None;
            if let Some(adapter) = adapter {
                for (i, delay) in delays.iter().enumerate() {
                    if *delay > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(*delay));
                    }
                    let typed: BotConfig = match serde_json::from_value(bot.clone()) {
                        Ok(t) => t,
                        Err(e) => {
                            last_error = Some(e.to_string());
                            if i + 1 == delays.len() {
                                break;
                            }
                            continue;
                        }
                    };
                    match adapter.resolve_name(&typed) {
                        Ok(Some(name)) if !name.trim().is_empty() => {
                            resolved_name = Some(name.trim().to_string());
                            break;
                        }
                        Ok(_) => {}
                        Err(e) => last_error = Some(e.message),
                    }
                }
            }
            if let Some(name) = resolved_name {
                obj_mut(&mut bot).insert("name".into(), json!(name));
            } else if let Some(error) = last_error {
                if let Some(rt) = &self.channel_runtime {
                    rt.warn(&format!("resolve bot name failed bot={bot_id}: {error}"));
                }
            }
        }
        validate_bot_config(&config, &bot)?;
        let mut bots: Vec<Value> = config
            .get("bots")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|item| s(item, "id") != Some(bot_id.as_str()))
            .collect();
        bots.push(bot.clone());
        let mut next = config.clone();
        obj_mut(&mut next).insert("bots".into(), json!(bots));
        let saved = self.write_bot_config(next)?;
        self.schedule_refresh(Some(&saved));
        Ok(bot)
    }

    /// TS removeBotSecret (8228): clearing the secret also clears the bound
    /// identity so the token row returns to the add-token state.
    pub fn remove_bot_secret(&self, bot_id: &str) -> Result<Value, String> {
        let config = self.repo.read_config()?;
        let bot = find_bot(&config, bot_id).ok_or_else(|| format!("Bot not found: {bot_id}"))?;
        self.runtime_stop_hooks(&bot);
        let mut next_bot = obj(&bot);
        for key in ["credentialRef", "webhookSecretRef", "providerUserId", "displayName"] {
            next_bot.remove(key);
        }
        if is_feishu(s(&bot, "provider").unwrap_or("")) {
            next_bot.remove("feishuAppId");
        }
        let next_bot = crate::bots_core::normalize_bot_config(&Value::Object(next_bot));
        let mut next = config.clone();
        let bots: Vec<Value> = config
            .get("bots")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|item| if s(&item, "id") == Some(bot_id) { next_bot.clone() } else { item })
            .collect();
        obj_mut(&mut next).insert("bots".into(), json!(bots));
        let saved = self.write_bot_config(next)?;
        self.repo.update_context(bot_id, &|_| None)?;
        self.schedule_refresh(Some(&saved));
        if let Some(delete) = &self.credential_delete {
            for key in ["credentialRef", "webhookSecretRef"] {
                if let Some(reference) = s(&bot, key) {
                    delete(reference);
                }
            }
        }
        Ok(next_bot)
    }

    /// TS deleteBot (8269). Note: the original schedules the telegram/weixin
    /// refresh with no config argument and skips feishu's here.
    pub fn delete_bot(&self, bot_id: &str) -> Result<(), String> {
        let config = self.repo.read_config()?;
        let bot = find_bot(&config, bot_id);
        if let Some(bot) = &bot {
            self.runtime_stop_hooks(bot);
        }
        let mut next = config.clone();
        let bots: Vec<Value> = config
            .get("bots")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|item| s(&item, "id") != Some(bot_id))
            .collect();
        obj_mut(&mut next).insert("bots".into(), json!(bots));
        self.write_bot_config(next)?;
        self.schedule_refresh(None);
        self.repo.update_context(bot_id, &|_| None)?;
        if let (Some(bot), Some(delete)) = (&bot, &self.credential_delete) {
            for key in ["credentialRef", "webhookSecretRef"] {
                if let Some(reference) = s(bot, key) {
                    delete(reference);
                }
            }
        }
        Ok(())
    }

    /// TS testBot (8295).
    pub fn test_bot(&self, bot_id: &str, resolve: &AdapterResolver) -> Result<Value, String> {
        let config = self.repo.read_config()?;
        let Some(bot) = find_bot(&config, bot_id) else {
            return Ok(json!({"ok": false, "message": "Bot not found."}));
        };
        let provider = s(&bot, "provider").unwrap_or("").to_string();
        let Some(adapter) = resolve(&provider) else {
            return Ok(json!({
                "ok": false,
                "message": format!("{provider} is reserved for a future version."),
                "provider": provider,
            }));
        };
        let typed: BotConfig = serde_json::from_value(bot).map_err(|e| e.to_string())?;
        let result = adapter.test(&typed).map_err(|e| e.message)?;
        let mut out = json!({"ok": result.ok, "message": result.message});
        if let Some(name) = result.name {
            obj_mut(&mut out).insert("name".into(), json!(name));
        }
        obj_mut(&mut out).insert("provider".into(), json!(provider));
        Ok(out)
    }

    /// TS getBotStates (8498): preparation snapshots and delivery projections
    /// are attached over the persisted context values.
    pub fn get_bot_states(&self, outbound: Option<&OutboundService>) -> Result<Value, String> {
        let state = self.repo.read_state()?;
        let bots = state.get("bots").and_then(Value::as_object).cloned().unwrap_or_default();
        let mut out = Vec::with_capacity(bots.len());
        for (key, context) in &bots {
            let mut ctx = context.clone();
            if ctx.get("group").map(Value::is_object) == Some(true) {
                let preparation = crate::lock_recover(&self.topic_preparation).snapshot(key);
                let preparation = serde_json::to_value(preparation).map_err(|e| e.to_string())?;
                let mut group = obj(ctx.get("group").unwrap_or(&Value::Null));
                group.insert("preparation".into(), preparation);
                if let Some(outbound) = outbound {
                    if let Some(sender) = outbound.peek_group_delivery_sender(key) {
                        let deliveries = obj(group.get("deliveries").unwrap_or(&Value::Null));
                        let mut projected = Map::new();
                        for (id, result) in deliveries {
                            projected.insert(id, sender.project(&result));
                        }
                        group.insert("deliveries".into(), Value::Object(projected));
                    }
                }
                obj_mut(&mut ctx).insert("group".into(), Value::Object(group));
            }
            out.push(ctx);
        }
        Ok(json!(out))
    }

    /// TS resetBotState (8634).
    pub fn reset_bot_state(&self, context_key: &str) -> Result<(), String> {
        self.repo.update_context(context_key, &|_| None)?;
        if let Some(reconcile) = &self.reconcile_private {
            reconcile(context_key);
        }
        Ok(())
    }

    /// TS getGroupMemberNames (8334): authorize before and after the provider
    /// lookup; a re-authorization mid-query discards the result.
    pub fn get_group_member_names(&self, params: &Value, resolve: &AdapterResolver) -> Result<Value, String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let chat_id = s(params, "chatId").unwrap_or("");
        let key = super::get_bot_conversation_key(&json!({
            "botId": bot_id, "chatType": "group", "chatId": chat_id,
        }))?;
        let authorize = |key: &str| -> Result<(Value, Value), String> {
            let config = self.repo.read_config()?;
            let bot = find_bot(&config, bot_id);
            let state = self.repo.read_state()?;
            let group = state.pointer(&format!(
                "/bots/{}/group",
                key.replace('~', "~0").replace('/', "~1")
            )).cloned().unwrap_or(Value::Null);
            let authorized = bot.as_ref().and_then(|b| b.get("enabled")).and_then(Value::as_bool) == Some(true)
                && bot.as_ref().and_then(|b| s(b, "providerUserId")).is_some()
                && group.get("enabled").and_then(Value::as_bool) == Some(true)
                && s(&group, "ownerId") == bot.as_ref().and_then(|b| s(b, "providerUserId"));
            if !authorized {
                return Err("Group member names are unavailable for this group".to_string());
            }
            Ok((bot.unwrap(), group))
        };
        let (before_bot, before_group) = authorize(&key)?;
        let provider = s(&before_bot, "provider").unwrap_or("");
        let names = match resolve(provider) {
            Some(adapter) => {
                let typed: BotConfig = serde_json::from_value(before_bot.clone()).map_err(|e| e.to_string())?;
                adapter.get_group_member_names(&typed, chat_id).map_err(|e| e.message)?.unwrap_or_default()
            }
            None => Default::default(),
        };
        let (after_bot, after_group) = authorize(&key)?;
        let changed = s(&before_group, "authorizationId") != s(&after_group, "authorizationId")
            || s(&before_bot, "providerUserId") != s(&after_bot, "providerUserId")
            || s(&before_bot, "credentialRef") != s(&after_bot, "credentialRef")
            || s(&before_bot, "feishuAppId") != s(&after_bot, "feishuAppId")
            || s(&before_bot, "provider") != s(&after_bot, "provider");
        if changed {
            return Err("Group authorization changed while resolving names".to_string());
        }
        let map: Map<String, Value> = names.into_iter().map(|(k, v)| (k, json!(v))).collect();
        Ok(Value::Object(map))
    }

    /// TS reconcileGroupResult (8521).
    pub fn reconcile_group_result(&self, params: &Value, outbound: &OutboundService) -> Result<Value, String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let chat_id = s(params, "chatId").unwrap_or("");
        let delivery_id = s(params, "deliveryId").unwrap_or("");
        let received = params.get("received").and_then(Value::as_bool) == Some(true);
        let key = super::get_bot_conversation_key(&json!({
            "botId": bot_id, "chatType": "group", "chatId": chat_id,
            "threadId": params.get("threadId").cloned().unwrap_or(Value::Null),
        }))?;
        let rejected = || "Saved group result cannot be reconciled in the current state".to_string();
        let reconciled;
        {
            let _write = crate::lock_recover(&self.state_write_lock);
            let config = self.repo.read_config()?;
            let bot = find_bot(&config, bot_id);
            let mut state = self.repo.read_state()?;
            let pointer = format!("/bots/{}", key.replace('~', "~0").replace('/', "~1"));
            let context = state.pointer_mut(&pointer).ok_or_else(rejected)?;
            let group_ok = context
                .get("group")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            let result = group_ok
                .get("deliveries")
                .and_then(|d| d.get(delivery_id))
                .cloned()
                .ok_or_else(rejected)?;
            let in_flight = outbound
                .peek_group_delivery_sender(&key)
                .map(|sender| sender.is_in_flight(delivery_id))
                .unwrap_or(false);
            let valid = bot.as_ref().and_then(|b| b.get("enabled")).and_then(Value::as_bool) == Some(true)
                && group_ok.get("enabled").and_then(Value::as_bool) == Some(true)
                && s(&Value::Object(group_ok.clone()), "ownerId") == bot.as_ref().and_then(|b| s(b, "providerUserId"))
                && s(&result, "taskId") == s(context, "activeTaskId")
                && s(&result, "status") == Some("unknown")
                && !in_flight;
            if !valid {
                return Err(rejected());
            }
            let mut next = obj(&result);
            next.insert("status".into(), json!(if received { "sent" } else { "failed" }));
            next.remove("lastError");
            next.insert("updatedAt".into(), json!((self.now)()));
            let result_id = s(&result, "id").unwrap_or(delivery_id).to_string();
            reconciled = Value::Object(next);
            let group = obj_mut(context.get_mut("group").unwrap());
            let mut deliveries = obj(group.get("deliveries").unwrap_or(&Value::Null));
            deliveries.insert(result_id, reconciled.clone());
            group.insert("deliveries".into(), Value::Object(deliveries));
            self.repo.write_state(state)?;
        }
        // TS `.catch(() => undefined)`: broadcast failures never fail the reconcile.
        if let Some(broadcast) = &self.broadcast {
            let _ = broadcast.send("bots:group-state", json!({"botId": bot_id, "chatId": chat_id}));
        }
        Ok(reconciled)
    }

    /// TS resendGroupResult (8568): feishu/lark only.
    pub fn resend_group_result(&self, params: &Value, outbound: &OutboundService) -> Result<Value, String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let chat_id = s(params, "chatId").unwrap_or("");
        let delivery_id = s(params, "deliveryId").unwrap_or("");
        let config = self.repo.read_config()?;
        let bot = find_bot(&config, bot_id)
            .filter(|b| is_feishu(s(b, "provider").unwrap_or("")))
            .ok_or_else(|| "Group bot unavailable".to_string())?;
        let key = super::get_bot_conversation_key(&json!({
            "botId": bot_id, "chatType": "group", "chatId": chat_id,
            "threadId": params.get("threadId").cloned().unwrap_or(Value::Null),
        }))?;
        let pointer = format!(
            "/bots/{}/group/deliveries/{}",
            key.replace('~', "~0").replace('/', "~1"),
            delivery_id.replace('~', "~0").replace('/', "~1")
        );
        let state = self.repo.read_state()?;
        let result = state.pointer(&pointer).cloned().ok_or_else(|| "Saved group result unavailable".to_string())?;
        let sender = outbound.group_delivery_sender_pub(&bot, chat_id, s(params, "threadId"))?;
        sender.deliver(&result, true)?;
        let state = self.repo.read_state()?;
        Ok(state.pointer(&pointer).cloned().unwrap_or(result))
    }

    /// TS setGroupEnabled (8587): routed through the owner activation flow.
    pub fn set_group_enabled(
        &self,
        params: &Value,
        ws: &dyn WorkspaceRuntimePort,
        group_info: Option<&dyn GroupInfoPort>,
    ) -> Result<(), String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let chat_id = s(params, "chatId").unwrap_or("");
        let enabled = params.get("enabled").and_then(Value::as_bool) == Some(true);
        let config = self.repo.read_config()?;
        let bot = find_bot(&config, bot_id);
        let owner = bot.as_ref().and_then(|b| s(b, "providerUserId")).map(str::to_string);
        let (bot, Some(owner)) = (bot.ok_or_else(|| "Bot owner unavailable".to_string())?, owner) else {
            return Err("Bot owner unavailable".to_string());
        };
        let message = json!({
            "botId": s(&bot, "id").unwrap_or(""),
            "actor": {
                "provider": s(&bot, "provider").unwrap_or(""),
                "botId": s(&bot, "id").unwrap_or(""),
                "chatType": "group",
                "chatId": chat_id,
                "providerUserId": owner,
            },
            "text": if enabled { "/enable" } else { "/disable" },
        });
        self.handle_group_activation(&message, enabled, ws, group_info)?;
        Ok(())
    }

    /// TS retryPrivateDelivery (8605).
    pub fn retry_private_delivery(&self, params: &Value, outbound: &OutboundService) -> Result<(), String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let delivery_id = s(params, "deliveryId").unwrap_or("");
        let unavailable = || "Private delivery is no longer available".to_string();
        {
            let mut map = crate::lock_recover(&self.failed_private_deliveries);
            let Some(failed) = map.get_mut(bot_id) else { return Err(unavailable()) };
            if failed.id != delivery_id || failed.sending {
                return Err(unavailable());
            }
            let config = self.repo.read_config()?;
            let bot = find_bot(&config, bot_id);
            let state = self.repo.read_state()?;
            let context = state.get("bots").and_then(|b| b.get(bot_id)).cloned().unwrap_or(Value::Null);
            let recipient = if bot.as_ref().and_then(|b| s(b, "provider")) == Some("weixin") {
                s(&context, "privateRecipientId")
            } else {
                bot.as_ref().and_then(|b| s(b, "providerUserId"))
            };
            let valid = bot.as_ref().and_then(|b| b.get("enabled")).and_then(Value::as_bool) == Some(true)
                && s(&context, "privateBindingId") == failed.binding_id.as_deref()
                && s(&context, "activeTaskId") == Some(failed.task_id.as_str())
                && recipient == s(&failed.message, "providerUserId");
            if !valid {
                return Err(unavailable());
            }
            failed.sending = true;
        }
        let send_result = (|| {
            let failed = crate::lock_recover(&self.failed_private_deliveries).get(bot_id).cloned();
            let Some(failed) = failed else { return Err(unavailable()) };
            let config = self.repo.read_config()?;
            let bot = find_bot(&config, bot_id).ok_or_else(unavailable)?;
            outbound.send_outbound(&bot, &failed.message, None)
        })();
        let mut map = crate::lock_recover(&self.failed_private_deliveries);
        if let Some(failed) = map.get_mut(bot_id) {
            failed.sending = false;
        }
        send_result?;
        if map.get(bot_id).map(|f| f.id.as_str()) == Some(delivery_id) {
            map.remove(bot_id);
            drop(map);
            // TS setRuntimeStatus({...runtime, deliveryRetryId: undefined,
            // deliveryError: undefined}): the keys drop on the wire.
            let mut runtimes = crate::lock_recover(&self.runtime_by_bot_id);
            if let Some(runtime) = runtimes.get_mut(bot_id) {
                let r = obj_mut(runtime);
                r.remove("deliveryRetryId");
                r.remove("deliveryError");
                r.insert("lastUpdateAt".into(), json!((self.now)()));
            }
        }
        Ok(())
    }

    /// TS watchAutomationRun (8052): automation pushes always pin the
    /// summary_changes granularity; misses warn once per target+reason.
    pub fn watch_automation_run(&self, params: &Value, tasks: &dyn TaskServicePort) -> Result<(), String> {
        let target = params.get("target").cloned().unwrap_or(Value::Null);
        let bot_id = s(&target, "botId").unwrap_or("");
        let config = self.repo.read_config()?;
        let Some(bot) = find_bot(&config, bot_id) else {
            self.warn_automation_delivery_once(&target, "bot_missing");
            return Ok(());
        };
        if bot.get("enabled").and_then(Value::as_bool) != Some(true) {
            self.warn_automation_delivery_once(&target, "bot_disabled");
            return Ok(());
        }
        if s(&bot, "provider") != s(&target, "provider") {
            self.warn_automation_delivery_once(&target, "provider_mismatch");
            return Ok(());
        }
        let chat_type = s(&target, "chatType").unwrap_or("");
        if chat_type == "private" {
            if let Some(reconcile) = &self.reconcile_private {
                reconcile(bot_id);
            }
        }
        let mut conversation_thread_id: Option<Value> = None;
        if chat_type == "group" {
            let key = super::get_bot_conversation_key(&json!({
                "botId": s(&bot, "id").unwrap_or(""),
                "chatType": "group",
                "chatId": s(&target, "providerUserId").unwrap_or(""),
                "threadId": target.get("threadId").cloned().unwrap_or(Value::Null),
            }))?;
            let state = self.repo.read_state()?;
            let entry = state.pointer(&format!("/bots/{}", key.replace('~', "~0").replace('/', "~1"))).cloned().unwrap_or(Value::Null);
            let group = entry.get("group").cloned().unwrap_or(Value::Null);
            let authorized = group.get("enabled").and_then(Value::as_bool) == Some(true)
                && s(&group, "ownerId") == s(&bot, "providerUserId");
            if !authorized {
                self.warn_automation_delivery_once(&target, "group_not_authorized");
                return Ok(());
            }
            conversation_thread_id = Some(group.get("threadId").cloned().unwrap_or(Value::Null));
        }
        let mut actor = json!({
            "provider": s(&target, "provider"),
            "botId": bot_id,
            "providerUserId": s(&target, "providerUserId"),
            "chatType": chat_type,
        });
        {
            let a = obj_mut(&mut actor);
            if let Some(thread) = target.get("threadId") {
                a.insert("threadId".into(), thread.clone());
            }
            if let Some(ct) = &conversation_thread_id {
                a.insert("conversationThreadId".into(), ct.clone());
            }
            if let Some(root) = target.get("rootMessageId") {
                a.insert("rootMessageId".into(), root.clone());
            }
            if chat_type == "group" {
                a.insert("chatId".into(), json!(s(&target, "providerUserId").unwrap_or("")));
            }
        }
        let mut context = json!({
            "botId": s(&bot, "id").unwrap_or(""),
            "workspacePath": s(params, "workspacePath").unwrap_or(""),
            "mode": "task",
            "activeTaskId": s(params, "taskId"),
            "updatedAt": (self.now)(),
        });
        if let Some(identity) = s(params, "workspaceIdentity") {
            obj_mut(&mut context).insert("workspaceIdentity".into(), json!(identity));
        }
        let mut user = bot.clone();
        obj_mut(&mut user).insert("replyMode".into(), json!("summary_changes"));
        let automation = params.get("runId").cloned().unwrap_or(json!(true));
        self.watch_task_stream(tasks, None, None, &bot, &actor, &context, &user, &automation)?;
        Ok(())
    }

    /// TS getTopicDetails (8411).
    pub fn get_topic_details(&self, params: &Value, tasks: &dyn TaskServicePort) -> Result<Value, String> {
        let bot_id = s(params, "botId").unwrap_or("");
        let chat_id = s(params, "chatId").unwrap_or("");
        let task_id = s(params, "taskId").unwrap_or("");
        let key = super::get_bot_conversation_key(&json!({
            "botId": bot_id, "chatType": "group", "chatId": chat_id,
            "threadId": params.get("threadId").cloned().unwrap_or(Value::Null),
        }))?;
        let state = self.repo.read_state()?;
        let context = state.pointer(&format!("/bots/{}", key.replace('~', "~0").replace('/', "~1"))).cloned().unwrap_or(Value::Null);
        let group = context.get("group").cloned().unwrap_or(Value::Null);
        let workspace = group
            .get("taskWorkspaces")
            .and_then(|w| w.get(task_id))
            .filter(|w| w.is_object())
            .cloned()
            .unwrap_or_else(|| context.clone());
        let task_ids = group.get("taskIds").and_then(Value::as_array).cloned().unwrap_or_default();
        let ws_identity = s(&workspace, "workspaceIdentity").map(str::trim).filter(|v| !v.is_empty())
            .or_else(|| s(&workspace, "workspacePath"));
        let params_identity = s(params, "workspaceIdentity").map(str::trim).filter(|v| !v.is_empty())
            .or_else(|| s(params, "workspacePath"));
        if !task_ids.iter().any(|t| t.as_str() == Some(task_id))
            || !workspace.is_object()
            || ws_identity != params_identity
        {
            return Err("Topic task scope mismatch".to_string());
        }
        let config = self.repo.read_config()?;
        let bot = find_bot(&config, bot_id);
        if bot.is_none() || s(&group, "ownerId") != bot.as_ref().and_then(|b| s(b, "providerUserId")) {
            return Err("Topic owner scope mismatch".to_string());
        }
        let batches: Vec<Value> = group
            .get("inputs")
            .and_then(Value::as_object)
            .map(|inputs| {
                inputs
                    .values()
                    .filter(|input| {
                        s(input, "taskId") == Some(task_id) && s(input, "admission") == Some("accepted")
                    })
                    .filter_map(|input| input.pointer("/source/topicContext").cloned())
                    .collect()
            })
            .unwrap_or_default();
        let parent_key = super::get_bot_conversation_key(&json!({
            "botId": bot_id, "chatType": "group", "chatId": chat_id,
        }))?;
        let parent = state.pointer(&format!("/bots/{}", parent_key.replace('~', "~0").replace('/', "~1"))).cloned();
        let summaries = tasks
            .read_bot_topic_summaries(task_id, s(params, "workspacePath").unwrap_or(""), s(params, "workspaceIdentity"))?
            .unwrap_or_default();
        let mut message_ids: Vec<&str> = vec![];
        for batch in &batches {
            if let Some(messages) = batch.get("messages").and_then(Value::as_array) {
                for record in messages {
                    if let Some(id) = s(record, "id") {
                        if !message_ids.contains(&id) {
                            message_ids.push(id);
                        }
                    }
                }
            }
        }
        let has_gap = batches.iter().any(|b| b.get("hasGap").and_then(Value::as_bool) == Some(true));
        let history_enabled = parent
            .and_then(|p| p.pointer("/group/historyEnabled").and_then(Value::as_bool))
            != Some(false);
        Ok(json!({
            "messageCount": message_ids.len(),
            "hasGap": has_gap,
            "historyEnabled": history_enabled,
            "summaries": summaries,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests_support::*;
    use super::*;
    use crate::bots_providers::{BotProviderAdapter, BotProviderTestResult, ProviderError};
    use crate::bots_types::{BotInboundMessage, BotOutboundMessage};

    fn bot(provider: &str) -> Value {
        json!({
            "id": "b1", "provider": provider, "name": "Bot", "enabled": true,
            "providerUserId": "owner-1", "credentialRef": "bot:b1:credential",
        })
    }

    #[derive(Default)]
    struct FakeRuntime {
        refreshed: Mutex<Vec<bool>>,
        stopped_ws: Mutex<Vec<String>>,
        stopped_poll: Mutex<Vec<String>>,
        commands_disabled: Mutex<Vec<String>>,
        warnings: Mutex<Vec<String>>,
    }
    impl BotChannelRuntimePort for FakeRuntime {
        fn schedule_refresh(&self, config: Option<&Value>) {
            self.refreshed.lock().unwrap().push(config.is_some());
        }
        fn sync_commands_disabled(&self, bot: &Value) {
            assert_eq!(bot.get("enabled").and_then(Value::as_bool), Some(false));
            self.commands_disabled.lock().unwrap().push(s(bot, "id").unwrap_or("").to_string());
        }
        fn stop_feishu_websocket(&self, bot_id: &str) {
            self.stopped_ws.lock().unwrap().push(bot_id.to_string());
        }
        fn stop_weixin_polling(&self, bot_id: &str) {
            self.stopped_poll.lock().unwrap().push(bot_id.to_string());
        }
        fn warn(&self, message: &str) {
            self.warnings.lock().unwrap().push(message.to_string());
        }
    }

    struct NameAdapter;
    impl BotProviderAdapter for NameAdapter {
        fn parse_callback(&self, _payload: &Value) -> Vec<BotInboundMessage> {
            vec![]
        }
        fn test(&self, _bot: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
            Ok(BotProviderTestResult { ok: true, message: "ok".into(), name: Some("Bot".into()) })
        }
        fn send(&self, _bot: &BotConfig, _message: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            Ok(None)
        }
        fn resolve_name(&self, _bot: &BotConfig) -> Result<Option<String>, ProviderError> {
            Ok(Some("Resolved Name".into()))
        }
    }

    fn fake_outbound(o: &BotsOrchestration) -> OutboundService {
        struct NoCards;
        impl super::super::delivery::GroupQueueCardStore for NoCards {
            fn read(&self, _key: &str) -> Result<Option<Value>, String> { Ok(None) }
            fn mutate(&self, _key: &str, _update: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> { Ok(None) }
            fn render(&self, _key: &str, _message_id: &str, _status: &str) -> Result<(), String> { Ok(()) }
        }
        OutboundService::new(
            o.repo.clone(),
            Arc::new(|_| None),
            Arc::new(super::super::delivery::GroupDeliveryThrottle::new(Arc::new(|| 0u64))),
            Arc::new(super::super::delivery::GroupQueueCardSync::new(Arc::new(NoCards))),
            None,
            Arc::new(Mutex::new(())),
            Arc::new(|| 0u64),
            Arc::new(|| None),
        )
    }

    fn resolver() -> AdapterResolver {
        Arc::new(|provider: &str| {
            if provider == "telegram" {
                Some(Arc::new(NameAdapter) as Arc<dyn BotProviderAdapter + Send + Sync>)
            } else {
                None
            }
        })
    }

    #[test]
    fn get_status_reports_counts_and_default_runtime() {
        let state = json!({"bots": {"b1": {"telegramOffset": 42}}});
        let (o, _, _) = orchestration(json!({"bots": [bot("telegram"), {"id": "b2", "provider": "weixin", "enabled": false}]}), state);
        let status = o.get_status().unwrap();
        assert_eq!(status["botsCount"], json!(2));
        assert_eq!(status["enabledBotsCount"], json!(1));
        assert_eq!(status["contextsCount"], json!(1));
        let runtimes = status["botRuntime"].as_array().unwrap();
        assert_eq!(runtimes[0]["status"], json!("idle"));
        assert_eq!(runtimes[0]["offset"], json!(42));
        assert_eq!(runtimes[1]["status"], json!("disabled"));
        assert!(runtimes[1].get("offset").is_none(), "undefined offset drops the key");
    }

    #[test]
    fn save_bot_stores_credential_resolves_name_and_refreshes() {
        let (o, repo, _) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let runtime = Arc::new(FakeRuntime::default());
        let mut o = o;
        o.channel_runtime = Some(runtime.clone());
        let saved_credentials: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(vec![]));
        let sc = saved_credentials.clone();
        o.credential_save = Some(Arc::new(move |k: &str, v: &str| sc.lock().unwrap().push((k.to_string(), v.to_string()))));
        let saved = o
            .save_bot(
                &json!({"bot": {"id": " b1 ", "provider": "telegram", "name": "  ", "enabled": true}, "credentialValue": " tok "}),
                &resolver(),
            )
            .unwrap();
        assert_eq!(saved["id"], json!("b1"));
        assert_eq!(saved["name"], json!("Resolved Name"));
        assert_eq!(saved["credentialRef"], json!("bot:b1:credential"));
        assert_eq!(saved_credentials.lock().unwrap().as_slice(), [("bot:b1:credential".to_string(), "tok".to_string())]);
        assert_eq!(o.repo.read_config().unwrap()["bots"].as_array().unwrap().len(), 1);
        assert_eq!(runtime.refreshed.lock().unwrap().as_slice(), [true]);
    }

    #[test]
    fn remove_bot_secret_clears_binding_context_and_credentials() {
        let (o, _, _) = orchestration(
            json!({"bots": [bot("feishu")]}),
            json!({"bots": {"b1": {"activeTaskId": "t1"}}}),
        );
        let runtime = Arc::new(FakeRuntime::default());
        let deleted: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let d = deleted.clone();
        let mut o = o;
        o.channel_runtime = Some(runtime.clone());
        o.credential_delete = Some(Arc::new(move |k: &str| d.lock().unwrap().push(k.to_string())));
        let next = o.remove_bot_secret("b1").unwrap();
        assert!(next.get("credentialRef").is_none());
        assert!(next.get("providerUserId").is_none());
        assert!(next.get("feishuAppId").is_none());
        assert!(o.repo.read_state().unwrap()["bots"].get("b1").is_none());
        assert_eq!(runtime.stopped_ws.lock().unwrap().as_slice(), ["b1"]);
        assert_eq!(deleted.lock().unwrap().as_slice(), ["bot:b1:credential"]);
    }

    #[test]
    fn delete_bot_removes_config_state_and_credentials() {
        let (o, _, _) = orchestration(json!({"bots": [bot("telegram")]}), json!({"bots": {"b1": {}}}));
        let runtime = Arc::new(FakeRuntime::default());
        let mut o = o;
        o.channel_runtime = Some(runtime.clone());
        o.delete_bot("b1").unwrap();
        assert!(o.repo.read_config().unwrap()["bots"].as_array().unwrap().is_empty());
        assert!(o.repo.read_state().unwrap()["bots"].get("b1").is_none());
        assert_eq!(runtime.commands_disabled.lock().unwrap().as_slice(), ["b1"]);
        assert_eq!(runtime.refreshed.lock().unwrap().as_slice(), [false]);
    }

    #[test]
    fn reconcile_group_result_marks_unknown_delivery_and_broadcasts() {
        let key = super::super::get_bot_conversation_key(&json!({
            "botId": "b1", "chatType": "group", "chatId": "gc", "threadId": Value::Null,
        }))
        .unwrap();
        let state = json!({"bots": {key: {
            "botId": "b1", "activeTaskId": "t1",
            "group": {"enabled": true, "ownerId": "owner-1", "deliveries": {
                "d1": {"id": "d1", "taskId": "t1", "status": "unknown", "lastError": "x"},
            }},
        }}});
        let (o, repo, broadcast) = orchestration(json!({"bots": [bot("feishu")]}), state);
        let outbound = fake_outbound(&o);
        let reconciled = o
            .reconcile_group_result(&json!({"botId": "b1", "chatId": "gc", "deliveryId": "d1", "received": true}), &outbound)
            .unwrap();
        assert_eq!(reconciled["status"], json!("sent"));
        assert!(reconciled.get("lastError").is_none());
        assert!(!broadcast_payloads(&broadcast, "bots:group-state").is_empty());
        // A second reconcile now fails: the delivery is no longer unknown.
        assert!(o
            .reconcile_group_result(&json!({"botId": "b1", "chatId": "gc", "deliveryId": "d1", "received": false}), &outbound)
            .is_err());
    }

    #[test]
    fn watch_automation_run_warns_once_and_watches_with_summary_changes() {
        let (o, _, _) = orchestration(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let runtime = Arc::new(FakeRuntime::default());
        let mut o = o;
        o.channel_runtime = Some(runtime.clone());
        o.now = Arc::new(|| 1_700_000_000_000);
        let tasks = super::super::task_stream::terminal_arm_tests::FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        // Unknown bot warns once per reason inside the TTL.
        let params = json!({"target": {"botId": "nope", "provider": "telegram", "providerUserId": "u1", "chatType": "private"}, "workspacePath": "/w", "taskId": "t1"});
        o.watch_automation_run(&params, &tasks).unwrap();
        o.watch_automation_run(&params, &tasks).unwrap();
        assert_eq!(runtime.warnings.lock().unwrap().len(), 1);
        // Happy path: the watch pins summary_changes.
        let params = json!({"target": {"botId": "b1", "provider": "telegram", "providerUserId": "u1", "chatType": "private"}, "workspacePath": "/w", "workspaceIdentity": "ws1", "taskId": "t1", "runId": "r1"});
        o.watch_automation_run(&params, &tasks).unwrap();
        let key = super::super::BotsOrchestration::task_stream_key(
            &json!({"botId": "b1", "workspacePath": "/w", "workspaceIdentity": "ws1", "mode": "task", "activeTaskId": "t1"}),
            &json!({"provider": "telegram", "botId": "b1", "providerUserId": "u1", "chatType": "private"}),
        );
        let entry = o.stream_subscriptions.lock().unwrap().get(&key).cloned().unwrap();
        let watch = entry.test_watch().unwrap();
        assert_eq!(watch.user.get("replyMode").and_then(Value::as_str), Some("summary_changes"));
    }

    #[test]
    fn get_topic_details_counts_unique_messages() {
        let key = super::super::get_bot_conversation_key(&json!({
            "botId": "b1", "chatType": "group", "chatId": "gc", "threadId": Value::Null,
        }))
        .unwrap();
        let state = json!({"bots": {key: {
            "botId": "b1", "workspacePath": "/w", "workspaceIdentity": "ws1",
            "group": {
                "enabled": true, "ownerId": "owner-1", "taskIds": ["t1"], "historyEnabled": false,
                "inputs": {
                    "i1": {"taskId": "t1", "admission": "accepted", "source": {"topicContext": {"hasGap": true, "messages": [{"id": "m1"}, {"id": "m2"}]}}},
                    "i2": {"taskId": "t1", "admission": "accepted", "source": {"topicContext": {"hasGap": false, "messages": [{"id": "m2"}, {"id": "m3"}]}}},
                    "i3": {"taskId": "t9", "admission": "accepted", "source": {"topicContext": {"messages": [{"id": "m9"}]}}},
                },
            },
        }}});
        let (o, _, _) = orchestration(json!({"bots": [bot("feishu")]}), state);
        let tasks = super::super::task_stream::terminal_arm_tests::FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let details = o
            .get_topic_details(&json!({"botId": "b1", "chatId": "gc", "taskId": "t1", "workspacePath": "/w", "workspaceIdentity": "ws1"}), &tasks)
            .unwrap();
        assert_eq!(details["messageCount"], json!(3));
        assert_eq!(details["hasGap"], json!(true));
        assert_eq!(details["historyEnabled"], json!(false));
        assert_eq!(details["summaries"], json!([]));
        // Scope mismatch errors.
        assert!(o
            .get_topic_details(&json!({"botId": "b1", "chatId": "gc", "taskId": "t9", "workspacePath": "/w", "workspaceIdentity": "ws1"}), &tasks)
            .is_err());
    }
}
