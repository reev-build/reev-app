//! Claude Code compatibility: CLAUDE.md discovery with @imports, `.claude/*` roots, flag aliases, session import.
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// Instruction files for a workspace, outermost first: `~/.claude/CLAUDE.md`, then each ancestor's
/// `CLAUDE.md` / `.claude/CLAUDE.md` / `AGENTS.md` down to the workspace, then `CLAUDE.local.md`.
pub fn instruction_files(home: &Path, workspace: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let g = home.join(".claude").join("CLAUDE.md");
    if g.is_file() { out.push(g) }
    let mut chain: Vec<PathBuf> = workspace.ancestors().take_while(|a| *a != home.parent().unwrap_or(Path::new("/")) || *a == workspace).map(Path::to_path_buf).collect();
    chain.reverse();
    for dir in chain {
        for n in ["CLAUDE.md", ".claude/CLAUDE.md", "AGENTS.md", "CLAUDE.local.md"] {
            let p = dir.join(n);
            if p.is_file() && !out.contains(&p) { out.push(p) }
        }
    }
    out
}

/// Expand `@path` import lines (max depth 5, cycle-safe). Paths are relative to the importing file; `~/` is the home dir.
pub fn expand_imports(file: &Path, home: &Path) -> String {
    fn go(file: &Path, home: &Path, depth: usize, seen: &mut Vec<PathBuf>) -> String {
        let canon = fs::canonicalize(file).unwrap_or(file.to_path_buf());
        if depth > 5 || seen.contains(&canon) { return String::new() }
        seen.push(canon);
        let Ok(text) = fs::read_to_string(file) else { return String::new() };
        let mut out = vec![];
        let mut fence = false;
        for line in text.lines() {
            if line.trim_start().starts_with("```") { fence = !fence }
            let t = line.trim();
            if !fence && t.starts_with('@') && t.len() > 1 && !t[1..].contains(char::is_whitespace) {
                let rel = &t[1..];
                let p = if let Some(r) = rel.strip_prefix("~/") { home.join(r) } else { file.parent().unwrap_or(Path::new(".")).join(rel) };
                if p.is_file() { out.push(go(&p, home, depth + 1, seen)); continue }
            }
            out.push(line.to_string());
        }
        out.join("\n")
    }
    go(file, home, 0, &mut vec![])
}

/// Extra roots Claude Code users already have, merged into discovery.
pub fn claude_roots(home: &Path, ws: Option<&Path>) -> Value {
    let mut skills = vec![home.join(".claude/skills")];
    let mut agents = vec![home.join(".claude/agents")];
    let mut commands = vec![home.join(".claude/commands")];
    if let Some(w) = ws { skills.push(w.join(".claude/skills")); agents.push(w.join(".claude/agents")); commands.push(w.join(".claude/commands")); }
    let s = |v: Vec<PathBuf>| v.into_iter().filter(|p| p.is_dir()).map(|p| p.to_string_lossy().to_string()).collect::<Vec<_>>();
    json!({"skills": s(skills), "agents": s(agents), "commands": s(commands)})
}

/// Map Claude Code CLI flags to our option names. Unknown flags are returned as-is (never dropped).
pub fn alias_flag(flag: &str) -> &str {
    match flag {
        "--dangerously-skip-permissions" => "--mode=yolo",
        "--permission-mode" => "--mode",
        "--allowedTools" | "--allowed-tools" => "--allow-tools",
        "--disallowedTools" | "--disallowed-tools" => "--deny-tools",
        "--append-system-prompt" => "--system-prompt-append",
        "--model" | "-m" => "--model",
        "-p" | "--print" => "--print",
        "--resume" | "-r" => "--resume",
        "--continue" | "-c" => "--continue",
        "--mcp-config" => "--mcp-config",
        other => other,
    }
}

/// Import a Claude Code session JSONL into `{role, text}` messages (user/assistant text only; tool blocks summarized).
pub fn import_session_jsonl(jsonl: &str) -> Value {
    let mut msgs = vec![];
    let mut skipped = 0;
    for line in jsonl.lines().filter(|l| !l.trim().is_empty()) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { skipped += 1; continue };
        let role = v.get("type").and_then(|t| t.as_str()).or_else(|| v.pointer("/message/role").and_then(|r| r.as_str())).unwrap_or("");
        if role != "user" && role != "assistant" { continue }
        let c = v.pointer("/message/content").or_else(|| v.get("content"));
        let text = match c {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Array(a)) => a.iter().filter_map(|b| match b.get("type").and_then(|t| t.as_str()) {
                Some("text") => b.get("text").and_then(|t| t.as_str()).map(String::from),
                Some("tool_use") => Some(format!("[tool: {}]", b.get("name").and_then(|n| n.as_str()).unwrap_or("?"))),
                Some("tool_result") => Some("[tool result]".to_string()),
                _ => None,
            }).collect::<Vec<_>>().join("\n"),
            _ => String::new(),
        };
        if text.trim().is_empty() { continue }
        msgs.push(json!({"role": role, "text": text, "ts": v.get("timestamp").cloned().unwrap_or(Value::Null)}));
    }
    json!({"messages": msgs, "skippedLines": skipped})
}
