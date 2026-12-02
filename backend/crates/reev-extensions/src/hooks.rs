//! Legacy hooks config (`{hooks:{Event:[{matcher,hooks:[...]}]}}`) <-> flat hook list. Mirrors workspaceHookSettingsModel.ts.
use serde_json::{json, Map, Value};

const EVENTS: &[&str] = &[
    "PreToolUse",
    "PostToolUse",
    "UserPromptSubmit",
    "Notification",
    "Stop",
    "SubagentStop",
    "SessionStart",
    "SessionEnd",
    "PreCompact",
    "PermissionRequest",
    "PostToolUseFailure",
    "StopFailure",
];
/// Handler types: shell `command`/`process`, plus script-free `http` (POST event JSON), `prompt` (model-evaluated) and
/// `builtin` (hub-implemented rule such as notify or cost-cap).
const SCRIPT_FREE: &[&str] = &["http", "prompt", "builtin"];
pub fn is_script_free(ty: &str) -> bool { SCRIPT_FREE.contains(&ty) }
pub fn is_event(e: &str) -> bool {
    EVENTS.contains(&e)
}

pub fn from_legacy(cfg: &Value, source: &str, scope: &str) -> Vec<Value> {
    let mut out = vec![];
    let mut n = 0;
    let Some(h) = cfg.get("hooks").and_then(|h| h.as_object()) else {
        return out;
    };
    for (ev, matchers) in h {
        if !is_event(ev) {
            continue;
        }
        let Some(ms) = matchers.as_array() else {
            continue;
        };
        for m in ms {
            for hook in m
                .get("hooks")
                .and_then(|x| x.as_array())
                .into_iter()
                .flatten()
            {
                let ty = hook.get("type").and_then(|t| t.as_str());
                let cmd = hook.get("command").and_then(|c| c.as_str()).unwrap_or("");
                let has = |k: &str| hook.get(k).and_then(|v| v.as_str()).is_some_and(|s| !s.is_empty());
                let ok = match ty {
                    Some("command" | "process") => !cmd.is_empty(),
                    Some("http") => has("url"),
                    Some("prompt") => has("prompt"),
                    Some("builtin") => has("builtin"),
                    _ => false,
                };
                if !ok {
                    continue;
                }
                let mut o = Map::new();
                o.insert("id".into(), json!(format!("hook-{source}-{scope}-{n}")));
                n += 1;
                o.insert("event".into(), json!(ev));
                if let Some(mt) = m.get("matcher") {
                    o.insert("matcher".into(), mt.clone());
                }
                o.insert("type".into(), json!(ty));
                o.insert("command".into(), json!(cmd));
                for k in ["url", "headers", "prompt", "builtin", "params"] {
                    if let Some(v) = hook.get(k) {
                        o.insert(k.into(), v.clone());
                    }
                }
                if let Some(a) = hook.get("args") {
                    o.insert("args".into(), a.clone());
                }
                for k in ["async", "shell"] {
                    if let Some(v) = hook.get(k) {
                        o.insert(k.into(), v.clone());
                    }
                }
                if let Some(s) = hook.get("statusMessage") {
                    o.insert("statusMessage".into(), s.clone());
                }
                let timeout = hook.get("timeout").cloned().or_else(|| {
                    hook.get("timeoutMs")
                        .and_then(|t| t.as_f64())
                        .map(|ms| json!(ms / 1000.0))
                });
                if let Some(t) = timeout {
                    o.insert("timeout".into(), t);
                }
                o.insert(
                    "enabled".into(),
                    hook.get("enabled").cloned().unwrap_or(json!(true)),
                );
                out.push(Value::Object(o));
            }
        }
    }
    out
}

/// Group flat hooks back into the legacy shape (matcher order preserved per event).
pub fn to_legacy(hooks: &[Value]) -> Value {
    let mut events: Map<String, Value> = Map::new();
    for h in hooks {
        let Some(ev) = h.get("event").and_then(|e| e.as_str()) else {
            continue;
        };
        let matcher = h.get("matcher").cloned();
        let mut def = Map::new();
        for k in ["type", "command", "statusMessage", "enabled", "url", "headers", "prompt", "builtin", "params"] {
            if let Some(v) = h.get(k) {
                def.insert(k.into(), v.clone());
            }
        }
        let is_cmd = h.get("type").and_then(|t| t.as_str()) == Some("command");
        if is_cmd {
            for k in ["async", "shell"] {
                if let Some(v) = h.get(k) {
                    def.insert(k.into(), v.clone());
                }
            }
            if let Some(t) = h.get("timeout").filter(|t| t.as_f64().unwrap_or(0.0) > 0.0) {
                def.insert("timeout".into(), t.clone());
            }
        } else {
            if let Some(a) = h
                .get("args")
                .filter(|a| a.as_array().is_some_and(|a| !a.is_empty()))
            {
                def.insert("args".into(), a.clone());
            }
            if let Some(t) = h
                .get("timeout")
                .and_then(|t| t.as_f64())
                .filter(|t| *t > 0.0)
            {
                def.insert("timeoutMs".into(), json!((t * 1000.0).round() as u64));
            }
        }
        let list = events.entry(ev.to_string()).or_insert_with(|| json!([]));
        let arr = list.as_array_mut().unwrap();
        match arr
            .iter_mut()
            .find(|m| m.get("matcher") == matcher.as_ref())
        {
            Some(m) => m["hooks"].as_array_mut().unwrap().push(Value::Object(def)),
            None => {
                let mut m = Map::new();
                if let Some(mt) = matcher {
                    m.insert("matcher".into(), mt);
                }
                m.insert("hooks".into(), json!([Value::Object(def)]));
                arr.push(Value::Object(m));
            }
        }
    }
    json!({"hooks": events})
}


/// Does a matcher select this tool name? Claude-style: empty/`*` = all, `A|B` alternation, `prefix*`, exact (case-sensitive).
pub fn matcher_selects(matcher: Option<&str>, tool: &str) -> bool {
    let m = matcher.unwrap_or("").trim();
    if m.is_empty() || m == "*" { return true }
    m.split('|').map(str::trim).any(|alt| match alt.strip_suffix('*') { Some(pre) => tool.starts_with(pre), None => alt == tool })
}

/// Enabled hooks for an event whose matcher selects `tool` (pass "" for events without a tool).
pub fn matching<'a>(hooks: &'a [Value], event: &str, tool: &str) -> Vec<&'a Value> {
    hooks.iter().filter(|h| h["event"] == event && h["enabled"] != false && matcher_selects(h["matcher"].as_str(), tool)).collect()
}

/// Push-safe body: generic text only. Never carries command text, URLs, paths or secrets.
pub fn push_body(event: &str, project: &str) -> String {
    let project: String = project.chars().filter(|c| c.is_alphanumeric() || " _-.".contains(*c)).take(40).collect();
    match event {
        "PermissionRequest" => format!("Approval needed in {project}"),
        "Stop" => format!("Task finished in {project}"),
        "StopFailure" | "PostToolUseFailure" => format!("Task failed in {project}"),
        _ => format!("Update in {project}"),
    }
}

/// `block-outside-workspace` rule: true when the edit target resolves outside `workspace` (lexical `..` collapse).
pub fn outside_workspace(path: &str, workspace: &str) -> bool {
    use std::path::{Component, Path, PathBuf};
    let norm = |p: &Path| { let mut o = PathBuf::new(); for c in p.components() { match c { Component::ParentDir => { o.pop(); } Component::CurDir => {} c => o.push(c) } } o };
    let ws = norm(Path::new(workspace));
    let p = Path::new(path);
    let full = if p.is_absolute() { norm(p) } else { norm(&ws.join(p)) };
    !full.starts_with(&ws)
}

/// `cost-cap` rule: stop when spent >= cap (cap <= 0 disables).
pub fn cost_cap_exceeded(spent_usd: f64, cap_usd: f64) -> bool { cap_usd > 0.0 && spent_usd >= cap_usd }

/// Ready-made flat hooks. All are script-free (no user scripts), disabled until the user turns them on.
pub fn templates() -> Vec<Value> {
    let b = |id: &str, title: &str, event: &str, matcher: Option<&str>, builtin: &str, params: Value| {
        let mut o = json!({"id": id, "title": title, "event": event, "type": "builtin", "command": "", "builtin": builtin, "params": params, "enabled": false});
        if let Some(m) = matcher { o["matcher"] = json!(m); }
        o
    };
    vec![
        b("tpl-notify-approval", "Notify when approval is needed", "PermissionRequest", None, "notify", json!({"generic": true})),
        b("tpl-notify-done", "Notify when a task finishes", "Stop", None, "notify", json!({"generic": true})),
        b("tpl-notify-failed", "Notify when a task fails", "StopFailure", None, "notify", json!({"generic": true})),
        b("tpl-run-tests", "Run tests after edits", "PostToolUse", Some("Edit|Write|MultiEdit"), "run-tests", json!({"command": "", "note": "set the project test command; runs in the sandboxed shell"})),
        b("tpl-block-outside", "Block edits outside the workspace", "PreToolUse", Some("Edit|Write|MultiEdit"), "block-outside-workspace", json!({})),
        b("tpl-cost-cap", "Stop when session cost passes a cap", "PostToolUse", None, "cost-cap", json!({"capUsd": 5.0})),
    ]
}
