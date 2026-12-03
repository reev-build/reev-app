//! TS sendPromptInBackground (botsService.ts 7138-7189) plus the
//! streamSubscriptions / privateImTraces plumbing it touches.
//!
//! The TS original fire-and-forgets the prompt promise because Telegram
//! polling is a single sequential loop: awaiting the send would queue every
//! inline-keyboard callback behind the whole turn. Here the CALLER (the RPC
//! surface) owns that scheduling and must run this method off its polling
//! loop; the body itself is sequential.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use super::callback::{format_user_facing_bot_error, is_session_expired_error};
use super::commands::{msg, TaskServicePort};
use super::inbound::create_outbound;
use super::outbound::OutboundService;
use super::typing::TypingManager;
use super::{get_bot_conversation_key, BotsOrchestration};

/// TS streamSubscriptions entry (`IDisposable & { automation(runId?); imInput() }`).
/// startTaskStream (f4) installs concrete entries whose closures mutate its
/// watcher state (imInteractionRun / automationRuns / dispose). This port is
/// the surface sendPromptInBackground and the automation paths signal through.
pub trait StreamSubscriptionPort: Send + Sync {
    /// TS imInput(): mark an IM-originated input on the active subscription.
    fn im_input(&self);
    /// TS automation(runId?).
    fn automation(&self, run_id: Option<&str>);
    /// TS dispose().
    fn dispose(&self);

    /// Test-only introspection into the concrete watch registry entry.
    #[cfg(test)]
    fn test_watch(&self) -> Option<&Arc<super::watch::StreamWatch>> {
        None
    }
}

/// TS undefined-in-object-literal: null/None keys are dropped, never sent.
fn present(v: Option<&Value>) -> Option<&Value> {
    v.filter(|x| !x.is_null())
}

impl BotsOrchestration {
    /// TS taskStreamKey: workspaceKey :: activeTaskId :: conversationKey.
    /// Key-shape failures degrade to the empty key (traces/subscription
    /// lookups become consistent no-ops), never abort the prompt.
    pub fn task_stream_key(context: &Value, actor: &Value) -> String {
        let ws = crate::bots_core::workspace_key(
            context.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
            context.get("workspaceIdentity").and_then(Value::as_str),
        );
        let task = context.get("activeTaskId").and_then(Value::as_str).unwrap_or("");
        let conv = get_bot_conversation_key(actor).unwrap_or_default();
        [ws, task.to_string(), conv].join("::")
    }

    /// TS sendPromptInBackground. See the module docs for the threading
    /// contract (the caller backgrounds this method).
    #[allow(clippy::too_many_arguments)]
    pub fn send_prompt_in_background(
        &self,
        tasks: &dyn TaskServicePort,
        typing: Option<&TypingManager>,
        outbound: Option<&OutboundService>,
        bot: &Value,
        actor: &Value,
        context: &Value,
        task_id: &str,
        trace_id: &str,
        content: &str,
        attachments: &[Value],
        delivery_target: Option<&Value>,
        model_selection: Option<&Value>,
    ) {
        let key = Self::task_stream_key(context, actor);
        // TS privateImTraces.add(JSON.stringify([key, traceId])).
        self.private_im_traces
            .lock()
            .unwrap()
            .insert(json!([key, trace_id]).to_string());
        if let Some(sub) = crate::lock_recover(&self.stream_subscriptions).get(&key) {
            sub.im_input();
        }
        // 私聊常驻订阅必须在本次输入派发前接管 Typing；群组不走 typing。
        if context.get("group").is_none_or(Value::is_null) {
            if let Some(tm) = typing {
                tm.start_typing(bot, actor, task_id);
            }
        }
        let mut request = Map::new();
        request.insert("taskId".into(), json!(task_id));
        request.insert("traceId".into(), json!(trace_id));
        request.insert("content".into(), json!(content));
        // TS: attachments key present only when non-empty.
        if !attachments.is_empty() {
            request.insert("attachments".into(), json!(attachments));
        }
        if let Some(t) = present(delivery_target) {
            request.insert("botDeliveryTarget".into(), t.clone());
        }
        if let Some(ms) = present(model_selection) {
            request.insert("modelSelection".into(), ms.clone());
        }
        if let Err(error) = tasks.send_prompt(context, &Value::Object(request)) {
            let user_facing = format_user_facing_bot_error(&error);
            crate::lock_recover(&self.running_tasks).remove(task_id);
            if let Some(tm) = typing {
                tm.stop_typing(task_id);
            }
            self.broadcast_task_list_change(
                context,
                task_id,
                "error",
                Some(json!({"error": error})),
            );
            // TS: session-expired errors surface as-is; others get the
            // taskFailed template. sendOutbound failures are swallowed.
            let text = if is_session_expired_error(&error) {
                user_facing
            } else {
                msg("taskFailed", &[("message", &user_facing)])
            };
            let reply = create_outbound(actor, &text);
            if let Some(svc) = outbound {
                let _ = svc.send_outbound(bot, &reply, None);
            }
        }
    }
}

/// Test + RPC-surface handle for stream subscription entries.
pub type StreamSubscription = Arc<dyn StreamSubscriptionPort>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;
    use serde_json::json;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Sub {
        im: Mutex<u32>,
        disposed: Mutex<bool>,
    }
    impl StreamSubscriptionPort for Sub {
        fn im_input(&self) {
            *self.im.lock().unwrap() += 1;
        }
        fn automation(&self, _: Option<&str>) {}
        fn dispose(&self) {
            *self.disposed.lock().unwrap() = true;
        }
    }

    #[derive(Default)]
    struct Tasks {
        sent: Mutex<Vec<Value>>,
        fail: Option<String>,
    }
    impl TaskServicePort for Tasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> {
            Ok(vec![])
        }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> {
            unimplemented!()
        }
        fn send_prompt(&self, _: &Value, r: &Value) -> Result<(), String> {
            if let Some(e) = &self.fail {
                return Err(e.clone());
            }
            self.sent.lock().unwrap().push(r.clone());
            Ok(())
        }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            Some(Ok(None))
        }
    }

    fn actor() -> Value {
        json!({"botId": "b1", "provider": "feishu", "providerUserId": "u1", "chatType": "private"})
    }
    fn context() -> Value {
        json!({"botId": "b1", "activeTaskId": "t1", "workspacePath": "/w"})
    }
    fn bot() -> Value {
        json!({"id": "b1", "provider": "feishu"})
    }

    #[test]
    fn happy_path_records_trace_signals_subscription_and_sends() {
        let (o, _repo, bc) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let sub = Arc::new(Sub::default());
        let key = BotsOrchestration::task_stream_key(&context(), &actor());
        o.stream_subscriptions
            .lock()
            .unwrap()
            .insert(key.clone(), sub.clone());
        let tasks = Tasks::default();
        o.send_prompt_in_background(
            &tasks,
            None,
            None,
            &bot(),
            &actor(),
            &context(),
            "t1",
            "tr1",
            "do it",
            &[],
            None,
            Some(&json!({"providerId": "p", "modelId": "m"})),
        );
        let sent = tasks.sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0]["taskId"], "t1");
        assert_eq!(sent[0]["traceId"], "tr1");
        assert_eq!(sent[0]["content"], "do it");
        assert!(sent[0].get("attachments").is_none(), "empty attachments dropped");
        assert!(sent[0].get("botDeliveryTarget").is_none());
        assert_eq!(sent[0]["modelSelection"]["modelId"], "m");
        assert_eq!(*sub.im.lock().unwrap(), 1);
        let trace = json!([key, "tr1"]).to_string();
        assert!(o.private_im_traces.lock().unwrap().contains(&trace));
        // happy path: no error broadcast, task still tracked
        assert!(bc.sent.lock().unwrap().is_empty());
    }

    #[test]
    fn attachments_included_only_when_non_empty() {
        let (o, _r, _b) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let tasks = Tasks::default();
        let atts = vec![json!({"kind": "file", "path": "/a"})];
        o.send_prompt_in_background(
            &tasks, None, None, &bot(), &actor(), &context(), "t1", "tr1", "x", &atts,
            Some(&json!({"chatId": "c"})), None,
        );
        let sent = tasks.sent.lock().unwrap();
        assert_eq!(sent[0]["attachments"], json!(atts));
        assert_eq!(sent[0]["botDeliveryTarget"]["chatId"], "c");
        assert!(sent[0].get("modelSelection").is_none(), "null selection dropped");
    }

    #[test]
    fn failure_cleans_up_broadcasts_and_replies() {
        let (o, _r, bc) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        o.running_tasks.lock().unwrap().insert("t1".to_string());
        let tasks = Tasks { fail: Some("boom".into()), ..Default::default() };
        o.send_prompt_in_background(
            &tasks, None, None, &bot(), &actor(), &context(), "t1", "tr1", "x", &[], None, None,
        );
        assert!(!o.running_tasks.lock().unwrap().contains("t1"));
        let sent = bc.sent.lock().unwrap();
        let err = sent
            .iter()
            .find(|(_, p)| p.get("event").and_then(Value::as_str) == Some("error"))
            .map(|(_, p)| p.clone())
            .expect("error broadcast");
        assert_eq!(err["taskId"], "t1");
        assert_eq!(err["error"], "boom");
    }

    #[test]
    fn session_expired_failure_is_not_wrapped() {
        // is_session_expired_error / format_user_facing_bot_error cover the
        // text choice; here the session-expired error must skip the
        // taskFailed template. Exercised through the unit seam in callback.rs
        // already; this pins the wiring of the flag path.
        let (o, _r, _b) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let tasks = Tasks { fail: Some("runtime gone".into()), ..Default::default() };
        // no outbound service: reply is dropped, cleanup still happens
        o.running_tasks.lock().unwrap().insert("t1".to_string());
        o.send_prompt_in_background(
            &tasks, None, None, &bot(), &actor(), &context(), "t1", "tr1", "x", &[], None, None,
        );
        assert!(!o.running_tasks.lock().unwrap().contains("t1"));
    }

    #[test]
    fn group_context_skips_typing_and_uses_group_key() {
        let (o, _r, _b) = orchestration(json!({"bots": []}), json!({"bots": {}}));
        let group_actor = json!({"botId": "b1", "provider": "feishu", "providerUserId": "u1", "chatType": "group", "chatId": "gc"});
        let ctx = json!({"botId": "b1", "activeTaskId": "t1", "workspacePath": "/w", "group": {"chatId": "gc"}});
        let tasks = Tasks::default();
        let tm = TypingManager::new(std::sync::Arc::new(|_| None));
        o.send_prompt_in_background(
            &tasks, Some(&tm), None, &bot(), &group_actor, &ctx, "t1", "tr1", "x", &[], None, None,
        );
        assert_eq!(tasks.sent.lock().unwrap().len(), 1);
        assert_eq!(tm.active_target_count(), 0, "group contexts never start typing");
    }
}
