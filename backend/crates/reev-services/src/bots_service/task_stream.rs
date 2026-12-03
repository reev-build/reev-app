//! TS startTaskStream delivery core (botsService.ts 4909-5030 stream setup
//! state, 4981-5005 isPrivateAuthorized, 5034-5114 sendTaskOutbound). The
//! subscription registry and event arms build on this.

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use super::outbound::{group_card_for, OutboundService};
use super::streaming_card::{StreamingCardSyncGate, StreamingCardTimeline};
use super::{obj, BotsOrchestration};

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn sha256_hex(input: &str) -> String {
    let mut h = Sha256::new();
    h.update(input.as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn str_vec(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// Mutable per-stream delivery state (the startTaskStream closure vars that
/// sendTaskOutbound and the event arms share).
#[derive(Debug, Clone)]
pub struct TaskStreamSender {
    pub disposed: bool,
    pub persistent_private: bool,
    pub im_interaction_run: bool,
    pub private_delivery_failed: bool,
    pub private_card_delivery_unknown: bool,
    pub automation_group_key: Option<String>,
    pub automation_authorization_id: Option<String>,
    pub binding_id: Option<String>,
    pub result_run_id: String,
    pub result_source_command_id: Option<String>,
    pub result_input_origin: String,
    pub result_part: u64,
    pub result_mentioned_user_ids: Option<Vec<String>>,
    /// TS automationRun / automationPending / automationRuns.
    pub automation_run: bool,
    pub automation_pending: bool,
    pub automation_runs: Vec<String>,
    /// TS `automation` when it is a string: the constant run attribution the
    /// non-persistent automation filter compares every event against.
    pub automation: Option<String>,
    /// TS assistantParts / assistantPartToolIds / toolCalls /
    /// sentToolCallReplyIds (insertion-ordered sets as Vecs).
    pub assistant_parts: Vec<Value>,
    pub assistant_part_tool_ids: Vec<String>,
    pub tool_calls: crate::bots_reply::ToolCalls,
    pub sent_tool_call_reply_ids: Vec<String>,
    /// TS sentAnyAssistantReply: set by flush sends, the tool-call arm and the
    /// terminal arm; decides the "Task completed." fallback.
    pub sent_any_assistant_reply: bool,
}

impl TaskStreamSender {
    /// TS: persistentPrivate = !group && !automation && privateSyncSupported;
    /// imInteractionRun starts as !persistentPrivate.
    pub fn new(
        persistent_private: bool,
        automation_group_key: Option<String>,
        automation_authorization_id: Option<String>,
        binding_id: Option<String>,
    ) -> Self {
        Self {
            disposed: false,
            persistent_private,
            im_interaction_run: !persistent_private,
            private_delivery_failed: false,
            private_card_delivery_unknown: false,
            automation_group_key,
            automation_authorization_id,
            binding_id,
            result_run_id: String::new(),
            result_source_command_id: None,
            result_input_origin: "desktop".to_string(),
            result_part: 0,
            result_mentioned_user_ids: None,
            automation_run: false,
            automation_pending: false,
            automation_runs: vec![],
            automation: None,
            assistant_parts: vec![],
            assistant_part_tool_ids: vec![],
            tool_calls: crate::bots_reply::ToolCalls(vec![]),
            sent_tool_call_reply_ids: vec![],
            sent_any_assistant_reply: false,
        }
    }

    /// TS task_run_started per-run reset of the reply assembly state. The
    /// caller resets its AssistantReplyBuffer and StreamingCardTimeline at
    /// the same time (they live outside the sender).
    pub fn reset_run_state(&mut self) {
        self.assistant_parts.clear();
        self.assistant_part_tool_ids.clear();
        self.tool_calls.0.clear();
        self.sent_tool_call_reply_ids.clear();
        self.sent_any_assistant_reply = false;
    }

    /// TS: automationRun = Boolean(automation), automationPending =
    /// automation === true, automationRuns seeded from a string automation.
    pub fn with_automation(mut self, automation: Option<&str>) -> Self {
        self.automation_run = automation.is_some();
        self.automation_pending = automation.is_none() && self.automation_run;
        if let Some(run) = automation {
            self.automation_runs = vec![run.to_string()];
            self.automation = Some(run.to_string());
        }
        self
    }

    /// TS: `automation = true` (boolean, no run id) pending until a run starts.
    pub fn with_boolean_automation(mut self) -> Self {
        self.automation_run = true;
        self.automation_pending = true;
        self
    }
}

impl BotsOrchestration {
    /// TS isPrivateAuthorized (4981-5005).
    pub fn task_stream_private_authorized(
        &self,
        bot: &Value,
        actor: &Value,
        context: &Value,
        sender: &TaskStreamSender,
    ) -> Result<bool, String> {
        let bot_id = s(bot, "id").unwrap_or("");
        let current_bot = crate::bots_core::find_bot(&self.repo.read_config()?, bot_id);
        let Some(current_bot) = current_bot else { return Ok(false) };
        if current_bot.get("enabled").and_then(Value::as_bool) != Some(true) {
            return Ok(false);
        }
        if s(&current_bot, "provider") != s(bot, "provider") {
            return Ok(false);
        }
        if !sender.persistent_private {
            if context.get("group").is_some_and(Value::is_object) {
                return Ok(true);
            }
            return Ok(
                s(&current_bot, "providerUserId") == s(bot, "providerUserId")
                    && s(&current_bot, "credentialRef") == s(bot, "credentialRef"),
            );
        }
        let state = self.repo.read_state()?;
        let latest = state.get("bots").and_then(|b| b.get(bot_id));
        let Some(latest) = latest else { return Ok(false) };
        let recipient = if s(&current_bot, "provider") == Some("weixin") {
            s(latest, "privateRecipientId")
        } else {
            s(&current_bot, "providerUserId")
        };
        if recipient != s(actor, "providerUserId") {
            return Ok(false);
        }
        if s(latest, "privateBindingId") != sender.binding_id.as_deref() {
            return Ok(false);
        }
        let latest_key = crate::bots_workspace::get_workspace_key(
            s(latest, "workspacePath").unwrap_or(""),
            s(latest, "workspaceIdentity"),
        );
        let workspace_id = s(latest, "workspaceId").unwrap_or(&latest_key);
        let allowed = str_vec(current_bot.get("allowedWorkspaces"));
        if !crate::bots_workspace::is_workspace_allowed(workspace_id, &allowed) {
            return Ok(false);
        }
        if s(latest, "activeTaskId") != s(context, "activeTaskId") {
            return Ok(false);
        }
        let context_key = crate::bots_workspace::get_workspace_key(
            s(context, "workspacePath").unwrap_or(""),
            s(context, "workspaceIdentity"),
        );
        Ok(latest_key == context_key)
    }

    /// TS sendTaskOutbound's automation re-authorization (also the authorize
    /// callback handed to sendOutbound).
    pub fn task_stream_automation_authorized(
        &self,
        bot_id: &str,
        automation_group_key: &str,
        automation_authorization_id: Option<&str>,
    ) -> Result<bool, String> {
        let state = self.repo.read_state()?;
        let current = state
            .get("bots")
            .and_then(|b| b.get(automation_group_key))
            .and_then(|c| c.get("group"));
        let current_bot = crate::bots_core::find_bot(&self.repo.read_config()?, bot_id);
        let (Some(current), Some(current_bot)) = (current, current_bot) else {
            return Ok(false);
        };
        Ok(current.get("enabled").and_then(Value::as_bool) == Some(true)
            && current_bot.get("enabled").and_then(Value::as_bool) == Some(true)
            && s(current, "ownerId") == s(&current_bot, "providerUserId")
            && s(current, "authorizationId") == automation_authorization_id)
    }

    /// TS sendTaskOutbound (5034-5114).
    #[allow(clippy::too_many_arguments)]
    pub fn task_stream_send_outbound(
        &self,
        bot: &Value,
        actor: &Value,
        context: &Value,
        message: &Value,
        sender: &mut TaskStreamSender,
        outbound: &OutboundService,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        let group = context.get("group").filter(|g| g.is_object());
        if sender.disposed && (group.is_some() || sender.persistent_private) {
            return Ok(());
        }
        if !self.task_stream_private_authorized(bot, actor, context, sender)? {
            return Ok(());
        }
        if sender.private_delivery_failed {
            return Ok(());
        }
        if sender.persistent_private
            && s(bot, "provider") == Some("weixin")
            && !sender.im_interaction_run
            && !credential_loaded(&super::weixin_context_key(bot, s(actor, "providerUserId").unwrap_or("")))
        {
            sender.private_delivery_failed = true;
            on_delivery_result(bot, "Send a message to the bot in Weixin, then retry.");
            return Ok(());
        }
        if let Some(key) = sender.automation_group_key.clone() {
            if !self.task_stream_automation_authorized(
                s(bot, "id").unwrap_or(""),
                &key,
                sender.automation_authorization_id.as_deref(),
            )? {
                return Ok(());
            }
        }
        let scoped = if let Some(group) = group {
            let mut m: Map<String, Value> = obj(message).clone();
            m.insert(
                "groupTaskId".into(),
                context.get("activeTaskId").cloned().unwrap_or(Value::Null),
            );
            if let Some(thread) = s(actor, "threadId").or_else(|| s(group, "threadId")) {
                m.insert("threadId".into(), json!(thread));
            }
            if let Some(root) = s(actor, "rootMessageId").or_else(|| s(group, "rootMessageId")) {
                m.insert("rootMessageId".into(), json!(root));
            }
            // Direct assignment: a present null clears; absent falls back to
            // threadId inside sendOutbound.
            if let Some(v) = actor.get("conversationThreadId") {
                m.insert("conversationThreadId".into(), v.clone());
            }
            if let Some(command) = &sender.result_source_command_id {
                m.insert("groupSourceCommandId".into(), json!(command));
            }
            m.insert("groupCard".into(), group_card_for(actor, context));
            if let Some(v) = actor.get("providerMessageId") {
                m.insert("replyToMessageId".into(), v.clone());
            }
            let has_selection = message.get("selection").is_some_and(|v| !v.is_null());
            // mentionedUserIds reads resultPart before the deliveryId spread
            // increments it (TS object-literal evaluation order).
            if message.get("mentionedUserIds").is_none_or(Value::is_null) {
                if has_selection || sender.result_part == 0 {
                    if let Some(ids) = &sender.result_mentioned_user_ids {
                        m.insert("mentionedUserIds".into(), json!(ids));
                    }
                }
            }
            if !has_selection && !sender.result_run_id.is_empty() {
                let part = sender.result_part;
                sender.result_part += 1;
                let digest = sha256_hex(
                    &json!([
                        s(bot, "id").unwrap_or(""),
                        s(group, "chatId").unwrap_or(""),
                        context.get("activeTaskId").cloned().unwrap_or(Value::Null),
                        sender.result_run_id,
                        part,
                    ])
                    .to_string(),
                );
                m.insert("deliveryId".into(), json!(digest));
            }
            Value::Object(m)
        } else {
            message.clone()
        };
        let automation_check = || {
            match &sender.automation_group_key {
                Some(key) => self.task_stream_automation_authorized(
                    s(bot, "id").unwrap_or(""),
                    key,
                    sender.automation_authorization_id.as_deref(),
                ),
                None => Ok(true),
            }
        };
        let authorize: Option<&dyn Fn() -> Result<bool, String>> =
            if sender.automation_group_key.is_some() { Some(&automation_check) } else { None };
        match outbound.send_outbound(bot, &scoped, authorize) {
            Ok(()) => Ok(()),
            Err(e) => {
                // A persistent private stream degrades to silent; anything
                // else surfaces the failure.
                if sender.persistent_private {
                    sender.private_delivery_failed = true;
                    Ok(())
                } else {
                    Err(e)
                }
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bots_providers::{BotProviderAdapter, BotProviderTestResult, BotTypingTarget, ProviderError};
    use crate::bots_service::delivery::{GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync};
    use crate::bots_service::tests_support::*;
    use crate::bots_types::{BotConfig, BotInboundMessage, BotOutboundMessage};
    use std::sync::{Arc, Mutex};

    pub(crate) fn bot(provider: &str) -> Value {
        json!({
            "id": "b1", "name": "n", "provider": provider, "enabled": true,
            "providerUserId": "owner", "credentialRef": "c1",
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        })
    }

    pub(crate) fn private_actor(provider: &str) -> Value {
        json!({"botId": "b1", "provider": provider, "chatType": "private", "providerUserId": "owner", "providerMessageId": "m1"})
    }

    pub(crate) fn group_actor(provider: &str) -> Value {
        json!({
            "botId": "b1", "provider": provider, "chatType": "group",
            "providerUserId": "u2", "chatId": "gc", "providerMessageId": "m2",
        })
    }

    pub(crate) fn private_context() -> Value {
        json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "privateBindingId": "pb1",
        })
    }

    pub(crate) fn group_context() -> Value {
        json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "group": {"chatId": "gc", "authorizationId": "a1", "enabled": true, "threadId": "th1"},
        })
    }

    #[derive(Default)]
    pub(crate) struct Rec {
        pub(crate) sends: Mutex<Vec<Value>>,
        error: Mutex<Option<String>>,
    }
    impl BotProviderAdapter for Rec {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> { vec![] }
        fn test(&self, _: &BotConfig) -> Result<BotProviderTestResult, ProviderError> { unimplemented!() }
        fn send(&self, _: &BotConfig, message: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            if let Some(e) = crate::lock_recover(&self.error).clone() {
                return Err(ProviderError::msg(e));
            }
            crate::lock_recover(&self.sends).push(serde_json::to_value(message).unwrap());
            Ok(None)
        }
    }

    struct NoopQueueCards;
    impl GroupQueueCardStore for NoopQueueCards {
        fn read(&self, _: &str) -> Result<Option<Value>, String> { Ok(None) }
        fn mutate(&self, _: &str, _: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> { Ok(None) }
        fn render(&self, _: &str, _: &str, _: &str) -> Result<(), String> { Ok(()) }
    }

    pub(crate) fn rig(config: Value, state: Value) -> (BotsOrchestration, Arc<Rec>, OutboundService) {
        let (o, repo, broadcast) = orchestration(config, state);
        let rec = Arc::new(Rec::default());
        let resolve: Arc<dyn Fn(&str) -> Option<Arc<dyn BotProviderAdapter + Send + Sync>> + Send + Sync> = {
            let r = rec.clone();
            Arc::new(move |_: &str| Some(r.clone()))
        };
        let outbound = OutboundService::new(
            repo,
            resolve,
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(Arc::new(NoopQueueCards))),
            Some(broadcast),
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        (o, rec, outbound)
    }

    pub(crate) fn rig_with_broadcast(
        config: Value,
        state: Value,
    ) -> (BotsOrchestration, Arc<Rec>, OutboundService, Arc<FakeBroadcast>) {
        let (o, repo, broadcast) = orchestration(config, state);
        let rec = Arc::new(Rec::default());
        let resolve: Arc<dyn Fn(&str) -> Option<Arc<dyn BotProviderAdapter + Send + Sync>> + Send + Sync> = {
            let r = rec.clone();
            Arc::new(move |_: &str| Some(r.clone()))
        };
        let outbound = OutboundService::new(
            repo,
            resolve,
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(Arc::new(NoopQueueCards))),
            Some(broadcast.clone()),
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        (o, rec, outbound, broadcast)
    }

    pub(crate) fn no_result(_: &Value, _: &str) {}

    #[test]
    fn private_auth_non_persistent_checks_identity() {
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let ctx = private_context();
        let sender = TaskStreamSender::new(false, None, None, None);
        assert!(o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &sender).unwrap());
        let mut disabled = bot("feishu");
        disabled["enabled"] = json!(false);
        let (o, _, _) = rig(json!({"bots": [disabled]}), json!({"bots": {}}));
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &sender).unwrap());
        let mut other = bot("feishu");
        other["providerUserId"] = json!("someone-else");
        let (o, _, _) = rig(json!({"bots": [other]}), json!({"bots": {}}));
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &sender).unwrap());
        let mut cred = bot("feishu");
        cred["credentialRef"] = json!("c2");
        let (o, _, _) = rig(json!({"bots": [cred]}), json!({"bots": {}}));
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &sender).unwrap());
        // Group contexts skip the identity check.
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        assert!(o.task_stream_private_authorized(&bot("feishu"), &group_actor("feishu"), &group_context(), &sender).unwrap());
    }

    #[test]
    fn private_auth_persistent_checks_binding_task_and_workspace() {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        let state = json!({"bots": {"b1": latest}});
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), state);
        let ctx = private_context();
        let sender = TaskStreamSender::new(true, None, None, Some("pb1".into()));
        assert!(o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &sender).unwrap());
        let wrong_binding = TaskStreamSender::new(true, None, None, Some("pb2".into()));
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &ctx, &wrong_binding).unwrap());
        let mut other_task = private_context();
        other_task["activeTaskId"] = json!("t9");
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &other_task, &sender).unwrap());
        // The workspace key prefers identity: same identity means same
        // workspace even under another path; a different identity mismatches.
        let mut same_ws = private_context();
        same_ws["workspacePath"] = json!("/elsewhere");
        assert!(o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &same_ws, &sender).unwrap());
        let mut other_ws = private_context();
        other_ws["workspaceIdentity"] = json!("ws2");
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &private_actor("feishu"), &other_ws, &sender).unwrap());
        let stranger = json!({"botId": "b1", "provider": "feishu", "chatType": "private", "providerUserId": "u9"});
        assert!(!o.task_stream_private_authorized(&bot("feishu"), &stranger, &ctx, &sender).unwrap());
    }

    #[test]
    fn group_send_scopes_card_mentions_and_delivery_ids() {
        let key = crate::bots_repo::conversation_key(
            &serde_json::from_value(json!({
                "botId": "b1", "provider": "telegram", "chatType": "group",
                "providerUserId": "", "chatId": "gc",
            }))
            .unwrap(),
        )
        .unwrap();
        let mut bots = Map::new();
        bots.insert(key, group_context());
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": Value::Object(bots)}));
        let ctx = group_context();
        let actor = group_actor("telegram");
        let mut sender = TaskStreamSender::new(false, None, None, None);
        sender.result_run_id = "run1".into();
        sender.result_source_command_id = Some("cmd1".into());
        sender.result_mentioned_user_ids = Some(vec!["u9".into()]);
        let loaded = |_: &str| true;
        let message = json!({"botId": "b1", "provider": "telegram", "providerUserId": "gc", "text": "hi"});
        o.task_stream_send_outbound(&bot("telegram"), &actor, &ctx, &message, &mut sender, &outbound, &loaded, &no_result)
            .unwrap();
        {
            let sends = crate::lock_recover(&rec.sends);
            assert_eq!(sends.len(), 1);
            let m = &sends[0];
            assert_eq!(m["groupTaskId"], "t1");
            assert_eq!(m["threadId"], "th1", "falls back to the group thread");
            assert_eq!(m["groupCard"]["chatId"], "gc");
            assert_eq!(m["replyToMessageId"], "m2");
            assert_eq!(m["groupSourceCommandId"], "cmd1");
            assert_eq!(m["mentionedUserIds"], json!(["u9"]), "first part carries the mentions");
            let expected = sha256_hex(&json!(["b1", "gc", "t1", "run1", 0]).to_string());
            assert_eq!(m["deliveryId"], json!(expected));
        }
        assert_eq!(sender.result_part, 1);
        // Second part: new deliveryId, no mentions without a selection.
        o.task_stream_send_outbound(&bot("telegram"), &actor, &ctx, &message, &mut sender, &outbound, &loaded, &no_result)
            .unwrap();
        // A selection carries mentions but no deliveryId and no part bump.
        let with_selection = json!({"botId": "b1", "provider": "telegram", "providerUserId": "gc", "text": "pick", "selection": {"title": "t"}});
        o.task_stream_send_outbound(&bot("telegram"), &actor, &ctx, &with_selection, &mut sender, &outbound, &loaded, &no_result)
            .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 3);
        let expected1 = sha256_hex(&json!(["b1", "gc", "t1", "run1", 1]).to_string());
        assert_eq!(sends[1]["deliveryId"], json!(expected1));
        assert!(sends[1].get("mentionedUserIds").is_none());
        assert!(sends[2].get("deliveryId").is_none(), "selections never get delivery ids");
        assert_eq!(sends[2]["mentionedUserIds"], json!(["u9"]));
        assert_eq!(sender.result_part, 2, "selection send does not bump the part counter");
        drop(sends);
        // The message's own mention list always wins.
        let own = json!({"botId": "b1", "provider": "telegram", "providerUserId": "gc", "text": "x", "mentionedUserIds": ["u1"]});
        o.task_stream_send_outbound(&bot("telegram"), &actor, &ctx, &own, &mut sender, &outbound, &loaded, &no_result)
            .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends[3]["mentionedUserIds"], json!(["u1"]));
    }

    #[test]
    fn weixin_credential_gate_flags_failure_and_reports() {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "privateRecipientId": "wx-user",
        });
        let (o, rec, outbound) = rig(json!({"bots": [bot("weixin")]}), json!({"bots": {"b1": latest}}));
        let ctx = private_context();
        let actor = json!({"botId": "b1", "provider": "weixin", "chatType": "private", "providerUserId": "wx-user"});
        let mut sender = TaskStreamSender::new(true, None, None, Some("pb1".into()));
        let results: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let r2 = results.clone();
        let on_result = move |_: &Value, message: &str| { crate::lock_recover(&r2).push(message.to_string()); };
        o.task_stream_send_outbound(
            &bot("weixin"), &actor, &ctx, &json!({"text": "hi"}), &mut sender, &outbound,
            &|_| false, &on_result,
        )
        .unwrap();
        assert!(sender.private_delivery_failed);
        assert_eq!(crate::lock_recover(&results).len(), 1);
        assert!(crate::lock_recover(&rec.sends).is_empty(), "gated send never reaches the adapter");
        // Later sends stay suppressed until the failure flag clears.
        o.task_stream_send_outbound(
            &bot("weixin"), &actor, &ctx, &json!({"text": "hi"}), &mut sender, &outbound,
            &|_| true, &on_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).is_empty());
    }

    #[test]
    fn send_failure_swallows_only_for_persistent_private() {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {"b1": latest}}));
        *crate::lock_recover(&rec.error) = Some("boom".into());
        let ctx = private_context();
        let actor = private_actor("feishu");
        let loaded = |_: &str| true;
        let out_msg = json!({"botId": "b1", "provider": "feishu", "providerUserId": "owner", "text": "hi"});
        let mut persistent = TaskStreamSender::new(true, None, None, Some("pb1".into()));
        o.task_stream_send_outbound(&bot("feishu"), &actor, &ctx, &out_msg, &mut persistent, &outbound, &loaded, &no_result)
            .unwrap();
        assert!(persistent.private_delivery_failed, "persistent private degrades silently");
        let mut plain = TaskStreamSender::new(false, None, None, None);
        let err = o
            .task_stream_send_outbound(&bot("feishu"), &actor, &ctx, &out_msg, &mut plain, &outbound, &loaded, &no_result)
            .unwrap_err();
        assert!(err.contains("boom"));
    }

    #[test]
    fn automation_group_recheck_gates_sends() {
        let group_key = "gk";
        let state = json!({"bots": {group_key: {"group": {
            "enabled": true, "ownerId": "owner", "authorizationId": "a1",
        }}}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), state);
        let ctx = private_context();
        let actor = private_actor("feishu");
        let loaded = |_: &str| true;
        let out_msg = json!({"botId": "b1", "provider": "feishu", "providerUserId": "owner", "text": "hi"});
        let mut sender = TaskStreamSender::new(false, Some(group_key.to_string()), Some("a1".into()), None);
        o.task_stream_send_outbound(&bot("feishu"), &actor, &ctx, &out_msg, &mut sender, &outbound, &loaded, &no_result)
            .unwrap();
        assert_eq!(crate::lock_recover(&rec.sends).len(), 1, "matching authorization sends");
        let mut stale = TaskStreamSender::new(false, Some(group_key.to_string()), Some("a0".into()), None);
        o.task_stream_send_outbound(&bot("feishu"), &actor, &ctx, &out_msg, &mut stale, &outbound, &loaded, &no_result)
            .unwrap();
        assert_eq!(crate::lock_recover(&rec.sends).len(), 1, "stale authorization blocks the send");
    }
}

/// TS assistantReplyBuffer + sentAnyAssistantReply (startTaskStream 5116-5119
/// and flushAssistantReplyBuffer 5361-5376). The buffer is pure state; the
/// caller delivers each drained message through sendTaskOutbound.
#[derive(Debug, Default)]
pub struct AssistantReplyBuffer {
    buffer: String,
    sent_any: bool,
}

impl AssistantReplyBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// TS agent_message_chunk arm: chunks concatenate verbatim.
    pub fn push_chunk(&mut self, chunk: &str) {
        self.buffer.push_str(chunk);
    }

    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    pub fn sent_any(&self) -> bool {
        self.sent_any
    }

    /// TS flushAssistantReplyBuffer: summary/streaming modes and an empty
    /// buffer never flush; even a no-message flush keeps the normalized rest.
    pub fn flush(&mut self, force: bool, mode: &str, streaming_supported: bool) -> Vec<String> {
        if mode == "summary_changes" || streaming_supported || self.buffer.is_empty() {
            return vec![];
        }
        let (messages, rest) =
            crate::bots_reply::extract_assistant_response_messages(&self.buffer, force);
        self.buffer = rest;
        if !messages.is_empty() {
            self.sent_any = true;
        }
        messages
    }
}

#[cfg(test)]
mod buffer_tests {
    use super::*;

    #[test]
    fn flush_gates_on_mode_streaming_and_empty_buffer() {
        let mut buf = AssistantReplyBuffer::new();
        buf.push_chunk("hello");
        assert!(buf.flush(true, "summary_changes", false).is_empty(), "summary mode never flushes");
        assert!(buf.flush(true, "assistant_changes", true).is_empty(), "streaming card owns the text");
        assert_eq!(buf.buffer(), "hello", "gated flushes keep the buffer");
        assert!(!buf.sent_any());
        assert!(AssistantReplyBuffer::new().flush(true, "assistant_changes", false).is_empty());
    }

    #[test]
    fn non_force_flush_normalizes_but_holds_the_buffer() {
        let mut buf = AssistantReplyBuffer::new();
        buf.push_chunk("a\r\nb");
        assert!(buf.flush(false, "assistant_changes", false).is_empty());
        assert_eq!(buf.buffer(), "a\nb", "CRLF normalized even without messages");
        assert!(!buf.sent_any());
    }

    #[test]
    fn force_flush_drains_and_marks_sent() {
        let mut buf = AssistantReplyBuffer::new();
        buf.push_chunk(&"x".repeat(3600));
        let messages = buf.flush(true, "assistant_changes", false);
        assert_eq!(messages.len(), 2, "3500-char split");
        assert!(buf.buffer().is_empty());
        assert!(buf.sent_any());
    }
}

/// TS terminalRuns: insertion-ordered, bounded at 128 with oldest-first
/// eviction (continuous runs never replay; the cap only guards memory).
#[derive(Debug, Default)]
pub struct TerminalRuns {
    runs: Vec<String>,
}

impl TerminalRuns {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains(&self, run: &str) -> bool {
        self.runs.iter().any(|r| r == run)
    }

    pub fn insert(&mut self, run: &str) {
        if self.contains(run) {
            return;
        }
        self.runs.push(run.to_string());
        if self.runs.len() > 128 {
            self.runs.remove(0);
        }
    }

    pub fn len(&self) -> usize {
        self.runs.len()
    }
}

/// Outcome of the persistent-private event gate (TS 5400-5451).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistentEventDecision {
    Process,
    Skip,
    /// task_run_started accepted: the caller resets the per-run reply and
    /// streaming-card state and refreshes the user config.
    RunStarted,
}

/// TS handleStreamEventImpl's persistentPrivate block. `im_trace` is the
/// privateImTraces membership for [streamSubscriptionKey, event.traceId].
pub fn gate_persistent_event(
    sender: &mut TaskStreamSender,
    terminal_runs: &mut TerminalRuns,
    event: &Value,
    im_trace: bool,
) -> PersistentEventDecision {
    let run_id = s(event, "inputId").or_else(|| s(event, "traceId"));
    if s(event, "type") == Some("task_run_started") {
        if let Some(run) = run_id {
            if terminal_runs.contains(run) || sender.result_run_id == run {
                return PersistentEventDecision::Skip;
            }
        }
        sender.result_run_id = run_id.unwrap_or("").to_string();
        sender.private_delivery_failed = false;
        sender.private_card_delivery_unknown = false;
        sender.result_source_command_id = s(event, "inputId").map(str::to_string);
        let run = run_id.unwrap_or("");
        let by_run = sender.automation_runs.iter().position(|r| r == run);
        let deleted = if let Some(index) = by_run {
            sender.automation_runs.remove(index);
            true
        } else if let Some(trace) = s(event, "traceId") {
            if run != trace {
                if let Some(index) = sender.automation_runs.iter().position(|r| r == trace) {
                    sender.automation_runs.remove(index);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        };
        sender.automation_run = deleted || sender.automation_pending;
        sender.automation_pending = false;
        // 桌面/手机轮次只能同步输出，不能凭常驻订阅增加 IM 审批入口。
        sender.im_interaction_run = im_trace;
        sender.reset_run_state();
        return PersistentEventDecision::RunStarted;
    }
    if let Some(run) = run_id {
        if terminal_runs.contains(run) {
            return PersistentEventDecision::Skip;
        }
        if sender.result_run_id.is_empty() {
            sender.result_run_id = run.to_string();
        }
    }
    if sender.result_source_command_id.is_some()
        && s(event, "inputId").is_some()
        && s(event, "inputId") != sender.result_source_command_id.as_deref()
    {
        return PersistentEventDecision::Skip;
    }
    if matches!(s(event, "type"), Some("task_complete" | "task_error")) {
        if let Some(run) = run_id {
            terminal_runs.insert(run);
        }
    }
    if !sender.im_interaction_run
        && matches!(s(event, "type"), Some("permission_request" | "elicitation_request"))
    {
        return PersistentEventDecision::Skip;
    }
    PersistentEventDecision::Process
}

impl BotsOrchestration {
    /// TS handleStreamEventImpl's group block (5453-5472): the latest
    /// state must still own this task and authorization, late inputs from a
    /// stopped continuation never overwrite the new run, and terminal events
    /// dedupe per input/trace/result run.
    pub fn task_stream_group_gate(
        &self,
        bot: &Value,
        context: &Value,
        sender: &TaskStreamSender,
        terminal_runs: &mut TerminalRuns,
        event: &Value,
    ) -> Result<bool, String> {
        let key = super::get_bot_state_key(context)?;
        let state = self.repo.read_state()?;
        let latest = state.get("bots").and_then(|b| b.get(&key));
        let current_bot = crate::bots_core::find_bot(&self.repo.read_config()?, s(bot, "id").unwrap_or(""));
        let Some(latest) = latest else { return Ok(false) };
        let group = latest.get("group").cloned().unwrap_or(Value::Null);
        if group.get("enabled").and_then(Value::as_bool) != Some(true) {
            return Ok(false);
        }
        if s(latest, "activeTaskId") != s(context, "activeTaskId") {
            return Ok(false);
        }
        let Some(current_bot) = current_bot else { return Ok(false) };
        if current_bot.get("enabled").and_then(Value::as_bool) != Some(true) {
            return Ok(false);
        }
        if s(&group, "ownerId") != s(&current_bot, "providerUserId") {
            return Ok(false);
        }
        if s(&group, "threadId").is_some()
            && sender.result_source_command_id.is_some()
            && s(event, "inputId").is_some()
            && s(event, "type") != Some("task_run_started")
            && s(event, "inputId") != sender.result_source_command_id.as_deref()
        {
            return Ok(false);
        }
        if matches!(s(event, "type"), Some("task_complete" | "task_error")) {
            let terminal_key = s(event, "inputId")
                .or_else(|| s(event, "traceId"))
                .or(if sender.result_run_id.is_empty() { None } else { Some(sender.result_run_id.as_str()) });
            if let Some(key) = terminal_key {
                if terminal_runs.contains(key) {
                    return Ok(false);
                }
                terminal_runs.insert(key);
            }
        }
        Ok(true)
    }
}

#[cfg(test)]
mod gate_tests2 {
    use super::*;
    use crate::bots_service::tests_support::*;

    fn fresh_sender() -> TaskStreamSender {
        TaskStreamSender::new(true, None, None, Some("pb1".into()))
    }

    #[test]
    fn run_started_resets_and_dedupes() {
        let mut sender = fresh_sender();
        let mut terminal = TerminalRuns::new();
        let event = json!({"type": "task_run_started", "inputId": "in1", "traceId": "tr1"});
        let d = gate_persistent_event(&mut sender, &mut terminal, &event, true);
        assert_eq!(d, PersistentEventDecision::RunStarted);
        assert_eq!(sender.result_run_id, "in1", "inputId wins over traceId");
        assert_eq!(sender.result_source_command_id.as_deref(), Some("in1"));
        assert!(sender.im_interaction_run, "IM trace grants the interaction entry");
        assert!(!sender.automation_run && !sender.automation_pending);
        // Same run again -> skip; same trace after terminal -> skip.
        assert_eq!(
            gate_persistent_event(&mut sender, &mut terminal, &event, true),
            PersistentEventDecision::Skip
        );
        terminal.insert("in1");
        assert_eq!(
            gate_persistent_event(&mut sender, &mut terminal, &json!({"type": "task_run_started", "inputId": "in1"}), false),
            PersistentEventDecision::Skip
        );
        // A fresh run without an IM trace blocks permission/elicitation.
        assert_eq!(
            gate_persistent_event(&mut sender, &mut terminal, &json!({"type": "task_run_started", "traceId": "tr2"}), false),
            PersistentEventDecision::RunStarted
        );
        assert!(!sender.im_interaction_run);
        assert_eq!(
            gate_persistent_event(&mut sender, &mut terminal, &json!({"type": "permission_request", "traceId": "tr2"}), false),
            PersistentEventDecision::Skip
        );
        assert_eq!(
            gate_persistent_event(&mut sender, &mut terminal, &json!({"type": "elicitation_request", "traceId": "tr2"}), false),
            PersistentEventDecision::Skip
        );
    }

    #[test]
    fn automation_run_attribution_and_source_command_gate() {
        let mut sender = fresh_sender().with_automation(Some("auto-run"));
        assert!(sender.automation_run && !sender.automation_pending);
        assert_eq!(sender.automation_runs, ["auto-run"]);
        let d = gate_persistent_event(
            &mut sender,
            &mut TerminalRuns::new(),
            &json!({"type": "task_run_started", "inputId": "auto-run", "traceId": "tr1"}),
            false,
        );
        assert_eq!(d, PersistentEventDecision::RunStarted);
        assert!(sender.automation_run, "run id consumed from the automation set");
        assert!(sender.automation_runs.is_empty());
        // A later event for a different input is dropped once a source exists.
        assert_eq!(
            gate_persistent_event(&mut sender, &mut TerminalRuns::new(), &json!({"type": "agent_message_chunk", "inputId": "other"}), false),
            PersistentEventDecision::Skip
        );
        assert_eq!(
            gate_persistent_event(&mut sender, &mut TerminalRuns::new(), &json!({"type": "agent_message_chunk", "inputId": "auto-run"}), false),
            PersistentEventDecision::Process
        );
        // Boolean automation: pending flips to run on the first start.
        let mut pending = fresh_sender().with_boolean_automation();
        assert!(pending.automation_pending);
        gate_persistent_event(
            &mut pending,
            &mut TerminalRuns::new(),
            &json!({"type": "task_run_started", "traceId": "tr9"}),
            false,
        );
        assert!(pending.automation_run && !pending.automation_pending);
    }

    #[test]
    fn terminal_runs_dedupe_and_evict_oldest() {
        let mut sender = fresh_sender();
        let mut terminal = TerminalRuns::new();
        let complete = json!({"type": "task_complete", "traceId": "tr1"});
        assert_eq!(gate_persistent_event(&mut sender, &mut terminal, &complete, false), PersistentEventDecision::Process);
        assert!(terminal.contains("tr1"));
        assert_eq!(gate_persistent_event(&mut sender, &mut terminal, &complete, false), PersistentEventDecision::Skip);
        for i in 0..130 {
            terminal.insert(&format!("run{i}"));
        }
        assert_eq!(terminal.len(), 128);
        assert!(!terminal.contains("run0"), "oldest evicted");
        assert!(!terminal.contains("run1"));
        assert!(terminal.contains("run129"));
    }

    #[test]
    fn group_gate_checks_latest_authority_and_terminal_dedupe() {
        let bot = json!({
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "providerUserId": "owner", "allowedWorkspaces": [],
            "allowedCommands": {"status": true, "new": true, "workspace": true, "model": true, "thoughtLevel": true, "reply": true},
            "currentOptions": {}, "replyMode": "assistant_changes",
        });
        let ctx = json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "group": {"chatId": "gc", "authorizationId": "a1", "enabled": true, "ownerId": "owner"},
        });
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let mut bots = Map::new();
        bots.insert(key.clone(), ctx.clone());
        let (o, _, _) = orchestration(json!({"bots": [bot.clone()]}), json!({"bots": Value::Object(bots)}));
        let sender = TaskStreamSender::new(false, None, None, None);
        let mut terminal = TerminalRuns::new();
        let chunk = json!({"type": "agent_message_chunk", "inputId": "in1"});
        assert!(o.task_stream_group_gate(&bot, &ctx, &sender, &mut terminal, &chunk).unwrap());
        // Task moved on: stored state has a different activeTaskId.
        let mut other = ctx.clone();
        other["activeTaskId"] = json!("t2");
        let mut bots = Map::new();
        bots.insert(key.clone(), other);
        let (o2, _, _) = orchestration(json!({"bots": [bot.clone()]}), json!({"bots": Value::Object(bots)}));
        assert!(!o2.task_stream_group_gate(&bot, &ctx, &sender, &mut terminal, &chunk).unwrap(), "stale activeTaskId drops");
        // Terminal dedupe by inputId.
        let complete = json!({"type": "task_complete", "inputId": "in1"});
        assert!(o.task_stream_group_gate(&bot, &ctx, &sender, &mut terminal, &complete).unwrap());
        assert!(!o.task_stream_group_gate(&bot, &ctx, &sender, &mut terminal, &complete).unwrap());
        // Disabled group drops everything.
        let mut disabled = ctx.clone();
        disabled["group"]["enabled"] = json!(false);
        let key = super::super::get_bot_state_key(&disabled).unwrap();
        let mut bots = Map::new();
        bots.insert(key, disabled);
        let (o, _, _) = orchestration(json!({"bots": [bot.clone()]}), json!({"bots": Value::Object(bots)}));
        assert!(!o.task_stream_group_gate(&bot, &ctx, &sender, &mut TerminalRuns::new(), &chunk).unwrap());
    }
}

// ===== handleStreamEventImpl arms (delta 47; TS 5377-5741 minus the
// permission/elicitation/terminal arms, which dispatch to the caller) =====

/// What the caller still owes after handle_task_stream_event returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamArmNext {
    /// The event was fully handled (or gated away).
    Done,
    /// TS 5741-5725 permission_request arm (selection card + pending options).
    PermissionRequest,
    /// TS 5726-5736: seal + handle_elicitation_request.
    ElicitationRequest,
    /// TS 5737-5742: clear pending elicitation + broadcast elicitation_resolved.
    ElicitationResponse,
    /// TS 5738-5907 task_complete/task_error arm.
    Terminal,
}

/// A streaming-card sync the arms asked for; the caller owns the
/// StreamingCardSyncGate and the card port (delta 48 wires the RPC itself).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamSyncRequest {
    pub event_type: String,
    pub force: bool,
}

/// The per-stream mutable state handle_task_stream_event shares across arms.
pub struct TaskStreamSession {
    pub sender: TaskStreamSender,
    pub buffer: AssistantReplyBuffer,
    pub timeline: StreamingCardTimeline,
    pub terminal_runs: TerminalRuns,
    /// TS streamSubscriptionKey: the taskStreamKey this stream watches; the
    /// persistent gate checks IM traces against it.
    pub stream_key: String,
    pub sync_requests: Vec<StreamSyncRequest>,
    /// TS streamingCardHandle / streamingCardSegmentIndex.
    pub card_handle: Option<crate::bots_providers::BotCardHandle>,
    pub card_segment_index: usize,
    /// Interaction arms collected from mirror-batch inner events; the
    /// handle_stream_event wrapper drains and dispatches them in order (the
    /// recursion inside handle_task_stream_event has no ports to dispatch
    /// with). Transient dispatch plumbing, not stream state.
    pub pending_arm_events: Vec<(StreamArmNext, Value)>,
}

impl TaskStreamSession {
    pub fn new(sender: TaskStreamSender, stream_key: String) -> Self {
        Self {
            sender,
            buffer: AssistantReplyBuffer::new(),
            timeline: StreamingCardTimeline::new(),
            terminal_runs: TerminalRuns::new(),
            stream_key,
            sync_requests: vec![],
            card_handle: None,
            card_segment_index: 0,
            pending_arm_events: vec![],
        }
    }

    /// TS task_run_started reset of the per-run streaming state (the caller
    /// resets its StreamingCardSyncGate too).
    fn reset_run(&mut self) {
        self.sender.reset_run_state();
        self.buffer = AssistantReplyBuffer::new();
        self.timeline = StreamingCardTimeline::new();
        self.sync_requests.clear();
        self.card_handle = None;
        self.card_segment_index = 0;
    }
}

/// TS getMode: group and automation streams pin summary_changes; private
/// streams follow the user's granularity for the provider.
pub fn task_stream_mode(bot: &Value, user: &Value, context: &Value, sender: &TaskStreamSender) -> String {
    if context.get("group").map(|g| g.is_object()).unwrap_or(false) || sender.automation_run {
        "summary_changes".to_string()
    } else {
        crate::bots_core::normalize_reply_granularity(
            s(bot, "provider").unwrap_or(""),
            user.get("replyMode").and_then(Value::as_str),
        )
        .to_string()
    }
}

/// The group gate with an already-read `latest` state, so one event's
/// authority check, turn_steer arm, and attribution arm all see the same
/// snapshot like TS does (5453-5472).
#[allow(clippy::too_many_arguments)]
fn group_gate_with_latest(
    latest: Option<&Value>,
    current_bot: Option<&Value>,
    context: &Value,
    sender: &TaskStreamSender,
    terminal_runs: &mut TerminalRuns,
    event: &Value,
) -> bool {
    let Some(latest) = latest else { return false };
    let group = latest.get("group").cloned().unwrap_or(Value::Null);
    if group.get("enabled").and_then(Value::as_bool) != Some(true) {
        return false;
    }
    if s(latest, "activeTaskId") != s(context, "activeTaskId") {
        return false;
    }
    let Some(current_bot) = current_bot else { return false };
    if current_bot.get("enabled").and_then(Value::as_bool) != Some(true) {
        return false;
    }
    if s(&group, "ownerId") != s(current_bot, "providerUserId") {
        return false;
    }
    if s(&group, "threadId").is_some()
        && sender.result_source_command_id.is_some()
        && s(event, "inputId").is_some()
        && s(event, "type") != Some("task_run_started")
        && s(event, "inputId") != sender.result_source_command_id.as_deref()
    {
        return false;
    }
    if matches!(s(event, "type"), Some("task_complete" | "task_error")) {
        let terminal_key = s(event, "inputId")
            .or_else(|| s(event, "traceId"))
            .or(if sender.result_run_id.is_empty() { None } else { Some(sender.result_run_id.as_str()) });
        if let Some(key) = terminal_key {
            if terminal_runs.contains(key) {
                return false;
            }
            terminal_runs.insert(key);
        }
    }
    true
}

/// Deduped sender ids, JS Set-insertion order preserved.
fn dedupe_ids(ids: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for id in ids {
        if !out.iter().any(|x| x == &id) {
            out.push(id);
        }
    }
    out
}

impl BotsOrchestration {
    /// TS broadcastTaskStreamEvent (3305-3322): fire-and-forget
    /// bots:task-stream broadcast.
    pub fn broadcast_task_stream_event(&self, context: &Value, event: &Value) {
        let Some(broadcast) = &self.broadcast else { return };
        let mut payload = Map::new();
        payload.insert(
            "workspacePath".into(),
            context.get("workspacePath").cloned().unwrap_or(Value::Null),
        );
        payload.insert(
            "workspaceIdentity".into(),
            context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
        );
        payload.insert(
            "taskId".into(),
            event.get("taskId").cloned().unwrap_or(Value::Null),
        );
        payload.insert("event".into(), event.clone());
        payload.insert("updatedAt".into(), Value::from((self.now)()));
        broadcast.send(
            super::message::BOT_TASK_STREAM_BROADCAST_CHANNEL,
            Value::Object(payload),
        );
    }

    /// TS handleStreamEventImpl minus the permission/elicitation/terminal
    /// arms: mirror batch replay, automation filter, persistent and group
    /// gates, turn_steer_status, input attribution, live status, message /
    /// thought / tool-call content arms with buffer flush and streaming-card
    /// append + sync requests. Returns what the caller still owes.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_task_stream_event(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &mut Value,
        context: &mut Value,
        event: &Value,
        should_broadcast: bool,
        streaming_adapter_supported: bool,
        outbound: &OutboundService,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
        depth: u32,
    ) -> Result<StreamArmNext, String> {
        if session.sender.disposed {
            return Ok(StreamArmNext::Done);
        }
        let event_type = s(event, "type").unwrap_or("").to_string();

        // TS 5379-5394: workspace mirror batches replay their stream ops.
        if event_type == "task_stream_mirror_batch" {
            if should_broadcast {
                self.broadcast_task_stream_event(context, event);
            }
            // Deviation: TS recurses unbounded on malformed nested batches;
            // a depth cap turns a pathological payload into a no-op instead
            // of a stack overflow. Real batches nest at most once.
            if depth >= 16 {
                return Ok(StreamArmNext::Done);
            }
            if let Some(ops) = event.get("ops").and_then(Value::as_array) {
                for op in ops {
                    if op.get("kind").and_then(Value::as_str) != Some("stream_event") {
                        continue;
                    }
                    let Some(inner) = op.get("event") else { continue };
                    let inner_next = self.handle_task_stream_event(
                        session, bot, user, actor, context, inner, false,
                        streaming_adapter_supported, outbound, credential_loaded,
                        on_delivery_result, depth + 1,
                    )?;
                    if inner_next != StreamArmNext::Done {
                        session.pending_arm_events.push((inner_next, inner.clone()));
                    }
                }
            }
            return Ok(StreamArmNext::Done);
        }

        // TS 5395-5400: a string-attributed automation only sees its own run.
        if let Some(automation) = session.sender.automation.clone() {
            if !session.sender.persistent_private
                && s(event, "traceId") != Some(automation.as_str())
                && s(event, "inputId") != Some(automation.as_str())
            {
                return Ok(StreamArmNext::Done);
            }
        }

        // TS 5401-5451: the persistent-private block.
        if session.sender.persistent_private {
            if !self.task_stream_private_authorized(bot, actor, context, &mut session.sender)? {
                return Ok(StreamArmNext::Done);
            }
            let im_trace = s(event, "traceId")
                .map(|trace| {
                    self.private_im_traces
                        .lock()
                        .unwrap()
                        .contains(&json!([session.stream_key, trace]).to_string())
                })
                .unwrap_or(false);
            match gate_persistent_event(&mut session.sender, &mut session.terminal_runs, event, im_trace) {
                PersistentEventDecision::Skip => return Ok(StreamArmNext::Done),
                PersistentEventDecision::RunStarted => session.reset_run(),
                PersistentEventDecision::Process => {}
            }
        }

        // TS 5453-5566: the group block.
        let mut latest_holder: Option<Value> = None;
        if context.get("group").map(|g| g.is_object()).unwrap_or(false) {
            let key = super::get_bot_state_key(context)?;
            let state = self.repo.read_state()?;
            let latest = state.get("bots").and_then(|b| b.get(&key)).cloned();
            let current_bot =
                crate::bots_core::find_bot(&self.repo.read_config()?, s(bot, "id").unwrap_or(""));
            if !group_gate_with_latest(
                latest.as_ref(),
                current_bot.as_ref(),
                context,
                &session.sender,
                &mut session.terminal_runs,
                event,
            ) {
                return Ok(StreamArmNext::Done);
            }
            let latest = latest.expect("gate requires latest");
            let latest_group = latest.get("group").cloned().unwrap_or(Value::Null);

            // TS 5473-5525: queued-input steer updates and their notices.
            if event_type == "turn_steer_status" && s(event, "status") != Some("drained") {
                let reason = s(event, "reason").unwrap_or("");
                let reaction = if reason == "session_resumed" { "discarded" } else { "cancelled" };
                let status = s(event, "status").unwrap_or("");
                for id in str_vec(event.get("pendingInputIds")) {
                    let Some(input) = latest_group.get("inputs").and_then(|i| i.get(&id)) else {
                        continue;
                    };
                    if s(input, "taskId") != s(context, "activeTaskId") {
                        continue;
                    }
                    let source = input.get("source").cloned().unwrap_or(Value::Null);
                    outbound.update_group_input_reaction(
                        bot,
                        context,
                        s(&source, "messageId"),
                        reaction,
                    );
                    // 话题不再提供排队/Steer 交互；旧运行丢弃事件只更新原输入状态与表情。
                    if s(&latest_group, "threadId").is_some() {
                        continue;
                    }
                    let text = if reason == "session_resumed" {
                        "Queued input was discarded after runtime restart; it was not executed."
                    } else {
                        "Queued input was removed or rejected; it will not execute."
                    };
                    let mut input_actor = actor.clone();
                    if let Some(a) = input_actor.as_object_mut() {
                        a.insert(
                            "providerUserId".into(),
                            source.get("senderId").cloned().unwrap_or(Value::Null),
                        );
                        a.insert(
                            "providerMessageId".into(),
                            source.get("messageId").cloned().unwrap_or(Value::Null),
                        );
                        if let Some(mb) = source.get("mentionedBot") {
                            a.insert("mentionedBot".into(), mb.clone());
                        }
                        a.insert(
                            "threadId".into(),
                            source
                                .get("threadId")
                                .cloned()
                                .or_else(|| latest_group.get("threadId").cloned())
                                .unwrap_or(Value::Null),
                        );
                        a.insert(
                            "rootMessageId".into(),
                            source
                                .get("rootMessageId")
                                .cloned()
                                .or_else(|| latest_group.get("rootMessageId").cloned())
                                .unwrap_or(Value::Null),
                        );
                        a.insert(
                            "conversationThreadId".into(),
                            latest_group.get("threadId").cloned().unwrap_or(Value::Null),
                        );
                    }
                    let mut message = super::inbound::create_outbound(&input_actor, text);
                    if let Some(m) = message.as_object_mut() {
                        if let Some(task) = context.get("activeTaskId").cloned() {
                            m.insert("groupTaskId".into(), task);
                        }
                        m.insert("groupCard".into(), group_card_for(&input_actor, context));
                        m.insert(
                            "replyToMessageId".into(),
                            source.get("messageId").cloned().unwrap_or(Value::Null),
                        );
                        m.insert(
                            "deliveryId".into(),
                            Value::String(sha256_hex(&format!("{id}:{status}:{reason}"))),
                        );
                    }
                    outbound.send_outbound(bot, &message, None)?;
                }
                return Ok(StreamArmNext::Done);
            }

            // TS 5526-5551: input attribution for this run.
            if event_type == "task_run_started" {
                session.sender.result_input_origin =
                    s(event, "inputOrigin").unwrap_or("desktop").to_string();
            }
            if event_type == "task_run_started" || s(event, "inputId").is_some() {
                let source = s(event, "inputId")
                    .and_then(|id| latest_group.get("inputs").and_then(|i| i.get(id)))
                    .and_then(|input| input.get("source"))
                    .cloned();
                let is_topic_reply = source
                    .as_ref()
                    .and_then(|src| src.get("threadId"))
                    .and_then(Value::as_str)
                    .is_some()
                    || s(&latest_group, "threadId").is_some();
                let mut mentioned: Option<Vec<String>> = source.as_ref().map(|src| {
                    let items: Vec<Value> = src
                        .get("messages")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_else(|| vec![src.clone()]);
                    dedupe_ids(
                        items
                            .iter()
                            .filter(|item| {
                                !is_topic_reply
                                    || item.get("mentionedBot").and_then(Value::as_bool) == Some(true)
                            })
                            .filter_map(|item| {
                                item.get("senderId").and_then(Value::as_str).map(str::to_string)
                            })
                            .collect(),
                    )
                });
                if mentioned.as_ref().map(|m| m.is_empty()).unwrap_or(false) {
                    mentioned = None;
                }
                session.sender.result_mentioned_user_ids = mentioned;
                if let Some(a) = actor.as_object_mut() {
                    a.insert(
                        "providerUserId".into(),
                        source
                            .as_ref()
                            .and_then(|src| src.get("senderId"))
                            .cloned()
                            .or_else(|| latest_group.get("ownerId").cloned())
                            .unwrap_or(Value::Null),
                    );
                    let display = source
                        .as_ref()
                        .and_then(|src| src.get("senderName"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| {
                            if session.sender.result_input_origin == "mobile" {
                                "Mobile Web".to_string()
                            } else {
                                "Desktop".to_string()
                            }
                        });
                    a.insert("displayName".into(), Value::String(display));
                    match source.as_ref().and_then(|src| src.get("messageId")) {
                        Some(v) => {
                            a.insert("providerMessageId".into(), v.clone());
                        }
                        None => {
                            a.remove("providerMessageId");
                        }
                    }
                    match source.as_ref().and_then(|src| src.get("mentionedBot")) {
                        Some(v) => {
                            a.insert("mentionedBot".into(), v.clone());
                        }
                        None => {
                            a.remove("mentionedBot");
                        }
                    }
                    a.insert(
                        "threadId".into(),
                        source
                            .as_ref()
                            .and_then(|src| src.get("threadId"))
                            .cloned()
                            .or_else(|| latest_group.get("threadId").cloned())
                            .unwrap_or(Value::Null),
                    );
                    a.insert(
                        "rootMessageId".into(),
                        source
                            .as_ref()
                            .and_then(|src| src.get("rootMessageId"))
                            .cloned()
                            .or_else(|| latest_group.get("rootMessageId").cloned())
                            .unwrap_or(Value::Null),
                    );
                    let source_thread = source
                        .as_ref()
                        .and_then(|src| src.get("threadId"))
                        .and_then(Value::as_str);
                    let group_thread = s(&latest_group, "threadId");
                    match (source_thread, group_thread) {
                        (Some(st), gt) if Some(st) != gt => {
                            a.insert(
                                "conversationThreadId".into(),
                                gt.map(|g| Value::String(g.to_string())).unwrap_or(Value::Null),
                            );
                        }
                        _ => {
                            a.remove("conversationThreadId");
                        }
                    }
                }
                let mut new_group = latest_group.clone();
                if let Some(g) = new_group.as_object_mut() {
                    match source.as_ref().and_then(|src| src.get("senderId")) {
                        Some(v) => {
                            g.insert("initiatorId".into(), v.clone());
                        }
                        None => {
                            g.remove("initiatorId");
                        }
                    }
                }
                if let Some(c) = context.as_object_mut() {
                    c.insert("group".into(), new_group);
                }
            }

            // TS 5552-5566: group run start resets and persists.
            if event_type == "task_run_started" {
                outbound.update_group_input_reaction(
                    bot,
                    context,
                    s(actor, "providerMessageId"),
                    "working",
                );
                session.sender.result_run_id = s(event, "inputId")
                    .or_else(|| s(event, "traceId"))
                    .unwrap_or("")
                    .to_string();
                session.sender.result_source_command_id =
                    s(event, "inputId").map(str::to_string);
                session.sender.result_part = 0;
                session.reset_run();
                self.write_context(
                    context,
                    false,
                    Some(s(context, "activeTaskId")),
                )?;
            }
            latest_holder = Some(latest);
        }
        drop(latest_holder);

        // TS 5567-5570: a group result without a run id yet still attributes.
        if context.get("group").map(|g| g.is_object()).unwrap_or(false)
            && session.sender.result_run_id.is_empty()
        {
            session.sender.result_run_id = s(event, "inputId")
                .or_else(|| s(event, "traceId"))
                .unwrap_or("")
                .to_string();
            session.sender.result_source_command_id = s(event, "inputId").map(str::to_string);
        }

        if should_broadcast {
            self.broadcast_task_stream_event(context, event);
        }
        crate::bots_reply::update_live_status_progress(
            &mut crate::lock_recover(&self.live_status_progress),
            event,
        );

        let streaming_supported = crate::bots_service::streaming_card::supports_streaming_card_reply(
            bot,
            user,
            context.get("group").map(|g| g.is_object()).unwrap_or(false)
                || session.sender.automation_run,
            streaming_adapter_supported,
        );
        let mode = task_stream_mode(bot, user, context, &session.sender);

        // TS 5573-5590: assistant text chunks.
        if event_type == "agent_message_chunk" {
            let content = s(event, "content").unwrap_or("");
            crate::bots_reply::append_assistant_message_part(
                &mut session.sender.assistant_parts,
                json!({"type": "content", "content": content}),
            );
            if streaming_supported {
                session.timeline.append_message_chunk(content);
                session.sync_requests.push(StreamSyncRequest {
                    event_type: event_type.clone(),
                    force: false,
                });
                return Ok(StreamArmNext::Done);
            }
            if mode != "summary_changes" {
                session.buffer.push_chunk(content);
                for text in session.buffer.flush(false, &mode, streaming_supported) {
                    let message = super::inbound::create_outbound(actor, &text);
                    self.task_stream_send_outbound(
                        bot, actor, context, &message, &mut session.sender, outbound,
                        credential_loaded, on_delivery_result,
                    )?;
                }
            }
            return Ok(StreamArmNext::Done);
        }

        // TS 5591-5595: thought chunks join the parts but never send alone.
        if event_type == "agent_thought_chunk" {
            crate::bots_reply::append_assistant_message_part(
                &mut session.sender.assistant_parts,
                json!({"type": "thought", "content": s(event, "content").unwrap_or("")}),
            );
        }

        // TS 5596-5608: tool-call part boundaries and streaming card tools.
        if event_type == "tool_call" || event_type == "tool_call_update" {
            if streaming_supported {
                session.timeline.append_tool(s(event, "toolId").unwrap_or(""));
            }
            if !streaming_supported {
                for text in session.buffer.flush(true, &mode, streaming_supported) {
                    let message = super::inbound::create_outbound(actor, &text);
                    self.task_stream_send_outbound(
                        bot, actor, context, &message, &mut session.sender, outbound,
                        credential_loaded, on_delivery_result,
                    )?;
                }
            }
            let tool_id = s(event, "toolId").unwrap_or("");
            if !session.sender.assistant_part_tool_ids.iter().any(|t| t == tool_id) {
                session.sender.assistant_part_tool_ids.push(tool_id.to_string());
                crate::bots_reply::append_assistant_message_part(
                    &mut session.sender.assistant_parts,
                    json!({"type": "tool-call", "toolId": tool_id}),
                );
            }
        }
        session.sender.tool_calls.update(event);
        if event_type == "tool_call" && streaming_supported {
            session.sync_requests.push(StreamSyncRequest {
                event_type: event_type.clone(),
                force: true,
            });
        }
        if event_type == "tool_call_update" && streaming_supported {
            session.sync_requests.push(StreamSyncRequest {
                event_type: event_type.clone(),
                force: crate::bots_reply::is_tool_call_reply_terminal(s(event, "status")),
            });
        }

        // TS 5625-5641: terminal tool-call replies in toolcalls mode.
        if event_type == "tool_call_update"
            && mode == "assistant_toolcalls_changes"
            && crate::bots_reply::is_tool_call_reply_terminal(s(event, "status"))
            && !session
                .sender
                .sent_tool_call_reply_ids
                .iter()
                .any(|t| t == s(event, "toolId").unwrap_or(""))
        {
            let tool_id = s(event, "toolId").unwrap_or("");
            if let Some(tool_call) = session.sender.tool_calls.get(tool_id).cloned() {
                session.sender.sent_tool_call_reply_ids.push(tool_id.to_string());
                session.sender.sent_any_assistant_reply = true;
                let text = crate::bots_reply::format_tool_call_reply(
                    &tool_call,
                    &crate::bots_reply::FormatOptions {
                        workspace_path: s(context, "workspacePath").map(str::to_string),
                        locale: Some("en-US".to_string()),
                    },
                );
                let message = super::inbound::create_outbound(actor, &text);
                self.task_stream_send_outbound(
                    bot, actor, context, &message, &mut session.sender, outbound,
                    credential_loaded, on_delivery_result,
                )?;
            }
        }

        Ok(match event_type.as_str() {
            "permission_request" => StreamArmNext::PermissionRequest,
            "elicitation_request" => StreamArmNext::ElicitationRequest,
            "elicitation_response" => StreamArmNext::ElicitationResponse,
            "task_complete" | "task_error" => StreamArmNext::Terminal,
            _ => StreamArmNext::Done,
        })
    }
}

#[cfg(test)]
mod arm_tests {
    use super::*;
    use super::tests::{bot, group_actor, group_context, no_result, private_actor, private_context, rig, rig_with_broadcast};

    fn telegram_session(persistent: bool) -> TaskStreamSession {
        TaskStreamSession::new(
            TaskStreamSender::new(persistent, None, None, None),
            "ws1::t1::conv".to_string(),
        )
    }

    fn user(mode: &str) -> Value {
        json!({"replyMode": mode})
    }

    fn chunk(task: &str, content: &str) -> Value {
        json!({"type": "agent_message_chunk", "taskId": task, "content": content})
    }

    #[test]
    fn mirror_batch_replays_stream_ops_without_double_broadcast() {
        let (o, rec, outbound, broadcast) = rig_with_broadcast(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let mut session = telegram_session(false);
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let batch = json!({
            "type": "task_stream_mirror_batch", "taskId": "t1",
            "ops": [
                {"kind": "stream_event", "event": chunk("t1", "a")},
                {"kind": "snapshot"},
                {"kind": "stream_event", "event": chunk("t1", "b")},
            ],
        });
        let next = o
            .handle_task_stream_event(
                &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
                &mut context, &batch, true, false, &outbound, &|_| true, &no_result, 0,
            )
            .unwrap();
        assert_eq!(next, StreamArmNext::Done);
        assert_eq!(session.buffer.buffer(), "ab", "both inner chunks replayed");
        assert!(crate::lock_recover(&rec.sends).is_empty());
        assert_eq!(
            crate::lock_recover(&o.live_status_progress).get("t1"),
            Some(&("message".to_string(), "ab".to_string())),
            "inner chunks update live status"
        );
        // Only the batch itself broadcasts; inner ops recurse with false.
        assert_eq!(
            crate::bots_service::tests_support::broadcast_count(&broadcast, "bots:task-stream"),
            1
        );
    }

    #[test]
    fn automation_string_filter_drops_foreign_runs() {
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let mut sender = TaskStreamSender::new(false, None, None, None).with_automation(Some("runA"));
        assert_eq!(sender.automation.as_deref(), Some("runA"));
        sender.automation_runs.clear();
        let mut session = TaskStreamSession::new(sender, "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let foreign = json!({"type": "agent_message_chunk", "taskId": "t1", "content": "x", "traceId": "runB"});
        o.handle_task_stream_event(
            &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
            &mut context, &foreign, false, false, &outbound, &|_| true, &no_result, 0,
        )
        .unwrap();
        assert!(session.buffer.buffer().is_empty(), "foreign run dropped");
        let own = json!({"type": "agent_message_chunk", "taskId": "t1", "content": "y", "inputId": "runA"});
        o.handle_task_stream_event(
            &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
            &mut context, &own, false, false, &outbound, &|_| true, &no_result, 0,
        )
        .unwrap();
        // Automation runs pin summary_changes: the chunk joins the parts for
        // the completion summary instead of the discrete-message buffer.
        assert!(session.buffer.buffer().is_empty());
        assert_eq!(
            session.sender.assistant_parts,
            vec![json!({"type": "content", "content": "y"})],
            "the automation's own run is processed"
        );
        let _ = rec;
    }

    #[test]
    fn chunk_arms_buffer_and_force_flush_on_tool_call() {
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let mut session = telegram_session(false);
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        for content in ["hello ", "world"] {
            o.handle_task_stream_event(
                &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
                &mut context, &chunk("t1", content), false, false, &outbound, &|_| true, &no_result, 0,
            )
            .unwrap();
        }
        assert!(crate::lock_recover(&rec.sends).is_empty(), "non-force flush holds short text");
        assert_eq!(
            session.sender.assistant_parts,
            vec![json!({"type": "content", "content": "hello world"})],
            "consecutive chunks merge into one content part"
        );
        let tool = json!({"type": "tool_call", "taskId": "t1", "toolId": "tc1", "title": "Bash", "kind": "bash", "input": {"command": "ls"}});
        o.handle_task_stream_event(
            &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
            &mut context, &tool, false, false, &outbound, &|_| true, &no_result, 0,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1, "tool call force-flushes the buffer");
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("hello world"));
        drop(sends);
        assert_eq!(
            session.sender.assistant_parts,
            vec![
                json!({"type": "content", "content": "hello world"}),
                json!({"type": "tool-call", "toolId": "tc1"}),
            ]
        );
        assert!(session.sender.tool_calls.get("tc1").is_some());
        assert!(session.buffer.sent_any());
    }

    #[test]
    fn toolcalls_mode_sends_terminal_tool_reply_once() {
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let mut session = telegram_session(false);
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let tool = json!({"type": "tool_call", "taskId": "t1", "toolId": "tc1", "title": "Bash", "kind": "bash", "input": {"command": "ls -la"}});
        o.handle_task_stream_event(
            &mut session, &bot("telegram"), &user("assistant_toolcalls_changes"), &mut actor,
            &mut context, &tool, false, false, &outbound, &|_| true, &no_result, 0,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).is_empty(), "no reply before a terminal update");
        let update = json!({"type": "tool_call_update", "taskId": "t1", "toolId": "tc1", "status": "completed"});
        for _ in 0..2 {
            o.handle_task_stream_event(
                &mut session, &bot("telegram"), &user("assistant_toolcalls_changes"), &mut actor,
                &mut context, &update, false, false, &outbound, &|_| true, &no_result, 0,
            )
            .unwrap();
        }
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1, "terminal tool reply sent once");
        let text = sends[0].get("text").and_then(Value::as_str).unwrap_or("");
        assert!(text.contains("ls -la"), "summary line carries the command: {text}");
    }

    #[test]
    fn live_status_progress_accumulates_switches_and_truncates() {
        let mut map = std::collections::HashMap::new();
        crate::bots_reply::update_live_status_progress(&mut map, &chunk("t1", "hello "));
        crate::bots_reply::update_live_status_progress(&mut map, &chunk("t1", "world"));
        // TS concatenates the normalized (trimmed) chunks verbatim.
        assert_eq!(map.get("t1"), Some(&("message".into(), "helloworld".into())));
        crate::bots_reply::update_live_status_progress(
            &mut map,
            &json!({"type": "agent_thought_chunk", "taskId": "t1", "content": "thinking"}),
        );
        assert_eq!(map.get("t1"), Some(&("thought".into(), "thinking".into())), "a kind switch replaces");
        crate::bots_reply::update_live_status_progress(
            &mut map,
            &json!({"type": "tool_call", "taskId": "t1", "title": "Bash", "input": {"command": "ls"}}),
        );
        assert_eq!(map.get("t1"), Some(&("tool".into(), "Bash: ls".into())));
        crate::bots_reply::update_live_status_progress(
            &mut map,
            &json!({"type": "agent_message_chunk", "taskId": "t1", "content": "   "}),
        );
        assert_eq!(map.get("t1").map(|(k, _)| k.as_str()), Some("tool"), "blank chunks ignored");
        let long = "x".repeat(1500);
        let mut map = std::collections::HashMap::new();
        crate::bots_reply::update_live_status_progress(&mut map, &chunk("t1", &long));
        assert_eq!(map.get("t1").map(|(_, t)| t.chars().count()), Some(1000), "tail kept at 1000");
    }

    #[test]
    fn turn_steer_notifies_and_reacts_per_pending_input() {
        let mut group = group_context();
        group["group"] = json!({"chatId": "gc", "authorizationId": "a1", "enabled": true, "ownerId": "owner"});
        let key = super::super::get_bot_state_key(&group).unwrap();
        let latest = json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "group": {
                "chatId": "gc", "authorizationId": "a1", "enabled": true, "ownerId": "owner",
                "inputs": {
                    "in1": {"taskId": "t1", "source": {"senderId": "u2", "messageId": "m9", "mentionedBot": true}},
                    "in2": {"taskId": "OTHER", "source": {"senderId": "u3", "messageId": "m10"}},
                },
            },
        });
        let state = json!({"bots": {key: latest}});
        // Telegram takes the plain adapter path so the built message is
        // asserted verbatim; feishu routes groupTaskId+deliveryId messages
        // through the delivery-result flow (covered in outbound.rs tests).
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let mut session = telegram_session(false);
        let mut actor = group_actor("telegram");
        let mut context = group;
        let event = json!({
            "type": "turn_steer_status", "taskId": "t1", "status": "steered",
            "reason": "session_resumed", "pendingInputIds": ["in1", "in2"],
        });
        let next = o
            .handle_task_stream_event(
                &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
                &mut context, &event, false, false, &outbound, &|_| true, &no_result, 0,
            )
            .unwrap();
        assert_eq!(next, StreamArmNext::Done);
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1, "only the current-task input is notified");
        let msg = &sends[0];
        assert_eq!(
            msg.get("text").and_then(Value::as_str),
            Some("Queued input was discarded after runtime restart; it was not executed.")
        );
        // createOutbound targets the group chat.
        assert_eq!(msg.get("providerUserId").and_then(Value::as_str), Some("gc"));
        assert_eq!(msg.get("replyToMessageId").and_then(Value::as_str), Some("m9"));
        assert_eq!(msg.get("groupTaskId").and_then(Value::as_str), Some("t1"));
        assert_eq!(
            msg.get("deliveryId").and_then(Value::as_str),
            Some(sha256_hex("in1:steered:session_resumed").as_str())
        );
    }

    #[test]
    fn group_run_started_attributes_input_and_resets_run_state() {
        let group = group_context();
        let key = super::super::get_bot_state_key(&group).unwrap();
        let latest = json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "group": {
                "chatId": "gc", "authorizationId": "a1", "enabled": true, "ownerId": "owner", "threadId": "th1",
                "inputs": {
                    "in1": {"taskId": "t1", "source": {"senderId": "u2", "senderName": "Sue", "messageId": "m9", "mentionedBot": true}},
                },
            },
        });
        let state = json!({"bots": {key.clone(): latest}});
        let (o, _, outbound) = rig(json!({"bots": [bot("feishu")]}), state);
        let mut session = telegram_session(false);
        session.sender.assistant_parts = vec![json!({"type": "content", "content": "stale"})];
        session.buffer.push_chunk("stale");
        let mut actor = group_actor("feishu");
        let mut context = group;
        let event = json!({"type": "task_run_started", "taskId": "t1", "inputId": "in1", "traceId": "tr1"});
        o.handle_task_stream_event(
            &mut session, &bot("feishu"), &user("assistant_changes"), &mut actor,
            &mut context, &event, false, false, &outbound, &|_| true, &no_result, 0,
        )
        .unwrap();
        assert_eq!(actor.get("providerUserId").and_then(Value::as_str), Some("u2"));
        assert_eq!(actor.get("displayName").and_then(Value::as_str), Some("Sue"));
        assert_eq!(actor.get("providerMessageId").and_then(Value::as_str), Some("m9"));
        assert_eq!(actor.get("threadId").and_then(Value::as_str), Some("th1"));
        assert!(actor.get("conversationThreadId").is_none(), "same-thread replies drop the key");
        assert_eq!(
            context.pointer("/group/initiatorId").and_then(Value::as_str),
            Some("u2")
        );
        assert_eq!(session.sender.result_run_id, "in1");
        assert_eq!(session.sender.result_source_command_id.as_deref(), Some("in1"));
        assert_eq!(session.sender.result_part, 0);
        assert_eq!(session.sender.result_mentioned_user_ids, Some(vec!["u2".to_string()]));
        assert!(session.sender.assistant_parts.is_empty(), "run start resets the parts");
        assert!(session.buffer.buffer().is_empty(), "run start resets the buffer");
        // write_context persisted the new group state.
        let state = o.repo.read_state().unwrap();
        assert_eq!(
            state.pointer(&format!("/bots/{}/group/initiatorId", key.replace('/', "~1")))
                .and_then(Value::as_str),
            Some("u2")
        );
    }

    #[test]
    fn streaming_card_path_appends_and_requests_sync() {
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let mut session = telegram_session(false);
        let mut actor = private_actor("feishu");
        let mut context = private_context();
        let events = [
            chunk("t1", "hi"),
            json!({"type": "tool_call", "taskId": "t1", "toolId": "tc1", "title": "Bash", "kind": "bash"}),
            json!({"type": "tool_call_update", "taskId": "t1", "toolId": "tc1", "status": "running"}),
            json!({"type": "tool_call_update", "taskId": "t1", "toolId": "tc1", "status": "completed"}),
        ];
        for event in &events {
            o.handle_task_stream_event(
                &mut session, &bot("feishu"), &user("assistant_changes"), &mut actor,
                &mut context, event, false, true, &outbound, &|_| true, &no_result, 0,
            )
            .unwrap();
        }
        assert!(crate::lock_recover(&rec.sends).is_empty(), "the card owns the text");
        assert!(session.buffer.buffer().is_empty());
        assert_eq!(
            session.sync_requests,
            vec![
                StreamSyncRequest { event_type: "agent_message_chunk".into(), force: false },
                StreamSyncRequest { event_type: "tool_call".into(), force: true },
                StreamSyncRequest { event_type: "tool_call_update".into(), force: false },
                StreamSyncRequest { event_type: "tool_call_update".into(), force: true },
            ]
        );
        assert!(session.timeline.has_message_text());
    }

    #[test]
    fn interaction_and_terminal_events_dispatch_to_the_caller() {
        let (o, _, outbound) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let mut session = telegram_session(false);
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        for (event, expected) in [
            (json!({"type": "permission_request", "taskId": "t1", "requestId": "r1"}), StreamArmNext::PermissionRequest),
            (json!({"type": "elicitation_request", "taskId": "t1", "requestId": "r2", "questions": []}), StreamArmNext::ElicitationRequest),
            (json!({"type": "elicitation_response", "taskId": "t1", "requestId": "r2"}), StreamArmNext::ElicitationResponse),
            (json!({"type": "task_complete", "taskId": "t1", "traceId": "tr9"}), StreamArmNext::Terminal),
            (json!({"type": "task_error", "taskId": "t1", "traceId": "tr9", "error": "x"}), StreamArmNext::Terminal),
            (json!({"type": "task_progress", "taskId": "t1"}), StreamArmNext::Done),
        ] {
            let next = o
                .handle_task_stream_event(
                    &mut session, &bot("telegram"), &user("assistant_changes"), &mut actor,
                    &mut context, &event, false, false, &outbound, &|_| true, &no_result, 0,
                )
                .unwrap();
            assert_eq!(next, expected, "event {event}");
        }
    }

    #[test]
    fn broadcast_task_stream_event_payload_shape() {
        let (o, _, _, broadcast) = rig_with_broadcast(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let context = private_context();
        let event = chunk("t1", "x");
        o.broadcast_task_stream_event(&context, &event);
        let broadcasts = crate::bots_service::tests_support::broadcast_payloads(&broadcast, "bots:task-stream");
        assert_eq!(broadcasts.len(), 1);
        let payload = &broadcasts[0];
        assert_eq!(payload.get("taskId").and_then(Value::as_str), Some("t1"));
        assert_eq!(payload.get("workspacePath").and_then(Value::as_str), Some("/w"));
        assert_eq!(payload.get("event"), Some(&event));
        assert!(payload.get("updatedAt").is_some());
    }
}

// ===== streaming card sync + seal (delta 48; TS 5231-5355) =====

impl BotsOrchestration {
    /// TS syncStreamingCardReply: gate (backoff before force, circuit),
    /// segment loop over split states, create-then-update with the segment
    /// rollover rule, and the failure recording (persistent-private delivery
    /// flags + onDeliveryResult). Card failures are swallowed like TS's
    /// catch; only repo/system errors propagate. The TS promise queue is
    /// unnecessary: port calls are synchronous. `trigger` is log-parity only.
    #[allow(clippy::too_many_arguments)]
    pub fn sync_streaming_card_reply(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &Value,
        context: &Value,
        port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        trigger: &str,
        force: bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        let _ = trigger;
        let streaming_supported = super::streaming_card::supports_streaming_card_reply(
            bot,
            user,
            context.get("group").map(|g| g.is_object()).unwrap_or(false)
                || session.sender.automation_run,
            port.supports_streaming_cards(bot),
        );
        if !streaming_supported
            || (session.sender.persistent_private && session.sender.private_card_delivery_unknown)
        {
            return Ok(());
        }
        let now = (self.now)();
        if !gate.may_attempt(now, session.card_handle.is_some(), force) {
            return Ok(());
        }
        let state = crate::bots_providers::BotStreamingReplyCardState {
            provider_user_id: s(actor, "providerUserId").unwrap_or("").to_string(),
            locale: Some("en-US".to_string()),
            blocks: session
                .timeline
                .build_blocks(s(context, "workspacePath"), &session.sender.tool_calls),
            status: session.timeline.status().as_str().to_string(),
        };
        let states = port.split_states(&state);
        let attempt: Result<(), String> = (|| {
            let start = session.card_segment_index.min(states.len().saturating_sub(1));
            for index in start..states.len() {
                if session.sender.disposed
                    || !self.task_stream_private_authorized(
                        bot,
                        actor,
                        context,
                        &mut session.sender,
                    )?
                {
                    return Ok(());
                }
                let segment = &states[index];
                match &session.card_handle {
                    None => {
                        let handle = port.create_card(bot, segment)?;
                        match handle {
                            Some(h) => session.card_handle = Some(h),
                            None => {
                                return Err(
                                    "Feishu create streaming card returned no message_id."
                                        .to_string(),
                                )
                            }
                        }
                    }
                    Some(h) => {
                        port.update_card(bot, h, segment)?;
                    }
                }
                if index < states.len() - 1 {
                    // 当前卡片达到飞书元素预算后必须保留为 sealed 历史段。
                    session.card_segment_index = index + 1;
                    session.card_handle = None;
                }
            }
            Ok(())
        })();
        match attempt {
            Ok(()) => {
                if session.sender.persistent_private {
                    session.sender.private_delivery_failed = false;
                }
                gate.record_success((self.now)());
            }
            Err(error) => {
                if session.sender.persistent_private {
                    session.sender.private_delivery_failed = true;
                    session.sender.private_card_delivery_unknown =
                        !error.starts_with(super::streaming_card::STREAMING_CARD_DELIVERY_REJECTED_PREFIX);
                }
                gate.record_failure((self.now)());
                on_delivery_result(bot, &error);
            }
        }
        Ok(())
    }

    /// TS sealStreamingCardReply: seal, final forced sync, then the
    /// continuation writes a fresh card. The reset runs even when the sync
    /// failed (TS sync never rejects).
    #[allow(clippy::too_many_arguments)]
    pub fn seal_streaming_card_reply(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &Value,
        context: &Value,
        port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        if session.card_handle.is_none() {
            return Ok(());
        }
        session.timeline.begin_seal();
        self.sync_streaming_card_reply(
            session, bot, user, actor, context, port, gate, "seal", true, on_delivery_result,
        )?;
        session.card_handle = None;
        session.card_segment_index = 0;
        session.timeline.reset_after_seal();
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod card_sync_tests {
    use super::*;
    use super::tests::{bot, no_result, private_actor, private_context, rig};
    use crate::bots_providers::{BotCardHandle, BotStreamingReplyCardState};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub(crate) struct FakeCards {
        pub(crate) calls: Mutex<Vec<String>>,
        pub(crate) create_result: Mutex<Option<Option<BotCardHandle>>>,
        pub(crate) error: Mutex<Option<String>>,
        pub(crate) supported: bool,
        pub(crate) segments: usize,
    }
    impl super::super::streaming_card::StreamingReplyCardPort for FakeCards {
        fn supports_streaming_cards(&self, _: &Value) -> bool {
            self.supported
        }
        fn split_states(&self, state: &BotStreamingReplyCardState) -> Vec<BotStreamingReplyCardState> {
            vec![state.clone(); self.segments.max(1)]
        }
        fn create_card(&self, _: &Value, state: &BotStreamingReplyCardState) -> Result<Option<BotCardHandle>, String> {
            if let Some(e) = crate::lock_recover(&self.error).clone() {
                return Err(e);
            }
            crate::lock_recover(&self.calls).push(format!("create:{}", state.status));
            Ok(self
                .create_result
                .lock()
                .unwrap()
                .clone()
                .unwrap_or(Some(BotCardHandle { provider_message_id: format!("card-{}", crate::lock_recover(&self.calls).len()) })))
        }
        fn update_card(&self, _: &Value, handle: &BotCardHandle, state: &BotStreamingReplyCardState) -> Result<(), String> {
            if let Some(e) = crate::lock_recover(&self.error).clone() {
                return Err(e);
            }
            crate::lock_recover(&self.calls).push(format!("update:{}:{}", handle.provider_message_id, state.status));
            Ok(())
        }
    }

    fn feishu_session() -> TaskStreamSession {
        let mut session = TaskStreamSession::new(
            TaskStreamSender::new(false, None, None, None),
            "k".into(),
        );
        session.timeline.append_message_chunk("hello");
        session
    }

    /// Persistent-private session with the d44 binding fixtures.
    fn feishu_persistent_rig() -> (BotsOrchestration, OutboundService) {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        let (o, _, outbound) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {"b1": latest}}));
        (o, outbound)
    }

    fn feishu_persistent_session() -> TaskStreamSession {
        let mut session = TaskStreamSession::new(
            TaskStreamSender::new(true, None, None, Some("pb1".into())),
            "k".into(),
        );
        session.timeline.append_message_chunk("hello");
        session
    }

    #[test]
    fn first_sync_creates_then_throttles_and_forced_updates() {
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        let mut session = feishu_session();
        let mut gate = StreamingCardSyncGate::new();
        let actor = private_actor("feishu");
        let context = private_context();
        let user = json!({});
        // First sync creates (never throttled without a handle).
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", false, &no_result).unwrap();
        assert!(session.card_handle.is_some());
        // A non-forced update inside the min interval is skipped.
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", false, &no_result).unwrap();
        assert_eq!(crate::lock_recover(&port.calls).len(), 1);
        // Force bypasses the throttle and updates the same card.
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "tool_call", true, &no_result).unwrap();
        let calls = crate::lock_recover(&port.calls);
        assert_eq!(*calls, vec!["create:running".to_string(), "update:card-1:running".to_string()]);
    }

    #[test]
    fn create_without_message_id_is_a_failure_with_backoff() {
        let (o, _) = feishu_persistent_rig();
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        *crate::lock_recover(&port.create_result) = Some(None);
        let mut session = feishu_persistent_session();
        let mut gate = StreamingCardSyncGate::new();
        let actor = private_actor("feishu");
        let context = private_context();
        let user = json!({});
        let delivered: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let d = delivered.clone();
        let on_result = move |_: &Value, m: &str| crate::lock_recover(&d).push(m.to_string());
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &on_result).unwrap();
        assert!(session.card_handle.is_none());
        assert!(session.sender.private_delivery_failed);
        assert!(session.sender.private_card_delivery_unknown, "no rejection flag = unknown");
        assert_eq!(crate::lock_recover(&delivered).as_slice(), ["Feishu create streaming card returned no message_id."]);
        // Backoff blocks the immediate retry even with force.
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &on_result).unwrap();
        assert_eq!(crate::lock_recover(&delivered).len(), 1, "backoff suppressed the retry");
        assert_eq!(gate.consecutive_failures(), 1);
    }

    #[test]
    fn delivery_rejected_is_a_known_failure_and_circuit_opens_at_threshold() {
        let (o, _) = feishu_persistent_rig();
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        *crate::lock_recover(&port.error) = Some(format!("{}nope", super::super::streaming_card::STREAMING_CARD_DELIVERY_REJECTED_PREFIX));
        let mut session = feishu_persistent_session();
        let mut gate = StreamingCardSyncGate::new();
        let actor = private_actor("feishu");
        let context = private_context();
        let user = json!({});
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &no_result).unwrap();
        assert!(!session.sender.private_card_delivery_unknown, "rejection is a known failure");
        assert!(session.sender.private_delivery_failed);
        // Three consecutive failures open the circuit; further syncs no-op.
        *crate::lock_recover(&port.error) = Some("boom".to_string());
        for _ in 0..2 {
            gate.record_failure(0);
        }
        assert!(gate.circuit_open());
        let before = crate::lock_recover(&port.calls).len();
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &no_result).unwrap();
        assert_eq!(crate::lock_recover(&port.calls).len(), before, "open circuit suppresses attempts");
    }

    #[test]
    fn split_segments_roll_to_a_fresh_card() {
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let port = FakeCards { supported: true, segments: 2, ..Default::default() };
        let mut session = feishu_session();
        let mut gate = StreamingCardSyncGate::new();
        let actor = private_actor("feishu");
        let context = private_context();
        let user = json!({});
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &no_result).unwrap();
        assert_eq!(session.card_segment_index, 1, "sealed history segment rolled");
        assert_eq!(session.card_handle.as_ref().map(|h| h.provider_message_id.as_str()), Some("card-2"));
        // Only the newest segment is updated afterwards.
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", true, &no_result).unwrap();
        let calls = crate::lock_recover(&port.calls);
        assert_eq!(*calls, vec![
            "create:running".to_string(),
            "create:running".to_string(),
            "update:card-2:running".to_string(),
        ]);
    }

    #[test]
    fn seal_sends_sealed_status_and_resets_for_a_fresh_card() {
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {}}));
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        let mut session = feishu_session();
        let mut gate = StreamingCardSyncGate::new();
        let actor = private_actor("feishu");
        let context = private_context();
        let user = json!({});
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", false, &no_result).unwrap();
        o.seal_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, &no_result).unwrap();
        assert!(session.card_handle.is_none());
        assert_eq!(session.card_segment_index, 0);
        assert!(!session.timeline.has_message_text(), "sealed blocks reset");
        // Seal without a handle is a no-op; the next sync creates a new card.
        o.seal_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, &no_result).unwrap();
        session.timeline.append_message_chunk("next");
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &user, &actor, &context, &port, &mut gate, "chunk", false, &no_result).unwrap();
        let calls = crate::lock_recover(&port.calls);
        assert_eq!(*calls, vec![
            "create:running".to_string(),
            "update:card-1:sealed".to_string(),
            "create:running".to_string(),
        ]);
    }
}

// ===== permission_request arm (delta 49; TS 5642-5725) =====

impl BotsOrchestration {
    /// TS permission_request event arm: stop typing, seal the streaming card,
    /// broadcast, then the UI-parity permission selection (fixed allow/always/
    /// deny order and labels, short /approve //deny commands with the real
    /// option ids kept in context.pendingPermissionOptions). Group requests
    /// escalate to the admin; transient cards upsert instead of sending.
    #[allow(clippy::too_many_arguments)]
    pub fn task_stream_permission_request(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &mut Value,
        context: &mut Value,
        event: &Value,
        outbound: &OutboundService,
        card_port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        transient_cards: &dyn super::callback::TransientCardPort,
        selections: &super::selections::PendingSelections,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        let task_id = s(event, "taskId").unwrap_or("");
        let request_id = s(event, "requestId").unwrap_or("");
        if let Some(stop) = &self.stop_typing {
            stop(task_id);
        }
        self.seal_streaming_card_reply(
            session, bot, user, actor, context, card_port, gate, on_delivery_result,
        )?;
        self.broadcast_task_list_change(
            context,
            task_id,
            "permission_request",
            Some(json!({"permissionRequest": event})),
        );
        // UI 会把 ZCode Agent 原始权限选项规整成"允许/始终允许/拒绝"的固定顺序和文案。
        let options = crate::bots_reply::sort_bot_permission_options(
            event.get("options").and_then(Value::as_array).cloned().unwrap_or_default().as_slice(),
        );
        let title = crate::bots_reply::format_permission_request_summary(
            event,
            &crate::bots_reply::FormatOptions {
                workspace_path: s(context, "workspacePath").map(str::to_string),
                locale: Some("en-US".to_string()),
            },
        );
        let mut selection_options: Vec<Value> = vec![];
        let mut pending_options: Vec<Value> = vec![];
        for option in &options {
            let option_id = s(option, "optionId").unwrap_or("");
            let deny = crate::bots_reply::is_bot_permission_reject_option(option);
            let mut entry = Map::new();
            entry.insert(
                "id".into(),
                Value::String(if deny {
                    format!("/deny {request_id}")
                } else {
                    format!("/approve {request_id} {option_id}")
                }),
            );
            entry.insert(
                "label".into(),
                Value::String(crate::bots_reply::format_bot_permission_option_label(option)),
            );
            // TS: description: undefined drops the key.
            if let Some(description) =
                crate::bots_reply::format_bot_permission_option_description(option, event)
            {
                entry.insert("description".into(), Value::String(description));
            }
            selection_options.push(Value::Object(entry));
            let mut pending = Map::new();
            pending.insert("requestId".into(), Value::String(request_id.to_string()));
            pending.insert("optionId".into(), Value::String(option_id.to_string()));
            pending.insert(
                "command".into(),
                Value::String(if deny { "deny" } else { "approve" }.to_string()),
            );
            pending.insert(
                "label".into(),
                Value::String(crate::bots_reply::format_bot_permission_option_label(option)),
            );
            if let Some(response) = option.get("response") {
                pending.insert("response".into(), response.clone());
            }
            pending_options.push(Value::Object(pending));
        }
        let selection = json!({
            "id": format!("permission-{request_id}"),
            "title": title,
            "action": "permission.respond",
            "showCancel": false,
            "options": selection_options,
        });
        // Telegram callback_data 只有 64 字节：按钮回传短序号，真实
        // requestId/optionId 暂存在 context 中再解析。
        if let Some(c) = context.as_object_mut() {
            c.insert("pendingPermissionOptions".into(), Value::Array(pending_options));
        }
        self.write_context(context, false, Some(s(context, "activeTaskId")))?;
        let replies = super::selections::create_selection_reply(
            actor,
            &selection,
            Some("en-US"),
            selections,
            &Value::Null,
        );
        let Some(reply) = replies.into_iter().next() else { return Ok(()) };
        let reason = format!("permission:{task_id}:{request_id}");
        if Self::should_use_transient_interaction_card(bot, user, transient_cards) {
            let message = if context.get("group").map(|g| g.is_object()).unwrap_or(false) {
                // Feishu 群配置归一化后也会走临时卡分支，群卡授权字段不能跳过。
                let mut m = obj(&reply).clone();
                if let Some(mention) =
                    self.admin_attention.mention(actor, s(bot, "providerUserId"), &reason)
                {
                    m.insert("mentionedUserIds".into(), json!(mention));
                }
                if let Some(task) = context.get("activeTaskId").cloned() {
                    m.insert("groupTaskId".into(), task);
                }
                m.insert("groupCard".into(), group_card_for(actor, context));
                Value::Object(m)
            } else {
                reply
            };
            transient_cards.upsert(bot, actor, task_id, &message)?;
        } else {
            let message = if context.get("group").map(|g| g.is_object()).unwrap_or(false) {
                super::commands::administrator_reply(
                    actor,
                    s(bot, "providerUserId"),
                    &reason,
                    reply,
                    &self.admin_attention,
                )
            } else {
                reply
            };
            self.task_stream_send_outbound(
                bot, actor, context, &message, &mut session.sender, outbound,
                credential_loaded, on_delivery_result,
            )?;
        }
        Ok(())
    }
}

// ===== elicitation arms (delta 49; TS 5726-5742) =====

impl BotsOrchestration {
    /// TS elicitation_request event arm: seal the streaming card, then the
    /// delta-41 elicitation flow (which itself stops typing).
    #[allow(clippy::too_many_arguments)]
    pub fn task_stream_elicitation_request(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &Value,
        context: &mut Value,
        event: &Value,
        typing: &super::typing::TypingManager,
        selections: &super::selections::PendingSelections,
        transient_cards: &dyn super::callback::TransientCardPort,
        outbound: &OutboundService,
        card_port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        self.seal_streaming_card_reply(
            session, bot, user, actor, context, card_port, gate, on_delivery_result,
        )?;
        let mentioned = session.sender.result_mentioned_user_ids.clone();
        self.handle_elicitation_request(
            bot,
            user,
            actor,
            context,
            event,
            mentioned.as_deref(),
            typing,
            selections,
            transient_cards,
            outbound,
            &self.admin_attention,
        )
    }

    /// TS elicitation_response event arm: clear the pending elicitation for
    /// the request and broadcast the resolution.
    pub fn task_stream_elicitation_response(
        &self,
        context: &Value,
        event: &Value,
    ) -> Result<(), String> {
        let request_id = s(event, "requestId").unwrap_or("");
        self.clear_pending_elicitation_for_request(context, request_id)?;
        self.broadcast_task_list_change(
            context,
            s(event, "taskId").unwrap_or(""),
            "elicitation_resolved",
            Some(json!({"requestId": request_id})),
        );
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod interaction_arm_tests {
    use super::*;
    use super::card_sync_tests::FakeCards;
    use super::tests::{bot, group_actor, group_context, no_result, private_actor, private_context, rig, rig_with_broadcast};
    use crate::bots_providers::{BotProviderAdapter, BotProviderTestResult, BotTypingTarget, ProviderError};
    use crate::bots_service::callback::{TransientCard, TransientCardPort};
    use crate::bots_service::selections::PendingSelections;
    use crate::bots_service::tests_support::*;
    use crate::bots_service::typing::TypingManager;
    use crate::bots_types::{BotConfig, BotInboundMessage, BotOutboundMessage};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    pub(crate) struct Cards {
        pub(crate) supported: bool,
        pub(crate) upserts: Mutex<Vec<Value>>,
    }
    impl TransientCardPort for Cards {
        fn get(&self, _: &str) -> Option<TransientCard> { None }
        fn delete(&self, _: &str) {}
        fn upsert(&self, _: &Value, _: &Value, _: &str, message: &Value) -> Result<(), String> {
            crate::lock_recover(&self.upserts).push(message.clone());
            Ok(())
        }
        fn finalize(&self, _: &Value, _: &Value) -> Result<(), String> { Ok(()) }
        fn supports_transient_cards(&self, _: &Value, _: &Value) -> bool { self.supported }
    }

    pub(crate) fn typing_for(rec: &Arc<super::tests::Rec>) -> TypingManager {
        let r = rec.clone();
        TypingManager::new(Arc::new(move |_: &str| Some(r.clone())))
    }

    fn permission_event() -> Value {
        json!({
            "type": "permission_request", "taskId": "t1", "requestId": "r1",
            "title": "Run command", "kind": "bash", "input": {"command": "ls"},
            "options": [
                {"optionId": "o2", "kind": "deny", "name": "Deny"},
                {"optionId": "o1", "kind": "allow", "name": "Allow"},
                {"optionId": "o3", "kind": "always", "name": "Always allow"},
            ],
        })
    }

    #[test]
    fn permission_request_sends_sorted_selection_and_persists_pending_options() {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let stopped: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let st = stopped.clone();
        let mut o = o;
        o.stop_typing = Some(Arc::new(move |task: &str| crate::lock_recover(&st).push(task.to_string())));
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_permission_request(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &permission_event(), &outbound, &port, &mut gate, &cards,
            &PendingSelections::new(), &|_| true, &no_result,
        )
        .unwrap();
        assert_eq!(crate::lock_recover(&stopped).as_slice(), ["t1"]);
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1);
        let selection = sends[0].get("selection").expect("structured selection reply");
        assert_eq!(selection.get("id").and_then(Value::as_str), Some("permission-r1"));
        assert_eq!(selection.get("action").and_then(Value::as_str), Some("permission.respond"));
        assert_eq!(selection.get("showCancel").and_then(Value::as_bool), Some(false));
        let options = selection.get("options").and_then(Value::as_array).unwrap();
        let ids: Vec<&str> = options.iter().filter_map(|o| o.get("id").and_then(Value::as_str)).collect();
        assert_eq!(ids, ["/approve r1 o1", "/approve r1 o3", "/deny r1"], "UI order: allow, always, deny");
        let labels: Vec<&str> = options.iter().filter_map(|o| o.get("label").and_then(Value::as_str)).collect();
        assert_eq!(labels, ["Allow", "Always Allow", "Deny"]);
        drop(sends);
        // Pending options persist in state for the short-command resolution.
        let key = super::super::get_bot_state_key(&private_context()).unwrap();
        let state = o.repo.read_state().unwrap();
        let pending = state.pointer(&format!("/bots/{}/pendingPermissionOptions", key.replace('/', "~1"))).and_then(Value::as_array).expect("pending options persisted");
        let commands: Vec<&str> = pending.iter().filter_map(|p| p.get("command").and_then(Value::as_str)).collect();
        assert_eq!(commands, ["approve", "approve", "deny"]);
        assert_eq!(pending[0].get("requestId").and_then(Value::as_str), Some("r1"));
    }

    #[test]
    fn permission_request_group_transient_upserts_with_admin_mention() {
        let ctx = group_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = group_actor("feishu");
        let mut context = group_context();
        let cards = Cards { supported: true, ..Default::default() };
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_permission_request(
            &mut session, &bot("feishu"), &json!({}), &mut actor, &mut context,
            &permission_event(), &outbound, &port, &mut gate, &cards,
            &PendingSelections::new(), &|_| true, &no_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).is_empty(), "transient card replaces the send");
        let upserts = crate::lock_recover(&cards.upserts);
        assert_eq!(upserts.len(), 1);
        let message = &upserts[0];
        assert_eq!(message.get("groupTaskId").and_then(Value::as_str), Some("t1"));
        assert!(message.get("groupCard").is_some(), "group authorization fields ride the card");
        assert_eq!(
            message.get("mentionedUserIds").and_then(Value::as_array).map(|a| a.len()),
            Some(1),
            "first admin attention mentions the owner"
        );
    }

    #[test]
    fn elicitation_response_clears_pending_and_broadcasts() {
        let mut context = private_context();
        context["pendingElicitation"] = json!({"taskId": "t1", "requestId": "r2", "questions": []});
        let key = super::super::get_bot_state_key(&context).unwrap();
        let state = json!({"bots": {key.clone(): context}});
        let (o, _, _, broadcast) = rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        let cleared: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
        let cl = cleared.clone();
        let mut o = o;
        o.clear_elicitation_selection = Some(Arc::new(move |pending: &Value| crate::lock_recover(&cl).push(pending.clone())));
        o.task_stream_elicitation_response(
            &context,
            &json!({"type": "elicitation_response", "taskId": "t1", "requestId": "r2"}),
        )
        .unwrap();
        assert_eq!(crate::lock_recover(&cleared).len(), 1, "selection cleared");
        let state = o.repo.read_state().unwrap();
        assert!(
            state.pointer(&format!("/bots/{}/pendingElicitation", key.replace('/', "~1"))).is_none(),
            "pending elicitation removed from state"
        );
        let payloads = crate::bots_service::tests_support::broadcast_payloads(&broadcast, "bots:task");
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].get("event").and_then(Value::as_str), Some("elicitation_resolved"));
        assert_eq!(payloads[0].get("requestId").and_then(Value::as_str), Some("r2"));
    }

    #[test]
    fn elicitation_request_seals_card_and_stores_pending() {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key.clone(): ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        session.timeline.append_message_chunk("partial answer");
        let mut actor = private_actor("feishu");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        let mut gate = StreamingCardSyncGate::new();
        let typing = typing_for(&rec);
        // Create the card first so the seal has a handle to close.
        o.sync_streaming_card_reply(&mut session, &bot("feishu"), &json!({}), &actor, &context, &port, &mut gate, "chunk", false, &no_result).unwrap();
        o.task_stream_elicitation_request(
            &mut session, &bot("feishu"), &json!({}), &actor, &mut context,
            &json!({"type": "elicitation_request", "taskId": "t1", "requestId": "r9", "traceId": "tr1", "questions": []}),
            &typing, &PendingSelections::new(), &cards, &outbound, &port, &mut gate, &no_result,
        )
        .unwrap();
        let calls = crate::lock_recover(&port.calls);
        assert_eq!(*calls, vec!["create:running".to_string(), "update:card-1:sealed".to_string()], "seal closed the streaming card");
        drop(calls);
        assert!(session.card_handle.is_none());
        let state = o.repo.read_state().unwrap();
        assert_eq!(
            state.pointer(&format!("/bots/{}/pendingElicitation/requestId", key.replace('/', "~1"))).and_then(Value::as_str),
            Some("r9"),
            "pending elicitation persisted"
        );
    }
}

/// TS BOT_TASK_META_RETRY_DELAYS_MS: terminal events can reach Bots before
/// the task index/meta lands on disk; re-read briefly so the terminal
/// broadcast and the list refresh use one stable frame.
const BOT_TASK_META_RETRY_DELAYS_MS: [u64; 3] = [80, 160, 320];

/// TS isTerminalTaskMeta.
fn is_terminal_task_meta(task: Option<&Value>, event_type: &str) -> bool {
    let Some(task) = task else { return false };
    let status = s(task, "status").unwrap_or("");
    if event_type == "task_error" {
        status == "error"
    } else {
        status == "completed"
    }
}

/// TS readTerminalTaskMeta (3674-3694). Sync port: thread::sleep between
/// retries; a failed read keeps the previous latest (TS .catch(() => latestTask)).
fn read_terminal_task_meta(
    task_service: &dyn super::commands::TaskServicePort,
    context: &Value,
    task_id: &str,
    event_type: &str,
) -> Option<Value> {
    let mut latest = task_service
        .list_tasks(context)
        .ok()
        .and_then(|tasks| tasks.into_iter().find(|t| s(t, "taskId") == Some(task_id)));
    if is_terminal_task_meta(latest.as_ref(), event_type) {
        return latest;
    }
    for delay in BOT_TASK_META_RETRY_DELAYS_MS {
        std::thread::sleep(std::time::Duration::from_millis(delay));
        if let Ok(tasks) = task_service.list_tasks(context) {
            latest = tasks.into_iter().find(|t| s(t, "taskId") == Some(task_id));
        }
        if is_terminal_task_meta(latest.as_ref(), event_type) {
            return latest;
        }
    }
    latest
}

/// TS /stop|cancel|interrupt|abort/iu against an optional stopReason.
fn is_stop_reason(stop_reason: Option<&str>) -> bool {
    let Some(stop_reason) = stop_reason else { return false };
    let lowered = stop_reason.to_lowercase();
    ["stop", "cancel", "interrupt", "abort"]
        .iter()
        .any(|word| lowered.contains(word))
}

impl BotsOrchestration {
    /// TS handleStreamEventImpl terminal arm (5738-5907): task_complete /
    /// task_error cleanup, terminal broadcast, streaming-card terminal path,
    /// change-summary replies and the "Task completed." fallback.
    #[allow(clippy::too_many_arguments)]
    pub fn task_stream_terminal(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &mut Value,
        context: &mut Value,
        event: &Value,
        outbound: &OutboundService,
        task_service: &dyn super::commands::TaskServicePort,
        card_port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        transient_cards: &dyn super::callback::TransientCardPort,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        let task_id = s(event, "taskId").unwrap_or("");
        let event_type = s(event, "type").unwrap_or("task_complete");
        let stopped = is_stop_reason(s(event, "stopReason"));
        let is_group = context.get("group").map(|g| g.is_object()).unwrap_or(false);

        if is_group {
            let state = if event_type == "task_error" {
                "failed"
            } else if stopped {
                "stopped"
            } else {
                "done"
            };
            outbound.update_group_input_reaction(bot, context, s(actor, "providerMessageId"), state);
        }
        if let Some(trace) = s(event, "traceId") {
            self.private_im_traces
                .lock()
                .unwrap()
                .remove(&json!([session.stream_key, trace]).to_string());
        }
        crate::lock_recover(&self.running_tasks).remove(task_id);
        crate::lock_recover(&self.live_status_progress).remove(task_id);
        if let Some(stop) = &self.stop_typing {
            stop(task_id);
        }
        let pending_elicitation = context
            .get("pendingElicitation")
            .filter(|p| !p.is_null())
            .cloned();
        if pending_elicitation.as_ref().and_then(|p| s(p, "taskId")) == Some(task_id) {
            if let (Some(hook), Some(pending)) =
                (&self.clear_elicitation_selection, pending_elicitation.as_ref())
            {
                hook(pending);
            }
            if let Some(c) = context.as_object_mut() {
                c.remove("pendingElicitation");
            }
            self.write_context(context, false, Some(s(context, "activeTaskId")))?;
        }
        let actor_key = super::selections::get_actor_context_key(actor);
        if let Some(card) = transient_cards.get(&actor_key) {
            if card.task_id == task_id {
                let message = if let Some(pending) = pending_elicitation.as_ref() {
                    super::elicitation::create_completed_elicitation_outbound(actor, pending, "cancel")
                } else if event_type == "task_error" {
                    super::inbound::create_outbound(
                        actor,
                        &super::commands::msg(
                            "taskFailed",
                            &[("message", s(event, "error").unwrap_or(""))],
                        ),
                    )
                } else {
                    super::inbound::create_outbound(actor, &super::commands::msg("received", &[]))
                };
                transient_cards.finalize(actor, &message)?;
            }
        }
        let completed_task = read_terminal_task_meta(task_service, context, task_id, event_type);
        let mut extras = Map::new();
        if let Some(task) = completed_task {
            extras.insert("task".into(), task);
        }
        // TS spreads {error: event.error} for task_error; an undefined error
        // drops the key in JSON.
        if event_type == "task_error" {
            if let Some(error) = event.get("error").filter(|e| !e.is_null()) {
                extras.insert("error".into(), error.clone());
            }
        }
        self.broadcast_task_list_change(
            context,
            task_id,
            if event_type == "task_error" { "error" } else { "completed" },
            Some(Value::Object(extras)),
        );
        // TS: streamSubscriptions.get(key)?.dispose() + delete(key).
        if !is_group && !session.sender.persistent_private {
            let entry = crate::lock_recover(&self.stream_subscriptions).remove(&session.stream_key);
            if let Some(entry) = entry {
                entry.dispose();
            }
        }
        let group_or_automation = is_group || session.sender.automation_run;
        let streaming_supported = super::streaming_card::supports_streaming_card_reply(
            bot,
            user,
            group_or_automation,
            card_port.supports_streaming_cards(bot),
        );
        if event_type == "task_error" {
            if streaming_supported {
                session.timeline.set_status(super::streaming_card::StreamingCardStatus::Error);
                if !session.timeline.has_message_text() {
                    let text = super::commands::msg(
                        "taskFailed",
                        &[("message", s(event, "error").unwrap_or(""))],
                    );
                    session.timeline.append_messages([text.as_str()]);
                }
                self.sync_streaming_card_reply(
                    session, bot, user, actor, context, card_port, gate, event_type, true,
                    on_delivery_result,
                )?;
                return Ok(());
            }
            let message = super::inbound::create_outbound(
                actor,
                &super::commands::msg(
                    "taskFailed",
                    &[("message", s(event, "error").unwrap_or(""))],
                ),
            );
            self.task_stream_send_outbound(
                bot, actor, context, &message, &mut session.sender, outbound,
                credential_loaded, on_delivery_result,
            )?;
            return Ok(());
        }

        // 停止通知会触发群内其他机器人继续回复；主聊天与话题统一静默，前面的状态清理仍保留。
        if is_group && stopped {
            return Ok(());
        }
        let mode = task_stream_mode(bot, user, context, &session.sender);
        let snapshot = task_service.task_snapshot(context, task_id).ok();
        let change_summary = crate::bots_reply::read_latest_assistant_turn_change_summary(snapshot.as_ref());
        let format = crate::bots_reply::FormatOptions {
            workspace_path: s(context, "workspacePath").map(str::to_string),
            locale: Some("en-US".to_string()),
        };
        if streaming_supported {
            let blocks = crate::bots_reply::create_assistant_reply_blocks(
                &[],
                &crate::bots_reply::ToolCalls(vec![]),
                Some(&mode),
                change_summary.as_ref(),
            );
            let messages = crate::bots_reply::format_assistant_reply_blocks(&blocks, &format);
            if !messages.is_empty() {
                session.timeline.append_messages(messages.iter().map(String::as_str));
            }
            session
                .timeline
                .set_status(super::streaming_card::StreamingCardStatus::Completed);
            self.sync_streaming_card_reply(
                session, bot, user, actor, context, card_port, gate, event_type, true,
                on_delivery_result,
            )?;
            session.sender.sent_any_assistant_reply = true;
            return Ok(());
        }
        let mut reply_messages: Vec<String> = vec![];
        if mode == "summary_changes" {
            let blocks = crate::bots_reply::create_assistant_reply_blocks(
                &session.sender.assistant_parts,
                &session.sender.tool_calls,
                Some(&mode),
                change_summary.as_ref(),
            );
            reply_messages = crate::bots_reply::format_assistant_reply_blocks(&blocks, &format);
        } else {
            let flushed = session.buffer.flush(true, &mode, false);
            for text in flushed {
                session.sender.sent_any_assistant_reply = true;
                let message = super::inbound::create_outbound(actor, &text);
                self.task_stream_send_outbound(
                    bot, actor, context, &message, &mut session.sender, outbound,
                    credential_loaded, on_delivery_result,
                )?;
            }
            let blocks = crate::bots_reply::create_assistant_reply_blocks(
                &[],
                &crate::bots_reply::ToolCalls(vec![]),
                Some(&mode),
                change_summary.as_ref(),
            );
            reply_messages = crate::bots_reply::format_assistant_reply_blocks(&blocks, &format);
        }
        let sent_any = session.sender.sent_any_assistant_reply || session.buffer.sent_any();
        if reply_messages.is_empty() && !sent_any {
            let source = session
                .sender
                .result_source_command_id
                .as_ref()
                .and_then(|id| {
                    context
                        .get("group")
                        .and_then(|g| g.get("inputs"))
                        .and_then(|inputs| inputs.get(id))
                        .and_then(|input| input.get("source"))
                });
            // 无 @ 续聊允许模型不参与，空输出不能再被“任务已完成”兜底变成抢答。
            let has_thread = context
                .get("group")
                .and_then(|g| g.get("threadId"))
                .map(|t| !t.is_null())
                .unwrap_or(false);
            let bot_identity = source
                .and_then(|src| src.get("botIdentity"))
                .map(|b| !b.is_null() && *b != Value::Bool(false) && *b != json!(""))
                .unwrap_or(false);
            let mentioned_false =
                source.and_then(|src| src.get("mentionedBot")).and_then(Value::as_bool)
                    == Some(false);
            let any_mentioned = source
                .and_then(|src| src.get("messages"))
                .and_then(Value::as_array)
                .map(|messages| {
                    messages
                        .iter()
                        .any(|m| m.get("mentionedBot").and_then(Value::as_bool) == Some(true))
                })
                .unwrap_or(false);
            if has_thread && bot_identity && mentioned_false && !any_mentioned {
                return Ok(());
            }
            // Hub bots localize en-US only (TS: locale === "en-US" ? ... : "任务已完成。").
            let message = super::inbound::create_outbound(actor, "Task completed.");
            self.task_stream_send_outbound(
                bot, actor, context, &message, &mut session.sender, outbound,
                credential_loaded, on_delivery_result,
            )?;
            return Ok(());
        }
        for text in reply_messages {
            session.sender.sent_any_assistant_reply = true;
            let message = super::inbound::create_outbound(actor, &text);
            self.task_stream_send_outbound(
                bot, actor, context, &message, &mut session.sender, outbound,
                credential_loaded, on_delivery_result,
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod terminal_arm_tests {
    use super::*;
    use super::card_sync_tests::FakeCards;
    use super::interaction_arm_tests::Cards;
    use super::tests::{bot, group_actor, group_context, no_result, private_actor, private_context, rig, rig_with_broadcast, Rec};
    use crate::bots_service::callback::{TransientCard, TransientCardPort};
    use crate::bots_service::commands::TaskServicePort;
    use crate::bots_service::tests_support::*;
    use std::sync::{Arc, Mutex};

    pub(crate) struct FakeTasks {
        pub(crate) metas: Mutex<Vec<Vec<Value>>>,
        pub(crate) snapshot: Mutex<Option<Value>>,
    }
    impl TaskServicePort for FakeTasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            let mut queue = crate::lock_recover(&self.metas);
            if queue.len() > 1 {
                Ok(queue.remove(0))
            } else {
                Ok(queue.first().cloned().unwrap_or_default())
            }
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            Ok(crate::lock_recover(&self.snapshot).clone().unwrap_or(Value::Null))
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> { Ok(Value::Null) }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> { None }
    }

    struct TermCards {
        card: Option<TransientCard>,
        finalized: Mutex<Vec<Value>>,
    }
    impl TransientCardPort for TermCards {
        fn get(&self, _: &str) -> Option<TransientCard> { self.card.clone() }
        fn delete(&self, _: &str) {}
        fn upsert(&self, _: &Value, _: &Value, _: &str, _: &Value) -> Result<(), String> { Ok(()) }
        fn finalize(&self, _: &Value, message: &Value) -> Result<(), String> {
            crate::lock_recover(&self.finalized).push(message.clone());
            Ok(())
        }
    }

    fn seeded_private() -> (Value, String) {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        (json!({"bots": {key.clone(): ctx}}), key)
    }

    fn complete_event() -> Value {
        json!({"type": "task_complete", "taskId": "t1", "traceId": "tr1"})
    }

    #[test]
    fn complete_private_flushes_buffer_and_broadcasts_terminal_meta() {
        let (state, _) = seeded_private();
        let (o, rec, outbound, broadcast) =
            rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        let stopped: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let st = stopped.clone();
        let mut o = o;
        o.stop_typing = Some(Arc::new(move |task: &str| crate::lock_recover(&st).push(task.to_string())));
        crate::lock_recover(&o.running_tasks).insert("t1".into());
        crate::lock_recover(&o.live_status_progress).insert("t1".into(), ("working".into(), "1s".into()));
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        session.buffer.push_chunk("final answer");
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let tasks = FakeTasks {
            metas: Mutex::new(vec![vec![json!({"taskId": "t1", "status": "completed"})]]),
            snapshot: Mutex::new(None),
        };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &complete_event(), &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("final answer"), "flushed buffer goes out, no fallback");
        drop(sends);
        assert_eq!(crate::lock_recover(&stopped).as_slice(), ["t1"]);
        assert!(crate::lock_recover(&o.running_tasks).is_empty());
        assert!(crate::lock_recover(&o.live_status_progress).is_empty());
        let payloads = broadcast_payloads(&broadcast, "bots:task");
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads[0].get("event").and_then(Value::as_str), Some("completed"));
        assert_eq!(payloads[0].pointer("/task/status").and_then(Value::as_str), Some("completed"));
    }

    #[test]
    fn complete_no_output_private_falls_back_to_task_completed() {
        let (state, _) = seeded_private();
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &complete_event(), &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("Task completed."));
    }

    #[test]
    fn group_stop_reason_stays_silent_after_cleanup() {
        let ctx = group_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound, broadcast) =
            rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = group_actor("telegram");
        let mut context = group_context();
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        let mut event = complete_event();
        event["stopReason"] = json!("Stopped by user");
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &event, &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).is_empty(), "stop notices stay silent in groups");
        let payloads = broadcast_payloads(&broadcast, "bots:task");
        assert_eq!(payloads.len(), 1, "terminal broadcast still goes out");
        assert_eq!(payloads[0].get("event").and_then(Value::as_str), Some("completed"));
    }

    #[test]
    fn group_no_at_continuation_does_not_answer_for_the_model() {
        let mut ctx = group_context();
        ctx["group"]["inputs"] = json!({
            "in1": {"source": {"botIdentity": "b1", "mentionedBot": false, "messages": [{"mentionedBot": false}]}}
        });
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        session.sender.result_source_command_id = Some("in1".into());
        let mut actor = group_actor("telegram");
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut ctx,
            &complete_event(), &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).is_empty(), "no-@ continuation: empty output never becomes a fallback answer");
    }

    #[test]
    fn error_private_sends_task_failed_and_disposes_stream() {
        let (state, _) = seeded_private();
        let (o, rec, outbound, broadcast) =
            rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        // Registry entry under the session's stream key: the terminal arm
        // removes and disposes it (TS streamSubscriptions.get(key)?.dispose()).
        let watch = Arc::new(super::super::watch::StreamWatch {
            key: "k".into(),
            hub_key: "h".into(),
            bot: bot("telegram"),
            user: json!({}),
            actor: Mutex::new(private_actor("telegram")),
            context: Mutex::new(private_context()),
            session: Mutex::new(TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into())),
            gate: Mutex::new(StreamingCardSyncGate::new()),
            forwarded: Mutex::new(std::collections::HashSet::new()),
            queue: Mutex::new(()),
            disposed_flag: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        });
        let hub_disposed = Arc::new(Mutex::new(0usize));
        struct D(Arc<Mutex<usize>>);
        impl super::super::watch::TaskStreamDisposable for D {
            fn dispose(&self) { *crate::lock_recover(&self.0) += 1; }
        }
        crate::lock_recover(&o.stream_subscriptions).insert(
            "k".into(),
            Arc::new(super::super::watch::WatchSubscription::new(watch.clone(), Some(Box::new(D(hub_disposed.clone()))))),
        );
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let tasks = FakeTasks {
            metas: Mutex::new(vec![vec![json!({"taskId": "t1", "status": "error"})]]),
            snapshot: Mutex::new(None),
        };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &json!({"type": "task_error", "taskId": "t1", "traceId": "tr1", "error": "boom"}),
            &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("Task failed: boom"));
        drop(sends);
        assert!(
            !crate::lock_recover(&o.stream_subscriptions).contains_key("k"),
            "non-persistent private stream removed from the registry"
        );
        assert_eq!(*crate::lock_recover(&hub_disposed), 1, "hub disposable disposed");
        assert!(crate::lock_recover(&watch.session).sender.disposed, "watch session marked disposed");
        let payloads = broadcast_payloads(&broadcast, "bots:task");
        assert_eq!(payloads[0].get("event").and_then(Value::as_str), Some("error"));
        assert_eq!(payloads[0].get("error").and_then(Value::as_str), Some("boom"));
        assert_eq!(payloads[0].pointer("/task/status").and_then(Value::as_str), Some("error"));
    }

    #[test]
    fn error_streaming_card_appends_failure_and_finishes_card() {
        let (state, _) = seeded_private();
        let (o, _, outbound) = rig(json!({"bots": [bot("feishu")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("feishu");
        let mut context = private_context();
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let cards = Cards::default();
        let port = FakeCards { supported: true, segments: 1, ..Default::default() };
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("feishu"), &json!({}), &mut actor, &mut context,
            &json!({"type": "task_error", "taskId": "t1", "traceId": "tr1", "error": "boom"}),
            &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        let calls = crate::lock_recover(&port.calls);
        assert_eq!(*calls, vec!["create:error".to_string()], "empty card gets the failure text and a final error sync");
    }

    #[test]
    fn terminal_meta_retries_until_terminal_state() {
        let (state, _) = seeded_private();
        let (o, rec, outbound, broadcast) =
            rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let tasks = FakeTasks {
            metas: Mutex::new(vec![
                vec![json!({"taskId": "t1", "status": "running"})],
                vec![json!({"taskId": "t1", "status": "completed"})],
            ]),
            snapshot: Mutex::new(None),
        };
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &complete_event(), &outbound, &tasks, &port, &mut gate, &cards, &|_| true, &no_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&rec.sends).len() <= 1);
        let payloads = broadcast_payloads(&broadcast, "bots:task");
        assert_eq!(
            payloads[0].pointer("/task/status").and_then(Value::as_str),
            Some("completed"),
            "retry loop reached the terminal meta before broadcasting"
        );
    }

    #[test]
    fn pending_elicitation_cleared_and_transient_card_finalized() {
        let mut ctx = private_context();
        ctx["pendingElicitation"] = json!({"taskId": "t1", "requestId": "r2", "questions": []});
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key.clone(): ctx}});
        let (o, _, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let cleared: Arc<Mutex<Vec<Value>>> = Arc::new(Mutex::new(vec![]));
        let cl = cleared.clone();
        let mut o = o;
        o.clear_elicitation_selection = Some(Arc::new(move |pending: &Value| crate::lock_recover(&cl).push(pending.clone())));
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = ctx;
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let term = TermCards {
            card: Some(TransientCard { bot: json!({}), handle: json!({}), task_id: "t1".into() }),
            finalized: Mutex::new(vec![]),
        };
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.task_stream_terminal(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &complete_event(), &outbound, &tasks, &port, &mut gate, &term, &|_| true, &no_result,
        )
        .unwrap();
        assert_eq!(crate::lock_recover(&cleared).len(), 1, "selection cleared");
        let finalized = crate::lock_recover(&term.finalized);
        assert_eq!(finalized.len(), 1);
        assert_eq!(
            finalized[0].pointer("/elicitation/status").and_then(Value::as_str),
            Some("cancelled"),
            "terminal finalize reports the pending elicitation as cancelled"
        );
        let state = o.repo.read_state().unwrap();
        assert!(
            state.pointer(&format!("/bots/{}/pendingElicitation", key.replace('/', "~1"))).is_none(),
            "pending elicitation removed from state"
        );
    }
}

// ===== handleStreamEvent wrapper (delta 51; TS 5908-5940) =====

/// TS failedPrivateDeliveries entry: a persistent-private terminal event whose
/// sends degraded silently parks one retry record per bot.
#[derive(Debug, Clone)]
pub struct FailedPrivateDelivery {
    pub id: String,
    pub binding_id: Option<String>,
    pub task_id: String,
    pub message: Value,
    pub sending: bool,
}

impl BotsOrchestration {
    /// TS setRuntimeStatus: shallow spread-merge over the stored runtime info.
    pub fn set_runtime_status(&self, status: &Value) {
        let bot_id = s(status, "botId").unwrap_or("").to_string();
        let mut map = crate::lock_recover(&self.runtime_by_bot_id);
        let mut merged = map
            .get(&bot_id)
            .and_then(|e| e.as_object().cloned())
            .unwrap_or_default();
        if let Some(update) = status.as_object() {
            for (k, v) in update {
                merged.insert(k.clone(), v.clone());
            }
        }
        map.insert(bot_id, Value::Object(merged));
    }

    #[allow(clippy::too_many_arguments)]
    fn dispatch_stream_arm(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &mut Value,
        context: &mut Value,
        next: StreamArmNext,
        event: &Value,
        outbound: &OutboundService,
        task_service: &dyn super::commands::TaskServicePort,
        card_port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        transient_cards: &dyn super::callback::TransientCardPort,
        selections: &super::selections::PendingSelections,
        typing: &super::typing::TypingManager,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        match next {
            StreamArmNext::Done => Ok(()),
            StreamArmNext::PermissionRequest => self.task_stream_permission_request(
                session, bot, user, actor, context, event, outbound, card_port, gate,
                transient_cards, selections, credential_loaded, on_delivery_result,
            ),
            StreamArmNext::ElicitationRequest => self.task_stream_elicitation_request(
                session, bot, user, actor, context, event, typing, selections,
                transient_cards, outbound, card_port, gate, on_delivery_result,
            ),
            StreamArmNext::ElicitationResponse => {
                self.task_stream_elicitation_response(context, event)
            }
            StreamArmNext::Terminal => self.task_stream_terminal(
                session, bot, user, actor, context, event, outbound, task_service,
                card_port, gate, transient_cards, credential_loaded, on_delivery_result,
            ),
        }
    }

    /// TS handleStreamEvent (5908-5940): run the dispatcher, dispatch the
    /// caller-side interaction arms, then the finally block that parks a
    /// failedPrivateDeliveries retry entry for persistent-private terminals.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_stream_event(
        &self,
        session: &mut TaskStreamSession,
        bot: &Value,
        user: &Value,
        actor: &mut Value,
        context: &mut Value,
        event: &Value,
        should_broadcast: bool,
        outbound: &OutboundService,
        task_service: &dyn super::commands::TaskServicePort,
        card_port: &dyn super::streaming_card::StreamingReplyCardPort,
        gate: &mut StreamingCardSyncGate,
        transient_cards: &dyn super::callback::TransientCardPort,
        selections: &super::selections::PendingSelections,
        typing: &super::typing::TypingManager,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        let streaming_supported = super::streaming_card::supports_streaming_card_reply(
            bot,
            user,
            context.get("group").map(|g| g.is_object()).unwrap_or(false)
                || session.sender.automation_run,
            card_port.supports_streaming_cards(bot),
        );
        let inner = self.handle_task_stream_event(
            session, bot, user, actor, context, event, should_broadcast,
            streaming_supported, outbound, credential_loaded, on_delivery_result, 0,
        );
        let result = inner.and_then(|next| {
            let mut result = self.dispatch_stream_arm(
                session, bot, user, actor, context, next, event, outbound,
                task_service, card_port, gate, transient_cards, selections, typing,
                credential_loaded, on_delivery_result,
            );
            // TS processes mirror-batch inner events fully and in order; the
            // recursion collected their caller-side arms.
            let pending = std::mem::take(&mut session.pending_arm_events);
            for (inner_next, inner_event) in pending {
                if result.is_err() {
                    break;
                }
                result = self.dispatch_stream_arm(
                    session, bot, user, actor, context, inner_next, &inner_event,
                    outbound, task_service, card_port, gate, transient_cards,
                    selections, typing, credential_loaded, on_delivery_result,
                );
            }
            result
        });

        // TS finally: runs even when the impl arm failed.
        let event_type = s(event, "type").unwrap_or("");
        if session.sender.persistent_private
            && session.sender.private_delivery_failed
            && matches!(event_type, "task_complete" | "task_error")
            && self
                .task_stream_private_authorized(bot, actor, context, &session.sender)
                .unwrap_or(false)
        {
            let blocks = crate::bots_reply::create_assistant_reply_blocks(
                &session.sender.assistant_parts,
                &session.sender.tool_calls,
                Some("assistant_changes"),
                None,
            );
            let texts = crate::bots_reply::format_assistant_reply_blocks(
                &blocks,
                &crate::bots_reply::FormatOptions {
                    workspace_path: s(context, "workspacePath").map(str::to_string),
                    locale: Some("en-US".to_string()),
                },
            );
            let text = if !texts.is_empty() {
                texts.join("\n\n")
            } else if event_type == "task_error" {
                // TS passes event.error verbatim; an absent error degrades to "".
                s(event, "error").unwrap_or("").to_string()
            } else {
                super::commands::msg("received", &[])
            };
            let id = (self.new_uuid)();
            session.sender.private_delivery_failed = false;
            let bot_id = s(bot, "id").unwrap_or("").to_string();
            crate::lock_recover(&self.failed_private_deliveries).insert(
                bot_id.clone(),
                FailedPrivateDelivery {
                    id: id.clone(),
                    binding_id: session.sender.binding_id.clone(),
                    task_id: s(context, "activeTaskId").unwrap_or("").to_string(),
                    message: super::inbound::create_outbound(actor, &text),
                    sending: false,
                },
            );
            let status = self
                .runtime_by_bot_id
                .lock()
                .unwrap()
                .get(&bot_id)
                .and_then(|r| s(r, "status").map(str::to_string))
                .unwrap_or_else(|| "idle".to_string());
            self.set_runtime_status(&json!({
                "botId": bot_id,
                "provider": s(bot, "provider").unwrap_or(""),
                "status": status,
                "deliveryRetryId": id,
            }));
        }
        result
    }
}

#[cfg(test)]
pub(crate) mod wrapper_tests {
    use super::*;
    use super::card_sync_tests::FakeCards;
    use super::interaction_arm_tests::{typing_for, Cards};
    use super::terminal_arm_tests::FakeTasks;
    use super::tests::{bot, no_result, private_actor, private_context, rig};
    use crate::bots_service::selections::PendingSelections;
    use std::sync::Mutex;

    fn permission_event() -> Value {
        json!({
            "type": "permission_request", "taskId": "t1", "requestId": "r1",
            "title": "Run command", "kind": "bash", "input": {"command": "ls"},
            "options": [{"optionId": "o1", "kind": "allow", "name": "Allow"}],
        })
    }

    fn no_tasks() -> FakeTasks {
        FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) }
    }

    #[test]
    fn wrapper_dispatches_permission_arm_end_to_end() {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let typing = typing_for(&rec);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.handle_stream_event(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &permission_event(), true, &outbound, &no_tasks(), &port, &mut gate, &cards,
            &PendingSelections::new(), &typing, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1, "wrapper dispatched the permission arm");
        assert_eq!(
            sends[0].pointer("/selection/id").and_then(Value::as_str),
            Some("permission-r1")
        );
    }

    #[test]
    fn wrapper_dispatches_terminal_arm_end_to_end() {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let typing = typing_for(&rec);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.handle_stream_event(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &json!({"type": "task_complete", "taskId": "t1", "traceId": "tr1"}),
            true, &outbound, &no_tasks(), &port, &mut gate, &cards,
            &PendingSelections::new(), &typing, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1);
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("Task completed."));
    }

    #[test]
    fn mirror_batch_inner_terminal_arm_is_dispatched() {
        let ctx = private_context();
        let key = super::super::get_bot_state_key(&ctx).unwrap();
        let state = json!({"bots": {key: ctx}});
        let (o, rec, outbound) = rig(json!({"bots": [bot("telegram")]}), state);
        let typing = typing_for(&rec);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(false, None, None, None), "k".into());
        let mut actor = private_actor("telegram");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        let batch = json!({
            "type": "task_stream_mirror_batch",
            "ops": [{"kind": "stream_event", "event": {"type": "task_complete", "taskId": "t1", "traceId": "tr1"}}],
        });
        o.handle_stream_event(
            &mut session, &bot("telegram"), &json!({}), &mut actor, &mut context,
            &batch, true, &outbound, &no_tasks(), &port, &mut gate, &cards,
            &PendingSelections::new(), &typing, &|_| true, &no_result,
        )
        .unwrap();
        let sends = crate::lock_recover(&rec.sends);
        assert_eq!(sends.len(), 1, "inner terminal event dispatched through the batch");
        assert_eq!(sends[0].get("text").and_then(Value::as_str), Some("Task completed."));
    }

    #[test]
    fn persistent_private_terminal_parks_failed_delivery() {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {"b1": latest}}));
        let typing = typing_for(&rec);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(true, None, None, Some("pb1".into())), "k".into());
        session.sender.private_delivery_failed = true;
        session.sender.assistant_parts = vec![json!({"type": "content", "content": "partial answer"})];
        let mut actor = private_actor("feishu");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.handle_stream_event(
            &mut session, &bot("feishu"), &json!({}), &mut actor, &mut context,
            &json!({"type": "task_error", "taskId": "t1", "traceId": "tr1", "error": "boom"}),
            true, &outbound, &no_tasks(), &port, &mut gate, &cards,
            &PendingSelections::new(), &typing, &|_| true, &no_result,
        )
        .unwrap();
        assert!(!session.sender.private_delivery_failed, "flag cleared once parked");
        let parked = crate::lock_recover(&o.failed_private_deliveries);
        let entry = parked.get("b1").expect("retry entry parked");
        assert_eq!(entry.task_id, "t1");
        assert_eq!(entry.binding_id.as_deref(), Some("pb1"));
        assert!(!entry.sending);
        assert_eq!(
            entry.message.get("text").and_then(Value::as_str),
            Some("partial answer"),
            "retry message carries the assembled reply, not the error"
        );
        let runtimes = crate::lock_recover(&o.runtime_by_bot_id);
        let runtime = runtimes.get("b1").expect("runtime status written");
        assert_eq!(runtime.get("deliveryRetryId").and_then(Value::as_str), Some(entry.id.as_str()));
        assert_eq!(runtime.get("status").and_then(Value::as_str), Some("idle"));
        assert_eq!(runtime.get("provider").and_then(Value::as_str), Some("feishu"));
    }

    #[test]
    fn no_retry_entry_without_a_delivery_failure() {
        let latest = json!({
            "privateBindingId": "pb1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        let (o, rec, outbound) = rig(json!({"bots": [bot("feishu")]}), json!({"bots": {"b1": latest}}));
        let typing = typing_for(&rec);
        let mut session = TaskStreamSession::new(TaskStreamSender::new(true, None, None, Some("pb1".into())), "k".into());
        let mut actor = private_actor("feishu");
        let mut context = private_context();
        let cards = Cards::default();
        let port = FakeCards::default();
        let mut gate = StreamingCardSyncGate::new();
        o.handle_stream_event(
            &mut session, &bot("feishu"), &json!({}), &mut actor, &mut context,
            &json!({"type": "task_error", "taskId": "t1", "traceId": "tr1", "error": "boom"}),
            true, &outbound, &no_tasks(), &port, &mut gate, &cards,
            &PendingSelections::new(), &typing, &|_| true, &no_result,
        )
        .unwrap();
        assert!(crate::lock_recover(&o.failed_private_deliveries).is_empty());
        assert!(crate::lock_recover(&o.runtime_by_bot_id).is_empty());
    }
}
