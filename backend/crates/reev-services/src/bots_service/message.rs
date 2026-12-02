//! Slice f2: handleMessage's small pure helpers and the draft-context
//! transition (TS session/sessionTitle.ts, botsService.ts 541-556,
//! 1723-1752, 3272-3303). The handleMessage admission pipeline itself
//! lands in this module next.

use serde_json::{Map, Value};

use super::BotsOrchestration;

/// shared/bots.ts.
pub const BOT_TASK_BROADCAST_CHANNEL: &str = "bots:task";
pub const BOT_TASK_STREAM_BROADCAST_CHANNEL: &str = "bots:task-stream";

/// TS deriveSessionTitle (session/sessionTitle.ts): first 50 UTF-16 units
/// of the content, else the attachment summary.
pub fn derive_session_title(content: &str, attachments: &[Value]) -> String {
    if !content.is_empty() {
        // JS .slice(0, 50) cuts UTF-16 code units.
        let units: Vec<u16> = content.encode_utf16().collect();
        let cut = units.len() > 50;
        let prefix = String::from_utf16_lossy(&units[..units.len().min(50)]);
        return if cut { format!("{prefix}...") } else { prefix };
    }
    let Some(first) = attachments.first() else { return String::new() };
    let filename = first
        .get("filename")
        .and_then(Value::as_str)
        .unwrap_or("");
    let extra = attachments.len() - 1;
    if extra > 0 {
        format!("{filename} +{extra}")
    } else {
        filename.to_string()
    }
}

/// TS resolveAutomationBotDeliveryTarget.
pub fn resolve_automation_bot_delivery_target(actor: &Value) -> Option<Value> {
    let provider = actor.get("provider").and_then(Value::as_str)?;
    if !matches!(provider, "feishu" | "lark" | "weixin") {
        return None;
    }
    let chat_id = actor.get("chatId").and_then(Value::as_str).unwrap_or("").trim();
    let provider_user_id = if !chat_id.is_empty() {
        chat_id.to_string()
    } else {
        actor
            .get("providerUserId")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    if provider_user_id.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("provider".into(), Value::String(provider.to_string()));
    out.insert(
        "botId".into(),
        actor.get("botId").cloned().unwrap_or(Value::Null),
    );
    out.insert("providerUserId".into(), Value::String(provider_user_id));
    out.insert(
        "chatType".into(),
        actor.get("chatType").cloned().unwrap_or(Value::Null),
    );
    if let Some(thread_id) = actor.get("threadId").and_then(Value::as_str) {
        out.insert("threadId".into(), Value::String(thread_id.to_string()));
        out.insert(
            "rootMessageId".into(),
            actor.get("rootMessageId").cloned().unwrap_or(Value::Null),
        );
    }
    Some(Value::Object(out))
}

impl BotsOrchestration {
    /// TS broadcastTaskListChange: fire-and-forget bots:task broadcast.
    pub fn broadcast_task_list_change(
        &self,
        context: &Value,
        task_id: &str,
        event: &str,
        extras: Option<Value>,
    ) {
        let Some(broadcast) = &self.broadcast else { return };
        let mut payload = Map::new();
        payload.insert(
            "workspacePath".into(),
            context.get("workspacePath").cloned().unwrap_or(Value::Null),
        );
        payload.insert(
            "workspaceIdentity".into(),
            context
                .get("workspaceIdentity")
                .cloned()
                .unwrap_or(Value::Null),
        );
        payload.insert("taskId".into(), Value::String(task_id.to_string()));
        payload.insert("event".into(), Value::String(event.to_string()));
        payload.insert("updatedAt".into(), Value::from((self.now)()));
        if let Some(Value::Object(extras)) = extras {
            // TS spread: explicit undefined extras are dropped, never null.
            for (k, v) in extras {
                payload.insert(k, v);
            }
        }
        broadcast.send(BOT_TASK_BROADCAST_CHANNEL, Value::Object(payload));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_service::tests_support::*;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[test]
    fn session_title_uses_content_then_attachments() {
        assert_eq!(derive_session_title("hello", &[]), "hello");
        let long = "x".repeat(60);
        assert_eq!(
            derive_session_title(&long, &[]),
            format!("{}...", "x".repeat(50))
        );
        // 50 UTF-16 units: an astral char counts double.
        let astral = "\u{1F600}".repeat(26); // 52 units
        let title = derive_session_title(&astral, &[]);
        assert!(title.ends_with("..."));
        assert_eq!(derive_session_title("", &[]), "");
        let one = json!([{"filename": "a.pdf"}]);
        assert_eq!(derive_session_title("", one.as_array().unwrap()), "a.pdf");
        let two = json!([{"filename": "a.pdf"}, {"filename": "b.png"}]);
        assert_eq!(derive_session_title("", two.as_array().unwrap()), "a.pdf +1");
        // Content wins over attachments.
        assert_eq!(derive_session_title("hi", two.as_array().unwrap()), "hi");
    }

    #[test]
    fn automation_delivery_target_providers_and_threads() {
        let base = json!({
            "botId": "b1", "provider": "feishu", "providerUserId": "u1",
            "chatType": "private",
        });
        let target = resolve_automation_bot_delivery_target(&base).unwrap();
        assert_eq!(target["providerUserId"], "u1");
        assert!(target.get("threadId").is_none());
        // Group: chatId wins over providerUserId.
        let group = json!({
            "botId": "b1", "provider": "lark", "providerUserId": "u1",
            "chatType": "group", "chatId": "oc_1",
            "threadId": "t1", "rootMessageId": "r1",
        });
        let target = resolve_automation_bot_delivery_target(&group).unwrap();
        assert_eq!(target["providerUserId"], "oc_1");
        assert_eq!(target["threadId"], "t1");
        assert_eq!(target["rootMessageId"], "r1");
        // Telegram/weixin-less providers get no target.
        let tg = json!({"botId": "b1", "provider": "telegram", "providerUserId": "u1", "chatType": "private"});
        assert!(resolve_automation_bot_delivery_target(&tg).is_none());
        // Empty ids -> None.
        let empty = json!({"botId": "b1", "provider": "weixin", "providerUserId": " ", "chatType": "private"});
        assert!(resolve_automation_bot_delivery_target(&empty).is_none());
    }

    #[test]
    fn task_list_broadcast_carries_context_and_extras() {
        let (o, _, broadcast) = orchestration(json!({}), json!({"bots": {}}));
        let context = json!({"workspacePath": "/w", "workspaceIdentity": {"id": "x"}});
        o.broadcast_task_list_change(&context, "t1", "created", Some(json!({"task": {"taskId": "t1"}})));
        let sent = broadcast.sent.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "bots:task");
        let payload = &sent[0].1;
        assert_eq!(payload["workspacePath"], "/w");
        assert_eq!(payload["taskId"], "t1");
        assert_eq!(payload["event"], "created");
        assert_eq!(payload["updatedAt"], 1000);
        assert_eq!(payload["task"]["taskId"], "t1");
        // No broadcast service: silent no-op (TS ?.send().catch()).
        let quiet = BotsOrchestration::new(
            Arc::new(FakeRepo::new(json!({}), json!({"bots": {}}))),
            None,
            Arc::new(|| 1000),
            uuids(),
        );
        quiet.broadcast_task_list_change(&context, "t1", "resumed", None);
    }
}
