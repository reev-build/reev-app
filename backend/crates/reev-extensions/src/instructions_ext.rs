//! Project-instruction discovery extras on top of `compat::instruction_files`:
//! * `AGENTS.override.md` (replaces `AGENTS.md` in the same directory),
//! * `.claude/rules/**/*.md` (unconditional rules load eagerly; rules with a `paths:` frontmatter
//!   list load lazily when the agent touches a matching file),
//! * nested-subdirectory discovery: when the agent touches `<ws>/a/b/file.rs`, the instruction files
//!   in `<ws>/a` and `<ws>/a/b` that are not loaded yet are returned (once),
//! * a size budget for injected instructions (nearest files win, truncation is explicit).
//! All repo files are untrusted data; this module only decides which files and how much text.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Default budgets (tokens, chars/4 like `instructions::tokens`). A product default, easy to change.
pub const DEFAULT_TOTAL_TOKENS: usize = 12_000;
pub const DEFAULT_FILE_TOKENS: usize = 4_000;

const NAMES: [&str; 3] = ["CLAUDE.md", ".claude/CLAUDE.md", "CLAUDE.local.md"];

/// Instruction files that live directly in `dir`, in load order. `AGENTS.override.md`, when present,
/// replaces `AGENTS.md`.
pub fn dir_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    for n in &NAMES[..2] {
        let p = dir.join(n);
        if p.is_file() { out.push(p) }
    }
    let ov = dir.join("AGENTS.override.md");
    let ag = dir.join("AGENTS.md");
    if ov.is_file() { out.push(ov) } else if ag.is_file() { out.push(ag) }
    let local = dir.join(NAMES[2]);
    if local.is_file() { out.push(local) }
    out
}

/// Parse the `paths:` globs of a rule file's YAML frontmatter. `None` = unconditional rule.
pub fn rule_paths(text: &str) -> Option<Vec<String>> {
    let rest = text.strip_prefix("---")?;
    let rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'))?;
    let end = rest.find("\n---")?;
    let fm = &rest[..end];
    let mut out: Vec<String> = vec![];
    let mut in_paths = false;
    let mut found = false;
    for line in fm.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("paths:") {
            found = true;
            let v = v.trim();
            if v.is_empty() { in_paths = true; continue }
            in_paths = false;
            let v = v.trim_start_matches('[').trim_end_matches(']');
            out.extend(v.split(',').map(|s| unquote(s.trim())).filter(|s| !s.is_empty()));
        } else if in_paths {
            if let Some(item) = t.strip_prefix('-') { let s = unquote(item.trim()); if !s.is_empty() { out.push(s) } }
            else if !t.is_empty() { in_paths = false }
        }
    }
    if found { Some(out) } else { None }
}

fn unquote(s: &str) -> String { s.trim_matches(|c| c == '"' || c == '\'').to_string() }

/// Glob match with `*` (no `/`), `**` (any depth) and `?`. Paths use `/`.
pub fn glob_match(pat: &str, path: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match p.first() {
            None => s.is_empty(),
            Some(b'*') if p.get(1) == Some(&b'*') => {
                let mut rest = &p[2..];
                if rest.first() == Some(&b'/') { rest = &rest[1..] }
                (0..=s.len()).any(|i| go(rest, &s[i..]))
            }
            Some(b'*') => {
                let rest = &p[1..];
                let mut i = 0;
                loop {
                    if go(rest, &s[i..]) { return true }
                    if i >= s.len() || s[i] == b'/' { return false }
                    i += 1;
                }
            }
            Some(b'?') => !s.is_empty() && s[0] != b'/' && go(&p[1..], &s[1..]),
            Some(c) => s.first() == Some(c) && go(&p[1..], &s[1..]),
        }
    }
    go(pat.trim_start_matches("./").as_bytes(), path.as_bytes())
}

fn collect_md(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 4 { return }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() { collect_md(&p, out, depth + 1) }
        else if p.extension().and_then(|e| e.to_str()) == Some("md") { out.push(p) }
    }
}

/// All `.claude/rules/**/*.md` files under `base`, sorted by path.
pub fn rule_files(base: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    collect_md(&base.join(".claude").join("rules"), &mut v, 0);
    v
}

/// Rules that load eagerly: no `paths:` frontmatter.
pub fn unconditional_rules(base: &Path) -> Vec<PathBuf> {
    rule_files(base).into_iter().filter(|p| rule_paths(&fs::read_to_string(p).unwrap_or_default()).is_none()).collect()
}

/// Path-scoped rules under `base` whose globs match `touched` (an absolute path inside `base`).
pub fn matching_rules(base: &Path, touched: &Path) -> Vec<PathBuf> {
    let Ok(rel) = touched.strip_prefix(base) else { return vec![] };
    let rel = rel.to_string_lossy().replace('\\', "/");
    rule_files(base).into_iter().filter(|p| {
        rule_paths(&fs::read_to_string(p).unwrap_or_default()).map(|g| g.iter().any(|pat| glob_match(pat, &rel))).unwrap_or(false)
    }).collect()
}

/// Instruction files to inject lazily after the agent touched `touched`: every directory strictly below
/// `ws` down to the file's directory contributes its `dir_files`, plus path-scoped rules from `ws` that
/// match. Files in `loaded` are skipped. Touched paths outside `ws` (or with `..`) yield nothing.
pub fn nested_for_path(ws: &Path, touched: &Path, loaded: &HashSet<PathBuf>) -> Vec<PathBuf> {
    let touched = if touched.is_absolute() { touched.to_path_buf() } else { ws.join(touched) };
    if touched.components().any(|c| matches!(c, std::path::Component::ParentDir)) { return vec![] }
    let Ok(rel) = touched.strip_prefix(ws) else { return vec![] };
    let mut dirs = vec![];
    let mut cur = ws.to_path_buf();
    let comps: Vec<_> = rel.components().collect();
    let dir_len = if touched.is_dir() { comps.len() } else { comps.len().saturating_sub(1) };
    for c in &comps[..dir_len] {
        cur.push(c);
        dirs.push(cur.clone());
    }
    let mut out = vec![];
    for d in dirs { for f in dir_files(&d) { if !loaded.contains(&f) && !out.contains(&f) { out.push(f) } } }
    for r in matching_rules(ws, &touched) { if !loaded.contains(&r) && !out.contains(&r) { out.push(r) } }
    out
}

/// One file after budgeting.
#[derive(Debug, Clone, PartialEq)]
pub struct Injected { pub path: PathBuf, pub content: String, pub truncated: bool, pub dropped: bool }

fn tok(s: &str) -> usize { s.chars().count().div_ceil(4) }

const MARKER: &str = "[truncated: instruction file exceeds the size budget]\n";

fn truncate_tokens(s: &str, max_tokens: usize) -> String {
    let max_chars = max_tokens * 4;
    if s.chars().count() <= max_chars { return s.to_string() }
    let max_chars = max_chars.saturating_sub(MARKER.chars().count() + 4);
    let mut out = String::new();
    for line in s.lines() {
        if out.chars().count() + line.chars().count() + 1 > max_chars { break }
        out.push_str(line);
        out.push('\n');
    }
    if out.is_empty() { out = s.chars().take(max_chars).collect(); out.push('\n') }
    out.push_str(MARKER);
    out
}

/// Apply a per-file and total token budget. `files` is in load order (outermost first); the nearest
/// (last) files are kept first when the total budget runs out, and dropped files are reported, never silent.
pub fn apply_budget(files: &[(PathBuf, String)], total_tokens: usize, file_tokens: usize) -> Vec<Injected> {
    let mut remaining = total_tokens;
    let mut out: Vec<Injected> = Vec::with_capacity(files.len());
    for (path, text) in files.iter().rev() {
        let capped = truncate_tokens(text, file_tokens.min(remaining.max(1)));
        let t = tok(&capped);
        if remaining == 0 || t > remaining {
            out.push(Injected { path: path.clone(), content: String::new(), truncated: false, dropped: true });
            remaining = 0;
            continue;
        }
        remaining -= t;
        out.push(Injected { path: path.clone(), truncated: capped != *text, content: capped, dropped: false });
    }
    out.reverse();
    out
}

/// Eager load order used by `instructions::load_order`: `base` files (as discovered by compat) with
/// `AGENTS.override.md` replacing `AGENTS.md`, and unconditional `.claude/rules` appended after the
/// workspace's own files.
pub fn finalize_order(mut base: Vec<PathBuf>, ws: &Path) -> Vec<PathBuf> {
    let mut extra: Vec<PathBuf> = vec![];
    let mut i = 0;
    while i < base.len() {
        if base[i].file_name().and_then(|n| n.to_str()) == Some("AGENTS.md") {
            let ov = base[i].with_file_name("AGENTS.override.md");
            if ov.is_file() { base[i] = ov; }
        }
        i += 1;
    }
    // overrides for dirs that have an override but no AGENTS.md
    for d in ws.ancestors() {
        let ov = d.join("AGENTS.override.md");
        if ov.is_file() && !base.contains(&ov) { extra.push(ov) }
        if d.join(".git").exists() { break }
    }
    extra.sort();
    for p in extra {
        // place it before the dir's CLAUDE.local.md if present, else append after the dir's other files
        let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
        let pos = base.iter().rposition(|q| q.parent() == Some(dir.as_path()) && q.file_name().and_then(|n| n.to_str()) != Some("CLAUDE.local.md")).map(|i| i + 1).unwrap_or(base.len());
        base.insert(pos, p);
    }
    for r in unconditional_rules(ws) { if !base.contains(&r) { base.push(r) } }
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn w(p: &Path, s: &str) { fs::create_dir_all(p.parent().unwrap()).unwrap(); fs::write(p, s).unwrap(); }

    #[test]
    fn glob() {
        assert!(glob_match("src/**/*.rs", "src/a/b/c.rs"));
        assert!(glob_match("src/**/*.rs", "src/c.rs"));
        assert!(!glob_match("src/*.rs", "src/a/c.rs"));
        assert!(glob_match("*.md", "README.md"));
        assert!(!glob_match("*.md", "docs/README.md"));
        assert!(glob_match("a?.txt", "ab.txt"));
        assert!(glob_match("./src/**", "src/x/y"));
    }

    #[test]
    fn frontmatter_paths() {
        assert_eq!(rule_paths("no frontmatter"), None);
        assert_eq!(rule_paths("---\ndescription: x\n---\nbody"), None);
        assert_eq!(rule_paths("---\npaths:\n  - \"src/**/*.rs\"\n  - docs/*.md\nother: 1\n---\nb").unwrap(), ["src/**/*.rs", "docs/*.md"]);
        assert_eq!(rule_paths("---\npaths: [\"a/**\", b.md]\n---\n").unwrap(), ["a/**", "b.md"]);
    }

    #[test]
    fn override_replaces_agents() {
        let d = tempfile::tempdir().unwrap();
        w(&d.path().join("AGENTS.md"), "a");
        assert_eq!(dir_files(d.path()), [d.path().join("AGENTS.md")]);
        w(&d.path().join("AGENTS.override.md"), "o");
        w(&d.path().join("CLAUDE.md"), "c");
        let f = dir_files(d.path());
        assert_eq!(f, [d.path().join("CLAUDE.md"), d.path().join("AGENTS.override.md")]);
    }

    #[test]
    fn finalize_order_swaps_override_and_adds_rules() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        w(&ws.join("AGENTS.md"), "a");
        w(&ws.join("AGENTS.override.md"), "o");
        w(&ws.join(".claude/rules/style.md"), "style");
        w(&ws.join(".claude/rules/rs.md"), "---\npaths:\n  - src/**\n---\nrs");
        let out = finalize_order(vec![ws.join("AGENTS.md")], &ws);
        assert_eq!(out, [ws.join("AGENTS.override.md"), ws.join(".claude/rules/style.md")]);
        // override with no AGENTS.md
        let ws2 = d.path().join("ws2");
        w(&ws2.join("AGENTS.override.md"), "o");
        assert_eq!(finalize_order(vec![], &ws2), [ws2.join("AGENTS.override.md")]);
    }

    #[test]
    fn nested_discovery() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path();
        w(&ws.join("CLAUDE.md"), "root");
        w(&ws.join("a/CLAUDE.md"), "a");
        w(&ws.join("a/b/AGENTS.md"), "b");
        w(&ws.join("a/b/main.rs"), "fn main(){}");
        w(&ws.join("x/AGENTS.md"), "x");
        w(&ws.join(".claude/rules/rs.md"), "---\npaths: [\"a/**/*.rs\"]\n---\nrs rule");
        let mut loaded: HashSet<PathBuf> = HashSet::new();
        loaded.insert(ws.join("CLAUDE.md"));
        let got = nested_for_path(ws, &ws.join("a/b/main.rs"), &loaded);
        assert_eq!(got, [ws.join("a/CLAUDE.md"), ws.join("a/b/AGENTS.md"), ws.join(".claude/rules/rs.md")]);
        // second touch: everything already loaded
        loaded.extend(got);
        assert!(nested_for_path(ws, &ws.join("a/b/main.rs"), &loaded).is_empty());
        // sibling tree
        assert_eq!(nested_for_path(ws, Path::new("x/new.rs"), &loaded), [ws.join("x/AGENTS.md")]);
    }

    #[test]
    fn nested_rejects_escape() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path().join("ws");
        w(&ws.join("a/AGENTS.md"), "a");
        w(&d.path().join("other/AGENTS.md"), "o");
        let l = HashSet::new();
        assert!(nested_for_path(&ws, &d.path().join("other/f.rs"), &l).is_empty());
        assert!(nested_for_path(&ws, &ws.join("a/../../other/f.rs"), &l).is_empty());
    }

    #[test]
    fn budget_keeps_nearest_and_reports() {
        let big = "line of text\n".repeat(400); // ~1300 tokens
        let files = vec![
            (PathBuf::from("/r/CLAUDE.md"), big.clone()),
            (PathBuf::from("/r/a/AGENTS.md"), big.clone()),
            (PathBuf::from("/r/a/b/AGENTS.md"), "small".to_string()),
        ];
        let out = apply_budget(&files, 1210, 1200);
        assert_eq!(out.len(), 3);
        assert_eq!(out[2].content, "small");
        assert!(!out[2].dropped);
        assert!(out[1].truncated && !out[1].dropped && out[1].content.contains("[truncated"));
        assert!(out[0].dropped && out[0].content.is_empty());
        // everything fits
        let all = apply_budget(&files, 100_000, 100_000);
        assert!(all.iter().all(|i| !i.dropped && !i.truncated));
    }

    #[test]
    fn budget_is_char_safe() {
        let s = "é".repeat(5000);
        let out = apply_budget(&[(PathBuf::from("x"), s)], 100, 100);
        assert!(out[0].truncated);
    }
}
