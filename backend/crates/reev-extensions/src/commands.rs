//! Slash-command markdown files. Mirrors commandFileParser.ts.
use crate::frontmatter::split_lines_fm;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCommand {
    pub name: String,
    pub prompt: String,
    pub content: String,
    pub file_path: String,
    pub description: Option<String>,
    pub argument_hint: Option<String>,
    /// Claude Code command frontmatter grants (`allowed-tools` / `disallowed-tools`).
    /// Trust filtering happens in slash::merge: workspace entries are untrusted and
    /// their grants are never effective there.
    pub allowed_tools: Option<Vec<String>>,
    pub disallowed_tools: Option<Vec<String>>,
}

/// `parseToolSpecList` string form: comma/whitespace separated, paren-aware so
/// `Bash(git:*)` stays one spec (same semantics as subagents.rs `tool_specs`).
pub fn tool_spec_split(s: &str) -> Vec<String> {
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
    out
}

fn key_of(line: &str) -> Option<String> {
    if line.starts_with(' ') || line.starts_with('\t') {
        return None;
    }
    let t = line.trim();
    let i = t.find(':')?;
    let k = &t[..i];
    (!k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    .then(|| k.to_lowercase())
}

fn multiline(lines: &[String], target: &str) -> Option<String> {
    let (mut got, mut collecting) = (vec![], false);
    for l in lines {
        if let Some(k) = key_of(l) {
            if collecting {
                break;
            }
            if k == target {
                collecting = true;
                let v = l.split_once(':').map_or("", |x| x.1).trim();
                if !v.is_empty() {
                    got.push(v.to_string());
                }
            }
            continue;
        }
        if collecting && (l.starts_with(' ') || l.starts_with('\t')) {
            got.push(l.trim().to_string());
        }
    }
    let v = got.join(" ").trim().to_string();
    (!v.is_empty()).then_some(v)
}

pub fn parse_command_file(content: &str, file_path: &str) -> Option<ParsedCommand> {
    let (fm, body) = split_lines_fm(content);
    let base = file_path.rsplit(['/', '\\']).next().unwrap_or("");
    let stem = if base.to_lowercase().ends_with(".md") {
        &base[..base.len() - 3]
    } else {
        base
    };
    Some(ParsedCommand {
        name: format!("/{stem}"),
        prompt: body.join("\n").trim().to_string(),
        content: body.join("\n"),
        file_path: file_path.to_string(),
        description: multiline(&fm, "description"),
        argument_hint: multiline(&fm, "argument-hint"),
        allowed_tools: multiline(&fm, "allowed-tools").map(|s| tool_spec_split(&s)).filter(|l| !l.is_empty()),
        disallowed_tools: multiline(&fm, "disallowed-tools").map(|s| tool_spec_split(&s)).filter(|l| !l.is_empty()),
    })
}

pub fn generate_command_file(
    prompt: &str,
    description: Option<&str>,
    argument_hint: Option<&str>,
    existing: Option<&str>,
) -> String {
    let (fm, _) = split_lines_fm(existing.unwrap_or(""));
    let mut keep = vec![];
    let mut skip = false;
    for l in fm {
        if let Some(k) = key_of(&l) {
            skip = k == "description" || k == "argument-hint";
        }
        if !skip {
            keep.push(l);
        }
    }
    if let Some(d) = description.map(str::trim).filter(|s| !s.is_empty()) {
        keep.push(format!("description: {d}"));
    }
    if let Some(h) = argument_hint.map(str::trim).filter(|s| !s.is_empty()) {
        keep.push(format!("argument-hint: {h}"));
    }
    if keep.is_empty() {
        prompt.to_string()
    } else {
        format!("---\n{}\n---\n\n{}", keep.join("\n"), prompt)
    }
}

/// Every command file under `dir`, recursively: subdirectories are walked, entries whose name starts
/// with "." are skipped, and the extension match is case-insensitive. Mirrors
/// discoverPluginCommandsRecursive (reference packages/services/src/commands/commandsService.ts:801), which both the plugin source and
/// the user/project source go through. The flat read this replaces could not see
/// `<root>/commands/ops/restart.md`, so a nested command was drawn by the UI and loaded by nothing.
fn command_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(ft) = e.file_type() else {
            continue;
        };
        let p = e.path();
        if ft.is_dir() {
            command_files(&p, out);
        } else if ft.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")) {
            out.push(p);
        }
    }
}

pub fn list_commands(dir: &Path, disabled: &HashSet<String>) -> Vec<Value> {
    let mut files: Vec<PathBuf> = vec![];
    command_files(dir, &mut files);
    files.sort();
    files
        .iter()
        .filter_map(|p| {
            let c = parse_command_file(&fs::read_to_string(p).ok()?, &p.to_string_lossy())?;
            let mut o = json!({"name": c.name, "prompt": c.prompt, "description": c.description,
                "argumentHint": c.argument_hint, "filePath": c.file_path, "enabled": !disabled.contains(&c.name)});
            if let Some(t) = c.allowed_tools {
                o["allowedTools"] = json!(t);
            }
            if let Some(t) = c.disallowed_tools {
                o["disallowedTools"] = json!(t);
            }
            Some(o)
        })
        .collect()
}
