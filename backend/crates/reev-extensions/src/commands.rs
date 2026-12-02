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

pub fn list_commands(dir: &Path, disabled: &HashSet<String>) -> Vec<Value> {
    let Ok(rd) = fs::read_dir(dir) else {
        return vec![];
    };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")))
        .collect();
    files.sort();
    files
        .iter()
        .filter_map(|p| {
            let c = parse_command_file(&fs::read_to_string(p).ok()?, &p.to_string_lossy())?;
            Some(json!({"name": c.name, "prompt": c.prompt, "description": c.description,
                "argumentHint": c.argument_hint, "filePath": c.file_path, "enabled": !disabled.contains(&c.name)}))
        })
        .collect()
}
