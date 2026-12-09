//! Skill discovery (SKILL.md walk) and parsing. Mirrors skillDiscoveryWalk.ts + skill-scan-policy.ts.
use crate::frontmatter;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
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
    /// Scopes of same-name skills this one shadows, filled by [`collapse_by_name`]. Empty for a skill
    /// nothing competes with.
    pub shadowed: Vec<String>,
}

impl Skill {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "name": self.name, "description": self.description,
               "path": self.path.to_string_lossy(), "scope": self.scope, "enabled": self.enabled,
               "shadowedScopes": self.shadowed})
    }
}

/// The one place that decides a SKILL.md is malformed rather than merely badly described.
///
/// `parse_skill` is deliberately lenient: a header that is absent, or that parses but says something
/// odd, falls back to the directory name. This is the narrower line - a document that opens with `---`
/// and never closes it loses its whole header, so it is malformed, and both the import and the scan
/// ask this function rather than each deciding for themselves.
pub fn skill_md_defect(content: &str) -> Option<String> {
    let n = content.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if n.lines().next().map(str::trim) == Some("---") && frontmatter::split(&n).0.is_none() {
        return Some("SKILL.md opens with --- but its frontmatter is never closed".to_string());
    }
    None
}

/// `parse_skill`, refusing a malformed document instead of falling back. The caller that can report a
/// reason (the import, on its row) uses this; the scan keeps `parse_skill` so a skill already on disk
/// does not vanish from the catalog over a header it can no longer show.
pub fn parse_skill_checked(content: &str, path: &Path, scope: &str) -> Result<Skill, String> {
    if let Some(why) = skill_md_defect(content) {
        return Err(why);
    }
    Ok(parse_skill(content, path, scope))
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
        shadowed: Vec::new(),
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
    if skill.scope.starts_with("plugin") {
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

/// Scope precedence for same-name skills: what the user set explicitly beats what shipped with the
/// app, which beats what a plugin brought. Used instead of discovery order so the winner cannot
/// depend on which root happened to be scanned first.
pub fn scope_rank(scope: &str) -> u8 {
    // Plugin scopes carry the plugin id (`plugin:<pluginId>`), so match on the prefix.
    if scope.starts_with("plugin") {
        return 3;
    }
    match scope {
        "workspace" => 0,
        "user" => 1,
        "builtin" => 2,
        "claude" => 4,
        _ => 5,
    }
}

/// One skill per name, case-insensitive. The winner is the highest-precedence scope (ties keep the
/// first seen) and carries the scopes it shadows in `shadowed`, so a caller can show
/// "builtin (overridden)" as a fact instead of rendering a second row whose switch would do nothing.
/// Callers that want the full set keep using [`list_skills`].
pub fn collapse_by_name(list: Vec<Skill>) -> Vec<Skill> {
    let mut out: Vec<Skill> = Vec::with_capacity(list.len());
    let mut at: HashMap<String, usize> = HashMap::new();
    for s in list {
        let key = s.name.trim().to_lowercase();
        match at.get(&key) {
            Some(&i) => {
                if scope_rank(&s.scope) < scope_rank(&out[i].scope) {
                    let mut shadowed = vec![out[i].scope.clone()];
                    shadowed.extend(out[i].shadowed.iter().cloned());
                    let mut winner = s;
                    winner.shadowed = shadowed;
                    out[i] = winner;
                } else {
                    out[i].shadowed.push(s.scope.clone());
                }
            }
            None => {
                at.insert(key, out.len());
                out.push(s);
            }
        }
    }
    for s in out.iter_mut() {
        s.shadowed.sort();
        s.shadowed.dedup();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, scope: &str) -> Skill {
        Skill {
            id: format!("{}:{}", scope, name.to_lowercase()),
            name: name.to_string(),
            description: String::new(),
            path: PathBuf::from(format!("/x/{scope}/{name}")),
            scope: scope.to_string(),
            body: String::new(),
            enabled: true,
            shadowed: Vec::new(),
        }
    }

    /// The scan is a read, not a write: a malformed SKILL.md stays listed, under its directory name,
    /// because a file the user cannot see is a file they cannot fix. Refusing it is the import's job -
    /// same check, different decision, and this is the test that pins which side does which.
    #[test]
    fn the_scan_lists_a_malformed_skill_md_under_its_directory_name() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("skills");
        fs::create_dir_all(root.join("good")).unwrap();
        fs::write(root.join("good").join("SKILL.md"), "---\nname: good\n---\nBody.\n").unwrap();
        // The header names it something else, so a listed name equal to the directory proves the
        // unclosed header was dropped rather than parsed.
        fs::create_dir_all(root.join("broken")).unwrap();
        fs::write(root.join("broken").join("SKILL.md"), "---\nname: not-the-dir-name\nBody.\n").unwrap();
        let out = list_skills(&[("user".to_string(), root)], &HashSet::new());
        assert_eq!(out.len(), 2, "the scan lists what is on disk: {out:?}");
        let broken = out.iter().find(|s| s.path.ends_with("broken/SKILL.md")).expect("the malformed skill is still listed");
        assert_eq!(broken.name, "broken", "an unclosed header is dropped, not parsed: {}", broken.name);
        assert!(out.iter().any(|s| s.name == "good"), "{out:?}");
    }

    /// The narrow line, asserted from both sides: an unclosed header is malformed, and everything
    /// `parse_skill` already tolerates stays a fallback.
    #[test]
    fn only_an_unclosed_frontmatter_is_malformed() {
        assert!(skill_md_defect("---\nname: a\n\nBody.\n").is_some());
        assert!(skill_md_defect("---\r\nname: a\r\n\r\nBody.\r\n").is_some());
        assert!(skill_md_defect("---\nname: a\ndescription: b\n---\n\nBody.\n").is_none());
        // No header at all is the documented fallback, not a defect.
        assert!(skill_md_defect("Just a body.\n").is_none());
        // A header that parses but says something odd is a fallback too.
        assert!(skill_md_defect("---\n: : :\n---\nBody.\n").is_none());
        // The checked parse refuses the one it should, with the reason the import row shows.
        let err = parse_skill_checked("---\nname: a\n\nBody.\n", Path::new("/x/user/a/SKILL.md"), "user").unwrap_err();
        assert!(err.contains("never closed"), "{err}");
    }

    /// The case that catches an order-dependent implementation: the lower-precedence copy is
    /// discovered first, and the winner still has to be the user's.
    #[test]
    fn collapse_picks_by_scope_not_by_discovery_order() {
        let out = collapse_by_name(vec![skill("pdf", "builtin"), skill("PDF", "user")]);
        assert_eq!(out.len(), 1, "one row per name, case-insensitive");
        assert_eq!(out[0].scope, "user");
        assert_eq!(out[0].shadowed, vec!["builtin".to_string()]);
    }

    /// Same shape the other way round: the result must not depend on the input order at all.
    #[test]
    fn collapse_is_order_independent() {
        let a = collapse_by_name(vec![skill("pdf", "builtin"), skill("pdf", "user")]);
        let b = collapse_by_name(vec![skill("pdf", "user"), skill("pdf", "builtin")]);
        assert_eq!(a.len(), 1);
        assert_eq!(b.len(), 1);
        assert_eq!((a[0].scope.as_str(), b[0].scope.as_str()), ("user", "user"));
        assert_eq!(a[0].shadowed, b[0].shadowed);
    }

    /// Three copies of one name collapse to one row that names both losers.
    #[test]
    fn collapse_records_every_shadowed_scope() {
        let out = collapse_by_name(vec![skill("pdf", "plugin"), skill("pdf", "builtin"), skill("pdf", "workspace")]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].scope, "workspace");
        assert_eq!(out[0].shadowed, vec!["builtin".to_string(), "plugin".to_string()]);
    }

    #[test]
    fn distinct_names_are_untouched() {
        let out = collapse_by_name(vec![skill("pdf", "builtin"), skill("docx", "builtin")]);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|s| s.shadowed.is_empty()));
    }
}

// ---------------------------------------------------------------------------
// System skills: shipped in the bundle, always on, not in the catalog
// ---------------------------------------------------------------------------

/// The manifest beside `index.json` that names the bundle's system skills.
pub const SYSTEM_SKILLS_MANIFEST: &str = "system_skills.json";

/// Ids the shipped bundle declares as system skills. A system skill ships with the app and is
/// always on: the model's per-turn skill list and the Skill tool see it, while the Skills page,
/// `skills/catalog`, the mention popup and slash resolution do not offer it, because there is no
/// switch to offer and nothing to uninstall. An absent or unreadable manifest means none - the
/// bundle is still a valid catalog without one.
pub fn system_skill_ids(bundle: &Path) -> HashSet<String> {
    let Ok(text) = fs::read_to_string(bundle.join(SYSTEM_SKILLS_MANIFEST)) else {
        return HashSet::new();
    };
    let Ok(v) = serde_json::from_str::<Value>(&text) else {
        return HashSet::new();
    };
    v.get("skills")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|r| r.get("id").and_then(Value::as_str))
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// The ids the manifest names, gathered from whichever roots are the shipped bundle (`builtin`).
pub fn system_skill_ids_in(roots: &[(String, PathBuf)]) -> HashSet<String> {
    roots
        .iter()
        .filter(|(scope, _)| scope == "builtin")
        .flat_map(|(_, root)| system_skill_ids(root))
        .collect()
}

/// Whether this row is one the manifest names: by the skill's name, or by the directory it was found
/// in, because frontmatter may spell the name differently from the directory.
fn is_system_row(s: &Skill, ids: &HashSet<String>) -> bool {
    if ids.is_empty() {
        return false;
    }
    if ids.contains(&s.name.trim().to_lowercase()) {
        return true;
    }
    s.path
        .parent()
        .and_then(|p| p.file_name())
        .map(|d| ids.contains(&d.to_string_lossy().to_lowercase()))
        .unwrap_or(false)
}

/// Mark the manifest's rows as scope `system`. The model's readers keep them; the id and scope say
/// where they came from, so a reader can tell them from an ordinary builtin row that has a switch.
pub fn mark_system(mut list: Vec<Skill>, ids: &HashSet<String>) -> Vec<Skill> {
    for s in list.iter_mut() {
        if is_system_row(s, ids) {
            s.scope = "system".to_string();
            s.id = format!("system:{}", s.name.to_lowercase());
        }
    }
    list
}

/// Drop the manifest's rows: a catalog that offers a skill nobody can switch off is a lie about what
/// the user controls.
pub fn without_system(list: Vec<Skill>, ids: &HashSet<String>) -> Vec<Skill> {
    if ids.is_empty() {
        return list;
    }
    list.into_iter().filter(|s| !is_system_row(s, ids)).collect()
}

#[cfg(test)]
mod system_skill_tests {
    use super::*;

    fn bundle_with(manifest: Option<&str>) -> (tempfile::TempDir, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let bundle = d.path().join("builtin_skills");
        for name in ["ordinary", "dynamic-workflows"] {
            let dir = bundle.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\nbody")).unwrap();
        }
        fs::write(bundle.join("index.json"), r#"{"schemaVersion":1,"skills":[{"id":"ordinary"}]}"#).unwrap();
        if let Some(m) = manifest {
            fs::write(bundle.join(SYSTEM_SKILLS_MANIFEST), m).unwrap();
        }
        (d, bundle)
    }

    #[test]
    fn the_manifest_names_the_system_skills_and_its_absence_names_none() {
        let (_d, bundle) = bundle_with(Some(r#"{"schemaVersion":1,"skills":[{"id":"dynamic-workflows","requiredFiles":["SKILL.md"]}]}"#));
        let ids = system_skill_ids(&bundle);
        assert_eq!(ids.len(), 1);
        assert!(ids.contains("dynamic-workflows"));
        let (_d2, bare) = bundle_with(None);
        assert!(system_skill_ids(&bare).is_empty(), "no manifest is no system skills, not an error");
        // a manifest that does not parse is also none: the bundle still catalogs fine
        let (_d3, broken) = bundle_with(Some("{ not json"));
        assert!(system_skill_ids(&broken).is_empty());
    }

    #[test]
    fn a_system_row_is_marked_for_the_model_and_dropped_from_the_catalog() {
        let (_d, bundle) = bundle_with(Some(r#"{"schemaVersion":1,"skills":[{"id":"dynamic-workflows"}]}"#));
        let roots = vec![("builtin".to_string(), bundle.clone())];
        let ids = system_skill_ids_in(&roots);
        let list = list_skills(&roots, &HashSet::new());
        assert_eq!(list.len(), 2);

        let kept = mark_system(list.clone(), &ids);
        let row = kept.iter().find(|s| s.name == "dynamic-workflows").unwrap();
        assert_eq!(row.scope, "system");
        assert_eq!(row.id, "system:dynamic-workflows");
        assert_eq!(kept.iter().find(|s| s.name == "ordinary").unwrap().scope, "builtin");

        let dropped = without_system(list, &ids);
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].name, "ordinary");
    }
}
