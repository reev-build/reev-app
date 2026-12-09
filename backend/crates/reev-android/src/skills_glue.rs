//! Device wiring for the skills-live probe: `skills_live(cwd)` lists the enabled skill names visible to a session
//! (workspace, user, plugin and Claude-compat roots, minus the user's disabled set). The engine compares the sorted
//! list once per turn and appends ONE `skillsLive` message when it changes, so the cached prefix is kept.
use reev_extensions::{compat, plugins, skills};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn roots(home: &Path, ws: &Path) -> Vec<(String, PathBuf)> {
    roots_inner(home, ws, reev_extensions::skill_registry::resolve_bundle_dir(home))
}

/// `bundle` is passed in so tests can describe a root exactly instead of inheriting the ambient
/// `REEV_BUILTIN_SKILLS_BUNDLE`.
fn roots_inner(home: &Path, ws: &Path, bundle: Option<PathBuf>) -> Vec<(String, PathBuf)> {
    let storage = home.join(".zcode");
    let mut r = vec![
        ("workspace".to_string(), ws.join(".zcode").join("skills")),
        ("workspace".to_string(), ws.join(".agents").join("skills")),
        ("user".to_string(), storage.join("skills")),
        ("user".to_string(), home.join(".agents").join("skills")),
    ];
    // App-assets bundled catalog (the APK's `assets/builtin_skills`, seeded to
    // `<files>/.zcode/assets/builtin_skills`). Without this root the Skill tool can load a bundled
    // SKILL.md while the engine's per-turn skills list never mentions it - the model is then told
    // about a smaller catalog than the one that exists. Same resolver as the Skills page.
    if let Some(bundle) = bundle {
        r.push(("builtin".to_string(), bundle));
    }
    for p in plugins::enabled_plugin_roots(home, &plugins::read_plugin_config(home)) {
        // `plugin:<pluginId>` so two plugins shipping one skill name do not share an id.
        let scope = format!("plugin:{}", p.plugin_id);
        r.extend(p.skill_roots().into_iter().map(|root| (scope.clone(), root)));
    }
    let claude = compat::claude_roots(home, Some(ws));
    r.extend(claude["skills"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(|d| ("claude".to_string(), PathBuf::from(d)))));
    r
}

fn disabled(home: &Path) -> HashSet<String> {
    std::fs::read_to_string(home.join(".zcode").join("v2").join("skills-disabled.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
        .unwrap_or_default()
        .into_iter()
        .collect()
}

/// Names of enabled skills for a session cwd (unsorted; the engine sorts and dedups).
pub fn skills_live(home: &Path, cwd: &str) -> Vec<String> {
    skills::list_skills(&roots(home, Path::new(cwd)), &disabled(home)).into_iter().filter(|s| s.enabled).map(|s| s.name).collect()
}

/// The reference CLI's shape for `skills list --json`: `{cwd, diagnostics, skills, totalDiscovered}`
/// with the reference's per-skill keys (description, directory, name, path, pluginName, qualifiedName,
/// rootPath, scope, source) plus ours (`shadowedScopes`, and `enabled` in --all mode).
///
/// This is a projection over every discovered row, NOT over the resolved set: a name defined in two
/// scopes prints twice, with its own scope, source and path, because a person whose own skill is
/// hidden behind a same-name built-in cannot see it exists and so cannot fix it. Precedence still
/// decides what executes - that is `collapse_by_name`, used by the resolver, not here.
pub fn skills_list(home: &Path, ws: Option<&Path>, include_disabled: bool) -> serde_json::Value {
    let env = reev_extensions::rpc::Env { home: home.to_path_buf() };
    let roots = env.skill_roots(ws);
    // System skills ship always-on with no switch, so this page, `skills list` and the mention popup
    // must not offer them. `skills_live` above still tells the model about them.
    let mut all = skills::without_system(skills::list_skills(&roots, &env.disabled_skills()), &skills::system_skill_ids_in(&roots));
    // Alphabetical by the plain name, so a plugin prefix does not move a row; ties on one name keep the
    // user's own row first, as the reference prints them.
    all.sort_by(|x, y| {
        x.name
            .to_lowercase()
            .cmp(&y.name.to_lowercase())
            .then(list_rank(&x.scope).cmp(&list_rank(&y.scope)))
            .then(x.scope.cmp(&y.scope))
    });
    let found = all.len();
    let by_name = |name: &str, skip: &str| -> Vec<String> {
        all.iter()
            .filter(|o| o.name == name && o.scope != skip)
            .map(|o| o.scope.clone())
            .collect()
    };
    let rows: Vec<serde_json::Value> = all
        .iter()
        .filter(|s| include_disabled || s.enabled)
        .map(|s| entry(s, &roots, &by_name(&s.name, &s.scope), include_disabled))
        .collect();
    serde_json::json!({
        "cwd": ws.map(|w| w.to_string_lossy().to_string()).unwrap_or_default(),
        "diagnostics": Vec::<String>::new(),
        "skills": rows,
        "totalDiscovered": found,
    })
}

/// Print order for rows that share a name: the user's own first, then the project's, then what shipped.
fn list_rank(scope: &str) -> u8 {
    if scope.starts_with("plugin:") {
        3
    } else {
        match scope {
            "user" => 0,
            "workspace" => 1,
            "builtin" => 2,
            _ => 4,
        }
    }
}

/// One skill in the reference's field shape. `scope`/`source` are the reference's vocabulary, evidenced
/// by a real capture with a user skill, a project skill, a bundled skill and a plugin skill present;
/// `rootPath` is the root the skill was actually found under, longest match wins.
fn entry(
    s: &skills::Skill,
    roots: &[(String, PathBuf)],
    also_in: &[String],
    include_enabled: bool,
) -> serde_json::Value {
    let (scope, source) = reference_scope(&s.scope);
    let root = roots
        .iter()
        .filter(|(_, r)| s.path.starts_with(r))
        .max_by_key(|(_, r)| r.components().count())
        .map(|(_, r)| r.to_string_lossy().to_string())
        .unwrap_or_default();
    let plugin = s.scope.strip_prefix("plugin:").map(|p| p.to_string());
    let mut o = serde_json::Map::new();
    o.insert("description".into(), serde_json::json!(s.description));
    o.insert(
        "directory".into(),
        serde_json::json!(s.path.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()),
    );
    if include_enabled {
        // Only in --all mode: the reference has no --all, so its shape stays byte-identical in the
        // ordinary case, and --all is exactly the mode where a switched-off skill appears.
        o.insert("enabled".into(), serde_json::json!(s.enabled));
    }
    o.insert("name".into(), serde_json::json!(s.name));
    o.insert("path".into(), serde_json::json!(s.path.to_string_lossy().to_string()));
    if let Some(p) = plugin.as_deref() {
        // The reference qualifies a plugin skill as `<pluginName>:<name>`; ours keeps the plugin id in
        // the internal scope, so both are carried and the qualified name is the alias.
        o.insert("pluginName".into(), serde_json::json!(p));
        o.insert("qualifiedName".into(), serde_json::json!(format!("{p}:{}", s.name)));
    }
    o.insert("rootPath".into(), serde_json::json!(root));
    o.insert("scope".into(), serde_json::json!(scope));
    if !also_in.is_empty() {
        // Ours, not the reference's: the other scopes that define this same name, so a duplicate is
        // visible from either row instead of only from the one that lost precedence.
        o.insert("shadowedScopes".into(), serde_json::json!(also_in));
    }
    o.insert("source".into(), serde_json::json!(source));
    serde_json::Value::Object(o)
}

/// Our internal scope -> the reference's (scope, source) pair.
fn reference_scope(scope: &str) -> (&'static str, &'static str) {
    if scope.starts_with("plugin:") {
        ("system", "plugin")
    } else {
        match scope {
            "builtin" => ("system", "bundled"),
            // Evidenced: a reference home with a user skill and a project skill printed `(user/zcode)`
            // and `(project/zcode)`, so the source is `zcode` for both and a workspace skill's scope
            // word is `project`.
            "workspace" => ("project", "zcode"),
            "user" => ("user", "zcode"),
            // Ours entirely: the reference has no Claude-compat root.
            "claude" => ("system", "claude"),
            _ => ("system", "unknown"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh device root: no workspace, no user, no plugin skills - only the bundled catalog the
    /// APK staged. The engine's skills-live probe must see it, or the bundled skills are invisible to
    /// the model even though the Skill tool can load them.
    #[test]
    fn a_fresh_device_root_finds_the_bundled_skills() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("files");
        let ws = home.join("workspace");
        let bundle = home.join(".zcode").join("assets").join("builtin_skills");
        std::fs::create_dir_all(bundle.join("pdf")).unwrap();
        std::fs::write(bundle.join("pdf").join("SKILL.md"), "---\nname: pdf\ndescription: PDFs\n---\nbody").unwrap();
        std::fs::create_dir_all(bundle.join("superpowers-brainstorming")).unwrap();
        std::fs::write(bundle.join("superpowers-brainstorming").join("SKILL.md"), "---\nname: brainstorming\n---\nbody").unwrap();
        std::fs::write(bundle.join("index.json"), r#"{"skills":[{"id":"pdf"},{"id":"superpowers-brainstorming"}]}"#).unwrap();
        std::fs::create_dir_all(&ws).unwrap();
        let mut listed = skills::list_skills(&roots_inner(&home, &ws, Some(bundle)), &HashSet::new());
        listed.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(listed.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), vec!["brainstorming", "pdf"]);
        // and the scope is "builtin", not "user"/"workspace", so the Skills page and delete rules agree
        assert!(listed.iter().all(|s| s.scope == "builtin"), "{:?}", listed.iter().map(|s| (&s.name, &s.scope)).collect::<Vec<_>>());
    }

    /// Real-bundle validation: point REEV_BUILTIN_SKILLS_BUNDLE at a generated bundle (the shape
    /// `scripts/build-builtin-skills.mjs` writes) and the catalog must be visible from an empty root.
    /// Skipped when the variable is unset, so the suite stays hermetic.
    #[test]
    fn the_real_bundle_is_visible_when_provided() {
        let Ok(bundle) = std::env::var("REEV_BUILTIN_SKILLS_BUNDLE") else { return };
        if bundle.trim().is_empty() {
            return;
        }
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("files");
        let ws = home.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let names: Vec<String> = skills::list_skills(&roots_inner(&home, &ws, Some(std::path::PathBuf::from(&bundle))), &HashSet::new())
            .into_iter()
            .map(|s| s.name)
            .collect();
        assert!(names.len() >= 20, "expected the bundled catalog, got {} skills: {names:?}", names.len());
        assert!(names.iter().any(|n| n == "pdf"), "the pdf skill must be in the bundle: {names:?}");
        assert!(names.iter().any(|n| n == "writing-skills"), "writing-skills must be in the bundle");
    }

    /// No bundle staged: no root, no panic, no phantom skill.
    #[test]
    fn a_root_without_a_bundle_lists_nothing() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("files");
        std::fs::create_dir_all(&home).unwrap();
        let ws = home.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        assert!(skills::list_skills(&roots_inner(&home, &ws, None), &HashSet::new()).is_empty());
    }

    #[test]
    fn lists_workspace_skills_and_honours_disabled() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = (t.path().join("home"), t.path().join("ws"));
        let d = ws.join(".zcode").join("skills").join("review");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("SKILL.md"), "---\nname: review\ndescription: d\n---\nbody").unwrap();
        std::fs::create_dir_all(&home).unwrap();
        // no bundle in this root, so the listing is exactly the workspace skill (the ambient
        // REEV_BUILTIN_SKILLS_BUNDLE must not be able to change this test)
        let s = skills::list_skills(&roots_inner(&home, &ws, None), &HashSet::new());
        assert_eq!(s.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), vec!["review"]);
        let id = s[0].id.clone();
        let disabled: HashSet<String> = [id].into_iter().collect();
        let after = skills::list_skills(&roots_inner(&home, &ws, None), &disabled);
        assert_eq!(after.len(), 1);
        assert!(!after[0].enabled, "a disabled id must come back disabled, which is what skills_live filters on");
    }

    /// Equivalence guard for the two root resolvers before the local one is deleted: `skills_live`'s
    /// `roots_inner` and the shared `Env::skill_roots` must describe the same roots, in the same order,
    /// with the same scopes. Two copies of one resolver quietly disagreeing is the defect we have chased
    /// twice, so this pins the agreement first; if it fails, the difference is the defect and it should be
    /// looked at, not erased. Plugin and Claude roots are built by the same calls on both sides, so the
    /// fixture covers workspace, user and the shipped bundle.
    #[test]
    fn the_local_resolver_and_the_shared_one_describe_the_same_roots() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("files");
        let ws = home.join("workspace");
        let bundle = home.join(".zcode").join("assets").join("builtin_skills");
        for (dir, name) in [
            (ws.join(".zcode").join("skills"), "review"),
            (home.join(".zcode").join("skills"), "mine"),
            (bundle.clone(), "pdf"),
        ] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            std::fs::write(
                dir.join(name).join("SKILL.md"),
                format!("---\nname: {name}\ndescription: d\n---\nbody"),
            )
            .unwrap();
        }
        std::fs::write(bundle.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        std::fs::create_dir_all(&ws).unwrap();

        // Both sides go through resolve_bundle_dir, so an ambient REEV_BUILTIN_SKILLS_BUNDLE cannot make
        // this comparison fail for the wrong reason.
        let local = roots(&home, &ws);
        let shared = reev_extensions::rpc::Env { home: home.clone() }.skill_roots(Some(ws.as_path()));
        assert_eq!(local, shared, "the two resolvers disagree; the difference is the defect");

        let disabled = HashSet::new();
        let mut a: Vec<String> = skills::list_skills(&local, &disabled).into_iter().map(|s| s.id).collect();
        let mut b: Vec<String> = skills::list_skills(&shared, &disabled).into_iter().map(|s| s.id).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b, "same roots must yield the same catalog");
        if std::env::var("REEV_BUILTIN_SKILLS_BUNDLE").is_err() {
            assert_eq!(a, vec!["builtin:pdf".to_string(), "user:mine".to_string(), "workspace:review".to_string()], "{a:?}");
        }
    }

    /// The Skill tool and the engine's per-turn list must agree: the Skills page writes one disabled
    /// set and both read it, from the same roots. This is the check that the page's switch reaches the
    /// path the model actually invokes a skill through.
    #[test]
    fn the_skill_tool_sees_the_same_catalog_as_the_engine() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("files");
        let ws = home.join("workspace");
        std::fs::create_dir_all(&ws).unwrap();
        let bundle = home.join(".zcode").join("assets").join("builtin_skills");
        std::fs::create_dir_all(bundle.join("pdf")).unwrap();
        std::fs::write(bundle.join("pdf").join("SKILL.md"), "---\nname: pdf\ndescription: PDFs\n---\nbody").unwrap();
        std::fs::write(bundle.join("index.json"), r#"{"skills":[{"id":"pdf"}]}"#).unwrap();
        let user = home.join(".zcode").join("skills").join("mine");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("SKILL.md"), "---\nname: mine\ndescription: d\n---\nbody").unwrap();
        let off = home.join(".zcode").join("skills").join("off");
        std::fs::create_dir_all(&off).unwrap();
        std::fs::write(off.join("SKILL.md"), "---\nname: off\ndescription: d\n---\nbody").unwrap();
        std::fs::create_dir_all(home.join(".zcode").join("v2")).unwrap();
        std::fs::write(home.join(".zcode").join("v2").join("skills-disabled.json"), r#"["user:off"]"#).unwrap();

        let tool = crate::inproc::skill_tool_for(&home, &ws);
        let mut from_tool: Vec<String> = tool.available().into_iter().map(|s| s.name).collect();
        from_tool.sort();
        let mut from_engine = skills_live(&home, ws.to_str().unwrap());
        from_engine.sort();
        from_engine.dedup();
        assert_eq!(from_tool, from_engine, "the Skill tool and skills_live disagree");
        assert!(from_tool.iter().any(|n| n == "mine"), "a user skill must be invocable: {from_tool:?}");
        assert!(!from_tool.iter().any(|n| n == "off"), "a switched-off skill must not be invocable: {from_tool:?}");
        // The ambient REEV_BUILTIN_SKILLS_BUNDLE would replace this home's bundle, so only assert the
        // bundled skill when it is unset (same guard as the real-bundle test above).
        if std::env::var("REEV_BUILTIN_SKILLS_BUNDLE").is_err() {
            assert!(from_tool.iter().any(|n| n == "pdf"), "a bundled skill must be invocable: {from_tool:?}");
        }
    }
    /// A system skill is in the model's per-turn list and absent from the page, `skills list` and the
    /// mention popup. That pair is the whole point of the manifest: the model needs the manual, the
    /// user has no switch for it.
    #[test]
    fn a_system_skill_reaches_the_model_and_not_the_page() {
        if std::env::var("REEV_BUILTIN_SKILLS_BUNDLE").is_ok() {
            // The bundle resolver prefers that variable, so this fixture's bundle would be ignored.
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let ws = d.path().join("ws");
        let bundle = home.join(".zcode").join("assets").join("builtin_skills");
        for name in ["ordinary", "dynamic-workflows"] {
            std::fs::create_dir_all(bundle.join(name)).unwrap();
            std::fs::write(bundle.join(name).join("SKILL.md"), format!("---\nname: {name}\ndescription: d\n---\nbody")).unwrap();
        }
        std::fs::write(bundle.join("index.json"), r#"{"schemaVersion":1,"skills":[{"id":"ordinary"}]}"#).unwrap();
        std::fs::write(bundle.join("system_skills.json"), r#"{"schemaVersion":1,"skills":[{"id":"dynamic-workflows"}]}"#).unwrap();
        let live = skills_live(&home, ws.to_str().unwrap());
        assert!(live.contains(&"dynamic-workflows".to_string()), "the model is told about it: {live:?}");
        let page = skills_list(&home, Some(ws.as_path()), false);
        assert!(
            !page.to_string().contains("dynamic-workflows"),
            "dynamic-workflows appeared in the catalog. It ships always-on with no switch, so the Skills page, `skills list` and the mention popup must not list it: {page}"
        );
        assert!(page.to_string().contains("ordinary"), "and still lists the catalog: {page}");
    }

}
