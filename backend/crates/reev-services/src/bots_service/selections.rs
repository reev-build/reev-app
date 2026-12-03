//! Pending selection state (botsService.ts 439-493, 2710-2830): the three
//! pending-selection maps keyed by actor context, numeric/text option
//! resolution, and implicit weixin reply-to-select command resolution.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use crate::bots_core::{parse_bot_command, BotCommand};

use super::obj;

/// TS normalizeText.
pub fn normalize_text(value: &str) -> String {
    value.trim().to_lowercase()
}

/// TS isSelectionIndexValue.
pub fn is_selection_index_value(value: &str) -> bool {
    let t = value.trim();
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit()) && !t.starts_with('0')
}

/// TS resolveOptionByValue over `[{id, label}]` option values.
pub fn resolve_option_by_value<'a>(items: &'a [Value], value: &str) -> Option<&'a Value> {
    let trimmed = value.trim();
    if is_selection_index_value(trimmed) {
        let index: usize = trimmed.parse().ok()?;
        return items.get(index - 1);
    }
    let normalized = normalize_text(trimmed);
    items.iter().find(|item| {
        normalize_text(item.get("id").and_then(Value::as_str).unwrap_or("")) == normalized
            || normalize_text(item.get("label").and_then(Value::as_str).unwrap_or(""))
                == normalized
        })
}

/// TS getActorContextKey.
pub fn get_actor_context_key(actor: &Value) -> String {
    let bot_id = actor.get("botId").and_then(Value::as_str).unwrap_or("");
    let provider = actor.get("provider").and_then(Value::as_str).unwrap_or("");
    let chat_id = actor
        .get("chatId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| actor.get("providerUserId").and_then(Value::as_str))
        .unwrap_or("");
    let mut parts = vec![bot_id.to_string(), provider.to_string(), chat_id.to_string()];
    if let Some(thread) = actor.get("threadId").and_then(Value::as_str) {
        parts.push(thread.to_string());
    }
    if actor.get("chatType").and_then(Value::as_str) == Some("group") {
        parts.push(
            actor.get("providerUserId").and_then(Value::as_str).unwrap_or("").to_string(),
        );
    }
    parts.join("::")
}

/// TS pendingSelectionsByContext + pendingTaskSelectionsByContext +
/// pendingWorkspaceSelectionsByContext.
#[derive(Default)]
pub struct PendingSelections {
    generic: Mutex<HashMap<String, Value>>,
    task: Mutex<HashMap<String, Value>>,
    workspace: Mutex<HashMap<String, Value>>,
}

impl PendingSelections {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, actor: &Value, selection: Value) {
        self.generic
            .lock()
            .unwrap()
            .insert(get_actor_context_key(actor), selection);
    }

    pub fn set_task(&self, actor: &Value, selection: Value) {
        crate::lock_recover(&self.task).insert(get_actor_context_key(actor), selection);
    }

    /// Workspace selections are stored as id -> { workspace } maps.
    pub fn set_workspace(&self, actor: &Value, entries: Value) {
        self.workspace
            .lock()
            .unwrap()
            .insert(get_actor_context_key(actor), entries);
    }

    pub fn workspace_entry(&self, actor: &Value, value: &str) -> Option<Value> {
        let map = crate::lock_recover(&self.workspace);
        let entries = map.get(&get_actor_context_key(actor))?;
        let entries = obj(entries);
        // TS resolvePendingWorkspaceSelectionEntry: pending map hit by id or
        // by numeric index over insertion order.
        if let Some(hit) = entries.get(value) {
            return Some(hit.clone());
        }
        if is_selection_index_value(value) {
            let index: usize = value.trim().parse().ok()?;
            return entries.values().nth(index - 1).cloned();
        }
        None
    }

    /// Current pending selection action without consuming it.
    pub fn peek_action(&self, actor_context_key: &str) -> Option<String> {
        self.generic
            .lock()
            .unwrap()
            .get(actor_context_key)
            .and_then(|s| s.get("action"))
            .and_then(Value::as_str)
            .map(str::to_string)
    }

    /// TS clearPendingSelection.
    pub fn clear(&self, actor: &Value) {
        let key = get_actor_context_key(actor);
        crate::lock_recover(&self.generic).remove(&key);
        crate::lock_recover(&self.task).remove(&key);
        crate::lock_recover(&self.workspace).remove(&key);
    }

    /// TS clearPrivatePendingSelectionsForBot: private new must not clear
    /// group members' menus; group keys carry the extra sender segment.
    pub fn clear_private_for_bot(&self, bot_id: &str) {
        let matches_bot = |context_key: &str| {
            context_key == bot_id
                || (context_key.starts_with(&format!("{bot_id}::"))
                    && context_key[bot_id.len() + 2..].split("::").count() == 2)
        };
        for map in [&self.generic, &self.task, &self.workspace] {
            crate::lock_recover(&map).retain(|k, _| !matches_bot(k));
        }
    }

    /// TS writeDraftContext group branch: drop every pending selection of the
    /// group chat (`{botId}::…::{chatId}::…` keys).
    pub fn clear_group_for_bot(&self, bot_id: &str, chat_id: &str) {
        let prefix = format!("{bot_id}::");
        let needle = format!("::{chat_id}::");
        for map in [&self.generic, &self.task, &self.workspace] {
            map.lock()
                .unwrap()
                .retain(|k, _| !(k.starts_with(&prefix) && k.contains(&needle)));
        }
    }

    /// TS resolvePendingSelectionOption.
    pub fn resolve_option(&self, actor: &Value, action: &str, value: &str) -> Option<Value> {
        let key = get_actor_context_key(actor);
        let mut map = crate::lock_recover(&self.generic);
        let selection = map.get(&key)?;
        if selection.get("action").and_then(Value::as_str) != Some(action) {
            return None;
        }
        let options = selection.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
        let option = resolve_option_by_value(&options, value)?.clone();
        map.remove(&key);
        Some(option)
    }

    /// TS resolvePendingSelectionCommand: only weixin turns plain text into
    /// a pending-selection pick, and only for pure numeric input.
    pub fn resolve_command(&self, actor: &Value, value: &str) -> Option<BotCommand> {
        let key = get_actor_context_key(actor);
        let provider = actor.get("provider").and_then(Value::as_str).unwrap_or("");
        let selection = crate::lock_recover(&self.generic).get(&key).cloned();
        let selection = selection?;
        if provider != "weixin" || !is_selection_index_value(value) {
            self.clear(actor);
            return None;
        }
        let options = selection.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
        let option = resolve_option_by_value(&options, value);
        let Some(option) = option else {
            self.clear(actor);
            return None;
        };
        crate::lock_recover(&self.generic).remove(&key);
        let id = option.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        match selection.get("action").and_then(Value::as_str).unwrap_or("") {
            "queue.cancel" => Some(parse_bot_command(&id)),
            "workspace.set" => Some(BotCommand::WorkspaceSet(id)),
            "model.provider.set" => Some(BotCommand::ModelProviderSet(id)),
            "model.set" => Some(BotCommand::ModelSet(id)),
            "mode.set" => Some(BotCommand::ModeSet(id)),
            "thoughtLevel.set" => Some(BotCommand::ThoughtLevelSet(id)),
            "task.set" => Some(BotCommand::TaskSet(id)),
            "reply.set" => Some(BotCommand::ReplySet(id)),
            "permission.respond" => Some(BotCommand::PermissionRespond(value.to_string())),
            "elicitation.respond" => Some(BotCommand::ElicitationRespond(id)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn actor(chat_type: &str, provider: &str) -> Value {
        json!({
            "botId": "b1", "provider": provider, "chatType": chat_type,
            "chatId": if chat_type == "group" { json!("c1") } else { Value::Null },
            "providerUserId": "u1",
            "threadId": if chat_type == "group" { json!("t9") } else { Value::Null },
        })
    }

    #[test]
    fn actor_context_key_segments() {
        assert_eq!(get_actor_context_key(&actor("private", "telegram")), "b1::telegram::u1");
        assert_eq!(
            get_actor_context_key(&actor("group", "telegram")),
            "b1::telegram::c1::t9::u1"
        );
    }

    #[test]
    fn option_resolution_numeric_and_text() {
        let items = vec![
            json!({"id": "ws-a", "label": "Alpha"}),
            json!({"id": "ws-b", "label": "Beta"}),
        ];
        assert!(is_selection_index_value("2"));
        assert!(!is_selection_index_value("0"));
        assert!(!is_selection_index_value("x"));
        assert_eq!(resolve_option_by_value(&items, "2").unwrap()["id"], "ws-b");
        assert_eq!(resolve_option_by_value(&items, " alpha ").unwrap()["id"], "ws-a");
        assert_eq!(resolve_option_by_value(&items, "ws-b").unwrap()["label"], "Beta");
        assert!(resolve_option_by_value(&items, "3").is_none());
    }

    #[test]
    fn weixin_numeric_reply_resolves_pending_selection() {
        let s = PendingSelections::new();
        let a = actor("private", "weixin");
        s.set(&a, json!({
            "action": "workspace.set",
            "options": [{"id": "ws-a", "label": "Alpha"}],
        }));
        match s.resolve_command(&a, "1") {
            Some(BotCommand::WorkspaceSet(v)) => assert_eq!(v, "ws-a"),
            other => panic!("unexpected {other:?}"),
        }
        // Consumed.
        assert!(s.resolve_command(&a, "1").is_none());
    }

    #[test]
    fn non_weixin_text_never_resolves_selection() {
        let s = PendingSelections::new();
        let a = actor("private", "telegram");
        s.set(&a, json!({
            "action": "task.set",
            "options": [{"id": "t1", "label": "Task"}],
        }));
        assert!(s.resolve_command(&a, "1").is_none());
    }

    #[test]
    fn permission_respond_keeps_raw_value() {
        let s = PendingSelections::new();
        let a = actor("private", "weixin");
        s.set(&a, json!({
            "action": "permission.respond",
            "options": [{"id": "allow", "label": "Allow"}],
        }));
        match s.resolve_command(&a, "1") {
            Some(BotCommand::PermissionRespond(v)) => assert_eq!(v, "1"),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn clear_private_keeps_group_menus() {
        let s = PendingSelections::new();
        let private = actor("private", "telegram");
        let group = actor("group", "telegram");
        s.set(&private, json!({"action": "task.set", "options": []}));
        s.set(&group, json!({"action": "task.set", "options": []}));
        s.clear_private_for_bot("b1");
        assert!(s.resolve_option(&private, "task.set", "x").is_none());
        // Group key (4 segments) survives.
        let key = get_actor_context_key(&group);
        assert!(s.generic.lock().unwrap().contains_key(&key));
    }

    #[test]
    fn clear_group_drops_chat_scoped_keys() {
        let s = PendingSelections::new();
        let group = actor("group", "telegram");
        s.set(&group, json!({"action": "task.set", "options": []}));
        s.clear_group_for_bot("b1", "c1");
        assert!(s.generic.lock().unwrap().is_empty());
    }

    #[test]
    fn workspace_entry_by_id_and_index() {
        let s = PendingSelections::new();
        let a = actor("private", "telegram");
        s.set_workspace(&a, json!({
            "ws-a": {"workspace": {"id": "ws-a"}},
            "ws-b": {"workspace": {"id": "ws-b"}},
        }));
        assert_eq!(s.workspace_entry(&a, "ws-b").unwrap()["workspace"]["id"], "ws-b");
        assert_eq!(s.workspace_entry(&a, "1").unwrap()["workspace"]["id"], "ws-a");
        assert!(s.workspace_entry(&a, "ws-x").is_none());
    }
}

/// TS currentOptionSuffix.
pub fn current_option_suffix(locale: Option<&str>) -> &'static str {
    if locale == Some("en-US") {
        "current"
    } else {
        "当前"
    }
}

/// TS markCurrentSelection: cancelLabel always set; the current option's
/// label gets the "· current" suffix.
pub fn mark_current_selection(selection: &Value, locale: Option<&str>) -> Value {
    let mut out = obj(selection).clone();
    out.insert(
        "cancelLabel".into(),
        Value::String(crate::bots_service::commands::msg("selectionCancelOption", &[])),
    );
    let Some(current_id) = selection.get("currentId").and_then(Value::as_str) else {
        return Value::Object(out);
    };
    let suffix = current_option_suffix(locale);
    if let Some(options) = out.get_mut("options").and_then(Value::as_array_mut) {
        for option in options.iter_mut() {
            if option.get("id").and_then(Value::as_str) == Some(current_id) {
                let label = option.get("label").and_then(Value::as_str).unwrap_or("");
                option["label"] = Value::String(format!("{label} · {suffix}"));
            }
        }
    }
    Value::Object(out)
}

/// TS stripModelProviderDescriptionsForTextSelection (model.provider.set
/// only; description key dropped, never null).
pub fn strip_model_provider_descriptions_for_text_selection(selection: &Value) -> Value {
    if selection.get("action").and_then(Value::as_str) != Some("model.provider.set") {
        return selection.clone();
    }
    let mut out = obj(selection).clone();
    if let Some(options) = out.get_mut("options").and_then(Value::as_array_mut) {
        for option in options.iter_mut() {
            if let Some(o) = option.as_object_mut() {
                o.remove("description");
            }
        }
    }
    Value::Object(out)
}

/// TS formatSelectionFallback (weixin text-only channel).
pub fn format_selection_fallback(selection: &Value) -> String {
    let mut lines: Vec<String> = vec![];
    if let Some(options) = selection.get("options").and_then(Value::as_array) {
        for (index, option) in options.iter().enumerate() {
            let label = option.get("label").and_then(Value::as_str).unwrap_or("");
            let description = option.get("description").and_then(Value::as_str).unwrap_or("");
            let description = if description.is_empty() {
                String::new()
            } else {
                format!(" {description}")
            };
            lines.push(format!("{}. {label}{description}", index + 1));
        }
    }
    let title = selection.get("title").and_then(Value::as_str).unwrap_or("");
    if selection.get("showCancel").and_then(Value::as_bool) == Some(false) {
        return format!(
            "{title}\n{}\n\n{}",
            lines.join("\n"),
            crate::bots_service::commands::msg("selectionTextHintNoCancel", &[])
        );
    }
    let cancel_label = selection
        .get("cancelLabel")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| crate::bots_service::commands::msg("selectionCancelOption", &[]));
    format!(
        "{title}\n0. {cancel_label}\n{}\n\n{}",
        lines.join("\n"),
        crate::bots_service::commands::msg("selectionTextHint", &[])
    )
}

/// TS createSelectionReply: registers the pending selection and renders the
/// outbound (structured selection everywhere except weixin's text fallback).
pub fn create_selection_reply(
    actor: &Value,
    selection: &Value,
    locale: Option<&str>,
    selections: &PendingSelections,
    extras: &Value,
) -> Vec<Value> {
    let marked = mark_current_selection(selection, locale);
    let supports_structured = actor.get("provider").and_then(Value::as_str) != Some("weixin");
    let text_selection = strip_model_provider_descriptions_for_text_selection(selection);
    let display = if supports_structured {
        marked.clone()
    } else {
        let mut d = obj(&text_selection).clone();
        if let Some(cl) = marked.get("cancelLabel").cloned() {
            d.insert("cancelLabel".into(), cl);
        }
        Value::Object(d)
    };
    selections.set(actor, display.clone());
    let text = if supports_structured {
        display
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    } else {
        format_selection_fallback(&display)
    };
    let mut full_extras = obj(extras).clone();
    full_extras.insert(
        "locale".into(),
        locale.map(|l| Value::String(l.to_string())).unwrap_or(Value::Null),
    );
    vec![super::inbound::create_outbound_full(
        actor,
        &text,
        if supports_structured { Some(&display) } else { None },
        &Value::Object(full_extras),
    )]
}
