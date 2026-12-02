//! Client-action contract: what the shell does when the hub interprets a UI-owned slash
//! command. Two delivery paths share one payload shape (the `ClientAction` object):
//! - synchronous: `sendText` returns `{type: "clientAction", action: <ClientAction>}` and
//!   the text is NOT forwarded to the engine;
//! - asynchronous (deep links, notifications, other hub paths): broadcast event
//!   [`UI_OPEN_REQUEST_EVENT`] carrying the same `<ClientAction>` payload.
//! Shell navigation mapping (shell-owned; the hub only names the action):
//! - `openReview {sessionId, focus?, turnId?}` -> Routes.review; `turnId` present only on
//!   async opens where the hub knows it, otherwise the shell reviews the session's latest
//!   turn (`host/review/turnSummary {turnId}`).
//! - `openModelPicker {sessionId}` -> the model picker; selection commits via the existing
//!   `switchModelConfig` command.
//! Extensible: new `type` values are additive; shells must ignore unknown types.
use serde_json::{json, Value};

/// Broadcast event for asynchronous client-open requests (payload = ClientAction object).
pub const UI_OPEN_REQUEST_EVENT: &str = "ui/openRequest";

/// Built-in UI-owned slash commands and their actions. `/compact`, `/init`, `/mode` stay
/// engine-forwarded (unchanged); add them here only when the shell takes ownership.
fn action_for_builtin(cmd: &str, arg: &str, session_id: &str) -> Option<Value> {
    match cmd {
        "review" => {
            let mut a = json!({"type": "openReview", "sessionId": session_id});
            if !arg.is_empty() { a["focus"] = json!(arg); }
            Some(a)
        }
        "model" => Some(json!({"type": "openModelPicker", "sessionId": session_id})),
        _ => None,
    }
}

/// If `text` is a UI-owned built-in slash command, return its ClientAction.
/// Skill/plugin/workspace commands and engine-owned built-ins return None (forwarded).
pub fn client_action_for_slash(text: &str, session_id: &str) -> Option<Value> {
    let t = text.trim();
    let rest = t.strip_prefix('/')?;
    let (cmd, arg) = match rest.split_once(char::is_whitespace) {
        Some((c, a)) => (c.to_lowercase(), a.trim().to_string()),
        None => (rest.to_lowercase(), String::new()),
    };
    action_for_builtin(&cmd, &arg, session_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_maps_to_open_review() {
        assert_eq!(client_action_for_slash("/review", "s1"), Some(json!({"type": "openReview", "sessionId": "s1"})));
        assert_eq!(client_action_for_slash("/review src/auth", "s1"), Some(json!({"type": "openReview", "sessionId": "s1", "focus": "src/auth"})));
    }

    #[test]
    fn model_maps_to_open_model_picker() {
        assert_eq!(client_action_for_slash("/model", "s1"), Some(json!({"type": "openModelPicker", "sessionId": "s1"})));
    }

    #[test]
    fn engine_owned_and_plain_text_forward() {
        assert_eq!(client_action_for_slash("/compact", "s1"), None);
        assert_eq!(client_action_for_slash("/commit", "s1"), None);
        assert_eq!(client_action_for_slash("hello", "s1"), None);
        assert_eq!(client_action_for_slash("  /review  ", "s1"), Some(json!({"type": "openReview", "sessionId": "s1"})));
    }
}
