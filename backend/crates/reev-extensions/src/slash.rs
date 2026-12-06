//! Slash palette source: built-ins + workspace/user/plugin commands + skills, with source marks and shadowing.
//! Precedence (highest first): builtin > workspace > user > plugin > skill. Built-ins can never be shadowed by
//! repo-supplied content. Repo-supplied entries are flagged `untrusted` and must not grant permissions:
//! `allowedTools`/`disallowedTools` frontmatter grants pass through only on trusted sources (builtin, user,
//! plugin, runtime); on untrusted (workspace/repo) entries they are moved to `ignoredGrants` for audit, so the
//! engine's tools_pinned applies grants from trusted entries only.
use crate::pinning::{live, LivePins};
use serde_json::{json, Value};
use std::sync::Arc;

pub const BUILTINS: &[(&str, &str, &str)] = &[
    ("/clear", "Clear the conversation", ""),
    ("/compact", "Summarize the conversation to free context", "[focus]"),
    ("/model", "Switch the model", "[model]"),
    ("/mode", "Switch permission mode", "[mode]"),
    ("/memory", "View or edit project instructions (AGENTS.md)", ""),
    ("/review", "Review the current changes", "[focus]"),
    ("/init", "Generate AGENTS.md for this project", ""),
];

const RANK: &[&str] = &["builtin", "workspace", "user", "plugin", "skill", "runtime"];
fn rank(s: &str) -> usize { RANK.iter().position(|r| *r == s).unwrap_or(RANK.len()) }
fn norm(n: &str) -> String { format!("/{}", n.trim().trim_start_matches('/').to_lowercase()) }

/// `groups` = (source, entries) where each entry has name/description/argumentHint/filePath/prompt?/enabled.
pub fn merge(groups: Vec<(&str, Vec<Value>)>, include_disabled: bool) -> Vec<Value> {
    let mut all: Vec<Value> = BUILTINS.iter().map(|(n, d, a)| json!({"name": n, "description": d, "argumentHint": a, "source": "builtin", "enabled": true, "untrusted": false})).collect();
    for (src, list) in groups {
        for e in list {
            if e["enabled"] == false && !include_disabled { continue }
            let name = norm(e["name"].as_str().unwrap_or(""));
            if name == "/" { continue }
            let untrusted = src == "workspace";
            let mut o = json!({"name": name, "description": e["description"], "argumentHint": e["argumentHint"], "source": src, "filePath": e["filePath"].clone().as_str().map(Value::from).unwrap_or(e["path"].clone()), "enabled": e["enabled"] != false,
                "untrusted": untrusted});
            // Grants: trusted sources pass them through; untrusted grants are audit-only.
            if untrusted {
                let mut ig = serde_json::Map::new();
                for k in ["allowedTools", "disallowedTools"] {
                    if let Some(v) = e.get(k).filter(|v| !v.is_null()) {
                        ig.insert(k.to_string(), v.clone());
                    }
                }
                if !ig.is_empty() {
                    o["ignoredGrants"] = Value::Object(ig);
                }
            } else {
                for k in ["allowedTools", "disallowedTools"] {
                    if let Some(v) = e.get(k).filter(|v| !v.is_null()) {
                        o[k] = v.clone();
                    }
                }
            }
            if src == "skill" { o["kind"] = json!("skill"); }
            if src == "runtime" { o["kind"] = json!("runtime"); }
            all.push(o);
        }
    }
    // stable by rank, then name
    all.sort_by(|a, b| rank(a["source"].as_str().unwrap()).cmp(&rank(b["source"].as_str().unwrap())));
    let mut out: Vec<Value> = vec![];
    for e in all {
        if let Some(w) = out.iter_mut().find(|w| w["name"] == e["name"]) {
            let sh = w.as_object_mut().unwrap().entry("shadows").or_insert(json!([]));
            sh.as_array_mut().unwrap().push(json!({"source": e["source"], "filePath": e["filePath"]}));
        } else { out.push(e); }
    }
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    out
}

// ---------------------------------------------------------------- /mcp (client command)

/// Install the client-side slash commands that need the live pin gate. Called from `register_all`, which
/// every host with the extension layer runs (the hub and the in-process device build), so one install covers
/// them all; the protocol crate stays free of the manager.
pub fn install_client_slash_commands() {
    reev_protocol::client_action::set_mcp_slash_handler(std::sync::Arc::new(|action: &str, rest: &str| {
        mcp_command(action, rest)
    }));
}

/// `/mcp [list|status|connect <server>|disconnect <server>]` against the installed live gate.
pub fn mcp_command(action: &str, rest: &str) -> Value {
    mcp_command_with(live(), action, rest)
}

/// The command with the gate passed in, so the tests exercise the real body without a process-wide install.
pub(crate) fn mcp_command_with(live: Option<Arc<dyn LivePins>>, action: &str, rest: &str) -> Value {
    use reev_protocol::client_action::{command_response, mcp_status_line, mcp_status_list, MCP_COMMAND_USAGE};
    let server = rest.split_whitespace().next();
    match action {
        "list" | "status" => match live.as_ref().and_then(|l| l.list_statuses()) {
            Some(statuses) => {
                let text = match server {
                    Some(name) => match statuses.get(name) {
                        Some(s) => mcp_status_line(name, s),
                        // The reference prints the whole list for `/mcp status <name>`; naming the miss is
                        // more use than silently printing something else, so this line is ours.
                        None => format!("MCP server is not configured: {name}"),
                    },
                    None => mcp_status_list(&statuses),
                };
                command_response(text)
            }
            None => command_response("MCP connection management is not available in this client."),
        },
        "connect" => {
            let Some(name) = server else { return command_response(MCP_COMMAND_USAGE) };
            let Some(l) = live else { return command_response("MCP connection management is not available in this client.") };
            match l.connect_live(name) {
                Ok(s) => command_response(format!("MCP server {}.", mcp_status_line(name, &s))),
                Err(e) => command_response(format!("Unable to connect MCP server {name}: {e}")),
            }
        }
        "disconnect" => {
            let Some(name) = server else { return command_response(MCP_COMMAND_USAGE) };
            let Some(l) = live else { return command_response("MCP connection management is not available in this client.") };
            match l.disconnect_live(name) {
                Ok(Some(s)) => command_response(format!("MCP server {}.", mcp_status_line(name, &s))),
                Ok(None) => command_response(format!("MCP server is not connected: {name}")),
                Err(e) => command_response(format!("Unable to disconnect MCP server {name}: {e}")),
            }
        }
        _ => command_response(MCP_COMMAND_USAGE),
    }
}

#[cfg(test)]
mod mcp_command_tests {
    use super::*;

    /// A gate that answers like the live one, without a manager: the command's body is what is under test.
    struct Fake;
    impl LivePins for Fake {
        fn pending(&self) -> Vec<Value> {
            vec![]
        }
        fn approve_live(&self, _server: &str, _names: Option<&[String]>) -> Result<Value, String> {
            Ok(json!({}))
        }
        fn list_statuses(&self) -> Option<Value> {
            Some(json!({
                "zeta": {"status": "failed", "transport": "stdio", "toolCount": 1, "error": "boom"},
                "alpha": {"status": "connected", "transport": "http", "toolCount": 3},
            }))
        }
        fn connect_live(&self, server: &str) -> Result<Value, String> {
            if server == "alpha" {
                Ok(json!({"status": "connected", "transport": "http", "toolCount": 2}))
            } else {
                Err(format!("MCP server is not configured: {server}"))
            }
        }
        fn disconnect_live(&self, server: &str) -> Result<Option<Value>, String> {
            if server == "alpha" {
                Ok(Some(json!({"status": "disconnected", "transport": "http", "toolCount": 0})))
            } else {
                Ok(None)
            }
        }
    }

    fn gate() -> Option<Arc<dyn LivePins>> {
        Some(Arc::new(Fake))
    }

    fn text(v: Value) -> String {
        assert_eq!(v["type"], "commandResponse", "{v}");
        v["text"].as_str().unwrap().to_string()
    }

    #[test]
    fn list_prints_the_reference_list_sorted() {
        assert_eq!(
            text(mcp_command_with(gate(), "list", "")),
            "MCP servers:\n- alpha: connected via http; 3 tools\n- zeta: failed via stdio; 1 tool (boom)\n"
        );
        // `/mcp status <name>` prints that server's line.
        assert_eq!(text(mcp_command_with(gate(), "status", "alpha")), "alpha: connected via http; 3 tools");
    }

    #[test]
    fn connect_and_disconnect_print_the_reference_lines() {
        assert_eq!(text(mcp_command_with(gate(), "connect", "alpha")), "MCP server alpha: connected via http; 2 tools.");
        assert_eq!(
            text(mcp_command_with(gate(), "disconnect", "alpha")),
            "MCP server alpha: disconnected via http; 0 tools."
        );
        // A server that is not configured is the reference's own error line, prefixed the way it prefixes it.
        assert_eq!(
            text(mcp_command_with(gate(), "connect", "nope")),
            "Unable to connect MCP server nope: MCP server is not configured: nope"
        );
        assert_eq!(text(mcp_command_with(gate(), "disconnect", "nope")), "MCP server is not connected: nope");
    }

    #[test]
    fn a_missing_server_name_is_the_usage_line() {
        let usage = "Usage: /mcp [list|status|connect <server>|disconnect <server>]";
        assert_eq!(text(mcp_command_with(gate(), "connect", "")), usage);
        assert_eq!(text(mcp_command_with(gate(), "disconnect", "  ")), usage);
        assert_eq!(text(mcp_command_with(gate(), "bogus", "alpha")), usage);
    }

    /// A host without the extension layer answers the reference's line instead of doing nothing.
    #[test]
    fn no_gate_answers_instead_of_doing_nothing() {
        assert_eq!(text(mcp_command_with(None, "list", "")), "MCP connection management is not available in this client.");
        assert_eq!(
            text(mcp_command_with(None, "connect", "alpha")),
            "MCP connection management is not available in this client."
        );
    }
}
