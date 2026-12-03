//! Outbound send path (botsService.ts sendOutbound 2972-3106,
//! getGroupDeliverySender 2876-2970, groupCardFor 526-538,
//! updateGroupInputReaction 7008-7065, onDeliveryResult 851-861).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::bots_core::is_feishu_provider;
use crate::bots_providers::{BotProviderAdapter, ProviderError};
use crate::bots_types::{BotConfig, BotOutboundMessage};

use super::delivery::{
    DeliveryError, GroupDeliveryThrottle, GroupQueueCardSync, GroupResultDelivery,
    GroupResultDeliveryStore,
};
use super::typing::AdapterResolver;
use super::{get_bot_conversation_key, obj, BotsRepoPort, BroadcastPort};

pub(crate) fn obj_pub(v: &Value) -> &Map<String, Value> {
    obj(v)
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// TS groupCardFor.
pub fn group_card_for(actor: &Value, context: &Value) -> Value {
    let group = context.get("group").cloned().unwrap_or(Value::Null);
    let g = obj(&group);
    let actor_thread = str_field(actor, "threadId");
    let group_thread = str_field(&group, "threadId");
    let thread_id = actor_thread.or(group_thread);
    let mut card = Map::new();
    card.insert("chatId".into(), g.get("chatId").cloned().unwrap_or(Value::Null));
    card.insert(
        "threadId".into(),
        thread_id.map(|t| Value::String(t.to_string())).unwrap_or(Value::Null),
    );
    card.insert(
        "taskId".into(),
        context.get("activeTaskId").cloned().unwrap_or(Value::Null),
    );
    card.insert(
        "authorizationId".into(),
        g.get("authorizationId").cloned().unwrap_or(Value::Null),
    );
    if thread_id != group_thread {
        card.insert(
            "conversationThreadId".into(),
            group_thread.map(|t| Value::String(t.to_string())).unwrap_or(Value::Null),
        );
    }
    Value::Object(card)
}

/// TS splitFeishuText: services lane's feishu provider export (d23).
pub use crate::bots_feishu_provider::split_feishu_text;

fn sha256_hex(text: &str) -> String {
    use sha2::Digest;
    hex_lower(&sha2::Sha256::digest(text.as_bytes()))
}

/// Queue-card key: JSON.stringify([botId, chatId, taskId, authorizationId,
/// inputId, threadId]) — array holes become null, matching JS.
fn queue_card_key(parts: [Value; 6]) -> String {
    Value::Array(parts.to_vec()).to_string()
}

/// getGroupDeliverySender's repo-backed store (one per conversation key).
struct RepoDeliveryStore {
    repo: Arc<dyn BotsRepoPort>,
    key: String,
    bot_id: String,
    provider: String,
    chat_id: String,
    thread_id: Option<String>,
    resolve: AdapterResolver,
    throttle: Arc<GroupDeliveryThrottle>,
    broadcast: Option<Arc<dyn BroadcastPort>>,
    state_lock: Arc<Mutex<()>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl RepoDeliveryStore {
    fn read_context(&self) -> Result<Option<Value>, String> {
        let state = self.repo.read_state()?;
        Ok(obj(&state)
            .get("bots")
            .and_then(|bots| obj(bots).get(&self.key).cloned()))
    }

    fn find_bot(&self) -> Result<Option<Value>, String> {
        let config = self.repo.read_config()?;
        Ok(obj(&config)
            .get("bots")
            .and_then(Value::as_array)
            .and_then(|bots| {
                bots.iter()
                    .find(|b| str_field(b, "id") == Some(self.bot_id.as_str()))
                    .cloned()
            }))
    }

    /// TS authorized(result).
    fn authorized(&self, result: &Value) -> Result<bool, String> {
        let context = self.read_context()?;
        let current_bot = self.find_bot()?;
        let bot_enabled = current_bot
            .as_ref()
            .and_then(|b| b.get("enabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let app_id_ok = match str_field(result, "appId") {
            None => true,
            Some(app) => {
                current_bot
                    .as_ref()
                    .and_then(|b| str_field(b, "feishuAppId"))
                    == Some(app)
            }
        };
        let group = context.as_ref().and_then(|c| c.get("group")).cloned().unwrap_or(Value::Null);
        let content_parts_ok = if result.get("contentParts").is_some_and(|p| !p.is_null()) {
            let status = group
                .get("inputs")
                .and_then(|i| obj(i).get(str_field(result, "sourceCommandId").unwrap_or("")))
                .and_then(|input| input.pointer("/progress/status"))
                .and_then(Value::as_str)
                .unwrap_or("");
            !["cancelled", "discarded", "stopped"].contains(&status)
        } else {
            true
        };
        let group_enabled =
            group.get("enabled").and_then(Value::as_bool).unwrap_or(false);
        let owner_ok = str_field(&group, "ownerId")
            == current_bot.as_ref().and_then(|b| str_field(b, "providerUserId"))
            && str_field(&group, "ownerId").is_some();
        let task_ok = context
            .as_ref()
            .and_then(|c| str_field(c, "activeTaskId"))
            .map(|t| Some(t) == str_field(result, "taskId"))
            .unwrap_or(false);
        let not_invalidated = group
            .get("deliveries")
            .and_then(|d| obj(d).get(str_field(result, "id").unwrap_or("")))
            .and_then(|d| str_field(d, "status"))
            != Some("invalidated");
        let authorization_ok = match str_field(result, "authorizationId") {
            None => true,
            Some(a) => str_field(&group, "authorizationId") == Some(a),
        };
        Ok(bot_enabled
            && app_id_ok
            && content_parts_ok
            && context.is_some()
            && group_enabled
            && owner_ok
            && task_ok
            && not_invalidated
            && authorization_ok)
    }
}

impl GroupResultDeliveryStore for RepoDeliveryStore {
    fn read(&self, id: &str) -> Result<Option<Value>, String> {
        let context = self.read_context()?;
        Ok(context
            .and_then(|c| {
                obj(&c)
                    .get("group")
                    .and_then(|g| obj(g).get("deliveries").and_then(|d| obj(d).get(id).cloned()))
            }))
    }

    fn write(&self, result: &Value) -> Result<(), String> {
        {
            let _guard = crate::lock_recover(&self.state_lock);
            let mut state = self.repo.read_state()?;
            let id = str_field(result, "id").unwrap_or("").to_string();
            let bots = obj(&state).get("bots").cloned().unwrap_or(Value::Null);
            let mut bots = obj(&bots).clone();
            let Some(context) = bots.get(&self.key).cloned() else { return Ok(()) };
            if context.get("group").is_none_or(Value::is_null) {
                return Ok(());
            }
            let group = context.get("group").cloned().unwrap_or(Value::Null);
            let invalidated = !group.get("enabled").and_then(Value::as_bool).unwrap_or(false)
                || str_field(&context, "activeTaskId") != str_field(result, "taskId")
                || (str_field(result, "authorizationId").is_some()
                    && str_field(&group, "authorizationId") != str_field(result, "authorizationId"))
                || group
                    .get("deliveries")
                    .and_then(|d| obj(d).get(&id))
                    .and_then(|d| str_field(d, "status"))
                    == Some("invalidated");
            let stored = if invalidated {
                let mut r = obj(result).clone();
                r.insert("status".into(), Value::String("invalidated".into()));
                Value::Object(r)
            } else {
                result.clone()
            };
            let mut group = obj(&group).clone();
            let mut deliveries =
                group.get("deliveries").map(|d| obj(d).clone()).unwrap_or_default();
            deliveries.insert(id, stored);
            group.insert("deliveries".into(), Value::Object(deliveries));
            let mut context = obj(&context).clone();
            context.insert("group".into(), Value::Object(group));
            bots.insert(self.key.clone(), Value::Object(context));
            let mut root = obj(&state).clone();
            root.insert("bots".into(), Value::Object(bots));
            state = Value::Object(root);
            self.repo.write_state(state)?;
        }
        if let Some(broadcast) = &self.broadcast {
            broadcast.send(
                "bots:group-state",
                json!({"botId": self.bot_id, "chatId": self.chat_id}),
            );
        }
        Ok(())
    }

    fn authorized(&self, result: &Value) -> Result<bool, String> {
        RepoDeliveryStore::authorized(self, result)
    }

    fn send(&self, result: &Value) -> Result<Option<String>, DeliveryError> {
        self.throttle.wait_turn(&format!("{}:{}", self.provider, self.chat_id));
        if !self.authorized(result).map_err(DeliveryError::plain)? {
            return Err(DeliveryError::rejected("Group delivery authorization changed", false));
        }
        let current_bot =
            self.find_bot().map_err(DeliveryError::plain)?.ok_or_else(|| {
                DeliveryError::rejected("Bot provider unavailable", false)
            })?;
        if result.get("contentParts").is_some_and(|p| !p.is_null())
            && (str_field(&current_bot, "provider") != Some(self.provider.as_str())
                || str_field(&current_bot, "feishuAppId") != str_field(result, "appId"))
        {
            return Err(DeliveryError::rejected("Channel reply application changed", false));
        }
        let adapter = (self.resolve)(&self.provider)
            .ok_or_else(|| DeliveryError::rejected("Bot provider unavailable", false))?;
        let bot: BotConfig = serde_json::from_value(current_bot)
            .map_err(|e| DeliveryError::plain(e.to_string()))?;
        let root_message_id = match str_field(result, "rootMessageId") {
            Some(r) => Some(Value::String(r.to_string())),
            None => self
                .read_context()
                .map_err(DeliveryError::plain)?
                .and_then(|c| c.pointer("/group/rootMessageId").cloned()),
        };
        let mut message = Map::new();
        message.insert("botId".into(), Value::String(self.bot_id.clone()));
        message.insert("provider".into(), Value::String(self.provider.clone()));
        message.insert("providerUserId".into(), Value::String(self.chat_id.clone()));
        for key in ["text", "deliveryId", "replyToMessageId", "mentionedUserIds", "contentParts", "trace"] {
            if let Some(v) = obj(result).get(key) {
                message.insert(key.into(), v.clone());
            }
        }
        message.insert(
            "threadId".into(),
            str_field(result, "threadId")
                .map(|t| Value::String(t.to_string()))
                .or_else(|| self.thread_id.clone().map(Value::String))
                .unwrap_or(Value::Null),
        );
        if let Some(root) = root_message_id {
            message.insert("rootMessageId".into(), root);
        }
        let outbound: BotOutboundMessage = serde_json::from_value(Value::Object(message))
            .map_err(|e| DeliveryError::plain(e.to_string()))?;
        match adapter.send(&bot, &outbound) {
            Ok(handle) => Ok(handle.map(|h| h.provider_message_id)),
            Err(error) => Err(if error.delivery_rejected {
                let mut e =
                    DeliveryError::rejected(error.message, error.delivery_reply_unavailable);
                e.retry_after_ms = error.retry_after.map(|s| (s * 1000.0) as u64);
                e
            } else {
                DeliveryError::plain(error.message)
            }),
        }
    }

    fn on_settled(&self) -> Result<(), String> {
        if let Some(broadcast) = &self.broadcast {
            broadcast.send(
                "bots:group-state",
                json!({"botId": self.bot_id, "chatId": self.chat_id}),
            );
        }
        Ok(())
    }
}

/// The outbound orchestration unit: sendOutbound + group delivery senders +
/// queue card reactions.
pub struct OutboundService {
    repo: Arc<dyn BotsRepoPort>,
    resolve: AdapterResolver,
    throttle: Arc<GroupDeliveryThrottle>,
    queue_cards: Arc<GroupQueueCardSync>,
    broadcast: Option<Arc<dyn BroadcastPort>>,
    state_lock: Arc<Mutex<()>>,
    senders: Mutex<HashMap<String, Arc<GroupResultDelivery>>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    /// credentialService.load for weixin context tokens.
    credential_load: Option<Arc<dyn Fn(&str) -> Result<Option<String>, String> + Send + Sync>>,
    /// TS onDeliveryResult (runtime deliveryError projection).
    delivery_result: Option<Arc<dyn Fn(&Value, Option<String>) + Send + Sync>>,
    read_locale: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

impl OutboundService {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        repo: Arc<dyn BotsRepoPort>,
        resolve: AdapterResolver,
        throttle: Arc<GroupDeliveryThrottle>,
        queue_cards: Arc<GroupQueueCardSync>,
        broadcast: Option<Arc<dyn BroadcastPort>>,
        state_lock: Arc<Mutex<()>>,
        now: Arc<dyn Fn() -> u64 + Send + Sync>,
        read_locale: Arc<dyn Fn() -> Option<String> + Send + Sync>,
    ) -> Self {
        Self {
            repo,
            resolve,
            throttle,
            queue_cards,
            broadcast,
            state_lock,
            senders: Mutex::new(HashMap::new()),
            now,
            credential_load: None,
            delivery_result: None,
            read_locale,
        }
    }

    pub fn set_credential_load(
        &mut self,
        load: Arc<dyn Fn(&str) -> Result<Option<String>, String> + Send + Sync>,
    ) {
        self.credential_load = Some(load);
    }

    pub(crate) fn repo(&self) -> &Arc<dyn BotsRepoPort> {
        &self.repo
    }

    pub(crate) fn now_ms(&self) -> u64 {
        (self.now)()
    }

    pub(crate) fn group_delivery_sender_pub(
        &self,
        bot: &Value,
        chat_id: &str,
        thread_id: Option<&str>,
    ) -> Result<Arc<GroupResultDelivery>, String> {
        self.group_delivery_sender(bot, chat_id, thread_id)
    }

    /// deps.listMembers: provider member directory (feishu/lark).
    pub(crate) fn list_group_members(
        &self,
        bot: &Value,
        chat_id: &str,
    ) -> Result<Option<std::collections::BTreeMap<String, String>>, String> {
        let provider = str_field(bot, "provider").unwrap_or("");
        let Some(adapter) = (self.resolve)(provider) else { return Ok(None) };
        let typed: BotConfig = serde_json::from_value(bot.clone()).map_err(|e| e.to_string())?;
        adapter
            .get_group_member_names(&typed, chat_id)
            .map_err(|e| e.message)
    }

    pub fn set_delivery_result(
        &mut self,
        hook: Arc<dyn Fn(&Value, Option<String>) + Send + Sync>,
    ) {
        self.delivery_result = Some(hook);
    }

    /// Cache-only lookup (TS groupDeliverySenders.get(key)): never creates.
    pub(crate) fn peek_group_delivery_sender(&self, key: &str) -> Option<Arc<GroupResultDelivery>> {
        crate::lock_recover(&self.senders).get(key).cloned()
    }

    /// TS getGroupDeliverySender (cached per conversation key).
    fn group_delivery_sender(
        &self,
        bot: &Value,
        chat_id: &str,
        thread_id: Option<&str>,
    ) -> Result<Arc<GroupResultDelivery>, String> {
        let actor = json!({
            "botId": str_field(bot, "id").unwrap_or(""),
            "provider": str_field(bot, "provider").unwrap_or(""),
            "botId2": Value::Null,
            "providerUserId": chat_id,
            "chatType": "group",
            "chatId": chat_id,
            "threadId": thread_id,
        });
        let mut actor = obj(&actor).clone();
        actor.remove("botId2");
        actor.remove("threadId");
        if let Some(t) = thread_id {
            actor.insert("threadId".into(), Value::String(t.to_string()));
        }
        let key = get_bot_conversation_key(&Value::Object(actor))?;
        if let Some(existing) = crate::lock_recover(&self.senders).get(&key) {
            return Ok(existing.clone());
        }
        let store = Arc::new(RepoDeliveryStore {
            repo: self.repo.clone(),
            key: key.clone(),
            bot_id: str_field(bot, "id").unwrap_or("").to_string(),
            provider: str_field(bot, "provider").unwrap_or("").to_string(),
            chat_id: chat_id.to_string(),
            thread_id: thread_id.map(str::to_string),
            resolve: self.resolve.clone(),
            throttle: self.throttle.clone(),
            broadcast: self.broadcast.clone(),
            state_lock: self.state_lock.clone(),
            now: self.now.clone(),
        });
        let delivery = Arc::new(GroupResultDelivery::new(store, self.now.clone()));
        crate::lock_recover(&self.senders).insert(key, delivery.clone());
        Ok(delivery)
    }

    /// TS sendOutbound. `authorize` re-checks scheduled-send authorization
    /// after the throttle wait.
    pub fn send_outbound(
        &self,
        bot: &Value,
        message: &Value,
        authorize: Option<&dyn Fn() -> Result<bool, String>>,
    ) -> Result<(), String> {
        let provider = str_field(bot, "provider").unwrap_or("");
        let provider_user_id = str_field(message, "providerUserId").unwrap_or("");
        // conversationThreadId key presence is significant: present-null
        // clears, absent falls back to threadId.
        let conversation_thread_id: Option<Option<String>> =
            if let Some(v) = obj(message).get("conversationThreadId") {
                Some(v.as_str().map(str::to_string))
            } else {
                str_field(message, "threadId").map(|t| Some(t.to_string()))
            };
        let group_task_id = str_field(message, "groupTaskId");
        let delivery_id = str_field(message, "deliveryId");
        if is_feishu_provider(provider) && group_task_id.is_some() && delivery_id.is_some() {
            let task_id = group_task_id.unwrap_or("");
            let delivery_id = delivery_id.unwrap_or("");
            let parts = split_feishu_text(str_field(message, "text").unwrap_or(""));
            let key_actor = json!({
                "botId": str_field(bot, "id").unwrap_or(""),
                "provider": provider,
                "providerUserId": provider_user_id,
                "chatType": "group",
                "chatId": provider_user_id,
                "threadId": str_field(message, "threadId"),
                "conversationThreadId": obj(message).get("conversationThreadId").cloned().unwrap_or(Value::Null),
            });
            let key = get_bot_conversation_key(&key_actor).unwrap_or_default();
            let group = self
                .repo
                .read_state()?
                .get("bots")
                .and_then(|b| obj(b).get(&key).and_then(|c| obj(c).get("group").cloned()));
            let authorization_id = message
                .pointer("/groupCard/authorizationId")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| {
                    group
                        .as_ref()
                        .and_then(|g| g.get("authorizationId").and_then(Value::as_str).map(str::to_string))
                });
            let sender = self.group_delivery_sender(
                bot,
                provider_user_id,
                conversation_thread_id.flatten().as_deref(),
            )?;
            for (index, text) in parts.iter().enumerate() {
                let id = sha256_hex(&format!("{delivery_id}:{index}"));
                let mut result = Map::new();
                if let Some(a) = &authorization_id {
                    result.insert("authorizationId".into(), Value::String(a.clone()));
                }
                result.insert("id".into(), Value::String(id));
                result.insert("taskId".into(), Value::String(task_id.to_string()));
                if let Some(s) = str_field(message, "groupSourceCommandId") {
                    result.insert("sourceCommandId".into(), Value::String(s.to_string()));
                }
                result.insert("text".into(), Value::String(text.clone()));
                if let Some(r) = str_field(message, "replyToMessageId") {
                    result.insert("replyToMessageId".into(), Value::String(r.to_string()));
                }
                if index == 0 {
                    if let Some(m) = message.get("mentionedUserIds") {
                        result.insert("mentionedUserIds".into(), m.clone());
                    }
                }
                for key in ["threadId", "rootMessageId"] {
                    if let Some(v) = obj(message).get(key) {
                        result.insert(key.into(), v.clone());
                    }
                }
                result.insert("status".into(), Value::String("pending".into()));
                result.insert("updatedAt".into(), Value::from((self.now)()));
                sender.deliver(&Value::Object(result), false)?;
            }
            return Ok(());
        }
        if is_feishu_provider(provider) && provider_user_id.starts_with("oc_") {
            self.throttle.wait_turn(&format!("{provider}:{provider_user_id}"));
        }
        // Scheduled sends use the same pinned group target; re-check after
        // waiting for the slot.
        if let Some(authorize) = authorize {
            if !authorize()? {
                return Ok(());
            }
        }
        if is_feishu_provider(provider) && group_task_id.is_some() {
            let task_id = group_task_id.unwrap_or("");
            let key_actor = json!({
                "botId": str_field(bot, "id").unwrap_or(""),
                "provider": provider,
                "providerUserId": provider_user_id,
                "chatType": "group",
                "chatId": provider_user_id,
                "threadId": str_field(message, "threadId"),
                "conversationThreadId": obj(message).get("conversationThreadId").cloned().unwrap_or(Value::Null),
            });
            let key = get_bot_conversation_key(&key_actor).unwrap_or_default();
            let context = self
                .repo
                .read_state()?
                .get("bots")
                .and_then(|b| obj(b).get(&key).cloned());
            let group = context.as_ref().and_then(|c| c.get("group")).cloned();
            let config = self.repo.read_config()?;
            let current_bot = config
                .get("bots")
                .and_then(Value::as_array)
                .and_then(|bots| {
                    bots.iter()
                        .find(|b| str_field(b, "id") == str_field(bot, "id"))
                        .cloned()
                });
            let bot_enabled = current_bot
                .as_ref()
                .and_then(|b| b.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let group_enabled = group
                .as_ref()
                .and_then(|g| g.get("enabled"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let owner_ok = group
                .as_ref()
                .and_then(|g| g.get("ownerId"))
                .and_then(Value::as_str)
                == current_bot
                    .as_ref()
                    .and_then(|b| b.get("providerUserId"))
                    .and_then(Value::as_str);
            let task_ok = context
                .as_ref()
                .and_then(|c| c.get("activeTaskId"))
                .and_then(Value::as_str)
                == Some(task_id);
            if !bot_enabled || !group_enabled || !owner_ok || !task_ok {
                return Ok(());
            }
        }
        let Some(adapter) = (self.resolve)(provider) else { return Ok(()) };
        let mut message = message.clone();
        if provider == "weixin" {
            if let Some(load) = &self.credential_load {
                let key = super::weixin_context_key(bot, provider_user_id);
                if let Some(token) = load(&key)? {
                    obj_mut_insert(&mut message, "providerContextToken", Value::String(token));
                }
            }
        }
        let typed_bot: BotConfig = serde_json::from_value(bot.clone())
            .map_err(|e| format!("bot config conversion: {e}"))?;
        let typed_message: BotOutboundMessage = serde_json::from_value(message.clone())
            .map_err(|e| format!("outbound message conversion: {e}"))?;
        let handle = match adapter.send(&typed_bot, &typed_message) {
            Ok(handle) => {
                if let Some(hook) = &self.delivery_result {
                    hook(bot, None);
                }
                handle
            }
            Err(error) => {
                let detail = error.message.clone();
                let detail = if provider == "weixin" {
                    let locale = (self.read_locale)();
                    if locale.as_deref() == Some("en-US") {
                        format!("{detail}. Send a message to the bot in Weixin, then retry.")
                    } else {
                        format!("{detail}。请在微信给机器人发一条消息后重试。")
                    }
                } else {
                    detail
                };
                if let Some(hook) = &self.delivery_result {
                    hook(bot, Some(detail));
                }
                return Err(error.message.into());
            }
        };
        // queue.cancel selection cards: bind the card message id so the
        // queue card catches up with its real anchor.
        if message.pointer("/selection/action").and_then(Value::as_str) == Some("queue.cancel")
            && message.get("groupSourceCommandId").is_some()
            && message.pointer("/groupCard/taskId").is_some()
        {
            if let Some(handle) = handle {
                let card = message.get("groupCard").cloned().unwrap_or(Value::Null);
                let thread_part = match obj(&card).get("conversationThreadId") {
                    Some(v) => v.clone(),
                    None => card.get("threadId").cloned().unwrap_or(Value::Null),
                };
                let key = queue_card_key([
                    Value::String(str_field(bot, "id").unwrap_or("").to_string()),
                    card.get("chatId").cloned().unwrap_or(Value::Null),
                    card.get("taskId").cloned().unwrap_or(Value::Null),
                    card.get("authorizationId").cloned().unwrap_or(Value::Null),
                    message.get("groupSourceCommandId").cloned().unwrap_or(Value::Null),
                    thread_part,
                ]);
                // TS logs and swallows catch-up failures.
                let _ = self.queue_cards.attach(&key, &handle.provider_message_id);
            }
        }
        Ok(())
    }

    /// TS startTaskStream's queue-card restore: a persisted card status can
    /// lag the input status across a restart; push the input status into the
    /// queue card. Failures only log in TS (botsLogger.warn).
    pub fn restore_group_queue_card_state(
        &self,
        bot: &Value,
        group: &Value,
        active_task_id: &str,
        input_id: &str,
        status: &str,
    ) {
        let key = queue_card_key([
            Value::String(str_field(bot, "id").unwrap_or("").to_string()),
            group.get("chatId").cloned().unwrap_or(Value::Null),
            Value::String(active_task_id.to_string()),
            group.get("authorizationId").cloned().unwrap_or(Value::Null),
            Value::String(input_id.to_string()),
            group.get("threadId").cloned().unwrap_or(Value::Null),
        ]);
        let _ = self.queue_cards.update(&key, status);
    }

    /// TS updateGroupInputReaction: reaction updates are status projections;
    /// platform failures never fail an accepted input or trigger a rerun.
    pub fn update_group_input_reaction(
        &self,
        bot: &Value,
        context: &Value,
        message_id: Option<&str>,
        state: &str,
    ) {
        let Some(message_id) = message_id else { return };
        let result: Result<(), String> = (|| {
            let group = context.get("group").cloned().unwrap_or(Value::Null);
            let entry = group
                .get("inputs")
                .and_then(Value::as_object)
                .and_then(|inputs| {
                    inputs
                        .iter()
                        .find(|(_, input)| {
                            input.pointer("/source/messageId").and_then(Value::as_str)
                                == Some(message_id)
                        })
                        .map(|(id, input)| (id.clone(), input.clone()))
                });
            let input_id = entry.as_ref().map(|(id, _)| id.clone());
            if let (Some(input_id), false) = (&input_id, group.is_null()) {
                let key = queue_card_key([
                    Value::String(str_field(bot, "id").unwrap_or("").to_string()),
                    group.get("chatId").cloned().unwrap_or(Value::Null),
                    context.get("activeTaskId").cloned().unwrap_or(Value::Null),
                    group.get("authorizationId").cloned().unwrap_or(Value::Null),
                    Value::String(input_id.clone()),
                    group.get("threadId").cloned().unwrap_or(Value::Null),
                ]);
                let _ = self.queue_cards.update(&key, state);
            }
            // A CLI terminal state can land before the admission ACK; the
            // reaction uses the persisted monotonic state.
            let mut state = state.to_string();
            if let Some(input_id) = &input_id {
                let key = super::get_bot_state_key(context)?;
                let latest = self.repo.read_state()?;
                if let Some(persisted) = latest
                    .get("bots")
                    .and_then(|b| obj(b).get(&key))
                    .and_then(|c| {
                        c.pointer(&format!(
                            "/group/inputs/{}/progress/status",
                            input_id.replace('/', "~1")
                        ))
                    })
                    .and_then(Value::as_str)
                {
                    state = persisted.to_string();
                }
            }
            // Batched inputs merge execution only; reactions belong to each
            // original message.
            let message_ids: Vec<String> = entry
                .as_ref()
                .and_then(|(_, input)| {
                    input.pointer("/source/messages").and_then(Value::as_array).map(|ms| {
                        ms.iter()
                            .filter_map(|m| m.get("messageId").and_then(Value::as_str).map(str::to_string))
                            .collect()
                    })
                })
                .filter(|ids: &Vec<String>| !ids.is_empty())
                .unwrap_or_else(|| vec![message_id.to_string()]);
            let adapter_state = if state == "stopped" || state == "discarded" {
                "cancelled"
            } else {
                &state
            };
            let typed_bot: BotConfig = serde_json::from_value(bot.clone())
                .map_err(|e| format!("bot config conversion: {e}"))?;
            if let Some(adapter) = (self.resolve)(str_field(bot, "provider").unwrap_or("")) {
                for original_id in message_ids {
                    let _ = adapter.update_input_reaction(&typed_bot, &original_id, adapter_state);
                }
            }
            Ok(())
        })();
        let _ = result;
    }
}

fn obj_mut_insert(target: &mut Value, key: &str, value: Value) {
    if let Some(map) = target.as_object_mut() {
        map.insert(key.to_string(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;
    use crate::bots_service::delivery::GroupQueueCardStore;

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

    #[test]
    fn group_card_for_marks_cross_thread_replies() {
        let actor = json!({"threadId": "t-other"});
        let context = json!({
            "activeTaskId": "task-1",
            "group": {"chatId": "oc_1", "threadId": "t1", "authorizationId": "A"},
        });
        let card = group_card_for(&actor, &context);
        assert_eq!(card["chatId"], "oc_1");
        assert_eq!(card["threadId"], "t-other");
        assert_eq!(card["conversationThreadId"], "t1");
        // Same thread: no conversationThreadId key at all.
        let same = group_card_for(&json!({"threadId": "t1"}), &context);
        assert!(same.get("conversationThreadId").is_none());
        // Actor without a thread inherits the group thread.
        let none = group_card_for(&json!({}), &context);
        assert_eq!(none["threadId"], "t1");
        assert!(none.get("conversationThreadId").is_none());
    }

    #[test]
    fn split_feishu_text_chunks_at_1900_utf16_units() {
        assert_eq!(split_feishu_text(""), vec!["".to_string()]);
        let short = "hello";
        assert_eq!(split_feishu_text(short), vec!["hello".to_string()]);
        let long = "x".repeat(4000);
        let chunks = split_feishu_text(&long);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].len(), 1900);
        assert_eq!(chunks[2].len(), 200);
        // JS slices UTF-16 units and can split a surrogate pair; the
        // services export mirrors that with from_utf16_lossy.
        let astral = "\u{1F600}".repeat(950); // exactly 1900 units
        let mut s = astral.clone();
        s.push('\u{1F600}');
        let chunks = split_feishu_text(&s);
        assert_eq!(chunks.len(), 2);
    }

    struct RecordingAdapter {
        sent: Mutex<Vec<(String, String)>>,
        reactions: Mutex<Vec<(String, String)>>,
        fail: Option<ProviderError>,
    }
    impl BotProviderAdapter for RecordingAdapter {
        fn parse_callback(&self, _: &Value) -> Vec<crate::bots_types::BotInboundMessage> {
            vec![]
        }
        fn test(
            &self,
            _: &BotConfig,
        ) -> Result<crate::bots_providers::BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(
            &self,
            bot: &BotConfig,
            message: &BotOutboundMessage,
        ) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            if let Some(e) = &self.fail {
                return Err(e.clone());
            }
            self.sent
                .lock()
                .unwrap()
                .push((bot.id.clone(), message.text.clone()));
            Ok(Some(crate::bots_providers::BotCardHandle {
                provider_message_id: "pm-1".into(),
            }))
        }
        fn update_input_reaction(
            &self,
            _: &BotConfig,
            message_id: &str,
            state: &str,
        ) -> Result<(), ProviderError> {
            self.reactions
                .lock()
                .unwrap()
                .push((message_id.to_string(), state.to_string()));
            Ok(())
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

    fn service(
        config: Value,
        state: Value,
        adapter: Arc<RecordingAdapter>,
    ) -> (OutboundService, Arc<FakeRepo>, Arc<FakeBroadcast>) {
        let repo = Arc::new(FakeRepo::new(config, state));
        let broadcast = Arc::new(FakeBroadcast { sent: Mutex::new(vec![]) });
        let resolve: AdapterResolver = Arc::new(move |_: &str| Some(adapter.clone()));
        let throttle = Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000)));
        let cards = Arc::new(GroupQueueCardSync::new(Arc::new(NoopCards)));
        let svc = OutboundService::new(
            repo.clone(),
            resolve,
            throttle,
            cards,
            Some(broadcast.clone()),
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        (svc, repo, broadcast)
    }

    fn group_state() -> Value {
        json!({
            "version": 3,
            "bots": {
                "[\"b1\",\"oc_1\"]": {
                    "botId": "b1", "hostId": "local",
                    "activeTaskId": "task-1",
                    "group": {
                        "chatId": "oc_1", "enabled": true, "ownerId": "owner",
                        "authorizationId": "A", "currentOptions": {},
                        "inputs": {
                            "in-1": {
                                "taskId": "task-1",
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

    fn group_message() -> Value {
        json!({
            "botId": "b1", "provider": "feishu", "providerUserId": "oc_1",
            "text": "result text",
            "groupTaskId": "task-1", "deliveryId": "del-1",
            "threadId": Value::Null,
        })
    }

    #[test]
    fn feishu_group_result_delivers_through_sender_and_persists() {
        let adapter = Arc::new(RecordingAdapter {
            sent: Mutex::new(vec![]),
            reactions: Mutex::new(vec![]),
            fail: None,
        });
        let (svc, repo, _) = service(json!({"bots": [feishu_bot()]}), group_state(), adapter.clone());
        svc.send_outbound(&feishu_bot(), &group_message(), None).unwrap();
        assert_eq!(adapter.sent.lock().unwrap().len(), 1);
        let state = repo.state();
        let context = &state["bots"]["[\"b1\",\"oc_1\"]"];
        let deliveries = context.pointer("/group/deliveries").unwrap().as_object().unwrap();
        assert_eq!(deliveries.len(), 1);
        let saved = deliveries.values().next().unwrap();
        assert_eq!(saved["status"], "sent");
        assert_eq!(saved["taskId"], "task-1");
        assert_eq!(saved["authorizationId"], "A");
    }

    #[test]
    fn feishu_group_result_skips_when_task_moved_on() {
        let adapter = Arc::new(RecordingAdapter {
            sent: Mutex::new(vec![]),
            reactions: Mutex::new(vec![]),
            fail: None,
        });
        let mut state = group_state();
        state["bots"]["[\"b1\",\"oc_1\"]"]
            .as_object_mut()
            .unwrap()
            .insert("activeTaskId".into(), json!("task-2"));
        let (svc, _, _) = service(json!({"bots": [feishu_bot()]}), state, adapter.clone());
        svc.send_outbound(&feishu_bot(), &group_message(), None).unwrap();
        // The delivery was written as invalidated, never sent.
        assert!(adapter.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn send_failure_reports_delivery_error_with_weixin_hint() {
        let adapter = Arc::new(RecordingAdapter {
            sent: Mutex::new(vec![]),
            reactions: Mutex::new(vec![]),
            fail: Some(ProviderError::msg("network down")),
        });
        let (mut svc, _, _) = service(json!({"bots": [feishu_bot()]}), json!({"bots": {}}), adapter);
        let reports = Arc::new(Mutex::new(Vec::<Option<String>>::new()));
        let r = reports.clone();
        svc.set_delivery_result(Arc::new(move |_, err| r.lock().unwrap().push(err)));
        let message = json!({
            "botId": "b1", "provider": "feishu", "providerUserId": "u1", "text": "hi",
        });
        assert!(svc.send_outbound(&feishu_bot(), &message, None).is_err());
        assert_eq!(reports.lock().unwrap().as_slice(), [Some("network down".to_string())]);
    }

    #[test]
    fn update_input_reaction_maps_terminal_states_to_cancelled() {
        let adapter = Arc::new(RecordingAdapter {
            sent: Mutex::new(vec![]),
            reactions: Mutex::new(vec![]),
            fail: None,
        });
        let (svc, _, _) = service(json!({"bots": [feishu_bot()]}), group_state(), adapter.clone());
        let context = group_state()["bots"]["[\"b1\",\"oc_1\"]"].clone();
        svc.update_group_input_reaction(&feishu_bot(), &context, Some("m-1"), "stopped");
        // Persisted state is "working" so the reaction follows it.
        assert_eq!(
            adapter.reactions.lock().unwrap().as_slice(),
            [("m-1".to_string(), "working".to_string())]
        );
        // Unknown message: still reacts on the raw id (batched fallback),
        // with the terminal state mapped to cancelled.
        svc.update_group_input_reaction(&feishu_bot(), &context, Some("nope"), "stopped");
        assert_eq!(
            adapter.reactions.lock().unwrap().as_slice(),
            [
                ("m-1".to_string(), "working".to_string()),
                ("nope".to_string(), "cancelled".to_string()),
            ]
        );
    }
}
