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
//! - `commandResponse {text}` -> the pane prints `text` as a notice row and no turn starts. Used by
//!   commands that do real work and answer with a line, such as `/mcp connect <server>`; the reference's
//!   command center prints a `response` string the same way.
//! Extensible: new `type` values are additive; shells must ignore unknown types.
use serde_json::{json, Value};

/// Broadcast event for asynchronous client-open requests (payload = ClientAction object).
pub const UI_OPEN_REQUEST_EVENT: &str = "ui/openRequest";

/// The reference's `MCP_COMMAND_USAGE` (`src/command-center/handlers/mcp.ts`), verbatim.
pub const MCP_COMMAND_USAGE: &str = "Usage: /mcp [list|status|connect <server>|disconnect <server>]";

/// A command that did work and answers with a line. The pane prints `text`; no turn starts.
pub fn command_response(text: impl Into<String>) -> Value {
    json!({"type": "commandResponse", "text": text.into()})
}

/// The reference's `formatMcpStatusLine`: one line built from four fields and nothing else - `status`,
/// `transport`, `toolCount` and `error` in parentheses when there is one. `1 tool`, not `1 tools`.
/// It lives here, not in a CLI, so every surface that prints a status line prints the same one.
pub fn mcp_status_line(name: &str, s: &Value) -> String {
    let n = s["toolCount"].as_u64().unwrap_or(0);
    let tools = if n == 1 { "1 tool".to_string() } else { format!("{n} tools") };
    let err = match s["error"].as_str() {
        Some(e) if !e.is_empty() => format!(" ({e})"),
        _ => String::new(),
    };
    format!(
        "{name}: {} via {}; {tools}{err}",
        s["status"].as_str().unwrap_or("unknown"),
        s["transport"].as_str().unwrap_or("")
    )
}

/// The reference's `formatMcpStatusList`: the header `MCP servers:` then one `- <line>` per server, or the
/// single line `No MCP servers configured.` when there are none (no header then). The reference sorts with
/// `localeCompare`; ours is case-insensitive with a case-sensitive tiebreak, which matches it for ordinary
/// names and, more to the point, never reorders between runs the way an unordered map does.
pub fn mcp_status_list(statuses: &Value) -> String {
    let empty = serde_json::Map::new();
    let statuses = statuses.as_object().unwrap_or(&empty);
    if statuses.is_empty() {
        return "No MCP servers configured.".to_string();
    }
    let mut names: Vec<&str> = statuses.keys().map(String::as_str).collect();
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()).then(a.cmp(b)));
    let mut out = String::from("MCP servers:\n");
    for n in names {
        out.push_str(&format!("- {}\n", mcp_status_line(n, &statuses[n])));
    }
    out
}

/// The host side of `/mcp`: `(action, rest)` in, a ClientAction out. The extension layer installs it,
/// because the live MCP manager is its, and this crate must not depend on it. Scoped to `/mcp` on
/// purpose: an installed handler cannot change what `/review` or `/model` do.
pub type McpSlashHandler = std::sync::Arc<dyn Fn(&str, &str) -> Value + Send + Sync>;

static MCP_HANDLER: std::sync::RwLock<Option<McpSlashHandler>> = std::sync::RwLock::new(None);

/// Install the `/mcp` handler (the extension layer, once per process).
pub fn set_mcp_slash_handler(h: McpSlashHandler) {
    *MCP_HANDLER.write().unwrap_or_else(|e| e.into_inner()) = Some(h);
}

/// Test hook: remove the installed handler, so one test cannot leak into another.
#[doc(hidden)]
pub fn clear_mcp_slash_handler() {
    *MCP_HANDLER.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// `/mcp [list|status|connect <server>|disconnect <server>]`. A host that installed no handler answers with
/// the reference's own lines rather than swallowing the command: an unregistered hook that does nothing is
/// the failure this tree keeps removing, and it is the state a protocol-only host is in.
fn mcp_action(action: &str, rest: &str) -> Value {
    if let Some(h) = MCP_HANDLER.read().unwrap_or_else(|e| e.into_inner()).clone() {
        return h(action, rest);
    }
    match action {
        // The reference has one line for a client without MCP, whatever the action: use its words, not ours.
        "list" | "status" | "connect" | "disconnect" => {
            command_response("MCP connection management is not available in this client.")
        }
        _ => command_response(MCP_COMMAND_USAGE),
    }
}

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
        // `/mcp` always answers something: the handler's reply, or the reference's line for a client
        // without MCP. It is never forwarded to the model as a message.
        "mcp" => {
            let (action, rest) = match arg.split_once(char::is_whitespace) {
                Some((a, r)) => (a.to_lowercase(), r.trim().to_string()),
                None if arg.is_empty() => ("list".to_string(), String::new()),
                None => (arg.to_lowercase(), String::new()),
            };
            Some(mcp_action(&action, &rest))
        }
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

    /// The handler is process-wide, so the tests that install one take turns.
    static GATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn guard() -> std::sync::MutexGuard<'static, ()> {
        GATE.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The state a host without the extension layer is in - and it must answer, not swallow the command.
    #[test]
    fn mcp_without_a_handler_answers_the_reference_lines() {
        let _g = guard();
        clear_mcp_slash_handler();
        assert_eq!(
            client_action_for_slash("/mcp", "s1"),
            Some(json!({"type": "commandResponse", "text": "MCP connection management is not available in this client."}))
        );
        assert_eq!(
            client_action_for_slash("/mcp list", "s1"),
            Some(json!({"type": "commandResponse", "text": "MCP connection management is not available in this client."}))
        );
        assert_eq!(
            client_action_for_slash("/mcp connect s1", "s1"),
            Some(json!({"type": "commandResponse", "text": "MCP connection management is not available in this client."}))
        );
        assert_eq!(
            client_action_for_slash("/mcp disconnect s1", "s1"),
            Some(json!({"type": "commandResponse", "text": "MCP connection management is not available in this client."}))
        );
        // An unknown action is a usage error, the reference's own line.
        assert_eq!(
            client_action_for_slash("/mcp bogus", "s1"),
            Some(json!({"type": "commandResponse", "text": MCP_COMMAND_USAGE}))
        );
        // And nothing leaks to the model: `/mcp` is never `None`.
        assert!(client_action_for_slash("/mcp", "s1").is_some());
    }

    #[test]
    fn mcp_with_a_handler_answers_through_it_with_the_one_formatter() {
        let _g = guard();
        set_mcp_slash_handler(std::sync::Arc::new(|action: &str, rest: &str| {
            if action == "connect" && rest == "s1" {
                return command_response(format!(
                    "MCP server {}.",
                    mcp_status_line("s1", &json!({"status": "connected", "transport": "http", "toolCount": 1}))
                ));
            }
            command_response(MCP_COMMAND_USAGE)
        }));
        assert_eq!(
            client_action_for_slash("/mcp connect s1", "s1"),
            Some(json!({"type": "commandResponse", "text": "MCP server s1: connected via http; 1 tool."}))
        );
        assert_eq!(
            client_action_for_slash("/mcp nope", "s1"),
            Some(json!({"type": "commandResponse", "text": MCP_COMMAND_USAGE}))
        );
        clear_mcp_slash_handler();
    }

    #[test]
    fn the_status_line_prints_the_reference_fields_and_nothing_else() {
        // Singular, the error in parentheses, and `failureKind`/`updatedAt` deliberately not printed: the
        // reference has no column for them.
        assert_eq!(
            mcp_status_line("zeta", &json!({"status": "failed", "transport": "stdio", "toolCount": 1, "error": "boom", "failureKind": "connection_failed", "updatedAt": "2026-12-06T00:00:00.000Z"})),
            "zeta: failed via stdio; 1 tool (boom)"
        );
        assert_eq!(
            mcp_status_line("alpha", &json!({"status": "connected", "transport": "http", "toolCount": 3})),
            "alpha: connected via http; 3 tools"
        );
    }

    #[test]
    fn the_list_is_sorted_by_name_and_says_so_when_empty() {
        let text = mcp_status_list(&json!({
            "zeta": {"status": "connected", "transport": "http", "toolCount": 0},
            "Alpha": {"status": "disabled", "transport": "stdio", "toolCount": 0},
            "beta": {"status": "disconnected", "transport": "http", "toolCount": 2},
        }));
        assert_eq!(
            text,
            "MCP servers:\n- Alpha: disabled via stdio; 0 tools\n- beta: disconnected via http; 2 tools\n- zeta: connected via http; 0 tools\n"
        );
        assert_eq!(mcp_status_list(&json!({})), "No MCP servers configured.");
    }
}
