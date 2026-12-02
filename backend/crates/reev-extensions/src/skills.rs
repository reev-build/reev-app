//! Skill discovery (SKILL.md walk) and parsing. Mirrors skillDiscoveryWalk.ts + skill-scan-policy.ts.
use crate::frontmatter;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

pub const SKILL_FILE_NAME: &str = "SKILL.md";
pub const MAX_SKILL_SCAN_DEPTH: usize = 8;
const EXCLUDED: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "vendor",
    "coverage",
    ".cache",
    ".next",
    ".turbo",
    ".venv",
    "__pycache__",
];

pub fn should_walk(name: &str) -> bool {
    if EXCLUDED.contains(&name) {
        return false;
    }
    !name.starts_with('.') || name == ".system"
}

/// Depth-first walk; yields every SKILL.md path. Symlinked dirs are deduped by canonical path.
pub fn walk_skill_paths(root: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut seen_links: HashSet<PathBuf> = HashSet::new();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        let (mut has, mut dirs, mut links) = (false, vec![], vec![]);
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if name == SKILL_FILE_NAME && !ft.is_dir() {
                has = true;
                continue;
            }
            if !should_walk(&name) {
                continue;
            }
            if ft.is_dir() {
                dirs.push(e.path());
            } else if ft.is_symlink() {
                links.push(e.path());
            }
        }
        if has {
            out.push(dir.join(SKILL_FILE_NAME));
        }
        if depth >= MAX_SKILL_SCAN_DEPTH {
            continue;
        }
        for d in dirs {
            stack.push((d, depth + 1));
        }
        for l in links {
            if !fs::metadata(&l).map(|m| m.is_dir()).unwrap_or(false) {
                continue;
            }
            let canon = fs::canonicalize(&l).unwrap_or_else(|_| l.clone());
            if seen_links.insert(canon) {
                stack.push((l, depth + 1));
            }
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub scope: String,
    pub body: String,
    pub enabled: bool,
}

impl Skill {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "description": self.description,
               "path": self.path.to_string_lossy(), "scope": self.scope, "enabled": self.enabled})
    }
}

/// Parse a SKILL.md. Missing frontmatter falls back to the directory name (no diagnostic).
pub fn parse_skill(content: &str, path: &Path, scope: &str) -> Skill {
    let (fm, body) = frontmatter::split(content);
    let m = fm
        .as_deref()
        .map(frontmatter::parse_loose)
        .unwrap_or_default();
    let dir_name = path
        .parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let name = frontmatter::get_str(&m, "name").unwrap_or(dir_name);
    Skill {
        id: format!("{}:{}", scope, name.to_lowercase()),
        description: frontmatter::get_str(&m, "description").unwrap_or_default(),
        name,
        path: path.to_path_buf(),
        scope: scope.to_string(),
        body: body.trim().to_string(),
        enabled: true,
    }
}

/// Scan roots in priority order (earlier root wins on duplicate id).
pub fn list_skills(roots: &[(String, PathBuf)], disabled_ids: &HashSet<String>) -> Vec<Skill> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for (scope, root) in roots {
        for p in walk_skill_paths(root) {
            let canon = fs::canonicalize(&p).unwrap_or(p.clone());
            if !seen.insert(canon) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&p) else {
                continue;
            };
            let mut s = parse_skill(&text, &p, scope);
            if disabled_ids.contains(&s.id) {
                s.enabled = false;
            }
            out.push(s);
        }
    }
    out
}

/// Delete is only allowed under `.zcode/skills` or `.agents/skills`, never plugin scope.
pub fn delete_skill(skill: &Skill, allowed_roots: &[PathBuf]) -> Result<(), String> {
    if skill.scope == "plugin" {
        return Err("plugin skills cannot be deleted".into());
    }
    let dir = skill.path.parent().ok_or("bad path")?;
    let dir = fs::canonicalize(dir).map_err(|e| e.to_string())?;
    let ok = allowed_roots
        .iter()
        .filter_map(|r| fs::canonicalize(r).ok())
        .any(|r| dir != r && dir.starts_with(&r));
    if !ok {
        return Err("skill is outside the allowed roots".into());
    }
    fs::remove_dir_all(dir).map_err(|e| e.to_string())
}

// ---- upgrade: progressive disclosure, slash invoke, pinned modes ----

/// Level 1 of progressive disclosure: metadata only (name + description), capped, so it costs few tokens.
pub fn catalog_entries(list: &[Skill], max_desc: usize) -> Vec<Value> {
    list.iter().filter(|s| s.enabled).map(|s| {
        let d: String = s.description.chars().take(max_desc).collect();
        json!({"name": s.name, "description": d, "path": s.path.to_string_lossy()})
    }).collect()
}

/// Level 2: full body, loaded only when the skill is invoked. `$ARGUMENTS` / `$1..$9` are substituted.
pub fn render_invocation(skill: &Skill, args: &str) -> String {
    let parts: Vec<&str> = args.split_whitespace().collect();
    let mut body = skill.body.replace("$ARGUMENTS", args);
    for i in (1..=9).rev() { body = body.replace(&format!("${i}"), parts.get(i - 1).copied().unwrap_or("")); }
    if !skill.body.contains("$ARGUMENTS") && !args.trim().is_empty() { body.push_str(&format!("\n\nARGUMENTS: {args}")); }
    body
}

/// Level 3: files next to SKILL.md the body can reference (scripts, references). Listed, never inlined.
pub fn bundled_files(skill: &Skill) -> Vec<String> {
    let Some(dir) = skill.path.parent() else { return vec![] };
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { if should_walk(&e.file_name().to_string_lossy()) { stack.push(p) } }
            else if e.file_name() != SKILL_FILE_NAME { if let Ok(r) = p.strip_prefix(dir) { out.push(r.to_string_lossy().to_string()) } }
        }
    }
    out.sort();
    out
}

/// Parse `/name args...` and resolve it against enabled skills (case-insensitive). Returns (skill index, args).
pub fn resolve_slash<'a>(list: &'a [Skill], input: &str) -> Option<(&'a Skill, String)> {
    let t = input.trim_start();
    let rest = t.strip_prefix('/')?;
    let (name, args) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    list.iter().find(|s| s.enabled && s.name.eq_ignore_ascii_case(name)).map(|s| (s, args.trim().to_string()))
}

/// Pinned custom modes: `{name, skill ids, systemPrompt}` kept in `<state>/modes.json`.
pub fn read_modes(state_dir: &Path) -> Vec<Value> {
    fs::read_to_string(state_dir.join("modes.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
pub fn save_mode(state_dir: &Path, mode: Value) -> Result<(), String> {
    let name = mode.get("name").and_then(|n| n.as_str()).filter(|n| !n.trim().is_empty()).ok_or("mode needs a name")?.to_string();
    let mut all = read_modes(state_dir);
    all.retain(|m| m["name"] != name.as_str());
    let pinned = mode.get("pinned").and_then(|p| p.as_bool()).unwrap_or(false);
    let mut m = mode.clone();
    m["pinned"] = json!(pinned);
    all.push(m);
    all.sort_by(|a, b| b["pinned"].as_bool().cmp(&a["pinned"].as_bool()).then(a["name"].as_str().cmp(&b["name"].as_str())));
    fs::create_dir_all(state_dir).map_err(|e| e.to_string())?;
    fs::write(state_dir.join("modes.json"), serde_json::to_vec_pretty(&all).unwrap()).map_err(|e| e.to_string())
}
