//! Device wiring for the skills-live probe: `skills_live(cwd)` lists the enabled skill names visible to a session
//! (workspace, user, plugin and Claude-compat roots, minus the user's disabled set). The engine compares the sorted
//! list once per turn and appends ONE `skillsLive` message when it changes, so the cached prefix is kept.
use reev_extensions::{compat, plugins, skills};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn roots(home: &Path, ws: &Path) -> Vec<(String, PathBuf)> {
    let storage = home.join(".zcode");
    let mut r = vec![
        ("workspace".to_string(), ws.join(".zcode").join("skills")),
        ("workspace".to_string(), ws.join(".agents").join("skills")),
        ("user".to_string(), storage.join("skills")),
        ("user".to_string(), home.join(".agents").join("skills")),
    ];
    for p in plugins::enabled_plugin_roots(home, &plugins::read_plugin_config(home)) {
        r.extend(p.skill_roots().into_iter().map(|root| ("plugin".to_string(), root)));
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

    #[test]
    fn lists_workspace_skills_and_honours_disabled() {
        let t = tempfile::tempdir().unwrap();
        let (home, ws) = (t.path().join("home"), t.path().join("ws"));
        let d = ws.join(".zcode").join("skills").join("review");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("SKILL.md"), "---\nname: review\ndescription: d\n---\nbody").unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let cwd = ws.to_string_lossy().to_string();
        assert_eq!(skills_live(&home, &cwd), vec!["review".to_string()]);
        let s = skills::list_skills(&roots(&home, &ws), &HashSet::new());
        let id = s[0].id.clone();
        std::fs::create_dir_all(home.join(".zcode").join("v2")).unwrap();
        std::fs::write(home.join(".zcode").join("v2").join("skills-disabled.json"), serde_json::to_vec(&vec![id]).unwrap()).unwrap();
        assert!(skills_live(&home, &cwd).is_empty());
    }
}
