//! Project instructions (AGENTS.md / CLAUDE.md): load order, active files, token estimate, hash-safe save,
//! and a combined hash so a session can tell "project instructions changed". Repo files are untrusted data.
use crate::{compat, mcp::write_text_atomic};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::{Path, PathBuf}};

pub fn sha(s: &str) -> String { Sha256::digest(s.as_bytes()).iter().map(|b| format!("{b:02x}")).collect() }
pub fn tokens(s: &str) -> usize { s.chars().count().div_ceil(4) }

/// Candidate files in load order. `storage` is ~/.zcode (global AGENTS.md first).
pub fn load_order(home: &Path, storage: &Path, ws: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let g = storage.join("AGENTS.md");
    if g.is_file() { out.push(g) }
    out.extend(compat::instruction_files(home, ws));
    crate::instructions_ext::finalize_order(out, ws)
}

/// Files a save may target: the load-order files plus `<ws>/AGENTS.md` and `<ws>/CLAUDE.md` (create).
pub fn writable_targets(home: &Path, storage: &Path, ws: &Path) -> Vec<PathBuf> {
    let mut v = load_order(home, storage, ws);
    for p in [ws.join("AGENTS.md"), ws.join("CLAUDE.md"), storage.join("AGENTS.md")] { if !v.contains(&p) { v.push(p) } }
    v
}

fn scope(p: &Path, home: &Path, storage: &Path, ws: &Path) -> &'static str {
    if p.starts_with(storage) || p.starts_with(home.join(".claude")) { "user" } else if p.starts_with(ws) { "workspace" } else { "ancestor" }
}

pub fn load(home: &Path, storage: &Path, ws: &Path) -> Value {
    let files: Vec<Value> = load_order(home, storage, ws).iter().map(|p| {
        let raw = fs::read_to_string(p).unwrap_or_default();
        let expanded = compat::expand_imports(p, home);
        json!({"path": p.to_string_lossy(), "scope": scope(p, home, storage, ws), "sha256": sha(&raw), "content": raw, "expandedTokens": tokens(&expanded), "tokens": tokens(&raw),
               "hasImports": raw.lines().any(|l| l.trim().starts_with('@') && l.trim().len() > 1)})
    }).collect();
    let combined = combined_hash(home, storage, ws);
    let total: usize = files.iter().map(|f| f["expandedTokens"].as_u64().unwrap_or(0) as usize).sum();
    json!({"files": files, "combinedHash": combined, "totalTokens": total})
}

/// Hash over (path, expanded content) of every active file. Changes when any file or imported file changes.
pub fn combined_hash(home: &Path, storage: &Path, ws: &Path) -> String {
    let mut s = String::new();
    for p in load_order(home, storage, ws) { s.push_str(&p.to_string_lossy()); s.push('\0'); s.push_str(&compat::expand_imports(&p, home)); s.push('\0'); }
    sha(&s)
}

const SECRET_HINTS: &[&str] = &["sk-", "AKIA", "ghp_", "gho_", "xoxb-", "-----BEGIN", "password=", "password:", "api_key", "apikey", "secret="];
pub fn looks_secret(s: &str) -> bool { let l = s.to_lowercase(); SECRET_HINTS.iter().any(|h| l.contains(&h.to_lowercase())) }

/// Hash-safe save: `expected` is the sha256 the editor loaded (None = file must not exist). Returns {sha256, added, removed}.
pub fn save(path: &Path, content: &str, expected: Option<&str>) -> Result<Value, String> {
    let cur = fs::read_to_string(path).ok();
    match (&cur, expected) {
        (Some(c), Some(e)) if sha(c) == e => {}
        (None, None) => {}
        _ => return Err("conflict: file changed on disk since it was loaded".into()),
    }
    if content.len() > 256 * 1024 { return Err("file too large (max 256 KiB)".into()) }
    if let Some(p) = path.parent() { fs::create_dir_all(p).map_err(|e| e.to_string())?; }
    write_text_atomic(path, content).map_err(|e| e.to_string())?;
    let old: Vec<&str> = cur.as_deref().unwrap_or("").lines().collect();
    let new: Vec<&str> = content.lines().collect();
    let added = new.iter().filter(|l| !old.contains(l)).count();
    let removed = old.iter().filter(|l| !new.contains(l)).count();
    Ok(json!({"sha256": sha(content), "added": added, "removed": removed, "tokens": tokens(content)}))
}

/// "Add this rule": append a bullet under `## Rules` (created if missing). Refuses secrets and multi-line rules.
pub fn append_rule(path: &Path, rule: &str, expected: Option<&str>) -> Result<Value, String> {
    let rule = rule.trim();
    if rule.is_empty() || rule.contains('\n') || rule.len() > 400 { return Err("rule must be one non-empty line (max 400 chars)".into()) }
    if looks_secret(rule) { return Err("rule looks like it contains a secret; not saved".into()) }
    let cur = fs::read_to_string(path).unwrap_or_default();
    let bullet = format!("- {rule}");
    if cur.lines().any(|l| l.trim() == bullet) { return Ok(json!({"sha256": sha(&cur), "added": 0, "removed": 0, "tokens": tokens(&cur), "duplicate": true})) }
    let out = if let Some(i) = cur.lines().position(|l| l.trim().eq_ignore_ascii_case("## rules")) {
        let mut lines: Vec<&str> = cur.lines().collect();
        let mut j = i + 1;
        while j < lines.len() && !lines[j].starts_with('#') { j += 1; }
        while j > i + 1 && lines[j - 1].trim().is_empty() { j -= 1; }
        lines.insert(j, &bullet);
        format!("{}\n", lines.join("\n"))
    } else {
        let sep = if cur.is_empty() || cur.ends_with("\n\n") { "" } else if cur.ends_with('\n') { "\n" } else { "\n\n" };
        format!("{cur}{sep}## Rules\n{bullet}\n")
    };
    save(path, &out, expected)
}
