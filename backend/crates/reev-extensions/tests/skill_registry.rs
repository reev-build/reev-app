//! skill-registry channel: built-in manifests, discovery, install/enable/settings,
//! tools/prompts/triggers aggregation. Mirrors skillRegistry.ts.
use reev_extensions::rpc::register_all;
use reev_protocol::services::ServiceRegistry;
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

fn call(r: &ServiceRegistry, m: &str, p: Value) -> Value {
    match r.dispatch(m, p).expect("host method") {
        Ok(v) => v,
        Err((c, msg)) => json!({"error": c, "msg": msg}),
    }
}

fn setup(_home: &Path, ws: &Path) {
    fs::create_dir_all(ws.join(".zcode/skills/custom")).unwrap();
    fs::write(
        ws.join(".zcode/skills/custom/skill.json"),
        json!({"id":"custom","name":"Custom","version":"1.0.0","description":"d",
            "entry":{"main":"custom.js"},"tools":[{"name":"do","description":"d","parameters":{}}],
            "permissions":{"fs":"read","git":"none","network":"none"},
            "triggers":{"manual":true},"systemPrompt":"sp","keywords":["kw"]}).to_string(),
    )
    .unwrap();
    fs::write(ws.join(".zcode/skills/custom/custom.js"), "// js").unwrap();
}

#[test]
fn registry_builtins_discovery_and_stats() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": wsp}));
    let skills = l["skills"].as_array().unwrap();
    // 9 builtins + 1 workspace skill
    assert_eq!(skills.len(), 10);
    assert!(skills.iter().any(|s| s["id"] == "review-pr" && s["builtin"] == true));
    assert!(skills.iter().any(|s| s["id"] == "custom" && s["scope"] == "workspace"));
    // scope filter
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": wsp, "scope": "workspace"}));
    assert_eq!(l["skills"].as_array().unwrap().len(), 1);
    // stats
    let s = call(&r, "host/skill-registry/getStats", json!({"workspacePath": wsp}));
    assert_eq!(s["stats"]["totalSkills"], 10);
    assert_eq!(s["stats"]["builtinSkills"], 9);
    assert_eq!(s["stats"]["workspaceSkills"], 1);
    // tools are namespaced by skill id
    let t = call(&r, "host/skill-registry/getAllTools", json!({"workspacePath": wsp}));
    assert!(t["tools"].as_array().unwrap().iter().any(|t| t["name"] == "custom:do"));
    // system prompts prefixed
    let sp = call(&r, "host/skill-registry/getSystemPrompts", json!({"workspacePath": wsp}));
    assert!(sp["prompts"].as_array().unwrap().iter().any(|p| p.as_str().unwrap().contains("[Skill: Custom] sp")));
    // triggers keyed by skill id
    let tr = call(&r, "host/skill-registry/getAllTriggers", json!({"workspacePath": wsp}));
    assert_eq!(tr["triggers"]["custom"]["manual"], true);
    // search by keyword
    let s = call(&r, "host/skill-registry/searchSkills", json!({"workspacePath": wsp, "query": "kw"}));
    assert_eq!(s["skills"].as_array().unwrap().len(), 1);
}

#[test]
fn registry_enable_settings_install_uninstall() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    // disable persists state.json for non-builtin
    let s = call(&r, "host/skill-registry/setSkillEnabled", json!({"workspacePath": wsp, "skillId": "custom", "enabled": false}));
    assert_eq!(s["success"], true);
    assert!(ws.path().join(".zcode/skills/custom/state.json").exists());
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": wsp, "enabledOnly": true}));
    assert!(!l["skills"].as_array().unwrap().iter().any(|s| s["id"] == "custom"));
    // settings merge
    let s = call(&r, "host/skill-registry/updateSkillSettings", json!({"workspacePath": wsp, "skillId": "custom", "settings": {"a": 1}}));
    assert_eq!(s["success"], true);
    let g = call(&r, "host/skill-registry/getSkill", json!({"workspacePath": wsp, "skillId": "custom"}));
    assert_eq!(g["skill"]["userSettings"]["a"], 1);
    // builtin can't be uninstalled
    let s = call(&r, "host/skill-registry/uninstallSkill", json!({"workspacePath": wsp, "skillId": "review-pr"}));
    assert_eq!(s["success"], false);
    // install writes manifest + loads when entry.main exists
    let s = call(&r, "host/skill-registry/installSkill", json!({"workspacePath": wsp, "entry": {
        "manifest": {"id":"newone","name":"New","version":"1.0.0","description":"d",
            "entry":{"main":"newone.js"},"tools":[],"permissions":{"fs":"none","git":"none","network":"none"}}}}));
    // entry file missing → load fails → error
    assert!(s.get("error").is_some());
    fs::create_dir_all(ws.path().join(".zcode/skills/newone")).unwrap();
    fs::write(ws.path().join(".zcode/skills/newone/newone.js"), "// js").unwrap();
    let s = call(&r, "host/skill-registry/installSkill", json!({"workspacePath": wsp, "entry": {
        "manifest": {"id":"newone","name":"New","version":"1.0.0","description":"d",
            "entry":{"main":"newone.js"},"tools":[],"permissions":{"fs":"none","git":"none","network":"none"}}}}));
    assert_eq!(s["skill"]["id"], "newone");
    let s = call(&r, "host/skill-registry/uninstallSkill", json!({"workspacePath": wsp, "skillId": "newone"}));
    assert_eq!(s["success"], true);
    assert!(!ws.path().join(".zcode/skills/newone").exists());
}
