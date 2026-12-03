//! TS watchTaskStream + startTaskStream (botsService.ts 4909-5030, 5990-5995)
//! and the enqueueStreamEvent queue (5941-5959): the task-stream watch
//! registry. The runtime owns the actual event source behind
//! TaskStreamHubPort; every received event must be routed to
//! BotsOrchestration::enqueue_stream_event (TS: the hub's enqueue callback).
//!
//! Threading: TS serializes per-key starts with a promise chain and per-watch
//! event processing with a promise queue. The sync port uses a per-key mutex
//! (watch_starts) and a per-watch queue mutex; callers own the threads.

use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::outbound::OutboundService;
use super::streaming_card::{StreamingCardSyncGate, StreamingReplyCardPort};
use super::task_stream::{TaskStreamSender, TaskStreamSession};
use super::typing::TypingManager;
use super::BotsOrchestration;

fn s<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}

/// TS taskStreamHub.add's returned IDisposable.
pub trait TaskStreamDisposable: Send + Sync {
    fn dispose(&self);
}

/// TS taskStreamHub (module-level multi-subscriber dispatcher). The
/// implementor owns wiring to the runtime event source
/// (onDynamicTaskEvent / onDynamicStreamEvent in TS) and must forward every
/// received event to BotsOrchestration::enqueue_stream_event for the watch
/// registered under `subscription_key`.
pub trait TaskStreamHubPort: Send + Sync {
    /// TS taskStreamHub.add(JSON [workspaceKey, taskId], streamSubscriptionKey,
    /// wire, enqueue). Returns the disposable that ends the source.
    fn subscribe(
        &self,
        hub_key: &str,
        subscription_key: &str,
    ) -> Result<Box<dyn TaskStreamDisposable>, String>;
}

/// One active task-stream watch: the per-subscription state TS kept in
/// startTaskStream closure vars. The session, actor, context and card gate
/// are mutex-guarded because registry signals (imInput/automation/dispose)
/// and event processing share them.
pub struct StreamWatch {
    /// TS streamSubscriptionKey.
    pub key: String,
    /// TS JSON.stringify([workspaceKey, activeTaskId]) hub key.
    pub hub_key: String,
    pub bot: Value,
    pub user: Value,
    pub actor: Mutex<Value>,
    pub context: Mutex<Value>,
    pub session: Mutex<TaskStreamSession>,
    /// TS streamingCardLastUpdateAt throttle state (per startTaskStream).
    pub gate: Mutex<StreamingCardSyncGate>,
    /// TS forwardedTaskEvents. TS keys the Set by object identity (the mirror
    /// relay forwards the same event object twice); the port hashes the
    /// serialized event, which dedupes identical payloads instead.
    pub forwarded: Mutex<HashSet<String>>,
    /// TS streamEventQueue: serialize event processing per watch.
    pub queue: Mutex<()>,
    /// Set by dispose() even while an event holds the session lock; merged
    /// into session.sender.disposed at the next enqueue.
    pub disposed_flag: Arc<AtomicBool>,
}

/// The concrete TS streamSubscriptions entry {imInput, automation, dispose}.
pub struct WatchSubscription {
    pub watch: Arc<StreamWatch>,
    disposable: Mutex<Option<Box<dyn TaskStreamDisposable>>>,
}

impl WatchSubscription {
    pub fn new(watch: Arc<StreamWatch>, disposable: Option<Box<dyn TaskStreamDisposable>>) -> Self {
        Self { watch, disposable: Mutex::new(disposable) }
    }
}

impl super::prompt::StreamSubscriptionPort for WatchSubscription {
    /// TS imInput(): an IM-originated input before any run marks the run
    /// IM-interactive.
    fn im_input(&self) {
        let mut session = crate::lock_recover(&self.watch.session);
        if session.sender.result_run_id.is_empty() {
            session.sender.im_interaction_run = true;
        }
    }

    /// TS automation(runId?): a run id joins the automation set; a bare
    /// signal flips pending (and the run flag until a real run exists).
    fn automation(&self, run_id: Option<&str>) {
        let mut session = crate::lock_recover(&self.watch.session);
        match run_id {
            Some(run_id) => {
                // TS automationRuns is a Set.
                if !session.sender.automation_runs.iter().any(|r| r == run_id) {
                    session.sender.automation_runs.push(run_id.to_string());
                }
            }
            None => {
                session.sender.automation_pending = true;
                if session.sender.result_run_id.is_empty() {
                    session.sender.automation_run = true;
                }
            }
        }
    }

    #[cfg(test)]
    fn test_watch(&self) -> Option<&Arc<StreamWatch>> {
        Some(&self.watch)
    }

    /// TS dispose(): disposed = true + streamDisposable.dispose().
    fn dispose(&self) {
        self.watch.disposed_flag.store(true, Ordering::SeqCst);
        // A dispose during event processing (the terminal arm's own
        // unsubscribe) must not re-enter the session lock; the flag merge at
        // the next enqueue covers that window.
        if let Ok(mut session) = self.watch.session.try_lock() {
            session.sender.disposed = true;
        }
        if let Some(disposable) = crate::lock_recover(&self.disposable).take() {
            disposable.dispose();
        }
    }
}

/// TS privateSyncSupported.
fn private_sync_supported(bot: &Value) -> bool {
    matches!(s(bot, "provider"), Some("feishu" | "lark" | "telegram" | "weixin"))
}

impl BotsOrchestration {
    /// TS watchTaskStream: starts are serialized per taskStreamKey (TS chains
    /// on watchStarts even across failures).
    #[allow(clippy::too_many_arguments)]
    pub fn watch_task_stream(
        &self,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
        outbound: Option<&OutboundService>,
        bot: &Value,
        actor: &Value,
        context: &Value,
        user: &Value,
        automation: &Value,
    ) -> Result<Option<Arc<StreamWatch>>, String> {
        let key = Self::task_stream_key(context, actor);
        let lock = {
            let mut starts = crate::lock_recover(&self.watch_starts);
            starts.entry(key.clone()).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
        };
        let guard = crate::lock_recover(&lock);
        let result =
            self.start_task_stream(tasks, typing, outbound, bot, actor, context, user, automation);
        drop(guard);
        // TS finally: watchStarts.delete(key) when the entry is still ours.
        let mut starts = crate::lock_recover(&self.watch_starts);
        if starts.get(&key).map(|l| Arc::ptr_eq(l, &lock)).unwrap_or(false) {
            starts.remove(&key);
        }
        result
    }

    /// TS startTaskStream. Returns the watch handle the event source feeds;
    /// None for the TS early returns (no active task, existing subscription,
    /// group pre-check lost the race).
    #[allow(clippy::too_many_arguments)]
    pub fn start_task_stream(
        &self,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
        outbound: Option<&OutboundService>,
        bot: &Value,
        actor: &Value,
        context: &Value,
        user: &Value,
        automation: &Value,
    ) -> Result<Option<Arc<StreamWatch>>, String> {
        let Some(active_task_id) = s(context, "activeTaskId") else { return Ok(None) };
        let is_group = context.get("group").map(|g| g.is_object()).unwrap_or(false);

        // Restart recovery: a persisted queue-card status can lag its input
        // status; push the input status through before listening.
        if let (Some(group), Some(outbound)) =
            (context.get("group").filter(|g| g.is_object()), outbound)
        {
            if let Some(inputs) = group.get("inputs").and_then(Value::as_object) {
                for (input_id, input) in inputs {
                    let progress = input.get("progress");
                    if s(input, "taskId") != Some(active_task_id)
                        || progress.and_then(|p| s(p, "cardMessageId")).is_none()
                        || progress.and_then(|p| s(p, "cardStatus"))
                            == progress.and_then(|p| s(p, "status"))
                    {
                        continue;
                    }
                    if let Some(status) = progress.and_then(|p| s(p, "status")) {
                        outbound.restore_group_queue_card_state(
                            bot,
                            group,
                            active_task_id,
                            input_id,
                            status,
                        );
                    }
                }
            }
        }

        let key = Self::task_stream_key(context, actor);
        // 启动恢复与首条输入可能并发，等待期间另一路已建立订阅时直接复用。
        if let Some(existing) = crate::lock_recover(&self.stream_subscriptions).get(&key).cloned() {
            // TS: if (automation) existingSubscription.automation(string | undefined).
            if automation.as_bool() == Some(true) {
                existing.automation(None);
            } else if let Some(run) = automation.as_str() {
                existing.automation(Some(run));
            }
            return Ok(None);
        }

        let automation_string = automation.as_str();
        let automation_on = automation.as_bool() == Some(true) || automation_string.is_some();
        let persistent_private = !is_group && !automation_on && private_sync_supported(bot);

        if is_group {
            // 先读取权威状态，再监听未来事件，避免新请求执行结束后无人消费结果。
            // TS awaits getBotGroupTaskBlockReason?.() without catch: a
            // rejection propagates out of startTaskStream.
            if let Some(result) = tasks.bot_group_task_block_reason(context, active_task_id) {
                result?;
            }
            if crate::lock_recover(&self.stream_subscriptions).contains_key(&key) {
                return Ok(None);
            }
        }

        let automation_group_key =
            if s(actor, "chatType") == Some("group") && !is_group {
                super::get_bot_conversation_key(actor).ok()
            } else {
                None
            };
        let automation_authorization_id = if let Some(group_key) = &automation_group_key {
            self.repo
                .read_state()?
                .get("bots")
                .and_then(|bots| bots.get(group_key))
                .and_then(|entry| entry.pointer("/group/authorizationId"))
                .and_then(Value::as_str)
                .map(str::to_string)
        } else {
            None
        };

        let mut sender = TaskStreamSender::new(
            persistent_private,
            automation_group_key,
            automation_authorization_id,
            s(context, "privateBindingId").map(str::to_string),
        );
        sender.automation_run = automation_on;
        sender.automation_pending = automation.as_bool() == Some(true);
        if let Some(run) = automation_string {
            sender.automation_runs.push(run.to_string());
            sender.automation = Some(run.to_string());
        }
        let session = TaskStreamSession::new(sender, key.clone());
        let hub_key = json!([
            crate::bots_workspace::get_workspace_key(
                s(context, "workspacePath").unwrap_or(""),
                s(context, "workspaceIdentity"),
            ),
            active_task_id,
        ])
        .to_string();
        let watch = Arc::new(StreamWatch {
            key: key.clone(),
            hub_key: hub_key.clone(),
            bot: bot.clone(),
            user: user.clone(),
            actor: Mutex::new(actor.clone()),
            context: Mutex::new(context.clone()),
            session: Mutex::new(session),
            gate: Mutex::new(StreamingCardSyncGate::new()),
            forwarded: Mutex::new(HashSet::new()),
            queue: Mutex::new(()),
            disposed_flag: Arc::new(AtomicBool::new(false)),
        });

        // TS subscribes through the hub before installing the registry entry.
        // Without a configured hub the watch stays registry-only (signals
        // still work; no events arrive).
        let disposable = match &self.task_stream_hub {
            Some(hub) => Some(hub.subscribe(&hub_key, &key)?),
            None => None,
        };
        self.stream_subscriptions
            .lock()
            .unwrap()
            .insert(key, Arc::new(WatchSubscription::new(watch.clone(), disposable)));
        if !is_group && !persistent_private {
            if let Some(typing) = typing {
                typing.start_typing(bot, actor, active_task_id);
            }
        }
        Ok(Some(watch))
    }

    /// TS enqueueStreamEvent: forwarded-event dedupe + serialized processing.
    /// TS swallows processing errors into botsLogger so the queue keeps
    /// moving; the sync port returns the error and lets the event source log
    /// it, which preserves the same continue-on-error behavior.
    #[allow(clippy::too_many_arguments)]
    pub fn enqueue_stream_event(
        &self,
        watch: &Arc<StreamWatch>,
        event: Value,
        outbound: &OutboundService,
        task_service: &dyn super::commands::TaskServicePort,
        card_port: &dyn StreamingReplyCardPort,
        transient_cards: &dyn super::callback::TransientCardPort,
        selections: &super::selections::PendingSelections,
        typing: &TypingManager,
        credential_loaded: &dyn Fn(&str) -> bool,
        on_delivery_result: &dyn Fn(&Value, &str),
    ) -> Result<(), String> {
        use sha2::{Digest, Sha256};
        let digest = format!(
            "{:x}",
            Sha256::digest(serde_json::to_string(&event).unwrap_or_default().as_bytes())
        );
        let should_broadcast = {
            let mut forwarded = crate::lock_recover(&watch.forwarded);
            if forwarded.contains(&digest) {
                false
            } else {
                forwarded.insert(digest);
                true
            }
        };
        let _queue = crate::lock_recover(&watch.queue);
        if watch.disposed_flag.load(Ordering::SeqCst) {
            crate::lock_recover(&watch.session).sender.disposed = true;
        }
        let mut session = crate::lock_recover(&watch.session);
        let mut actor = crate::lock_recover(&watch.actor);
        let mut context = crate::lock_recover(&watch.context);
        let mut gate = crate::lock_recover(&watch.gate);
        let bot = watch.bot.clone();
        let user = watch.user.clone();
        self.handle_stream_event(
            &mut session,
            &bot,
            &user,
            &mut actor,
            &mut context,
            &event,
            should_broadcast,
            outbound,
            task_service,
            card_port,
            &mut gate,
            transient_cards,
            selections,
            typing,
            credential_loaded,
            on_delivery_result,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::outbound::OutboundService;
    use super::super::delivery::{GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync};
    use super::super::task_stream::card_sync_tests::FakeCards;
    use super::super::task_stream::interaction_arm_tests::{typing_for, Cards};
    use super::super::task_stream::terminal_arm_tests::FakeTasks;
    use super::super::task_stream::tests::{bot, group_actor, group_context, no_result, private_actor, private_context, rig, rig_with_broadcast};
    use super::super::tests_support::*;
    use serde_json::Map;

    struct RecordingStore {
        entries: Mutex<std::collections::HashMap<String, Value>>,
        mutated: Mutex<Vec<String>>,
    }
    impl GroupQueueCardStore for RecordingStore {
        fn read(&self, key: &str) -> Result<Option<Value>, String> {
            Ok(self.entries.lock().unwrap().get(key).cloned())
        }
        fn mutate(&self, key: &str, update: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> {
            self.mutated.lock().unwrap().push(key.to_string());
            let mut entries = self.entries.lock().unwrap();
            let current = entries.get(key).cloned().unwrap_or(Value::Object(Map::new()));
            let next = update(&current);
            entries.insert(key.to_string(), next.clone());
            Ok(Some(next))
        }
        fn render(&self, _: &str, _: &str, _: &str) -> Result<(), String> { Ok(()) }
    }

    #[test]
    fn start_without_active_task_is_a_noop() {
        let (o, _, _) = rig(json!({"bots": [bot("telegram")]}), json!({"bots": {}}));
        let hub = Arc::new(FakeHub::default());
        let mut o = o;
        o.task_stream_hub = Some(hub.clone());
        let mut ctx = private_context();
        ctx.as_object_mut().unwrap().remove("activeTaskId");
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let result = o
            .start_task_stream(&tasks, None, None, &bot("telegram"), &private_actor("telegram"), &ctx, &json!({}), &Value::Bool(false))
            .unwrap();
        assert!(result.is_none());
        assert!(hub.subscribed.lock().unwrap().is_empty());
    }

    #[test]
    fn existing_subscription_reuses_and_signals_automation() {
        let ctx = private_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &private_actor("telegram"));
        let state = json!({"bots": {key: ctx}});
        let (o, _, _) = rig(json!({"bots": [bot("telegram")]}), state);
        let hub = Arc::new(FakeHub::default());
        let mut o = o;
        o.task_stream_hub = Some(hub.clone());
        let ctx = private_context();
        let actor = private_actor("telegram");
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let first = o
            .start_task_stream(&tasks, None, None, &bot("telegram"), &actor, &ctx, &json!({}), &Value::Bool(false))
            .unwrap()
            .expect("first watch installs");
        let second = o
            .start_task_stream(&tasks, None, None, &bot("telegram"), &actor, &ctx, &json!({}), &json!("run-9"))
            .unwrap();
        assert!(second.is_none(), "existing subscription is reused");
        assert_eq!(hub.subscribed.lock().unwrap().len(), 1, "no duplicate hub subscription");
        let session = first.session.lock().unwrap();
        assert_eq!(session.sender.automation_runs, ["run-9"], "automation run signaled to the live subscription");
    }

    #[test]
    fn private_supported_provider_marks_persistent() {
        let ctx = private_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &private_actor("feishu"));
        let state = json!({"bots": {key: ctx}});
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), state);
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let watch = o
            .start_task_stream(&tasks, None, None, &bot("feishu"), &private_actor("feishu"), &private_context(), &json!({}), &Value::Bool(false))
            .unwrap()
            .unwrap();
        assert!(watch.session.lock().unwrap().sender.persistent_private, "feishu private is persistent");
        let watch = o
            .start_task_stream(&tasks, None, None, &bot("feishu"), &private_actor("feishu"), &private_context(), &json!({}), &json!(true))
            .unwrap();
        assert!(watch.is_none(), "automation rewatch reuses the subscription");
        assert!(watch_session_automation(&o, &watch_key_for(&private_context(), &private_actor("feishu"))), "bare automation flips pending+run");
    }

    fn watch_key_for(context: &Value, actor: &Value) -> String {
        super::BotsOrchestration::task_stream_key(context, actor)
    }
    fn watch_session_automation(o: &BotsOrchestration, key: &str) -> bool {
        let registry = o.stream_subscriptions.lock().unwrap();
        let watch = registry.get(key).and_then(|e| e.test_watch()).unwrap();
        let session = watch.session.lock().unwrap();
        session.sender.automation_pending && session.sender.automation_run
    }

    #[test]
    fn group_precheck_reads_block_reason_and_errors_propagate() {
        struct BlockTasks { called: Mutex<usize>, fail: bool }
        impl super::super::commands::TaskServicePort for BlockTasks {
            fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> { Ok(vec![]) }
            fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> { Ok(Value::Null) }
            fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { Ok(vec![]) }
            fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> { Ok(Value::Null) }
            fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
                *self.called.lock().unwrap() += 1;
                if self.fail { Some(Err("runtime down".into())) } else { Some(Ok(Some("blocked".into()))) }
            }
        }
        let ctx = group_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &group_actor("feishu"));
        let state = json!({"bots": {key: ctx}});
        let (o, _, _) = rig(json!({"bots": [bot("feishu")]}), state);
        let tasks = BlockTasks { called: Mutex::new(0), fail: false };
        let watch = o
            .start_task_stream(&tasks, None, None, &bot("feishu"), &group_actor("feishu"), &group_context(), &json!({}), &Value::Bool(false))
            .unwrap()
            .expect("group watch installs");
        assert_eq!(*tasks.called.lock().unwrap(), 1, "authoritative block-reason read precedes listening");
        assert!(!watch.session.lock().unwrap().sender.persistent_private);
        let failing = BlockTasks { called: Mutex::new(0), fail: true };
        let ctx2 = {
            let mut c = group_context();
            c["activeTaskId"] = json!("t2");
            c
        };
        let err = o
            .start_task_stream(&failing, None, None, &bot("feishu"), &group_actor("feishu"), &ctx2, &json!({}), &Value::Bool(false))
            .err()
            .expect("pre-check failure propagates");
        assert_eq!(err, "runtime down", "TS awaits the pre-check without catch");
    }

    #[test]
    fn stale_queue_card_state_is_restored_for_group_inputs() {
        let mut ctx = group_context();
        ctx["group"]["inputs"] = json!({
            "in1": {"taskId": "t1", "progress": {"status": "done", "cardStatus": "waiting", "cardMessageId": "cm1"}},
            "in2": {"taskId": "t1", "progress": {"status": "done", "cardStatus": "done", "cardMessageId": "cm2"}},
            "in3": {"taskId": "t0", "progress": {"status": "done", "cardStatus": "waiting", "cardMessageId": "cm3"}},
        });
        let key = super::BotsOrchestration::task_stream_key(&ctx, &group_actor("feishu"));
        let state = json!({"bots": {key: ctx.clone()}});
        let (o, repo, _) = orchestration(json!({"bots": [bot("feishu")]}), state);
        let store = Arc::new(RecordingStore { entries: Mutex::new(std::collections::HashMap::new()), mutated: Mutex::new(vec![]) });
        let outbound = OutboundService::new(
            repo,
            Arc::new(|_: &str| None),
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(store.clone())),
            None,
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        o.start_task_stream(&tasks, None, Some(&outbound), &bot("feishu"), &group_actor("feishu"), &ctx, &json!({}), &Value::Bool(false))
            .unwrap();
        let mutated = store.mutated.lock().unwrap();
        assert_eq!(mutated.len(), 1, "only the stale in-flight input restores");
        let expected_key = json!(["b1", "gc", "t1", "a1", "in1", "th1"]).to_string();
        assert_eq!(mutated[0], expected_key);
    }

    #[test]
    fn enqueue_dedupes_forwarded_events_for_broadcast() {
        let ctx = private_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &private_actor("telegram"));
        // Persistent-private authorization reads the latest state by bot id;
        // the registry watch also keeps the conversation-key entry.
        let state = json!({"bots": {
            key: ctx,
            "b1": {"privateBindingId": "pb1", "activeTaskId": "t1", "workspacePath": "/w", "workspaceIdentity": "ws1"},
        }});
        let (o, rec, outbound, broadcast) = rig_with_broadcast(json!({"bots": [bot("telegram")]}), state);
        let typing = typing_for(&rec);
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let watch = o
            .start_task_stream(&tasks, None, None, &bot("telegram"), &private_actor("telegram"), &private_context(), &json!({}), &Value::Bool(false))
            .unwrap()
            .unwrap();
        // send_prompt_in_background registers the IM trace that admits the
        // event through the persistent-private gate.
        o.private_im_traces
            .lock()
            .unwrap()
            .insert(json!([watch.key, "tr1"]).to_string());
        let event = json!({"type": "agent_message_chunk", "taskId": "t1", "traceId": "tr1", "inputId": "in1", "content": "hi"});
        let cards = Cards::default();
        let port = FakeCards::default();
        let selections = super::super::selections::PendingSelections::new();
        o.enqueue_stream_event(&watch, event.clone(), &outbound, &tasks, &port, &cards, &selections, &typing, &|_| true, &no_result).unwrap();
        o.enqueue_stream_event(&watch, event, &outbound, &tasks, &port, &cards, &selections, &typing, &|_| true, &no_result).unwrap();
        let payloads = broadcast_payloads(&broadcast, "bots:task-stream");
        assert_eq!(payloads.len(), 1, "the forwarded duplicate processes without a second broadcast");
    }

    #[test]
    fn registry_dispose_marks_session_and_disposes_source() {
        let ctx = private_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &private_actor("telegram"));
        let state = json!({"bots": {key: ctx}});
        let (o, _, _) = rig(json!({"bots": [bot("telegram")]}), state);
        let hub = Arc::new(FakeHub::default());
        let mut o = o;
        o.task_stream_hub = Some(hub.clone());
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let watch = o
            .start_task_stream(&tasks, None, None, &bot("telegram"), &private_actor("telegram"), &private_context(), &json!({}), &Value::Bool(false))
            .unwrap()
            .unwrap();
        let entry = o.stream_subscriptions.lock().unwrap().get(&watch.key).cloned().unwrap();
        entry.im_input();
        assert!(watch.session.lock().unwrap().sender.im_interaction_run, "imInput marks the run IM-interactive");
        entry.dispose();
        assert!(watch.session.lock().unwrap().sender.disposed);
        assert_eq!(*hub.disposed.lock().unwrap(), 1, "source disposable disposed");
    }

    #[test]
    fn watch_task_stream_serializes_and_cleans_start_registry() {
        let ctx = private_context();
        let key = super::BotsOrchestration::task_stream_key(&ctx, &private_actor("telegram"));
        let state = json!({"bots": {key: ctx}});
        let (o, _, _) = rig(json!({"bots": [bot("telegram")]}), state);
        let tasks = FakeTasks { metas: Mutex::new(vec![vec![]]), snapshot: Mutex::new(None) };
        let watch = o
            .watch_task_stream(&tasks, None, None, &bot("telegram"), &private_actor("telegram"), &private_context(), &json!({}), &Value::Bool(false))
            .unwrap();
        assert!(watch.is_some());
        assert!(o.watch_starts.lock().unwrap().is_empty(), "TS finally: watchStarts entry removed");
    }
}
