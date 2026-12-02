//! Slash palette source: built-ins + workspace/user/plugin commands + skills, with source marks and shadowing.
//! Precedence (highest first): builtin > workspace > user > plugin > skill. Built-ins can never be shadowed by
//! repo-supplied content. Repo-supplied entries are flagged `untrusted` and must not grant permissions:
//! `allowedTools`/`disallowedTools` frontmatter grants pass through only on trusted sources (builtin, user,
//! plugin, runtime); on untrusted (workspace/repo) entries they are moved to `ignoredGrants` for audit, so the
//! engine's tools_pinned applies grants from trusted entries only.
use serde_json::{json, Value};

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
