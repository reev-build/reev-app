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
}
