//! Typing indicator lifecycle (botsService.ts sendTyping/stopInboundTyping/
//! startTyping/stopTyping 3167-3243). Provider capability presence is static
//! per provider: feishu/lark have startTyping (long-running targets),
//! telegram/weixin only sendTyping (one shot + 4s interval), webhook none.
//! Every adapter error is swallowed: typing never breaks message flow.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use crate::bots_providers::{BotProviderAdapter, BotTypingTarget};
use crate::bots_types::BotConfig;

/// TS BOT_TYPING_INTERVAL_MS.
pub const BOT_TYPING_INTERVAL_MS: u64 = 4_000;

/// Static per-provider typing capabilities (TS provider method presence).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TypingCapabilities {
    pub start: bool,
    pub send: bool,
    pub stop: bool,
}

pub fn typing_capabilities(provider: &str) -> TypingCapabilities {
    match provider {
        "feishu" | "lark" => TypingCapabilities { start: true, send: true, stop: true },
        "telegram" | "weixin" => TypingCapabilities { start: false, send: true, stop: false },
        _ => TypingCapabilities::default(),
    }
}

fn str_field<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn parse_bot(bot: &Value) -> Option<BotConfig> {
    serde_json::from_value(bot.clone()).ok()
}

fn target_for(actor: &Value) -> Option<BotTypingTarget> {
    let provider_user_id = str_field(actor, "chatId").or(str_field(actor, "providerUserId"))?;
    Some(BotTypingTarget {
        provider_user_id: provider_user_id.to_string(),
        provider_message_id: str_field(actor, "providerMessageId").map(str::to_string),
        provider_context_token: str_field(actor, "providerContextToken").map(str::to_string),
    })
}

/// Resolves the provider adapter for a bot (the RPC surface wires this to
/// the services lane's provider registry).
pub type AdapterResolver =
    Arc<dyn Fn(&str) -> Option<Arc<dyn BotProviderAdapter + Send + Sync>> + Send + Sync>;

pub struct TypingManager {
    resolve: AdapterResolver,
    /// taskId -> (bot config, target) for long-running (startTyping) targets.
    targets: Mutex<HashMap<String, (BotConfig, BotTypingTarget)>>,
    /// taskId -> stop flag for interval (sendTyping-only) typing.
    interval_stops: Mutex<HashMap<String, Arc<AtomicBool>>>,
    interval_ms: u64,
    /// Test seam: when false, interval threads are not spawned.
    spawn_intervals: bool,
}

impl TypingManager {
    pub fn new(resolve: AdapterResolver) -> Self {
        Self {
            resolve,
            targets: Mutex::new(HashMap::new()),
            interval_stops: Mutex::new(HashMap::new()),
            interval_ms: BOT_TYPING_INTERVAL_MS,
            spawn_intervals: true,
        }
    }

    #[cfg(test)]
    fn no_threads(resolve: AdapterResolver) -> Self {
        Self { spawn_intervals: false, ..Self::new(resolve) }
    }

    fn adapter(&self, bot: &BotConfig) -> Option<Arc<dyn BotProviderAdapter + Send + Sync>> {
        (self.resolve)(&bot.provider)
    }

    /// TS sendTyping: one-shot typing reaction for an inbound message.
    pub fn send_typing(&self, bot: &Value, actor: &Value) {
        let (Some(bot), Some(target)) = (parse_bot(bot), target_for(actor)) else {
            return;
        };
        if !typing_capabilities(&bot.provider).send {
            return;
        }
        if let Some(adapter) = self.adapter(&bot) {
            let _ = adapter.send_typing(&bot, &target);
        }
    }

    /// TS stopInboundTyping: remove the short-command typing reaction unless
    /// a long-running typing target shares the same provider message id.
    pub fn stop_inbound_typing(&self, bot: &Value, actor: &Value) {
        let (Some(bot), Some(target)) = (parse_bot(bot), target_for(actor)) else {
            return;
        };
        let capabilities = typing_capabilities(&bot.provider);
        if !capabilities.stop || target.provider_message_id.is_none() {
            return;
        }
        let message_id = target.provider_message_id.as_deref().unwrap_or("");
        let long_running = self
            .targets
            .lock()
            .unwrap()
            .values()
            .any(|(b, t)| b.id == bot.id && t.provider_message_id.as_deref() == Some(message_id));
        if long_running {
            return;
        }
        if let Some(adapter) = self.adapter(&bot) {
            let _ = adapter.stop_typing(&bot, &target);
        }
    }

    /// TS startTyping: long-running adapter typing when available, else one
    /// send plus a 4s interval until stopTyping. One target per task.
    pub fn start_typing(&self, bot: &Value, actor: &Value, task_id: &str) {
        let (Some(bot), Some(target)) = (parse_bot(bot), target_for(actor)) else {
            return;
        };
        {
            let targets = crate::lock_recover(&self.targets);
            let stops = crate::lock_recover(&self.interval_stops);
            if targets.contains_key(task_id) || stops.contains_key(task_id) {
                return;
            }
        }
        let capabilities = typing_capabilities(&bot.provider);
        let Some(adapter) = self.adapter(&bot) else { return };
        if capabilities.start {
            self.targets
                .lock()
                .unwrap()
                .insert(task_id.to_string(), (bot.clone(), target.clone()));
            let _ = adapter.start_typing(&bot, &target);
            return;
        }
        if capabilities.send {
            let _ = adapter.send_typing(&bot, &target);
            let stop = Arc::new(AtomicBool::new(false));
            crate::lock_recover(&self.interval_stops).insert(task_id.to_string(), stop.clone());
            if self.spawn_intervals {
                let interval = self.interval_ms;
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_millis(interval));
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let _ = adapter.send_typing(&bot, &target);
                });
            }
        }
    }

    /// TS stopTyping: stop the adapter target or clear the interval.
    pub fn stop_typing(&self, task_id: &str) {
        let active = crate::lock_recover(&self.targets).remove(task_id);
        if let Some((bot, target)) = active {
            if let Some(adapter) = self.adapter(&bot) {
                let _ = adapter.stop_typing(&bot, &target);
            }
        }
        if let Some(stop) = crate::lock_recover(&self.interval_stops).remove(task_id) {
            stop.store(true, Ordering::SeqCst);
        }
    }

    /// Active long-running target count (tests + status projections).
    pub fn active_target_count(&self) -> usize {
        crate::lock_recover(&self.targets).len() + crate::lock_recover(&self.interval_stops).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_providers::ProviderError;
    use crate::bots_types::{BotInboundMessage, BotOutboundMessage};
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct Recording {
        calls: StdMutex<Vec<String>>,
    }
    impl BotProviderAdapter for Recording {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> {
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
            _: &BotConfig,
            _: &BotOutboundMessage,
        ) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            unimplemented!()
        }
        fn send_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("send:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
        fn start_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("start:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
        fn stop_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("stop:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
    }

    fn bot(provider: &str) -> Value {
        serde_json::json!({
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

    fn actor(provider: &str) -> Value {
        serde_json::json!({
            "botId": "b1", "provider": provider, "chatType": "private",
            "providerUserId": "u1", "providerMessageId": "m1",
        })
    }

    fn manager(rec: Arc<Recording>) -> TypingManager {
        TypingManager::no_threads(Arc::new(move |_: &str| Some(rec.clone())))
    }

    #[test]
    fn feishu_start_typing_registers_long_running_target() {
        let rec = Arc::new(Recording::default());
        let m = manager(rec.clone());
        m.start_typing(&bot("feishu"), &actor("feishu"), "t1");
        m.start_typing(&bot("feishu"), &actor("feishu"), "t1"); // dedupe
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["start:b1:u1"]);
        m.stop_typing("t1");
        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            ["start:b1:u1", "stop:b1:u1"]
        );
        assert_eq!(m.active_target_count(), 0);
    }

    #[test]
    fn telegram_start_typing_sends_once_and_interval_stops() {
        let rec = Arc::new(Recording::default());
        let m = manager(rec.clone());
        m.start_typing(&bot("telegram"), &actor("telegram"), "t1");
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["send:b1:u1"]);
        assert_eq!(m.active_target_count(), 1);
        m.stop_typing("t1");
        // Interval adapters never get stopTyping calls.
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["send:b1:u1"]);
        assert_eq!(m.active_target_count(), 0);
    }

    #[test]
    fn stop_inbound_typing_skips_long_running_message_target() {
        let rec = Arc::new(Recording::default());
        let m = manager(rec.clone());
        // No long-running target: the short reaction is removed.
        m.stop_inbound_typing(&bot("feishu"), &actor("feishu"));
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["stop:b1:u1"]);
        // With a long-running target on the same message id: kept.
        m.start_typing(&bot("feishu"), &actor("feishu"), "t1");
        m.stop_inbound_typing(&bot("feishu"), &actor("feishu"));
        assert_eq!(
            rec.calls.lock().unwrap().as_slice(),
            ["stop:b1:u1", "start:b1:u1"]
        );
    }

    #[test]
    fn webhook_and_unknown_providers_never_type() {
        let rec = Arc::new(Recording::default());
        let m = manager(rec.clone());
        m.send_typing(&bot("webhook"), &actor("webhook"));
        m.start_typing(&bot("webhook"), &actor("webhook"), "t1");
        m.stop_inbound_typing(&bot("webhook"), &actor("webhook"));
        assert!(rec.calls.lock().unwrap().is_empty());
        assert_eq!(m.active_target_count(), 0);
    }

    #[test]
    fn send_typing_uses_chat_id_over_user_id() {
        let rec = Arc::new(Recording::default());
        let m = manager(rec.clone());
        let mut a = actor("telegram");
        a.as_object_mut().unwrap().insert("chatId".into(), Value::String("c9".into()));
        m.send_typing(&bot("telegram"), &a);
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["send:b1:c9"]);
    }
}

/// The RPC dispatch surface passes the manager where a TypingPort is asked.
impl super::commands::TypingPort for TypingManager {
    fn send_typing(&self, bot: &Value, actor: &Value) {
        TypingManager::send_typing(self, bot, actor);
    }
}
