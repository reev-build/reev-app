//! Inbound pipeline (port of botsService.ts slice c, part 1): delivery
//! dedupe, per-context processing queues, outbound message construction, and
//! the read-only pre-routing gate of handleInboundMessage (8639-8755).
//! The command dispatch switch itself is slice c part 2.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::bots_core::find_bot;
use super::{get_bot_conversation_key, obj, obj_mut, BotsOrchestration};

/// TS BOT_INBOUND_DELIVERY_DEDUPE_TTL_MS.
pub const INBOUND_DELIVERY_DEDUPE_TTL_MS: i64 = 2 * 60_000;

/// TS buildInboundDeliveryKey: idempotency key per provider message id.
pub fn build_inbound_delivery_key(message: &Value) -> Option<String> {
    let actor = message.get("actor")?;
    let provider_message_id = actor
        .get("providerMessageId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let bot_id = actor.get("botId").and_then(Value::as_str).unwrap_or("");
    let provider = actor.get("provider").and_then(Value::as_str).unwrap_or("");
    let target = actor
        .get("chatId")
        .and_then(Value::as_str)
        .or_else(|| actor.get("providerUserId").and_then(Value::as_str))
        .unwrap_or("");
    Some(format!("{bot_id}::{provider}::{target}::{provider_message_id}"))
}

/// TS recentInboundDeliveryAtByKey + markInboundDelivery +
/// releaseInboundDelivery + pruneRecentInboundDeliveryDedupe.
pub struct InboundDeliveryDedupe {
    seen: Mutex<HashMap<String, i64>>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
}

impl InboundDeliveryDedupe {
    pub fn new(now: Arc<dyn Fn() -> i64 + Send + Sync>) -> Self {
        Self { seen: Mutex::new(HashMap::new()), now }
    }

    /// True when the delivery is new and processing may proceed.
    pub fn mark(&self, message: &Value) -> bool {
        let now = (self.now)();
        let mut seen = crate::lock_recover(&self.seen);
        seen.retain(|_, at| now - *at < INBOUND_DELIVERY_DEDUPE_TTL_MS);
        match build_inbound_delivery_key(message) {
            None => true,
            Some(key) => {
                if seen.contains_key(&key) {
                    return false;
                }
                seen.insert(key, now);
                true
            }
        }
    }

    pub fn release(&self, message: &Value) {
        if let Some(key) = build_inbound_delivery_key(message) {
            crate::lock_recover(&self.seen).remove(&key);
        }
    }
}

/// TS inboundProcessingQueuesByContext + enqueueInboundProcessing: per
/// conversation serialization; control requests get their own queue so a
/// control message is never stuck behind ordinary input.
pub struct InboundProcessingQueues {
    queues: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl Default for InboundProcessingQueues {
    fn default() -> Self {
        Self::new()
    }
}

impl InboundProcessingQueues {
    pub fn new() -> Self {
        Self { queues: Mutex::new(HashMap::new()) }
    }

    pub fn run<T>(
        &self,
        actor_conversation_key: &str,
        control: bool,
        task: impl FnOnce() -> T,
    ) -> T {
        let key = if control {
            format!("{actor_conversation_key}:control")
        } else {
            actor_conversation_key.to_string()
        };
        let queue = {
            let mut queues = crate::lock_recover(&self.queues);
            queues.entry(key.clone()).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
        };
        let _guard = crate::lock_recover(&queue);
        let result = task();
        drop(_guard);
        // TS drops the entry when the queue identity is unchanged, i.e. no
        // waiter replaced it. Equivalent here: nobody else holds the Arc.
        let mut queues = crate::lock_recover(&self.queues);
        if Arc::strong_count(&queue) == 2 {
            queues.remove(&key);
        }
        result
    }
}

/// TS createOutbound (495-523), 2-arg form.
pub fn create_outbound(actor: &Value, text: &str) -> Value {
    create_outbound_full(actor, text, None, &Value::Null)
}

/// TS createOutbound with selection + extras (elicitation, locale,
/// groupSourceCommandId, groupTaskId). Null extras entries are dropped,
/// matching `...extras` with undefined values.
pub fn create_outbound_full(actor: &Value, text: &str, selection: Option<&Value>, extras: &Value) -> Value {
    let mut out = Map::new();
    out.insert("botId".into(), actor.get("botId").cloned().unwrap_or(Value::Null));
    out.insert("provider".into(), actor.get("provider").cloned().unwrap_or(Value::Null));
    let user_id = actor
        .get("chatId")
        .and_then(Value::as_str)
        .or_else(|| actor.get("providerUserId").and_then(Value::as_str))
        .unwrap_or("");
    out.insert("providerUserId".into(), json!(user_id));
    let is_feishu = crate::bots_core::is_feishu_provider(actor.get("provider").and_then(Value::as_str).unwrap_or(""));
    if is_feishu
        && actor.get("chatType").and_then(Value::as_str) == Some("group")
        && actor.get("providerMessageId").and_then(Value::as_str).is_some()
    {
        out.insert(
            "replyToMessageId".into(),
            actor.get("providerMessageId").cloned().unwrap_or(Value::Null),
        );
        if actor.get("threadId").is_none_or(Value::is_null)
            || actor.get("mentionedBot").and_then(Value::as_bool) == Some(true)
        {
            out.insert(
                "mentionedUserIds".into(),
                json!([actor.get("providerUserId").cloned().unwrap_or(Value::Null)]),
            );
        }
    }
    if let Some(thread) = actor.get("threadId").filter(|t| !t.is_null()) {
        out.insert("threadId".into(), thread.clone());
        out.insert(
            "rootMessageId".into(),
            actor.get("rootMessageId").cloned().unwrap_or(Value::Null),
        );
    }
    if let Some(ct) = actor.get("conversationThreadId") {
        if !ct.is_null() {
            out.insert("conversationThreadId".into(), ct.clone());
        }
    }
    out.insert("text".into(), json!(text));
    if let Some(selection) = selection {
        out.insert("selection".into(), selection.clone());
    }
    if let Some(extras) = extras.as_object() {
        for key in ["elicitation", "locale", "groupSourceCommandId", "groupTaskId"] {
            if let Some(value) = extras.get(key).filter(|v| !v.is_null()) {
                out.insert(key.into(), value.clone());
            }
        }
    }
    if let Some(token) = actor.get("providerContextToken").filter(|t| !t.is_null()) {
        out.insert("providerContextToken".into(), token.clone());
    }
    Value::Object(out)
}

/// Result of the pre-routing gate of handleInboundMessage.
pub enum PreRoute {
    /// Message must not be processed (returns [] in TS).
    Drop,
    /// Proceed to command parsing with the (possibly rewritten) message.
    Continue(Value),
    /// Immediate reply, no command processing (alias migration block).
    Reply(Vec<Value>),
}

/// TS service.getBotGroupTaskBlockReason result folded with the
/// method-missing case.
pub enum GroupTaskBlock {
    /// Adapter does not implement getBotGroupTaskBlockReason -> blocked.
    Unsupported,
    /// Reason string non-empty -> blocked.
    Blocked,
    Allowed,
}

impl BotsOrchestration {
    /// TS handleInboundMessage lines 8640-8755: every gating check that runs
    /// before command parsing. `topic_continuations` reports whether a live
    /// continuation exists for the conversation key (topicContinuations map,
    /// slice f). `task_blocker` resolves the zcode task service for the
    /// aliased context and asks for its block reason. `resolve_topic` is the
    /// provider adapter's resolveTopic.
    pub fn pre_route_gate(
        &self,
        message: &Value,
        topic_continuations: &dyn Fn(&str) -> bool,
        task_blocker: &dyn Fn(&Value, &str) -> GroupTaskBlock,
        resolve_topic: &dyn Fn(&Value, &Value) -> Result<Map<String, Value>, String>,
    ) -> Result<PreRoute, String> {
        let mut message = message.clone();
        let chat_type = message.pointer("/actor/chatType").and_then(Value::as_str).unwrap_or("").to_string();
        let group_card_action = message.get("groupCardAction").is_some_and(|v| !v.is_null());
        let elicitation_response =
            message.get("elicitationResponse").is_some_and(|v| !v.is_null());

        // Bot-authored messages may only use groups/topics a human enabled.
        if message.get("senderType").and_then(Value::as_str) == Some("app") {
            if chat_type != "group" || group_card_action || elicitation_response {
                return Ok(PreRoute::Drop);
            }
            let key = conversation_key_without(&message["actor"], true)?;
            let state = self.repo.read_state()?;
            let topic = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
            if topic
                .as_ref()
                .and_then(|t| t.pointer("/group/enabled"))
                .and_then(Value::as_bool)
                != Some(true)
            {
                return Ok(PreRoute::Drop);
            }
            let group = topic.as_ref().and_then(|t| t.get("group")).cloned().unwrap_or(Value::Null);
            if message.pointer("/actor/threadId").is_some_and(|t| !t.is_null()) {
                if group.get("topicActive").and_then(Value::as_bool) != Some(true) {
                    return Ok(PreRoute::Drop);
                }
            } else if message.get("mentionedBot").and_then(Value::as_bool) != Some(true)
                || group.get("chatMode").and_then(Value::as_str) == Some("topic")
            {
                return Ok(PreRoute::Drop);
            }
        }

        // Normalize mentionedBot onto the actor.
        let mentioned = message.get("mentionedBot").and_then(Value::as_bool) == Some(true);
        obj_mut(&mut message["actor"]).insert("mentionedBot".into(), json!(mentioned));

        if chat_type == "group" && !mentioned && !group_card_action {
            let key = conversation_key_without(&message["actor"], true)?;
            let state = self.repo.read_state()?;
            let topic = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
            let topic_active =
                topic.as_ref().and_then(|t| t.pointer("/group/topicActive")).and_then(Value::as_bool);
            let no_thread =
                message.pointer("/actor/threadId").is_none_or(Value::is_null);
            if no_thread
                || topic_active == Some(false)
                || (topic_active != Some(true)
                    && message.get("topicRootIsCurrentBot").and_then(Value::as_bool) != Some(true)
                    && !topic_continuations(&get_bot_conversation_key(&message["actor"])?))
            {
                return Ok(PreRoute::Drop);
            }
        }

        if chat_type == "group" && message.pointer("/actor/threadId").is_some_and(|t| !t.is_null())
        {
            let mut actor = obj(&message["actor"]).clone();
            actor.remove("conversationThreadId");
            let actor = Value::Object(actor);
            let key = get_bot_conversation_key(&actor)?;
            let state = self.repo.read_state()?;
            let bots = obj(state.get("bots").unwrap_or(&Value::Null));
            if !bots.contains_key(&key) {
                // One-off alias migration safety check; never re-route a
                // topic to the default task.
                let actor_bot = actor.get("botId").and_then(Value::as_str).unwrap_or("");
                let actor_chat = actor.get("chatId").and_then(Value::as_str).unwrap_or("");
                let thread = actor.get("threadId").and_then(Value::as_str).unwrap_or("");
                for candidate in bots.values() {
                    let group = match candidate.get("group") {
                        Some(g) if !g.is_null() => g,
                        _ => continue,
                    };
                    if candidate.get("botId").and_then(Value::as_str) != Some(actor_bot)
                        || group.get("chatId").and_then(Value::as_str) != Some(actor_chat)
                    {
                        continue;
                    }
                    let alias = group.pointer(&format!("/topicAliases/{thread}")).cloned();
                    let Some(alias) = alias.filter(|a| !a.is_null()) else { continue };
                    let task_id = alias.get("taskId").and_then(Value::as_str).unwrap_or("");
                    let workspace = group
                        .pointer(&format!("/taskWorkspaces/{task_id}"))
                        .cloned()
                        .filter(|w| !w.is_null())
                        .unwrap_or_else(|| candidate.clone());
                    let mut merged = obj(candidate).clone();
                    for (k, v) in obj(&workspace) {
                        merged.insert(k.clone(), v.clone());
                    }
                    match task_blocker(&Value::Object(merged), task_id) {
                        GroupTaskBlock::Unsupported | GroupTaskBlock::Blocked => {
                            return Ok(PreRoute::Reply(vec![create_outbound(
                                &actor,
                                "原话题任务仍在执行，请结束后重新接入话题。",
                            )]));
                        }
                        GroupTaskBlock::Allowed => {}
                    }
                }
            }
            obj_mut(&mut message).insert("actor".into(), actor);
        }

        if chat_type == "group" && !group_card_action {
            let key = conversation_key_without(&message["actor"], false)?;
            let state = self.repo.read_state()?;
            let parent = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
            let parent_group =
                parent.as_ref().and_then(|p| p.get("group")).cloned().unwrap_or(Value::Null);
            if parent_group.get("enabled").and_then(Value::as_bool) == Some(true)
                && parent_group.get("chatMode").and_then(Value::as_str) == Some("topic")
                && message.pointer("/actor/threadId").is_none_or(Value::is_null)
            {
                let config = self.repo.read_config()?;
                let bot_id = message.get("botId").and_then(Value::as_str).unwrap_or("");
                let bot = find_bot(&config, bot_id)
                    .ok_or_else(|| "Topic routing is unavailable".to_string())?;
                let patch = resolve_topic(&bot, &message["actor"])?;
                let actor = obj_mut(&mut message["actor"]);
                for (k, v) in patch {
                    actor.insert(k, v);
                }
            }
        }

        let has_channel_mention = message
            .get("contentParts")
            .and_then(Value::as_array)
            .is_some_and(|parts| {
                parts.iter().any(|p| p.get("type").and_then(Value::as_str) == Some("channelMention"))
            });
        if chat_type == "group"
            && !group_card_action
            && !elicitation_response
            && !mentioned
            && has_channel_mention
        {
            // Only record the background catch-up boundary; never a control
            // action or CLI admission.
            if message.pointer("/actor/threadId").is_some_and(|t| !t.is_null()) {
                let _g = crate::lock_recover(&self.state_write_lock);
                let mut state = self.repo.read_state()?;
                let key = get_bot_conversation_key(&message["actor"])?;
                let current = obj(state.get("bots").unwrap_or(&Value::Null)).get(&key).cloned();
                if let Some(mut current) = current {
                    let group = current.get("group").cloned().unwrap_or(Value::Null);
                    if group.get("enabled").and_then(Value::as_bool) == Some(true)
                        && group.get("topicActive").and_then(Value::as_bool) == Some(true)
                    {
                        let checkpoint = group
                            .pointer("/backgroundHistory/checkpoint")
                            .cloned()
                            .filter(|c| !c.is_null())
                            .or_else(|| {
                                let inputs = obj(group.get("inputs").unwrap_or(&Value::Null));
                                inputs
                                    .values()
                                    .filter(|i| {
                                        i.get("admission").and_then(Value::as_str)
                                            == Some("accepted")
                                    })
                                    .next_back()
                                    .and_then(|i| i.pointer("/source/messageId"))
                                    .cloned()
                            });
                        let g = obj_mut(current.get_mut("group").unwrap());
                        g.insert(
                            "backgroundHistory".into(),
                            json!({
                                "revision": (self.new_uuid)(),
                                "checkpoint": checkpoint.unwrap_or(Value::Null),
                            }),
                        );
                        obj_mut(state.get_mut("bots").unwrap()).insert(key, current);
                        self.repo.write_state(state)?;
                    }
                }
            }
            return Ok(PreRoute::Drop);
        }

        Ok(PreRoute::Continue(message))
    }
}

/// Conversation key with fields nulled the way the TS lookups do:
/// `strip_conversation` also drops conversationThreadId; `strip_thread` also
/// drops threadId.
fn conversation_key_without(
    actor: &Value,
    strip_conversation_only: bool,
) -> Result<String, String> {
    let mut a = obj(actor).clone();
    a.remove("conversationThreadId");
    if !strip_conversation_only {
        a.remove("threadId");
    }
    get_bot_conversation_key(&Value::Object(a))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;

    fn actor(fields: &[(&str, Value)]) -> Value {
        let mut a = json!({
            "botId": "b1", "provider": "telegram", "chatType": "group",
            "chatId": "c1", "providerUserId": "u1",
        });
        for (k, v) in fields {
            obj_mut(&mut a).insert(k.to_string(), v.clone());
        }
        a
    }

    fn message(actor: Value, fields: &[(&str, Value)]) -> Value {
        let mut m = json!({"botId": "b1", "actor": actor, "text": "hi"});
        for (k, v) in fields {
            obj_mut(&mut m).insert(k.to_string(), v.clone());
        }
        m
    }

    #[test]
    fn delivery_key_requires_provider_message_id() {
        let m = message(actor(&[]), &[]);
        assert_eq!(build_inbound_delivery_key(&m), None);
        let m = message(actor(&[("providerMessageId", json!("m7"))]), &[]);
        assert_eq!(build_inbound_delivery_key(&m).as_deref(), Some("b1::telegram::c1::m7"));
        let m = message(actor(&[
            ("providerMessageId", json!("m7")),
            ("chatType", json!("private")),
            ("chatId", Value::Null),
        ]), &[]);
        assert_eq!(build_inbound_delivery_key(&m).as_deref(), Some("b1::telegram::u1::m7"));
    }

    #[test]
    fn dedupe_marks_once_within_ttl_and_releases() {
        let now = Arc::new(Mutex::new(0i64));
        let n = now.clone();
        let dedupe = InboundDeliveryDedupe::new(Arc::new(move || *n.lock().unwrap()));
        let m = message(actor(&[("providerMessageId", json!("m7"))]), &[]);
        assert!(dedupe.mark(&m));
        assert!(!dedupe.mark(&m));
        *now.lock().unwrap() = INBOUND_DELIVERY_DEDUPE_TTL_MS + 1;
        assert!(dedupe.mark(&m));
        dedupe.release(&m);
        assert!(dedupe.mark(&m));
        // No provider message id: always allowed.
        assert!(dedupe.mark(&message(actor(&[]), &[])));
    }

    #[test]
    fn queues_run_and_control_uses_separate_key() {
        let queues = InboundProcessingQueues::new();
        assert_eq!(queues.run("k1", false, || 1), 1);
        assert_eq!(queues.run("k1", true, || 2), 2);
        assert!(queues.queues.lock().unwrap().is_empty());
    }

    #[test]
    fn outbound_feishu_group_reply_and_thread_fields() {
        let a = actor(&[
            ("provider", json!("feishu")),
            ("providerMessageId", json!("om_1")),
            ("threadId", json!("t9")),
            ("rootMessageId", json!("r9")),
            ("providerContextToken", json!("tok")),
        ]);
        let out = create_outbound(&a, "hello");
        assert_eq!(out["providerUserId"], "c1");
        assert_eq!(out["replyToMessageId"], "om_1");
        assert!(out.get("mentionedUserIds").is_none());
        assert_eq!(out["threadId"], "t9");
        assert_eq!(out["rootMessageId"], "r9");
        assert_eq!(out["providerContextToken"], "tok");
        assert_eq!(out["text"], "hello");
        // Mentioned bot at the root: mention the sender.
        let a = actor(&[
            ("provider", json!("feishu")),
            ("providerMessageId", json!("om_1")),
            ("mentionedBot", json!(true)),
        ]);
        let out = create_outbound(&a, "hi");
        assert_eq!(out["mentionedUserIds"], json!(["u1"]));
    }

    fn gate_orchestration(state: Value) -> BotsOrchestration {
        orchestration_for_inbound(json!({"bots": [{"id": "b1", "provider": "telegram"}]}), state)
    }

    fn false_cont(_: &str) -> bool {
        false
    }

    fn allowed_blocker(_: &Value, _: &str) -> GroupTaskBlock {
        GroupTaskBlock::Allowed
    }

    fn no_resolve(_: &Value, _: &Value) -> Result<Map<String, Value>, String> {
        Ok(Map::new())
    }

    #[test]
    fn gate_app_sender_private_drops() {
        let o = gate_orchestration(json!({"bots": {}}));
        let m = message(
            actor(&[("chatType", json!("private"))]),
            &[("senderType", json!("app"))],
        );
        assert!(matches!(
            o.pre_route_gate(&m, &false_cont, &allowed_blocker, &no_resolve).unwrap(),
            PreRoute::Drop
        ));
    }

    #[test]
    fn gate_group_unmentioned_without_thread_drops() {
        let o = gate_orchestration(json!({"bots": {}}));
        let m = message(actor(&[]), &[("mentionedBot", json!(false))]);
        assert!(matches!(
            o.pre_route_gate(&m, &false_cont, &allowed_blocker, &no_resolve).unwrap(),
            PreRoute::Drop
        ));
    }

    #[test]
    fn gate_topic_mode_root_resolves_topic() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1",
            "group": {"chatId": "c1", "enabled": true, "chatMode": "topic"},
        }}});
        let o = gate_orchestration(state);
        let m = message(actor(&[]), &[("mentionedBot", json!(true))]);
        let out = o
            .pre_route_gate(&m, &false_cont, &allowed_blocker, &|_, _| {
                let mut p = Map::new();
                p.insert("threadId".into(), json!("resolved-1"));
                Ok(p)
            })
            .unwrap();
        match out {
            PreRoute::Continue(m) => assert_eq!(m["actor"]["threadId"], "resolved-1"),
            _ => panic!("expected Continue"),
        }
    }

    #[test]
    fn gate_alias_migration_blocks_when_task_running() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1",
            "group": {
                "chatId": "c1", "enabled": true,
                "topicAliases": {"t-old": {"taskId": "task-1"}},
            },
        }}});
        let o = gate_orchestration(state);
        let m = message(
            actor(&[("threadId", json!("t-old")), ("conversationThreadId", json!("conv-1"))]),
            &[("mentionedBot", json!(true))],
        );
        let out = o
            .pre_route_gate(&m, &false_cont, &|_, _| GroupTaskBlock::Blocked, &no_resolve)
            .unwrap();
        match out {
            PreRoute::Reply(replies) => {
                assert_eq!(replies.len(), 1);
                assert!(replies[0]["text"].as_str().unwrap().contains("原话题任务仍在执行"));
            }
            _ => panic!("expected Reply"),
        }
    }

    #[test]
    fn gate_channel_mention_marks_background_and_drops() {
        let key = "[\"b1\",\"c1\",\"t9\"]";
        let state = json!({"bots": {key: {
            "botId": "b1",
            "group": {
                "chatId": "c1", "threadId": "t9", "enabled": true, "topicActive": true,
                "inputs": {"i1": {"admission": "accepted", "source": {"messageId": "src-1"}}},
            },
        }}});
        let o = gate_orchestration(state);
        let m = message(
            actor(&[("threadId", json!("t9"))]),
            &[
                ("mentionedBot", json!(false)),
                ("contentParts", json!([{"type": "channelMention"}])),
            ],
        );
        let out = o.pre_route_gate(&m, &false_cont, &allowed_blocker, &no_resolve).unwrap();
        assert!(matches!(out, PreRoute::Drop));
        let state = o.repo.read_state().unwrap();
        let history = &state["bots"][key]["group"]["backgroundHistory"];
        assert_eq!(history["checkpoint"], "src-1");
        assert!(history["revision"].as_str().unwrap().starts_with("uuid-"));
    }
}
