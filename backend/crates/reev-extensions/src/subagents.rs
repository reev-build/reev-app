//! Subagent markdown profiles + disabled/override state. Mirrors subagentMarkdown.ts /
//! subagentStorage.ts / the plugin-agent discovery half of subagentsService.ts.
use crate::frontmatter::{self, get_bool, get_list, get_str};
use crate::plugins;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// Built-in agent names; reserved for plugin bare-name aliases (BUILT_IN_AGENT_NAMES).
pub const BUILT_IN_AGENT_NAMES: [&str; 2] = ["general-purpose", "Explore"];

/// `plugin:<pluginId>:<bare lower>` — stable across plugin upgrades (createPluginAgentStateId).
pub fn plugin_state_id(plugin_id: &str, agent_name: &str) -> String {
    format!("plugin:{}:{}", plugin_id, agent_name.trim().to_lowercase())
}

const COLORS: &[&str] = &[
    "red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan",
];
/// A colour name the settings picker can store, or None. The Agent call's own input carries one of
/// these so the timeline card can paint the subagent name with it; anything else is not a colour this
/// build paints and falls back to the name hash.
pub fn color_name(v: &str) -> Option<&'static str> {
    let n = v.trim();
    COLORS.iter().copied().find(|c| c.eq_ignore_ascii_case(n))
}

const PERMS: &[&str] = &[
    "acceptEdits",
    "auto",
    "bypassPermissions",
    "default",
    "dontAsk",
    "plan",
];

pub fn state_id(name: &str, scope: &str, source: &str) -> String {
    format!("{}:{}:{}", source, scope, name.trim().to_lowercase())
}

#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Agent(Value),
    Diagnostic { code: &'static str, message: String },
}

fn tool_specs(v: &Value) -> Option<Vec<String>> {
    match v {
        Value::Array(_) => {
            let l: Vec<String> = v
                .as_array()?
                .iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            (!l.is_empty()).then_some(l)
        }
        Value::String(s) => {
            let (mut out, mut cur, mut depth) = (vec![], String::new(), 0i32);
            for c in s.chars() {
                if c == '(' {
                    depth += 1;
                }
                if c == ')' {
                    depth = (depth - 1).max(0);
                }
                if depth == 0 && (c == ',' || c.is_whitespace()) {
                    if !cur.trim().is_empty() {
                        out.push(cur.trim().to_string());
                    }
                    cur.clear();
                    continue;
                }
                cur.push(c);
            }
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
            }
            (!out.is_empty()).then_some(out)
        }
        _ => None,
    }
}

pub fn parse_subagent(content: &str, path: &str, scope: &str) -> Parsed {
    let (fm, body) = frontmatter::split(content);
    let Some(fm) = fm else {
        return Parsed::Diagnostic {
            code: "agent_missing_frontmatter",
            message: format!("Agent Markdown must include frontmatter: {path}"),
        };
    };
    let m = frontmatter::parse_loose(&fm);
    let missing = |f: &str| Parsed::Diagnostic {
        code: "agent_missing_required_frontmatter",
        message: format!("Agent frontmatter must include {f}: {path}"),
    };
    let Some(name) = get_str(&m, "name") else {
        return missing("name");
    };
    let Some(description) = get_str(&m, "description") else {
        return missing("description");
    };
    let source = if scope == "built-in" {
        "built-in"
    } else {
        "user"
    };
    let mut a = Map::new();
    a.insert("id".into(), json!(state_id(&name, scope, source)));
    a.insert("name".into(), json!(name));
    a.insert(
        "description".into(),
        json!(description.replace("\\n", "\n")),
    );
    a.insert("systemPrompt".into(), json!(body.trim()));
    if let Some(c) = get_str(&m, "color").filter(|c| COLORS.contains(&c.as_str())) {
        a.insert("color".into(), json!(c));
    }
    if let Some(model) = m.get("model").cloned() {
        a.insert("model".into(), model);
    }
    if let Some(t) = m.get("tools").and_then(tool_specs) {
        a.insert("tools".into(), json!(t));
    }
    if let Some(t) = m.get("disallowedTools").and_then(tool_specs) {
        a.insert("disallowedTools".into(), json!(t));
    }
    if let Some(s) = get_list(&m, "skills") {
        a.insert("skills".into(), json!(s));
    }
    if let Some(p) = get_str(&m, "permissionMode").filter(|p| PERMS.contains(&p.as_str())) {
        a.insert("permissionMode".into(), json!(p));
    }
    let turns = match m.get("maxTurns") {
        Some(Value::Number(n)) => n.as_u64(),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    };
    if let Some(t) = turns.filter(|t| *t > 0) {
        a.insert("maxTurns".into(), json!(t));
    }
    if let Some(b) = get_bool(&m, "background") {
        a.insert("background".into(), json!(b));
    }
    if let Some(b) = get_bool(&m, "injectAgentsMd") {
        a.insert("injectAgentsMd".into(), json!(b));
    }
    a.insert("path".into(), json!(path));
    a.insert("scope".into(), json!(scope));
    a.insert("source".into(), json!(source));
    a.insert("enabled".into(), json!(true));
    a.insert("readOnly".into(), json!(scope == "built-in"));
    Parsed::Agent(Value::Object(a))
}

fn yaml_safe(v: &str) -> bool {
    if v.is_empty() || v.trim() != v {
        return false;
    }
    let l = v.to_lowercase();
    if matches!(l.as_str(), "true" | "false" | "null" | "~") {
        return false;
    }
    if v.parse::<f64>().is_ok() {
        return false;
    }
    let first = v.chars().next().unwrap_or(' ');
    if "*?:,[]{}&!|>'\"%@`-".contains(first) {
        return false;
    }
    if v.contains('#') || v.contains(": ") || v.contains(":\t") {
        return false;
    }
    let mut cs = v.chars();
    let f = cs.next().unwrap_or(' ');
    (f.is_ascii_alphanumeric() || "_./@*".contains(f))
        && cs.all(|c| c.is_ascii_alphanumeric() || "_./@*()- \t".contains(c))
}

fn esc(v: &str) -> String {
    v.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}
fn scalar(v: &str) -> String {
    if yaml_safe(v) {
        v.to_string()
    } else {
        format!("\"{}\"", esc(v))
    }
}

/// Serialize a profile (camelCase JSON as produced by `parse_subagent`) back to markdown.
pub fn serialize_subagent(c: &Value) -> String {
    let s = |k: &str| c.get(k).and_then(|v| v.as_str()).unwrap_or("");
    let mut l = vec![
        format!("name: \"{}\"", esc(s("name"))),
        format!("description: \"{}\"", esc(s("description"))),
    ];
    if !s("color").is_empty() {
        l.push(format!("color: {}", scalar(s("color"))));
    }
    if let Some(m) = c.get("model").and_then(|v| v.as_str()) {
        l.push(format!("model: {}", scalar(m)));
    }
    for k in ["tools", "disallowedTools", "skills"] {
        if let Some(a) = c
            .get(k)
            .and_then(|v| v.as_array())
            .filter(|a| !a.is_empty())
        {
            l.push(format!("{k}:"));
            for i in a {
                l.push(format!("  - {}", scalar(i.as_str().unwrap_or(""))));
            }
        }
    }
    if !s("permissionMode").is_empty() {
        l.push(format!("permissionMode: {}", scalar(s("permissionMode"))));
    }
    if let Some(t) = c.get("maxTurns").and_then(|v| v.as_u64()) {
        l.push(format!("maxTurns: {t}"));
    }
    for k in ["background", "injectAgentsMd"] {
        if let Some(b) = c.get(k).and_then(|v| v.as_bool()) {
            l.push(format!("{k}: {b}"));
        }
    }
    let body = s("systemPrompt").trim();
    format!(
        "---\n{}\n---\n{}",
        l.join("\n"),
        if body.is_empty() {
            "\n".to_string()
        } else {
            format!("\n{body}\n")
        }
    )
}

pub fn list_agents(dir: &Path, scope: &str) -> (Vec<Value>, Vec<Value>) {
    let (mut agents, mut diags) = (vec![], vec![]);
    let Ok(rd) = fs::read_dir(dir) else {
        return (agents, diags);
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    for p in files {
        let Ok(t) = fs::read_to_string(&p) else {
            continue;
        };
        match parse_subagent(&t, &p.to_string_lossy(), scope) {
            Parsed::Agent(a) => agents.push(a),
            Parsed::Diagnostic { code, message } => {
                diags.push(json!({"code": code, "message": message, "path": p.to_string_lossy()}))
            }
        }
    }
    (agents, diags)
}

/// `{storage}/v2/agents-state.json`: disabled ids and model overrides.
pub fn state_file(storage_root: &Path) -> PathBuf {
    storage_root.join("v2").join("agents-state.json")
}

pub fn read_state(storage_root: &Path) -> Value {
    fs::read_to_string(state_file(storage_root)).ok().and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_else(|| json!({"disabledAgentIds": [], "builtInModelSelectionOverrides": {}, "pluginAgentModelSelectionOverrides": {}}))
}

pub fn set_enabled(storage_root: &Path, agent_id: &str, enabled: bool) -> std::io::Result<()> {
    let mut st = read_state(storage_root);
    let mut ids: Vec<String> = st["disabledAgentIds"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();
    ids.retain(|i| i != agent_id);
    if !enabled {
        ids.push(agent_id.to_string());
    }
    ids.sort();
    st["disabledAgentIds"] = json!(ids);
    write_state(storage_root, &st)
}

/// modelSelectionSchema: strict {providerId, modelId, options?: {reasoningLevel?}}.
/// Mirrors normalizeSubagentModelSelection + parsePluginSubagentModelSelectionOverrides' check.
pub fn normalize_model_selection(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let provider = o.get("providerId")?.as_str()?.trim();
    let model = o.get("modelId")?.as_str()?.trim();
    if provider.is_empty() || model.is_empty() {
        return None;
    }
    let mut out = Map::new();
    out.insert("providerId".into(), json!(provider));
    out.insert("modelId".into(), json!(model));
    if let Some(opts) = o.get("options") {
        let oo = opts.as_object()?;
        if let Some(rl) = oo.get("reasoningLevel") {
            let rl = rl.as_str()?.trim();
            if rl.is_empty() {
                return None;
            }
            out.insert("options".into(), json!({"reasoningLevel": rl}));
        }
    }
    Some(Value::Object(out))
}

/// The two built-in agents with any structured model-selection overrides applied
/// (createBuiltInAgents). Legacy double-map override fields are never restored.
pub fn create_built_in_agents(state: &Value) -> Vec<Value> {
    let overrides = state.get("builtInModelSelectionOverrides").cloned().unwrap_or(json!({}));
    let built = |name: &str, description: &str, color: &str, inject: bool, tools: Value| {
        let mut a = Map::new();
        a.insert("id".into(), json!(state_id(name, "built-in", "built-in")));
        a.insert("name".into(), json!(name));
        a.insert("description".into(), json!(description));
        a.insert("color".into(), json!(color));
        a.insert("injectAgentsMd".into(), json!(inject));
        a.insert("systemPrompt".into(), json!(""));
        a.insert("tools".into(), tools);
        a.insert("path".into(), json!(format!("built-in:{name}")));
        a.insert("scope".into(), json!("built-in"));
        a.insert("source".into(), json!("built-in"));
        a.insert("enabled".into(), json!(true));
        a.insert("readOnly".into(), json!(true));
        if let Some(sel) = overrides.get(name).and_then(normalize_model_selection) {
            a.insert("modelSelection".into(), sel.clone());
            a.insert("modelSelectionOverride".into(), sel);
        }
        Value::Object(a)
    };
    vec![
        built(
            "general-purpose",
            "General-purpose agent for researching complex questions, searching for code, and executing multi-step tasks. When you are searching for a keyword or file and are not confident that you will find the right match in the first few tries use this agent to perform the search for you.",
            "blue",
            true,
            json!(["*"]),
        ),
        built(
            "Explore",
            "Read-only search agent for broad fan-out searches - when answering means sweeping many files, directories, or naming conventions and you only need the conclusion, not the file dumps. It reads excerpts rather than whole files, so it locates code; it doesn't review or audit it. Specify search breadth: \"medium\" for moderate exploration, \"very thorough\" for multiple locations and naming conventions.",
            "cyan",
            false,
            json!(["Bash", "Glob", "Grep", "Read", "WebFetch", "WebSearch", "TodoWrite"]),
        ),
    ]
}

/// Tools every subagent loses: it has no plan-approval surface of its own, so exposing the plan
/// tools would park the parent turn on a confirmation nobody can give (tool-policy.ts
/// SUBAGENT_CHILD_FORCED_DISALLOWED_TOOLS).
const SUBAGENT_FORCED_DISALLOWED: [&str; 2] = ["EnterPlanMode", "ExitPlanMode"];

/// One `disallowedTools` rule -> the tool name it names (`tool-visibility.ts` `getToolRuleName`):
/// the text before a `(spec)` suffix, with the one alias the reference knows (`web_search`).
fn tool_rule_name(rule: &str) -> String {
    let t = rule.trim();
    let name = t.split('(').next().unwrap_or(t).trim();
    if name == "web_search" { "WebSearch".to_string() } else { name.to_string() }
}

/// The blocked-name set, including the Agent/Task pair: `Task` is the Claude-Code-compatible alias of
/// `Agent` in this contract, so a profile that disallows one must not advertise the other - the listing
/// would otherwise name a tool the profile meant to hide (permission-shaped, not cosmetic). The
/// reference has no such alias; this only ever hides more.
fn disallowed_names(v: Option<&Value>) -> Vec<String> {
    let mut out: Vec<String> = v
        .and_then(Value::as_array)
        .map(|rules| rules.iter().filter_map(Value::as_str).map(tool_rule_name).collect())
        .unwrap_or_default();
    if out.iter().any(|n| n == "Agent" || n == "Task") {
        out.push("Agent".into());
        out.push("Task".into());
    }
    out
}

/// The model-facing agent listing (`formatAgentProfilesForPrompt` in subagent/profile.ts, the
/// initial `agent_listing_delta` body): one `- name: description (Tools: a, b)` line per ENABLED
/// profile, sorted by name as the reference sorts its initial attachment. `None` when nothing is
/// enabled, so the caller can skip the reminder instead of sending an empty heading.
pub fn agent_listing_block(agents: &[Value]) -> Option<String> {
    let mut active: Vec<&Value> = agents
        .iter()
        .filter(|a| a.get("enabled").and_then(Value::as_bool).unwrap_or(true))
        .collect();
    // Plain name order, not localeCompare: no ICU here, and every built-in name is ASCII. A
    // non-ASCII user name could order differently than the reference - accepted.
    active.sort_by_key(|a| a["name"].as_str().unwrap_or("").to_string());
    let lines: Vec<String> = active
        .iter()
        .filter_map(|a| {
            let name = a["name"].as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let description = a["description"].as_str().unwrap_or("").trim();
            let mut line = format!("- {name}: {description}");
            if let Some(tools) = a.get("tools").and_then(Value::as_array) {
                let blocked = disallowed_names(a.get("disallowedTools"));
                let names: Vec<&str> = tools
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|t| {
                        let n = tool_rule_name(t);
                        !SUBAGENT_FORCED_DISALLOWED.contains(&n.as_str()) && !blocked.iter().any(|b| *b == n)
                    })
                    .collect();
                // no tool list at all -> no parenthetical (reference: `toolText ? ... : ""`)
                if !names.is_empty() {
                    line.push_str(&format!(" (Tools: {})", names.join(", ")));
                }
            }
            Some(line)
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "Available agent types and the tools they have access to:\n{}",
        lines.join("\n")
    ))
}

/// `.md`/`.markdown` paths under root, first level only unless `recursive`
/// (collectAgentMarkdownPaths; plugin roots recurse).
pub fn collect_agent_md_paths(root: &Path, recursive: bool) -> Vec<PathBuf> {
    let mut out = vec![];
    let Ok(rd) = fs::read_dir(root) else {
        return out;
    };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if recursive {
                out.extend(collect_agent_md_paths(&p, true));
            }
        } else if ft.is_file()
            && p.extension().is_some_and(|x| {
                x.to_string_lossy().eq_ignore_ascii_case("md")
                    || x.to_string_lossy().eq_ignore_ascii_case("markdown")
            })
        {
            out.push(p);
        }
    }
    out.sort();
    out
}

/// Plugin-file model selection is only a default; a stored override replaces it whole
/// (applyPluginAgentOverrides).
pub fn apply_plugin_agent_overrides(agent: &mut Value, state: &Value) {
    let id = agent.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let o = agent.as_object_mut().unwrap();
    if let Some(ms) = o.get("modelSelection").cloned() {
        o.insert("defaultModelSelection".into(), ms);
    }
    if let Some(sel) = state
        .get("pluginAgentModelSelectionOverrides")
        .and_then(|m| m.get(&id))
        .and_then(normalize_model_selection)
    {
        o.insert("modelSelection".into(), sel.clone());
        o.insert("modelSelectionOverride".into(), sel);
    }
}

/// Discover agents contributed by enabled plugins (discoverPluginAgents): names are
/// `pluginName:agentName` with `plugin:` ids, readOnly, source "plugin". Unambiguous,
/// unreserved bare names also get a runtime alias; conflicts/duplicates raise
/// `agent_ambiguous_name` diagnostics. Returns (profiles, runtime_agents, diagnostics).
pub fn discover_plugin_agents(
    home: &Path,
    state: &Value,
    reserved: &HashSet<String>,
) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let config = plugins::read_plugin_config(home);
    let mut parsed: Vec<(Value, String, String)> = vec![];
    let mut diags = vec![];
    for rec in plugins::enabled_plugin_roots(home, &config) {
        for root in rec.agent_roots() {
            for path in collect_agent_md_paths(&root, true) {
                let Ok(md) = fs::read_to_string(&path) else {
                    diags.push(json!({"code": "agent_read_failed",
                        "message": format!("Failed to read plugin agent Markdown: {}", path.display()),
                        "path": path.to_string_lossy()}));
                    continue;
                };
                // Hub plugin records are user-scope installs (original workspace-scope
                // records carry projectPath, which the hub layout does not produce).
                match parse_subagent(&md, &path.to_string_lossy(), "user") {
                    Parsed::Diagnostic { code, message } => diags.push(
                        json!({"code": code, "message": message, "path": path.to_string_lossy()}),
                    ),
                    Parsed::Agent(mut a) => {
                        let bare = a["name"].as_str().unwrap_or("").to_string();
                        let o = a.as_object_mut().unwrap();
                        o.insert("id".into(), json!(plugin_state_id(&rec.plugin_id, &bare)));
                        o.insert("name".into(), json!(format!("{}:{}", rec.name, bare)));
                        o.insert("readOnly".into(), json!(true));
                        o.insert("source".into(), json!("plugin"));
                        o.insert("pluginId".into(), json!(rec.plugin_id));
                        o.insert("pluginName".into(), json!(rec.name));
                        apply_plugin_agent_overrides(&mut a, state);
                        parsed.push((a, bare, rec.name.clone()));
                    }
                }
            }
        }
    }
    let mut reserved_all: HashSet<String> = BUILT_IN_AGENT_NAMES.iter().map(|s| s.to_string()).collect();
    reserved_all.extend(reserved.iter().cloned());
    let mut counts: HashMap<String, usize> = HashMap::new();
    for (_, bare, _) in &parsed {
        *counts.entry(bare.clone()).or_insert(0) += 1;
    }
    let (mut profiles, mut runtime) = (vec![], vec![]);
    for (agent, bare, pname) in parsed {
        profiles.push(agent.clone());
        runtime.push(agent.clone());
        if counts.get(&bare) == Some(&1) && !reserved_all.contains(&bare) {
            let mut alias = agent.as_object().unwrap().clone();
            let aid = alias["id"].as_str().unwrap_or("").to_string();
            alias.insert("id".into(), json!(plugin_state_id(&format!("{aid}:alias"), &bare)));
            alias.insert("name".into(), json!(bare));
            runtime.push(Value::Object(alias));
        } else if reserved_all.contains(&bare) {
            diags.push(json!({"code": "agent_ambiguous_name",
                "message": format!("Plugin agent bare name conflicts with an existing profile; use {pname}:{bare}"),
                "path": agent["path"]}));
        } else {
            diags.push(json!({"code": "agent_ambiguous_name",
                "message": format!("Plugin agent bare name is ambiguous; use {pname}:{bare}"),
                "path": agent["path"]}));
        }
    }
    (profiles, runtime, diags)
}

/// enabled = scope=="user" ? !disabled : true (attachEnabledState).
pub fn attach_enabled_state(agents: Vec<Value>, state: &Value) -> Vec<Value> {
    let disabled: HashSet<String> = state["disabledAgentIds"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    agents
        .into_iter()
        .map(|mut a| {
            let enabled = a["scope"].as_str() != Some("user")
                || !disabled.contains(a["id"].as_str().unwrap_or(""));
            a.as_object_mut().unwrap().insert("enabled".into(), json!(enabled));
            a
        })
        .collect()
}

/// Later entries win by name, first-seen order kept (applyRuntimePrecedence).
pub fn apply_runtime_precedence(agents: Vec<Value>) -> Vec<Value> {
    let mut order: Vec<String> = vec![];
    let mut by_name: HashMap<String, Value> = HashMap::new();
    for a in agents {
        let name = a["name"].as_str().unwrap_or("").to_string();
        if !by_name.contains_key(&name) {
            order.push(name.clone());
        }
        by_name.insert(name, a);
    }
    order.into_iter().filter_map(|n| by_name.remove(&n)).collect()
}

/// Persist the whole agents-state file (writeAgentStateFile).
pub fn write_state(storage_root: &Path, state: &Value) -> std::io::Result<()> {
    let f = state_file(storage_root);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(f, serde_json::to_vec_pretty(state)?)
}
