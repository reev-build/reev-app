//! Subagent markdown profiles + disabled/override state. Mirrors subagentMarkdown.ts / subagentStorage.ts.
use crate::frontmatter::{self, get_bool, get_list, get_str};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

const COLORS: &[&str] = &[
    "red", "blue", "green", "yellow", "purple", "orange", "pink", "cyan",
];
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
    st["disabledAgentIds"] = json!(ids);
    let f = state_file(storage_root);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    fs::write(f, serde_json::to_vec_pretty(&st)?)
}
