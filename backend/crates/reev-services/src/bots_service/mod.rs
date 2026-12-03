//! Bots service orchestration (port of `packages/services/src/bots/botsService.ts`).
//! This module is the persistence + merge core (slice b): serialized state
//! writes, context merge semantics, config-write invalidation. The pure layer
//! (bots_core/bots_types) and the repo/provider adapters come from the
//! services lane; external systems are ports.
//!
//! State file values stay `serde_json::Value` (bots_core is Value-oriented);
//! field names mirror the TS object keys.

pub mod commands;
pub mod callback;
pub mod channel_reply;
pub mod context;
pub mod delivery;
pub mod dispatch;
pub mod typing;
pub mod inbound;
pub mod message;
pub mod repo_adapter;
pub mod outbound;
pub mod prepare;
pub mod submit;
pub mod draft_options;
pub mod elicitation;
pub mod handle_message;
pub mod prompt;
pub mod selections;
pub mod streaming_card;
pub mod task_stream;
pub mod admin;
pub mod watch;

use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use super::bots_core::workspace_key;

// groupSessions.ts keys: services lane, bots_repo.rs. The Value wrappers add
// the empty-string defaults their lenient typed structs require (key logic
// never reads provider/providerUserId).

pub(crate) fn get_bot_conversation_key(actor: &Value) -> Result<String, String> {
    let mut a = obj(actor).clone();
    for k in ["provider", "providerUserId", "botId", "chatType"] {
        a.entry(k.to_string()).or_insert_with(|| json!(""));
    }
    let typed: crate::bots_types::BotActor =
        serde_json::from_value(Value::Object(a)).map_err(|e| e.to_string())?;
    crate::bots_repo::conversation_key(&typed)
}

pub(crate) fn get_bot_state_key(context: &Value) -> Result<String, String> {
    let group = context.get("group");
    get_bot_conversation_key(&json!({
        "botId": context.get("botId").cloned().unwrap_or(Value::Null),
        "chatType": if group.is_some() { "group" } else { "private" },
        "chatId": group.and_then(|g| g.get("chatId")).cloned().unwrap_or(Value::Null),
        "threadId": group.and_then(|g| g.get("threadId")).cloned().unwrap_or(Value::Null),
    }))
}

/// TS BotsRepo persistence surface (services lane delivers the concrete repo).
pub trait BotsRepoPort: Send + Sync {
    fn read_config(&self) -> Result<Value, String>;
    fn write_config(&self, config: Value) -> Result<Value, String>;
    fn read_state(&self) -> Result<Value, String>;
    fn write_state(&self, state: Value) -> Result<(), String>;
    /// Locked read-modify-write of one context entry (TS updateContext).
    fn update_context(
        &self,
        key: &str,
        update: &dyn Fn(Option<&Value>) -> Option<Value>,
    ) -> Result<Option<Value>, String>;
}

/// TS IBroadcastService (fire-and-forget; failures are swallowed at call sites).
pub trait BroadcastPort: Send + Sync {
    fn send(&self, channel: &str, payload: Value);
}

pub struct BotsOrchestration {
    pub repo: Arc<dyn BotsRepoPort>,
    pub broadcast: Option<Arc<dyn BroadcastPort>>,
    /// weixin context credential cleanup (credentialService.delete).
    pub credential_delete: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    /// stopGroupSynchronization(topic) hook for topic cascade invalidation.
    pub stop_group_sync: Option<Arc<dyn Fn(&Value) + Send + Sync>>,
    /// reconcilePrivateSynchronization(botId) hook.
    pub reconcile_private: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    /// credentialService.save for weixin provider context tokens.
    pub credential_save: Option<Arc<dyn Fn(&str, &str) + Send + Sync>>,
    /// restoreGroupSynchronization(context) hook.
    pub restore_group_sync: Option<Arc<dyn Fn(&Value) + Send + Sync>>,
    /// settingService locale reader (TS readMessageLocale).
    pub read_locale: Option<Arc<dyn Fn() -> Option<String> + Send + Sync>>,
    pub(crate) cached_locale: Mutex<Option<String>>,
    /// TS adminAttention dedupe.
    pub admin_attention: commands::GroupAdminAttention,
    /// TS groupHistoryEpoch / botHistoryEpoch.
    pub group_history_epoch: commands::EpochMap,
    pub bot_history_epoch: commands::EpochMap,
    /// TS topicHistoryReady: last prepared generation per state key.
    pub topic_history_ready: std::sync::Mutex<std::collections::HashMap<String, String>>,
    /// TS taskStreamHub handle: the runtime's stream-event source registry.
    /// Set once by the dispatch layer; watches stay inert (registry only)
    /// until it exists.
    pub task_stream_hub: Option<Arc<dyn watch::TaskStreamHubPort>>,
    /// TS watchStarts: per-key serialization of startTaskStream.
    pub watch_starts: Mutex<std::collections::HashMap<String, Arc<Mutex<()>>>>,
    /// TS telegram/weixin/feishu channel runtimes + botsLogger (admin surface).
    pub channel_runtime: Option<Arc<dyn admin::BotChannelRuntimePort>>,
    /// TS topicPreparation (createTopicPreparationState singleton).
    pub topic_preparation: Mutex<crate::bots_topic::TopicPreparationState>,
    /// TS automationDeliveryWarningAtByKey.
    pub automation_delivery_warnings: Mutex<std::collections::HashMap<String, i64>>,

    /// TS privateImTraces: JSON.stringify([taskStreamKey, traceId]) of every
    /// private-IM-originated prompt, for stream-event provenance.
    pub private_im_traces: Mutex<std::collections::HashSet<String>>,
    /// TS streamSubscriptions: active task-stream watchers by taskStreamKey.
    /// startTaskStream (f4) installs entries; sendPromptInBackground signals
    /// them via StreamSubscriptionPort::im_input.
    pub stream_subscriptions:
        Mutex<std::collections::HashMap<String, prompt::StreamSubscription>>,
    /// TS bindCodes.
    pub bind_codes: Mutex<std::collections::HashMap<String, commands::BindCodeRecord>>,
    /// TS pending/recent remote reconnect dedupe.
    pub reconnect_state: commands::RemoteReconnectState,
    /// TS liveStatusProgressByTaskId ((kind, text) per running task; the
    /// task-stream watcher writes it via update_live_status_progress).
    pub live_status_progress: Mutex<std::collections::HashMap<String, (String, String)>>,
    /// updateGroupInputReaction (queueCards, slice d) hook.
    pub update_input_reaction: Option<Arc<dyn Fn(&Value, &Value, &str, &str) + Send + Sync>>,
    /// TS runningTasks: tasks this process started and has not seen finish.
    pub running_tasks: Mutex<std::collections::HashSet<String>>,
    /// TS stopTyping(taskId) hook (typing lifecycle, slice d).
    pub stop_typing: Option<Arc<dyn Fn(&str) + Send + Sync>>,
    /// TS clearPendingElicitationSelection hook.
    pub clear_elicitation_selection: Option<Arc<dyn Fn(&Value) + Send + Sync>>,
    /// TS runtimeByBotId (status projection store; written via
    /// set_runtime_status, read by status surfaces).
    pub runtime_by_bot_id: Mutex<std::collections::HashMap<String, Value>>,
    /// TS failedPrivateDeliveries: persistent-private terminal events park a
    /// delivery retry entry here when sends degraded silently.
    pub failed_private_deliveries:
        Mutex<std::collections::HashMap<String, task_stream::FailedPrivateDelivery>>,
    /// cancelTopicInputs(actor) hook for invalidated topics.
    pub cancel_topic_inputs: Option<Arc<dyn Fn(&Value) + Send + Sync>>,
    /// serializeStateWrite: one writer at a time, in order.
    state_write_lock: Mutex<()>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    new_uuid: Arc<dyn Fn() -> String + Send + Sync>,
}

/// TS weixinContextKey: credential scoped per account + recipient.
pub(crate) fn weixin_context_key(bot: &Value, user_id: &str) -> String {
    use sha2::Digest;
    let payload = json!([
        bot.get("id").cloned().unwrap_or(Value::Null),
        bot.get("providerUserId").cloned().unwrap_or(Value::Null),
        bot.get("credentialRef").cloned().unwrap_or(Value::Null),
        user_id,
    ]);
    let digest = sha2::Sha256::digest(payload.to_string().as_bytes());
    format!("bot-weixin-context-{}", hex_lower(&digest))
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn obj_mut(v: &mut Value) -> &mut Map<String, Value> {
    if !v.is_object() {
        *v = json!({});
    }
    v.as_object_mut().unwrap()
}

fn obj(v: &Value) -> &Map<String, Value> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    v.as_object().unwrap_or_else(|| EMPTY.get_or_init(Map::new))
}

fn merge_value_map(latest: &Value, incoming: &Value) -> Value {
    let mut out = obj(latest).clone();
    for (k, v) in obj(incoming) {
        out.insert(k.clone(), v.clone());
    }
    Value::Object(out)
}

fn union_task_ids(a: &Value, b: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for src in [a, b] {
        if let Some(arr) = src.as_array() {
            for v in arr {
                if !out.contains(v) {
                    out.push(v.clone());
                }
            }
        }
    }
    out
}

/// Mark every non-"sent" delivery invalidated (config disable / task switch /
/// authorization change).
fn invalidate_deliveries(group: &mut Map<String, Value>) {
    let deliveries = obj(group.get("deliveries").unwrap_or(&Value::Null)).clone();
    let mut next = Map::new();
    for (id, entry) in deliveries {
        let mut e = entry;
        if e.get("status").and_then(Value::as_str) != Some("sent") {
            obj_mut(&mut e).insert("status".into(), json!("invalidated"));
        }
        next.insert(id, e);
    }
    group.insert("deliveries".into(), Value::Object(next));
}

impl BotsOrchestration {
    pub fn new(
        repo: Arc<dyn BotsRepoPort>,
        broadcast: Option<Arc<dyn BroadcastPort>>,
        now: Arc<dyn Fn() -> i64 + Send + Sync>,
        new_uuid: Arc<dyn Fn() -> String + Send + Sync>,
    ) -> Self {
        Self {
            repo,
            broadcast,
            credential_delete: None,
            credential_save: None,
            restore_group_sync: None,
            read_locale: None,
            cached_locale: Mutex::new(None),
            admin_attention: commands::GroupAdminAttention::new(),
            group_history_epoch: Mutex::new(std::collections::HashMap::new()),
            bot_history_epoch: Mutex::new(std::collections::HashMap::new()),
            bind_codes: Mutex::new(std::collections::HashMap::new()),
            reconnect_state: commands::RemoteReconnectState::new(),
            live_status_progress: Mutex::new(std::collections::HashMap::new()),
            update_input_reaction: None,
            running_tasks: Mutex::new(std::collections::HashSet::new()),
            stop_typing: None,
            clear_elicitation_selection: None,
            runtime_by_bot_id: Mutex::new(std::collections::HashMap::new()),
            failed_private_deliveries: Mutex::new(std::collections::HashMap::new()),
            stop_group_sync: None,
            reconcile_private: None,
            cancel_topic_inputs: None,
            topic_history_ready: std::sync::Mutex::new(std::collections::HashMap::new()),
            task_stream_hub: None,
            watch_starts: Mutex::new(std::collections::HashMap::new()),
            channel_runtime: None,
            topic_preparation: Mutex::new(crate::bots_topic::TopicPreparationState::new()),
            automation_delivery_warnings: Mutex::new(std::collections::HashMap::new()),
            private_im_traces: Mutex::new(std::collections::HashSet::new()),
            stream_subscriptions: Mutex::new(std::collections::HashMap::new()),
            state_write_lock: Mutex::new(()),
            now,
            new_uuid,
        }
    }

    /// TS updateProviderCursor: patch telegramOffset / weixinGetUpdatesBuf on
    /// the private context of a bound bot.
    pub fn update_provider_cursor(&self, bot_id: &str, patch: &Value) -> Result<(), String> {
        let config = self.repo.read_config()?;
        if super::bots_core::find_bot(&config, bot_id).is_none() {
            return Ok(());
        }
        if !self.context_exists(bot_id)? {
            return Ok(());
        }
        let _g = crate::lock_recover(&self.state_write_lock);
        let now = (self.now)();
        self.repo.update_context(bot_id, &|current| {
            current.map(|c| {
                let mut c = c.clone();
                let o = obj_mut(&mut c);
                for (k, v) in obj(patch) {
                    o.insert(k.clone(), v.clone());
                }
                o.insert("updatedAt".into(), json!(now));
                c
            })
        })?;
        Ok(())
    }

    fn context_exists(&self, bot_id: &str) -> Result<bool, String> {
        let state = self.repo.read_state()?;
        Ok(obj(state.get("bots").unwrap_or(&Value::Null)).contains_key(bot_id))
    }

    /// TS writeContext. `expected_task_id`: None = not passed, Some(None) =
    /// null, Some(Some(id)) = a task id guard.
    /// Returns the written context (TS mutates the caller's object: the
    /// private branch reads privateBindingId back after the write).
    pub fn write_context(
        &self,
        context: &Value,
        update_authorization: bool,
        expected_task_id: Option<Option<&str>>,
    ) -> Result<Value, String> {
        let key = get_bot_state_key(context)?;
        let written: Value;
        let mut invalidate_topic_keys: Vec<(String, Value)> = vec![];
        {
            let _g = crate::lock_recover(&self.state_write_lock);
            let mut state = self.repo.read_state()?;
            let bots = obj_mut(state.get_mut("bots").unwrap());
            let latest = bots.get(&key).cloned();
            let latest_group = latest.as_ref().and_then(|l| l.get("group")).cloned();
            let context_group = context.get("group").cloned();

            if context_group.is_none()
                && expected_task_id.is_some()
                && (latest
                    .as_ref()
                    .and_then(|l| l.get("activeTaskId"))
                    .and_then(Value::as_str)
                    != expected_task_id.flatten()
                    || latest
                        .as_ref()
                        .and_then(|l| l.get("privateBindingId"))
                        .and_then(Value::as_str)
                        != context.get("privateBindingId").and_then(Value::as_str))
            {
                return Ok(context.clone());
            }
            if context_group.is_some()
                && !update_authorization
                && latest_group.is_some()
                && (latest_group
                    .as_ref()
                    .and_then(|g| g.get("authorizationId"))
                    .and_then(Value::as_str)
                    != context_group
                        .as_ref()
                        .and_then(|g| g.get("authorizationId"))
                        .and_then(Value::as_str)
                    || (expected_task_id.is_some()
                        && latest
                            .as_ref()
                            .and_then(|l| l.get("activeTaskId"))
                            .and_then(Value::as_str)
                            != expected_task_id.flatten()))
            {
                return Ok(context.clone());
            }

            let mut group = match (context_group, &latest_group) {
                (Some(cg), Some(lg)) if !update_authorization => {
                    let mut g = obj(&cg).clone();
                    // group-level authority fields come from the latest write.
                    for k in ["enabled", "ownerId", "authorizationId", "historyEnabled"] {
                        if let Some(v) = lg.get(k) {
                            g.insert(k.into(), v.clone());
                        }
                    }
                    if let Some(ta) = lg.get("topicActive") {
                        g.insert("topicActive".into(), ta.clone());
                    }
                    g.insert(
                        "taskIds".into(),
                        Value::Array(union_task_ids(
                            lg.get("taskIds").unwrap_or(&Value::Null),
                            g.get("taskIds").unwrap_or(&Value::Null),
                        )),
                    );
                    // inputs: accepted/rejected admissions are terminal; stream
                    // events keep already-advanced card progress.
                    let mut inputs = merge_value_map(
                        lg.get("inputs").unwrap_or(&Value::Null),
                        g.get("inputs").unwrap_or(&Value::Null),
                    );
                    if let Some(io) = inputs.as_object_mut() {
                        for (id, input) in io.iter_mut() {
                            let latest_input = lg.get("inputs").and_then(|i| i.get(id));
                            let admission = latest_input
                                .and_then(|i| i.get("admission"))
                                .and_then(Value::as_str);
                            let selected = if matches!(admission, Some("accepted") | Some("rejected"))
                            {
                                latest_input.unwrap().clone()
                            } else {
                                input.clone()
                            };
                            let progress = latest_input
                                .and_then(|i| i.get("progress"))
                                .cloned()
                                .or_else(|| selected.get("progress").cloned());
                            let mut s = selected;
                            if let Some(p) = progress {
                                obj_mut(&mut s).insert("progress".into(), p);
                            }
                            *input = s;
                        }
                    }
                    g.insert("inputs".into(), inputs);
                    g.insert(
                        "taskWorkspaces".into(),
                        merge_value_map(
                            lg.get("taskWorkspaces").unwrap_or(&Value::Null),
                            g.get("taskWorkspaces").unwrap_or(&Value::Null),
                        ),
                    );
                    if let Some(v) = lg.get("topicAliases") {
                        g.insert("topicAliases".into(), v.clone());
                    }
                    if let Some(v) = lg.get("deliveries") {
                        g.insert("deliveries".into(), v.clone());
                    }
                    Some(Value::Object(g))
                }
                (cg, _) => cg,
            };

            if let (Some(g), Some(lg)) = (&mut group, &latest_group) {
                let go = obj_mut(g);
                // auto-reply quota and background checkpoint are ingress-owned.
                if let Some(v) = lg.get("autoReplyGuard") {
                    go.insert("autoReplyGuard".into(), v.clone());
                }
                if let Some(v) = lg.get("backgroundHistory") {
                    go.insert("backgroundHistory".into(), v.clone());
                }
                let task_changed = latest
                    .as_ref()
                    .and_then(|l| l.get("activeTaskId"))
                    .and_then(Value::as_str)
                    != context.get("activeTaskId").and_then(Value::as_str);
                if go.get("enabled").and_then(Value::as_bool) != Some(true) || task_changed {
                    invalidate_deliveries(go);
                }
            }

            let task_ids = group.as_ref().map(|g| {
                let mut ids = union_task_ids(
                    g.get("taskIds").unwrap_or(&Value::Null),
                    &Value::Null,
                );
                if let Some(active) = context.get("activeTaskId") {
                    if !active.is_null() && !ids.contains(active) {
                        ids.push(active.clone());
                    }
                }
                Value::Array(ids)
            });

            // Final context value.
            let mut next = obj(context).clone();
            if let Some(l) = &latest {
                for k in ["telegramOffset", "weixinGetUpdatesBuf"] {
                    if let Some(v) = l.get(k) {
                        next.insert(k.into(), v.clone());
                    }
                }
            }
            if let (Some(g), Some(ids)) = (&mut group, task_ids) {
                let go = obj_mut(g);
                go.insert("taskIds".into(), ids);
                if let Some(active) = context.get("activeTaskId") {
                    if !active.is_null() {
                        let mut tw = obj(go.get("taskWorkspaces").unwrap_or(&Value::Null)).clone();
                        tw.insert(
                            active.as_str().unwrap_or_default().to_string(),
                            json!({
                                "workspacePath": context.get("workspacePath").cloned().unwrap_or(Value::Null),
                                "workspaceIdentity": context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
                            }),
                        );
                        go.insert("taskWorkspaces".into(), Value::Object(tw));
                    }
                }
            }
            match &group {
                Some(g) => {
                    next.insert("group".into(), g.clone());
                }
                None => {
                    // private binding: keep the latest binding only when the
                    // task AND workspace still match; otherwise re-issue.
                    let keep = latest.as_ref().is_some_and(|l| {
                        l.get("activeTaskId").and_then(Value::as_str)
                            == context.get("activeTaskId").and_then(Value::as_str)
                            && workspace_key(
                                l.get("workspacePath").and_then(Value::as_str).unwrap_or(""),
                                l.get("workspaceIdentity").and_then(Value::as_str),
                            ) == workspace_key(
                                context
                                    .get("workspacePath")
                                    .and_then(Value::as_str)
                                    .unwrap_or(""),
                                context.get("workspaceIdentity").and_then(Value::as_str),
                            )
                    });
                    let binding = if keep {
                        latest
                            .as_ref()
                            .and_then(|l| l.get("privateBindingId"))
                            .and_then(Value::as_str)
                            .map(str::to_string)
                            .unwrap_or_else(|| (self.new_uuid)())
                    } else {
                        (self.new_uuid)()
                    };
                    next.insert("privateBindingId".into(), json!(binding));
                }
            }
            next.insert("updatedAt".into(), json!((self.now)()));

            // Group authorization is the single authority: disabling or
            // re-binding invalidates every topic card in the same write.
            if update_authorization {
                if let Some(g) = &group {
                    if g.get("threadId").is_none_or(Value::is_null) {
                        let bot_id = context.get("botId").and_then(Value::as_str).unwrap_or("");
                        let chat_id = g.get("chatId").and_then(Value::as_str).unwrap_or("");
                        let keys: Vec<String> = bots
                            .iter()
                            .filter(|(_, topic)| {
                                topic.get("botId").and_then(Value::as_str) == Some(bot_id)
                                    && topic
                                        .get("group")
                                        .and_then(|tg| tg.get("chatId"))
                                        .and_then(Value::as_str)
                                        == Some(chat_id)
                                    && topic
                                        .get("group")
                                        .and_then(|tg| tg.get("threadId"))
                                        .is_some_and(|t| !t.is_null())
                            })
                            .map(|(k, _)| k.clone())
                            .collect();
                        for tk in keys {
                            if let Some(mut topic) = bots.get(&tk).cloned() {
                                let to = obj_mut(&mut topic);
                                let mut tg = obj(to.get("group").unwrap_or(&Value::Null)).clone();
                                for k in ["enabled", "ownerId", "authorizationId"] {
                                    if let Some(v) = g.get(k) {
                                        tg.insert(k.into(), v.clone());
                                    }
                                }
                                invalidate_deliveries(&mut tg);
                                to.insert("group".into(), Value::Object(tg));
                                invalidate_topic_keys.push((tk.clone(), topic.clone()));
                                bots.insert(tk, topic);
                            }
                        }
                    }
                }
            }

            let next_v = Value::Object(next);
            written = next_v.clone();
            bots.insert(key.clone(), next_v);
            self.repo.write_state(state)?;
        }

        for (_, topic) in &invalidate_topic_keys {
            if let Some(hook) = &self.stop_group_sync {
                hook(topic);
            }
        }
        if let Some(g) = context.get("group") {
            if let Some(b) = &self.broadcast {
                b.send(
                    "bots:group-state",
                    json!({
                        "botId": context.get("botId").cloned().unwrap_or(Value::Null),
                        "chatId": g.get("chatId").cloned().unwrap_or(Value::Null),
                    }),
                );
            }
        } else if let Some(hook) = &self.reconcile_private {
            let bot_id = context.get("botId").and_then(Value::as_str).unwrap_or("");
            hook(bot_id);
        }
        Ok(written)
    }

    /// TS writeBotConfig: persist config, re-issue private bindings and
    /// invalidate group authorizations for changed/removed bots, cancel
    /// in-flight topic inputs, broadcast, reconcile private sync.
    pub fn write_bot_config(&self, next: Value) -> Result<Value, String> {
        let previous = self.repo.read_config()?;
        let saved = self.repo.write_config(next)?;
        let prev_bots = previous.get("bots").and_then(Value::as_array).cloned().unwrap_or_default();
        let saved_bots = saved.get("bots").and_then(Value::as_array).cloned().unwrap_or_default();
        let find_in = |bots: &[Value], id: &str| -> Option<usize> {
            bots.iter()
                .position(|b| b.get("id").and_then(Value::as_str) == Some(id))
        };
        let changed_bindings: Vec<String> = prev_bots
            .iter()
            .filter(|before| {
                let id = before.get("id").and_then(Value::as_str).unwrap_or("");
                match find_in(&saved_bots, id).map(|i| &saved_bots[i]) {
                    None => true,
                    Some(after) => {
                        before.get("providerUserId") != after.get("providerUserId")
                            || before.get("provider") != after.get("provider")
                            || before.get("feishuAppId") != after.get("feishuAppId")
                            || before.get("credentialRef") != after.get("credentialRef")
                    }
                }
            })
            .map(|b| b.get("id").and_then(Value::as_str).unwrap_or("").to_string())
            .collect();

        let mut invalidated_topics: Vec<Value> = vec![];
        {
            let _g = crate::lock_recover(&self.state_write_lock);
            let mut state = self.repo.read_state()?;
            let bots = obj_mut(state.get_mut("bots").unwrap());
            let keys: Vec<String> = bots.keys().cloned().collect();
            let mut changed = false;
            for key in keys {
                let context = bots.get(&key).unwrap().clone();
                let bot_id = context.get("botId").and_then(Value::as_str).unwrap_or("");
                let binding_changed = changed_bindings.iter().any(|b| b == bot_id);
                let group = context.get("group").cloned();
                match group {
                    None => {
                        let before = find_in(&prev_bots, bot_id).map(|i| &prev_bots[i]);
                        let after = find_in(&saved_bots, bot_id).map(|i| &saved_bots[i]);
                        let enabled_changed = before.and_then(|b| b.get("enabled"))
                            != after.and_then(|b| b.get("enabled"));
                        if binding_changed || enabled_changed {
                            if binding_changed
                                && before.and_then(|b| b.get("provider")).and_then(Value::as_str)
                                    == Some("weixin")
                            {
                                if let Some(recipient) =
                                    context.get("privateRecipientId").and_then(Value::as_str)
                                {
                                    if let (Some(del), Some(b)) =
                                        (&self.credential_delete, before)
                                    {
                                        del(&weixin_context_key(b, recipient));
                                    }
                                }
                            }
                            let mut c = context.clone();
                            let co = obj_mut(&mut c);
                            co.insert("privateBindingId".into(), json!((self.new_uuid)()));
                            if binding_changed {
                                // TS sets privateRecipientId: undefined; JSON drops the key.
                                co.remove("privateRecipientId");
                            }
                            bots.insert(key.clone(), c);
                            changed = true;
                        }
                    }
                    Some(group) => {
                        let current = find_in(&saved_bots, bot_id).map(|i| &saved_bots[i]);
                        if !binding_changed
                            && current.and_then(|b| b.get("providerUserId"))
                                == group.get("ownerId")
                        {
                            continue;
                        }
                        if group.get("threadId").is_some_and(|t| !t.is_null()) {
                            if let Some(original) = find_in(&prev_bots, bot_id).map(|i| &prev_bots[i]) {
                                invalidated_topics.push(json!({
                                    "botId": bot_id,
                                    "provider": original.get("provider").cloned().unwrap_or(Value::Null),
                                    "chatType": "group",
                                    "chatId": group.get("chatId").cloned().unwrap_or(Value::Null),
                                    "threadId": group.get("threadId").cloned().unwrap_or(Value::Null),
                                    "providerUserId": group.get("ownerId").cloned().unwrap_or(Value::Null),
                                }));
                            }
                        }
                        let mut c = context.clone();
                        let co = obj_mut(&mut c);
                        let mut g = obj(&group).clone();
                        g.insert("enabled".into(), json!(false));
                        g.insert("authorizationId".into(), json!((self.new_uuid)()));
                        invalidate_deliveries(&mut g);
                        co.insert("group".into(), Value::Object(g));
                        bots.insert(key.clone(), c);
                        changed = true;
                    }
                }
            }
            if changed {
                self.repo.write_state(state)?;
            }
        }

        // Authorization changes invalidate unsubmitted material too.
        for actor in &invalidated_topics {
            if let Some(hook) = &self.cancel_topic_inputs {
                hook(actor);
            }
        }
        if !changed_bindings.is_empty() {
            if let Some(b) = &self.broadcast {
                b.send("bots:group-state", json!({}));
            }
        }
        if let Some(hook) = &self.reconcile_private {
            let mut ids: Vec<String> = prev_bots
                .iter()
                .chain(saved_bots.iter())
                .filter_map(|b| b.get("id").and_then(Value::as_str).map(str::to_string))
                .collect();
            ids.sort();
            ids.dedup();
            for id in ids {
                hook(&id);
            }
        }
        Ok(saved)
    }
}

#[cfg(test)]
pub(crate) mod tests_support {
    use super::*;

    /// Fake TaskStreamHubPort: records subscriptions, counts disposals.
    #[derive(Default)]
    pub(crate) struct FakeHub {
        pub(crate) subscribed: Mutex<Vec<(String, String)>>,
        pub(crate) disposed: Arc<Mutex<usize>>,
    }

    impl watch::TaskStreamHubPort for FakeHub {
        fn subscribe(
            &self,
            hub_key: &str,
            subscription_key: &str,
        ) -> Result<Box<dyn watch::TaskStreamDisposable>, String> {
            self.subscribed
                .lock()
                .unwrap()
                .push((hub_key.to_string(), subscription_key.to_string()));
            struct D(Arc<Mutex<usize>>);
            impl watch::TaskStreamDisposable for D {
                fn dispose(&self) {
                    *crate::lock_recover(&self.0) += 1;
                }
            }
            Ok(Box::new(D(self.disposed.clone())))
        }
    }

    pub(crate) struct FakeRepo {
        pub(crate) config: Mutex<Value>,
        pub(crate) state: Mutex<Value>,
    }

    impl FakeRepo {
        pub(crate) fn new(config: Value, state: Value) -> Self {
            Self { config: Mutex::new(config), state: Mutex::new(state) }
        }
        #[allow(dead_code)]
        pub(crate) fn state(&self) -> Value {
            crate::lock_recover(&self.state).clone()
        }
    }

    impl BotsRepoPort for FakeRepo {
        fn read_config(&self) -> Result<Value, String> {
            Ok(crate::lock_recover(&self.config).clone())
        }
        fn write_config(&self, config: Value) -> Result<Value, String> {
            *crate::lock_recover(&self.config) = config.clone();
            Ok(config)
        }
        fn read_state(&self) -> Result<Value, String> {
            Ok(crate::lock_recover(&self.state).clone())
        }
        fn write_state(&self, state: Value) -> Result<(), String> {
            *crate::lock_recover(&self.state) = state;
            Ok(())
        }
        fn update_context(
            &self,
            key: &str,
            update: &dyn Fn(Option<&Value>) -> Option<Value>,
        ) -> Result<Option<Value>, String> {
            let mut st = crate::lock_recover(&self.state);
            let bots = obj_mut(st.get_mut("bots").unwrap());
            let result = update(bots.get(key));
            match result.clone() {
                Some(v) => {
                    bots.insert(key.to_string(), v);
                }
                // TS repo: updateContext(ctx -> undefined) removes the entry.
                None => {
                    bots.remove(key);
                }
            }
            Ok(result)
        }
    }

    pub(crate) struct FakeBroadcast {
        pub(crate) sent: Mutex<Vec<(String, Value)>>,
    }

    impl BroadcastPort for FakeBroadcast {
        fn send(&self, channel: &str, payload: Value) {
            crate::lock_recover(&self.sent).push((channel.to_string(), payload));
        }
    }

    pub(crate) fn uuids() -> Arc<dyn Fn() -> String + Send + Sync> {
        let n = Arc::new(Mutex::new(0u64));
        Arc::new(move || {
            let mut g = crate::lock_recover(&n);
            *g += 1;
            format!("uuid-{}", *g)
        })
    }

    pub(crate) fn broadcast_count(b: &FakeBroadcast, channel: &str) -> usize {
        crate::lock_recover(&b.sent).iter().filter(|(c, _)| c == channel).count()
    }

    pub(crate) fn broadcast_payloads(b: &FakeBroadcast, channel: &str) -> Vec<Value> {
        b.sent
            .lock()
            .unwrap()
            .iter()
            .filter(|(c, _)| c == channel)
            .map(|(_, p)| p.clone())
            .collect()
    }

    pub(crate) fn orchestration(
        config: Value,
        state: Value,
    ) -> (BotsOrchestration, Arc<FakeRepo>, Arc<FakeBroadcast>) {
        let repo = Arc::new(FakeRepo::new(config, state));
        let broadcast = Arc::new(FakeBroadcast { sent: Mutex::new(vec![]) });
        let o = BotsOrchestration::new(
            repo.clone(),
            Some(broadcast.clone()),
            Arc::new(|| 1000),
            uuids(),
        );
        (o, repo, broadcast)
    }

    pub(crate) fn orchestration_for_inbound(config: Value, state: Value) -> BotsOrchestration {
        BotsOrchestration::new(
            Arc::new(FakeRepo::new(config, state)),
            None,
            Arc::new(|| 1000),
            uuids(),
        )
    }
}

#[cfg(test)]
mod tests {
    
    use super::*;

    

    struct FakeRepo {
        config: Mutex<Value>,
        state: Mutex<Value>,
    }

    impl FakeRepo {
        fn new(config: Value, state: Value) -> Self {
            Self { config: Mutex::new(config), state: Mutex::new(state) }
        }
        fn state(&self) -> Value {
            self.state.lock().unwrap().clone()
        }
    }

    impl BotsRepoPort for FakeRepo {
        fn read_config(&self) -> Result<Value, String> {
            Ok(self.config.lock().unwrap().clone())
        }
        fn write_config(&self, config: Value) -> Result<Value, String> {
            *self.config.lock().unwrap() = config.clone();
            Ok(config)
        }
        fn read_state(&self) -> Result<Value, String> {
            Ok(self.state.lock().unwrap().clone())
        }
        fn write_state(&self, state: Value) -> Result<(), String> {
            *self.state.lock().unwrap() = state;
            Ok(())
        }
        fn update_context(
            &self,
            key: &str,
            update: &dyn Fn(Option<&Value>) -> Option<Value>,
        ) -> Result<Option<Value>, String> {
            let mut st = self.state.lock().unwrap();
            let bots = obj_mut(st.get_mut("bots").unwrap());
            let result = update(bots.get(key));
            match result.clone() {
                Some(v) => {
                    bots.insert(key.to_string(), v);
                }
                // TS repo: updateContext(ctx -> undefined) removes the entry.
                None => {
                    bots.remove(key);
                }
            }
            Ok(result)
        }
    }

    struct FakeBroadcast {
        sent: Mutex<Vec<(String, Value)>>,
    }

    impl BroadcastPort for FakeBroadcast {
        fn send(&self, channel: &str, payload: Value) {
            self.sent.lock().unwrap().push((channel.to_string(), payload));
        }
    }

    fn uuids() -> Arc<dyn Fn() -> String + Send + Sync> {
        let n = Arc::new(Mutex::new(0u64));
        Arc::new(move || {
            let mut g = n.lock().unwrap();
            *g += 1;
            format!("uuid-{}", *g)
        })
    }

    fn orchestration(
        config: Value,
        state: Value,
    ) -> (BotsOrchestration, Arc<FakeRepo>, Arc<FakeBroadcast>) {
        let repo = Arc::new(FakeRepo::new(config, state));
        let broadcast = Arc::new(FakeBroadcast { sent: Mutex::new(vec![]) });
        let o = BotsOrchestration::new(
            repo.clone(),
            Some(broadcast.clone()),
            Arc::new(|| 1000),
            uuids(),
        );
        (o, repo, broadcast)
    }

    fn private_context(bot: &str, task: &str) -> Value {
        json!({
            "botId": bot,
            "activeTaskId": task,
            "workspacePath": "/w",
            "workspaceIdentity": Value::Null,
        })
    }

    fn group(chat_id: &str, auth: &str, enabled: bool) -> Value {
        json!({
            "chatId": chat_id,
            "threadId": Value::Null,
            "enabled": enabled,
            "ownerId": "o1",
            "authorizationId": auth,
        })
    }

    #[test]
    fn cursor_noop_for_unknown_bot() {
        let (o, repo, _) = orchestration(json!({}), json!({"bots": {}}));
        o.update_provider_cursor("nope", &json!({"telegramOffset": 5})).unwrap();
        assert_eq!(repo.state(), json!({"bots": {}}));
    }

    #[test]
    fn cursor_patches_existing_context() {
        let state = json!({"bots": {"b1": {"botId": "b1", "privateBindingId": "B"}}});
        let (o, repo, _) = orchestration(json!({"bots": [{"id": "b1"}]}), state);
        o.update_provider_cursor("b1", &json!({"telegramOffset": 42})).unwrap();
        let ctx = &repo.state()["bots"]["b1"];
        assert_eq!(ctx["telegramOffset"], 42);
        assert_eq!(ctx["updatedAt"], 1000);
        assert_eq!(ctx["privateBindingId"], "B");
    }

    #[test]
    fn private_write_creates_binding() {
        let (o, repo, _) = orchestration(json!({}), json!({"bots": {}}));
        let written = o.write_context(&private_context("b1", "t1"), false, None).unwrap();
        assert_eq!(written["privateBindingId"], "uuid-1");
        assert_eq!(written["updatedAt"], 1000);
        assert_eq!(repo.state()["bots"]["b1"]["privateBindingId"], "uuid-1");
    }

    #[test]
    fn private_write_guard_mismatch_noop() {
        let state = json!({"bots": {"b1": {
            "botId": "b1", "activeTaskId": "t1", "privateBindingId": "B",
            "workspacePath": "/w", "workspaceIdentity": Value::Null,
        }}});
        let (o, repo, _) = orchestration(json!({}), state.clone());
        let mut ctx = private_context("b1", "t1");
        ctx["privateBindingId"] = json!("B");
        let out = o.write_context(&ctx, false, Some(Some("t2"))).unwrap();
        assert_eq!(out, ctx);
        assert_eq!(repo.state(), state);
    }

    #[test]
    fn private_binding_kept_then_reissued_on_task_switch() {
        let state = json!({"bots": {"b1": {
            "botId": "b1", "activeTaskId": "t1", "privateBindingId": "keep-me",
            "workspacePath": "/w", "workspaceIdentity": Value::Null,
        }}});
        let (o, _, _) = orchestration(json!({}), state);
        let written = o.write_context(&private_context("b1", "t1"), false, None).unwrap();
        assert_eq!(written["privateBindingId"], "keep-me");
        let written = o.write_context(&private_context("b1", "t2"), false, None).unwrap();
        assert_eq!(written["privateBindingId"], "uuid-1");
    }

    #[test]
    fn group_authority_fields_come_from_latest() {
        let mut g_latest = group("c1", "A", false);
        g_latest["ownerId"] = json!("o1");
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "activeTaskId": "t1", "group": g_latest,
        }}});
        let (o, _, _) = orchestration(json!({}), state);
        let mut ctx = private_context("b1", "t1");
        let mut g_in = group("c1", "A", true);
        g_in["ownerId"] = json!("intruder");
        ctx["group"] = g_in;
        let written = o.write_context(&ctx, false, None).unwrap();
        assert_eq!(written["group"]["enabled"], false);
        assert_eq!(written["group"]["ownerId"], "o1");
    }

    #[test]
    fn group_write_auth_mismatch_noop() {
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "activeTaskId": "t1", "group": group("c1", "A", true),
        }}});
        let (o, repo, _) = orchestration(json!({}), state.clone());
        let mut ctx = private_context("b1", "t1");
        ctx["group"] = group("c1", "B", true);
        let out = o.write_context(&ctx, false, None).unwrap();
        assert_eq!(out, ctx);
        assert_eq!(repo.state(), state);
    }

    #[test]
    fn group_deliveries_invalidated_on_task_switch() {
        let mut g = group("c1", "A", true);
        g["deliveries"] = json!({
            "d1": {"status": "pending"},
            "d2": {"status": "sent"},
        });
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "activeTaskId": "t1", "group": g,
        }}});
        let (o, _, _) = orchestration(json!({}), state);
        let mut ctx = private_context("b1", "t2");
        ctx["group"] = group("c1", "A", true);
        let written = o.write_context(&ctx, false, None).unwrap();
        let deliveries = &written["group"]["deliveries"];
        assert_eq!(deliveries["d1"]["status"], "invalidated");
        assert_eq!(deliveries["d2"]["status"], "sent");
    }

    #[test]
    fn config_write_rebinds_private_and_broadcasts() {
        let prev = json!({"bots": [{"id": "b1", "providerUserId": "u1"}]});
        let next = json!({"bots": [{"id": "b1", "providerUserId": "u2"}]});
        let state = json!({"bots": {"b1": {
            "botId": "b1", "privateRecipientId": "u1", "privateBindingId": "old",
        }}});
        let (o, repo, broadcast) = orchestration(prev, state);
        o.write_bot_config(next).unwrap();
        let ctx = &repo.state()["bots"]["b1"];
        assert_eq!(ctx["privateBindingId"], "uuid-1");
        assert!(ctx.get("privateRecipientId").is_none());
        assert_eq!(broadcast.sent.lock().unwrap().len(), 1);
        assert_eq!(broadcast.sent.lock().unwrap()[0].0, "bots:group-state");
    }

    #[test]
    fn config_write_deletes_weixin_credential_on_rebind() {
        let prev_bot = json!({
            "id": "b1", "provider": "weixin", "providerUserId": "u1",
            "credentialRef": "cr",
        });
        let prev = json!({"bots": [prev_bot.clone()]});
        let next = json!({"bots": [{
            "id": "b1", "provider": "weixin", "providerUserId": "u2",
            "credentialRef": "cr",
        }]});
        let state = json!({"bots": {"b1": {
            "botId": "b1", "privateRecipientId": "u1", "privateBindingId": "old",
        }}});
        let (mut o, _, _) = orchestration(prev, state);
        let deleted: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let d = deleted.clone();
        o.credential_delete = Some(Arc::new(move |key: &str| {
            d.lock().unwrap().push(key.to_string());
        }));
        o.write_bot_config(next).unwrap();
        let expected = weixin_context_key(&prev_bot, "u1");
        assert_eq!(deleted.lock().unwrap().as_slice(), &[expected]);
    }

    #[test]
    fn config_write_invalidates_group_on_binding_change() {
        let prev = json!({"bots": [{"id": "b1", "providerUserId": "u1"}]});
        let next = json!({"bots": [{"id": "b1", "providerUserId": "u2"}]});
        let mut g = group("c1", "A", true);
        g["deliveries"] = json!({"d1": {"status": "pending"}});
        let state = json!({"bots": {"[\"b1\",\"c1\"]": {
            "botId": "b1", "group": g,
        }}});
        let (o, repo, _) = orchestration(prev, state);
        o.write_bot_config(next).unwrap();
        let ctx = &repo.state()["bots"]["[\"b1\",\"c1\"]"];
        assert_eq!(ctx["group"]["enabled"], false);
        assert_eq!(ctx["group"]["authorizationId"], "uuid-1");
        assert_eq!(ctx["group"]["deliveries"]["d1"]["status"], "invalidated");
    }
}
