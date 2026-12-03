//! Outbound delivery layer: groupReply.ts, groupDeliveryThrottle.ts,
//! groupResultDelivery.ts, groupQueueCard.ts. channelReply.ts waits on the
//! services lane's shared channel-mention module + channelMentionResolver.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value};

fn obj(v: &Value) -> &Map<String, Value> {
    static EMPTY: std::sync::OnceLock<Map<String, Value>> = std::sync::OnceLock::new();
    v.as_object().unwrap_or_else(|| EMPTY.get_or_init(Map::new))
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// TS getUnavailableReplyFallback (groupReply.ts): after an explicit
/// delivery rejection, degrade the reply anchor only. Plain group messages
/// drop the quote; topic messages may fall back at most to the root anchor;
/// the group target itself never moves.
pub fn unavailable_reply_fallback(target: &Value) -> Option<Value> {
    let t = obj(target);
    let reply_to = str_field(target, "replyToMessageId");
    let thread_id = str_field(target, "threadId");
    let root = str_field(target, "rootMessageId");
    let current = reply_to.or(if thread_id.is_some() { root } else { None })?;
    if thread_id.is_none() {
        let mut next = t.clone();
        next.remove("replyToMessageId");
        return Some(Value::Object(next));
    }
    let root = root?;
    if current == root {
        return None;
    }
    let mut next = t.clone();
    next.insert("replyToMessageId".into(), Value::String(root.to_string()));
    Some(Value::Object(next))
}

/// TS createGroupDeliveryThrottle: shared per-chat send spacing; reserves a
/// send slot, never stores or runs task input. Idle keys do not linger.
pub struct GroupDeliveryThrottle {
    next_send_at: Mutex<HashMap<String, u64>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    sleep: Arc<dyn Fn(u64) + Send + Sync>,
}

impl GroupDeliveryThrottle {
    pub fn new(now: Arc<dyn Fn() -> u64 + Send + Sync>) -> Self {
        Self {
            next_send_at: Mutex::new(HashMap::new()),
            now,
            sleep: Arc::new(|ms| std::thread::sleep(std::time::Duration::from_millis(ms))),
        }
    }

    #[cfg(test)]
    fn with_sleep(
        now: Arc<dyn Fn() -> u64 + Send + Sync>,
        sleep: Arc<dyn Fn(u64) + Send + Sync>,
    ) -> Self {
        Self { next_send_at: Mutex::new(HashMap::new()), now, sleep }
    }

    /// Reserve the next slot for this chat and wait out the spacing.
    pub fn wait_turn(&self, chat_key: &str) {
        let at = {
            let now = (self.now)();
            let mut map = crate::lock_recover(&self.next_send_at);
            let at = map.get(chat_key).copied().unwrap_or(now).max(now);
            map.insert(chat_key.to_string(), at + 250);
            at
        };
        let now = (self.now)();
        if at > now {
            (self.sleep)(at - now);
        }
        // An idle key must not linger; a later reservation must keep its
        // slot, so only clear when nothing is booked past now.
        let mut map = crate::lock_recover(&self.next_send_at);
        if map.get(chat_key).copied().unwrap_or(0) <= (self.now)() {
            map.remove(chat_key);
        }
    }
}

/// TS rank: waiting < working < terminal.
fn input_status_rank(status: &str) -> u8 {
    match status {
        "waiting" => 0,
        "working" => 1,
        _ => 2,
    }
}

/// groupQueueCard.ts dependencies.
pub trait GroupQueueCardStore: Send + Sync {
    fn read(&self, key: &str) -> Result<Option<Value>, String>;
    /// Locked read-modify-write; returns the updated entry.
    fn mutate(
        &self,
        key: &str,
        update: &dyn Fn(&Value) -> Value,
    ) -> Result<Option<Value>, String>;
    fn render(&self, key: &str, message_id: &str, status: &str) -> Result<(), String>;
}

/// TS createGroupQueueCardSync: per-key serialized card updates. Status is a
/// one-way lifecycle; a late admission can never overwrite a terminal state.
pub struct GroupQueueCardSync {
    store: Arc<dyn GroupQueueCardStore>,
    operations: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl GroupQueueCardSync {
    pub fn new(store: Arc<dyn GroupQueueCardStore>) -> Self {
        Self { store, operations: Mutex::new(HashMap::new()) }
    }

    fn change(&self, key: &str, mutate: &dyn Fn(&Value) -> Value) -> Result<(), String> {
        let lock = {
            let mut ops = crate::lock_recover(&self.operations);
            ops.entry(key.to_string()).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
        };
        let result = {
            let _guard = crate::lock_recover(&lock);
            self.store.mutate(key, mutate)?;
            let current = self.store.read(key)?;
            match current {
                Some(current) => {
                    let card_id = str_field(&current, "cardMessageId").map(str::to_string);
                    let status = str_field(&current, "status").map(str::to_string);
                    let card_status = str_field(&current, "cardStatus").map(str::to_string);
                    if let (Some(card_id), Some(status)) = (card_id, status) {
                        if card_status.as_deref() != Some(status.as_str()) {
                            self.store.render(key, &card_id, &status)?;
                            self.store.mutate(key, &|latest| {
                                let mut next = obj(latest).clone();
                                next.insert("cardStatus".into(), Value::String(status.clone()));
                                Value::Object(next)
                            })?;
                        }
                    }
                    Ok(())
                }
                None => Ok(()),
            }
        };
        {
            let mut ops = crate::lock_recover(&self.operations);
            if Arc::strong_count(&lock) == 2 {
                ops.remove(key);
            }
        }
        result
    }

    /// TS update: monotonic status bump (card records the one-way lifecycle).
    pub fn update(&self, key: &str, status: &str) -> Result<(), String> {
        self.change(key, &|current| {
            let current_status = str_field(current, "status").unwrap_or("waiting");
            let next = if input_status_rank(status) > input_status_rank(current_status) {
                status
            } else {
                current_status
            };
            let mut out = obj(current).clone();
            out.insert("status".into(), Value::String(next.to_string()));
            Value::Object(out)
        })
    }

    /// TS attach: bind the card message id; card rendering starts waiting.
    pub fn attach(&self, key: &str, card_message_id: &str) -> Result<(), String> {
        self.change(key, &|current| {
            let mut out = obj(current).clone();
            out.insert("cardMessageId".into(), Value::String(card_message_id.to_string()));
            out.insert("cardStatus".into(), Value::String("waiting".into()));
            Value::Object(out)
        })
    }
}

/// groupResultDelivery.ts dependencies.
pub trait GroupResultDeliveryStore: Send + Sync {
    fn read(&self, id: &str) -> Result<Option<Value>, String>;
    fn write(&self, result: &Value) -> Result<(), String>;
    fn authorized(&self, result: &Value) -> Result<bool, String>;
    /// Ok(None) = sent without provider id; Ok(Some(id)) = provider accepted.
    /// Delivery rejections surface as Err(DeliveryError).
    fn send(&self, result: &Value) -> Result<Option<String>, DeliveryError>;
    fn on_settled(&self) -> Result<(), String> {
        Ok(())
    }
}

/// TS delivery error details (deliveryRejected / deliveryReplyUnavailable /
/// retryAfterMs ride on the thrown error).
#[derive(Debug)]
pub struct DeliveryError {
    pub message: String,
    pub rejected: bool,
    pub reply_unavailable: bool,
    pub retry_after_ms: Option<u64>,
}

impl DeliveryError {
    pub fn rejected(message: impl Into<String>, reply_unavailable: bool) -> Self {
        Self {
            message: message.into(),
            rejected: true,
            reply_unavailable,
            retry_after_ms: None,
        }
    }
    pub fn retry_after(message: impl Into<String>, retry_after_ms: u64) -> Self {
        Self {
            message: message.into(),
            rejected: true,
            reply_unavailable: false,
            retry_after_ms: Some(retry_after_ms),
        }
    }
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            rejected: false,
            reply_unavailable: false,
            retry_after_ms: None,
        }
    }
}

impl std::fmt::Display for DeliveryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}
impl std::error::Error for DeliveryError {}

/// TS createGroupResultDelivery: persists and sends generated results only.
pub struct GroupResultDelivery {
    store: Arc<dyn GroupResultDeliveryStore>,
    in_flight: Mutex<HashMap<String, Arc<Mutex<()>>>>,
    active: Mutex<HashSet<String>>,
    now: Arc<dyn Fn() -> u64 + Send + Sync>,
    delay: Arc<dyn Fn(u64) + Send + Sync>,
}

impl GroupResultDelivery {
    pub fn new(store: Arc<dyn GroupResultDeliveryStore>, now: Arc<dyn Fn() -> u64 + Send + Sync>) -> Self {
        Self {
            store,
            in_flight: Mutex::new(HashMap::new()),
            active: Mutex::new(HashSet::new()),
            now,
            delay: Arc::new(|ms| std::thread::sleep(std::time::Duration::from_millis(ms))),
        }
    }

    #[cfg(test)]
    fn with_delay(
        store: Arc<dyn GroupResultDeliveryStore>,
        now: Arc<dyn Fn() -> u64 + Send + Sync>,
        delay: Arc<dyn Fn(u64) + Send + Sync>,
    ) -> Self {
        Self { store, in_flight: Mutex::new(HashMap::new()), active: Mutex::new(HashSet::new()), now, delay }
    }

    fn write_patch(
        &self,
        base: &Value,
        patch: &[(&str, Value)],
        clear_last_error: bool,
    ) -> Result<(), String> {
        let mut next = obj(base).clone();
        for (k, v) in patch {
            next.insert((*k).to_string(), v.clone());
        }
        if clear_last_error {
            next.remove("lastError");
        }
        next.insert("updatedAt".into(), Value::from((self.now)()));
        self.store.write(&Value::Object(next))
    }

    /// TS deliver(result, retry). Concurrent deliveries of the same id
    /// dedupe: the second caller waits for the first and then re-reads the
    /// settled record instead of resending.
    pub fn deliver(&self, result: &Value, retry: bool) -> Result<(), String> {
        let id = str_field(result, "id").unwrap_or("").to_string();
        let lock = {
            let mut map = crate::lock_recover(&self.in_flight);
            map.entry(id.clone()).or_insert_with(|| Arc::new(Mutex::new(()))).clone()
        };
        let outcome = {
            let _guard = crate::lock_recover(&lock);
            crate::lock_recover(&self.active).insert(id.clone());
            let r = self.deliver_locked(result, retry);
            crate::lock_recover(&self.active).remove(&id);
            r
        };
        {
            let mut map = crate::lock_recover(&self.in_flight);
            if Arc::strong_count(&lock) == 2 {
                map.remove(&id);
            }
        }
        // TS .finally(onSettled): runs after success and failure alike.
        let settled = self.store.on_settled();
        outcome.and(settled)
    }

    fn deliver_locked(&self, result: &Value, retry: bool) -> Result<(), String> {
        let id = str_field(result, "id").unwrap_or("").to_string();
        let saved = self.store.read(&id)?;
        let current = saved.clone().unwrap_or_else(|| result.clone());
        if saved.is_some() && (str_field(&current, "status") != Some("failed") || !retry) {
            return Ok(());
        }
        let mut attempt = current;
        let mut retries = 0u32;
        loop {
            if !self.store.authorized(&attempt)? {
                return self.write_patch(
                    &attempt,
                    &[("status", Value::String("invalidated".into()))],
                    false,
                );
            }
            // Persist unknown before the request: after a crash an uncertain
            // result must never read as unsent.
            self.write_patch(&attempt, &[("status", Value::String("unknown".into()))], false)?;
            match self.store.send(&attempt) {
                Ok(provider_message_id) => {
                    let mut patch = vec![("status", Value::String("sent".into()))];
                    if let Some(pid) = provider_message_id {
                        patch.push(("providerMessageId", Value::String(pid)));
                    }
                    return self.write_patch(&attempt, &patch, true);
                }
                Err(error) => {
                    self.write_patch(
                        &attempt,
                        &[
                            (
                                "status",
                                Value::String(
                                    if error.rejected { "failed" } else { "unknown" }.into(),
                                ),
                            ),
                            ("lastError", Value::String(error.message.clone())),
                        ],
                        false,
                    )?;
                    // Only an explicit rejection degrades, and only its
                    // anchor; the group target stays pinned by the caller.
                    if error.rejected && error.reply_unavailable {
                        if let Some(fallback) = unavailable_reply_fallback(&attempt) {
                            attempt = fallback;
                            continue;
                        }
                    }
                    if error.rejected {
                        if let Some(after_ms) = error.retry_after_ms {
                            if retries < 2 {
                                retries += 1;
                                let wait =
                                    (after_ms * u64::from(retries)).clamp(250, 30_000);
                                (self.delay)(wait);
                                continue;
                            }
                        }
                    }
                    return Ok(());
                }
            }
        }
    }

    /// TS isInFlight.
    pub fn is_in_flight(&self, id: &str) -> bool {
        crate::lock_recover(&self.active).contains(id)
    }

    /// TS project: an active send only projects pending; it never rewrites
    /// the crash-recovery record.
    pub fn project(&self, result: &Value) -> Value {
        let id = str_field(result, "id").unwrap_or("");
        if self.is_in_flight(id) {
            let mut next = obj(result).clone();
            next.insert("status".into(), Value::String("pending".into()));
            Value::Object(next)
        } else {
            result.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed_now() -> Arc<dyn Fn() -> u64 + Send + Sync> {
        Arc::new(|| 1_000_000)
    }

    #[test]
    fn fallback_plain_group_drops_quote_only() {
        let target = serde_json::json!({
            "replyToMessageId": "m1", "chatId": "c1", "text": "hi",
        });
        let next = unavailable_reply_fallback(&target).unwrap();
        assert!(next.get("replyToMessageId").is_none());
        assert_eq!(next["chatId"], "c1");
        // Nothing to degrade: no fallback.
        assert!(unavailable_reply_fallback(&serde_json::json!({"chatId": "c1"})).is_none());
    }

    #[test]
    fn fallback_topic_retreats_to_root_anchor_once() {
        let target = serde_json::json!({
            "replyToMessageId": "m1", "threadId": "t1", "rootMessageId": "r1",
        });
        let next = unavailable_reply_fallback(&target).unwrap();
        assert_eq!(next["replyToMessageId"], "r1");
        // Already at the root: no further fallback.
        assert!(unavailable_reply_fallback(&next).is_none());
        // Topic without a root anchor cannot degrade.
        let no_root = serde_json::json!({"replyToMessageId": "m1", "threadId": "t1"});
        assert!(unavailable_reply_fallback(&no_root).is_none());
    }

    #[test]
    fn throttle_reserves_250ms_slots_and_drops_idle_keys() {
        let now = Arc::new(Mutex::new(1_000u64));
        let sleeps = Arc::new(Mutex::new(Vec::<u64>::new()));
        let overshoot = Arc::new(Mutex::new(0u64));
        let n = now.clone();
        let n2 = now.clone();
        let s = sleeps.clone();
        let o = overshoot.clone();
        let throttle = GroupDeliveryThrottle::with_sleep(
            Arc::new(move || *n.lock().unwrap()),
            Arc::new(move |ms| {
                s.lock().unwrap().push(ms);
                // Sleeping advances the clock; the overshoot models a busy
                // event loop waking late.
                *n2.lock().unwrap() += ms + *o.lock().unwrap();
            }),
        );
        throttle.wait_turn("chat"); // at=1000, no sleep; reservation 1250 stays
        throttle.wait_turn("chat"); // at=1250, sleeps 250; reservation 1500 stays
        assert_eq!(*sleeps.lock().unwrap(), vec![250]);
        assert_eq!(throttle.next_send_at.lock().unwrap()["chat"], 1_500);
        // A call whose wait overshoots the reservation clears the idle key;
        // TS does the same once Date.now() passes the booked slot.
        *overshoot.lock().unwrap() = 300;
        throttle.wait_turn("chat"); // at=1500, sleeps 250, wakes at 1800
        assert!(throttle.next_send_at.lock().unwrap().is_empty());
    }

    struct MemCards {
        entries: Mutex<HashMap<String, Value>>,
        renders: Mutex<Vec<(String, String, String)>>,
    }
    impl GroupQueueCardStore for MemCards {
        fn read(&self, key: &str) -> Result<Option<Value>, String> {
            Ok(self.entries.lock().unwrap().get(key).cloned())
        }
        fn mutate(
            &self,
            key: &str,
            update: &dyn Fn(&Value) -> Value,
        ) -> Result<Option<Value>, String> {
            let mut map = self.entries.lock().unwrap();
            let current = map.get(key).cloned().unwrap_or(Value::Null);
            let next = update(&current);
            map.insert(key.to_string(), next.clone());
            Ok(Some(next))
        }
        fn render(&self, key: &str, message_id: &str, status: &str) -> Result<(), String> {
            self.renders.lock().unwrap().push((
                key.to_string(),
                message_id.to_string(),
                status.to_string(),
            ));
            Ok(())
        }
    }

    #[test]
    fn queue_card_status_is_monotonic_and_renders_once() {
        let store = Arc::new(MemCards {
            entries: Mutex::new(HashMap::from([(
                "k".to_string(),
                serde_json::json!({"status": "waiting"}),
            )])),
            renders: Mutex::new(vec![]),
        });
        let cards = GroupQueueCardSync::new(store.clone());
        cards.attach("k", "card-1").unwrap();
        cards.update("k", "working").unwrap();
        // A late waiting admission cannot overwrite the working state.
        cards.update("k", "waiting").unwrap();
        cards.update("k", "stopped").unwrap();
        let entry = store.entries.lock().unwrap().get("k").unwrap().clone();
        assert_eq!(entry["status"], "stopped");
        assert_eq!(entry["cardStatus"], "stopped");
        assert_eq!(
            store.renders.lock().unwrap().as_slice(),
            &[
                ("k".to_string(), "card-1".to_string(), "working".to_string()),
                ("k".to_string(), "card-1".to_string(), "stopped".to_string()),
            ]
        );
    }

    struct MemDeliveries {
        entries: Mutex<HashMap<String, Value>>,
        authorized: bool,
        send_plan: Mutex<Vec<Result<Option<String>, DeliveryError>>>,
        sends: Mutex<Vec<Value>>,
        settled: Mutex<u32>,
    }
    impl MemDeliveries {
        fn new(plan: Vec<Result<Option<String>, DeliveryError>>) -> Self {
            Self {
                entries: Mutex::new(HashMap::new()),
                authorized: true,
                send_plan: Mutex::new(plan),
                sends: Mutex::new(vec![]),
                settled: Mutex::new(0),
            }
        }
        fn get(&self, id: &str) -> Value {
            self.entries.lock().unwrap().get(id).cloned().unwrap_or(Value::Null)
        }
    }
    impl GroupResultDeliveryStore for MemDeliveries {
        fn read(&self, id: &str) -> Result<Option<Value>, String> {
            Ok(self.entries.lock().unwrap().get(id).cloned())
        }
        fn write(&self, result: &Value) -> Result<(), String> {
            let id = str_field(result, "id").unwrap_or("").to_string();
            self.entries.lock().unwrap().insert(id, result.clone());
            Ok(())
        }
        fn authorized(&self, _: &Value) -> Result<bool, String> {
            Ok(self.authorized)
        }
        fn send(&self, result: &Value) -> Result<Option<String>, DeliveryError> {
            self.sends.lock().unwrap().push(result.clone());
            self.send_plan
                .lock()
                .unwrap()
                .pop()
                .unwrap_or(Ok(None))
        }
        fn on_settled(&self) -> Result<(), String> {
            *self.settled.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[test]
    fn delivery_persists_unknown_then_sent() {
        let store = Arc::new(MemDeliveries::new(vec![Ok(Some("pm-1".into()))]));
        let d = GroupResultDelivery::new(store.clone(), fixed_now());
        let result = serde_json::json!({"id": "d1", "taskId": "t1", "status": "pending"});
        d.deliver(&result, false).unwrap();
        let saved = store.get("d1");
        assert_eq!(saved["status"], "sent");
        assert_eq!(saved["providerMessageId"], "pm-1");
        assert!(saved.get("lastError").is_none());
        assert_eq!(*store.settled.lock().unwrap(), 1);
        // A settled record is not resent.
        d.deliver(&result, false).unwrap();
        assert_eq!(store.sends.lock().unwrap().len(), 1);
    }

    #[test]
    fn delivery_retry_after_rejected_sends_again() {
        let store = Arc::new(MemDeliveries::new(vec![
            Ok(None),
            Err(DeliveryError::retry_after("slow down", 100)),
        ]));
        let delays = Arc::new(Mutex::new(Vec::<u64>::new()));
        let dl = delays.clone();
        let d = GroupResultDelivery::with_delay(
            store.clone(),
            fixed_now(),
            Arc::new(move |ms| dl.lock().unwrap().push(ms)),
        );
        d.deliver(&serde_json::json!({"id": "d2", "status": "pending"}), false).unwrap();
        assert_eq!(*delays.lock().unwrap(), vec![250]); // clamp: max(250, 100*1)
        assert_eq!(store.get("d2")["status"], "sent");
        assert_eq!(store.sends.lock().unwrap().len(), 2);
    }

    #[test]
    fn delivery_reply_unavailable_degrades_anchor_and_retries() {
        let store = Arc::new(MemDeliveries::new(vec![
            Ok(None),
            Err(DeliveryError::rejected("anchor gone", true)),
        ]));
        let d = GroupResultDelivery::new(store.clone(), fixed_now());
        let result = serde_json::json!({
            "id": "d3", "status": "pending", "replyToMessageId": "m1", "chatId": "c1",
        });
        d.deliver(&result, false).unwrap();
        assert_eq!(store.get("d3")["status"], "sent");
        // Second send went out without the quote.
        let sends = store.sends.lock().unwrap();
        assert!(sends[0].get("replyToMessageId").is_some());
        assert!(sends[1].get("replyToMessageId").is_none());
    }

    #[test]
    fn delivery_unauthorized_invalidates_without_sending() {
        let mut store = MemDeliveries::new(vec![]);
        store.authorized = false;
        let store = Arc::new(store);
        let d = GroupResultDelivery::new(store.clone(), fixed_now());
        d.deliver(&serde_json::json!({"id": "d4", "status": "pending"}), false).unwrap();
        assert_eq!(store.get("d4")["status"], "invalidated");
        assert!(store.sends.lock().unwrap().is_empty());
    }

    #[test]
    fn delivery_project_only_marks_active_sends_pending() {
        let store = Arc::new(MemDeliveries::new(vec![Ok(None)]));
        let d = GroupResultDelivery::new(store, fixed_now());
        let result = serde_json::json!({"id": "d5", "status": "unknown"});
        assert_eq!(d.project(&result)["status"], "unknown");
        d.active.lock().unwrap().insert("d5".into());
        assert_eq!(d.project(&result)["status"], "pending");
    }

    #[test]
    fn delivery_failed_record_resends_only_with_retry_flag() {
        let store = Arc::new(MemDeliveries::new(vec![Ok(None)]));
        let d = GroupResultDelivery::new(store.clone(), fixed_now());
        store.entries.lock().unwrap().insert(
            "d6".into(),
            serde_json::json!({"id": "d6", "status": "failed"}),
        );
        d.deliver(&serde_json::json!({"id": "d6", "status": "failed"}), false).unwrap();
        assert!(store.sends.lock().unwrap().is_empty());
        d.deliver(&serde_json::json!({"id": "d6", "status": "failed"}), true).unwrap();
        assert_eq!(store.sends.lock().unwrap().len(), 1);
        assert_eq!(store.get("d6")["status"], "sent");
    }
}
