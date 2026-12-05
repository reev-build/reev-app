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

/// Builtin-skills bundle (app-assets index.json): registration, install-gate classes,
/// enable/disable persistence, preamble rule, install-tap terminal wiring.
fn bundle_home() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join(".zcode").join("assets").join("builtin_skills");
    fs::create_dir_all(dir.join("alpha-skill")).unwrap();
    fs::create_dir_all(dir.join("beta-skill")).unwrap();
    fs::write(dir.join("alpha-skill").join("SKILL.md"), "---\nname: alpha-skill\n---\nalpha").unwrap();
    fs::write(dir.join("beta-skill").join("SKILL.md"), "---\nname: beta-skill\n---\nbeta").unwrap();
    fs::write(
        dir.join("index.json"),
        json!({"schemaVersion": 1, "bundleVersion": "t", "skills": [
            {"id": "alpha-skill", "name": "Alpha", "description": "a", "skillClass": "a", "requires": null,
                "source": {"repo": "x", "license": "MIT"}, "bundledBytes": 10, "defaultEnabled": true},
            {"id": "beta-skill", "name": "Beta", "description": "b", "skillClass": "b",
                "requires": {"apt": ["git"], "pip": ["openai"], "npm": ["vercel"], "approxDownloadMB": 42, "note": "n"},
                "source": {"repo": "REEV original", "license": "project license (authored for REEV, set at integration)"},
                "bundledBytes": 20, "defaultEnabled": true}
        ]}).to_string(),
    )
    .unwrap();
    home
}

#[test]
fn builtin_bundle_registration_gate_and_install() {
    let home = bundle_home();
    let ws = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    // 9 hardcoded builtins + 2 bundle skills
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": wsp}));
    let skills = l["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 11);
    let beta = skills.iter().find(|s| s["id"] == "beta-skill").unwrap();
    assert_eq!(beta["builtin"], true);
    assert_eq!(beta["skillClass"], "b");
    assert_eq!(beta["installState"], "needs-install");
    assert_eq!(beta["requires"]["apt"], json!(["git"]));
    assert_eq!(beta["requires"]["approxDownloadMB"], 42);
    // REEV-original license normalized to MIT
    assert_eq!(beta["source"]["license"], "MIT");
    let alpha = skills.iter().find(|s| s["id"] == "alpha-skill").unwrap();
    assert_eq!(alpha["installState"], "ready");
    assert_eq!(alpha["enabled"], true);
    // preamble present because an enabled skill declares tool requirements
    let sp = call(&r, "host/skill-registry/getSystemPrompts", json!({"workspacePath": wsp}));
    let prompts: Vec<&str> = sp["prompts"].as_array().unwrap().iter().filter_map(|p| p.as_str()).collect();
    assert!(prompts.iter().any(|p| p.contains("needs setup")), "global preamble missing: {prompts:?}");
    // disable persists across refresh
    let d = call(&r, "host/skill-registry/setSkillEnabled", json!({"workspacePath": wsp, "skillId": "alpha-skill", "enabled": false}));
    assert_eq!(d["success"], true);
    assert!(home.path().join(".zcode/builtin-skills/alpha-skill/state.json").is_file());
    let _ = call(&r, "host/skill-registry/refresh", json!({"workspacePath": wsp}));
    let g = call(&r, "host/skill-registry/getSkill", json!({"workspacePath": wsp, "skillId": "alpha-skill"}));
    assert_eq!(g["skill"]["enabled"], false);
    // install-tap without a wired terminal returns the commands for the shell
    let i = call(&r, "host/skill-registry/installSkillDeps", json!({"workspacePath": wsp, "skillId": "beta-skill"}));
    assert_eq!(i["started"], false);
    let cmds: Vec<&str> = i["commands"].as_array().unwrap().iter().filter_map(|c| c.as_str()).collect();
    assert_eq!(cmds, ["apt-get install -y git", "pip3 install --user openai", "npm install -g vercel"]);
    // wire a fake terminal: create -> id, write -> ok, read -> exited 0; state settles installed
    let svc = r.get("skill-registry").unwrap();
    svc.set_dispatch(std::sync::Arc::new(|ch: &str, cmd: &str, _p: Value| {
        match (ch, cmd) {
            ("terminal", "create") => Some(Ok(json!({"id": "t1"}))),
            ("terminal", "write") => Some(Ok(Value::Null)),
            ("terminal", "read") => Some(Ok(json!({"exited": true, "exitCode": 0}))),
            _ => None,
        }
    }));
    let i = call(&r, "host/skill-registry/installSkillDeps", json!({"workspacePath": wsp, "skillId": "beta-skill"}));
    assert_eq!(i["started"], true);
    assert_eq!(i["installState"], "installing");
    let g = call(&r, "host/skill-registry/getSkill", json!({"workspacePath": wsp, "skillId": "beta-skill"}));
    assert_eq!(g["skill"]["installState"], "installed");
    // settled state persists
    let _ = call(&r, "host/skill-registry/refresh", json!({"workspacePath": wsp}));
    let g = call(&r, "host/skill-registry/getSkill", json!({"workspacePath": wsp, "skillId": "beta-skill"}));
    assert_eq!(g["skill"]["installState"], "installed");
}

/// Real bundle validation: set REEV_BUILTIN_SKILLS_BUNDLE to the extracted assets dir.
#[test]
fn real_bundle_loads() {
    let Ok(bundle) = std::env::var("REEV_BUILTIN_SKILLS_BUNDLE") else { return };
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".zcode/assets")).unwrap();
    std::os::unix::fs::symlink(&bundle, home.path().join(".zcode/assets/builtin_skills")).unwrap();
    let ws = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": ws.path().to_string_lossy().to_string()}));
    let skills = l["skills"].as_array().unwrap();
    let bundle_count = fs::read_to_string(format!("{bundle}/index.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("skills").and_then(|s| s.as_array()).map(|a| a.len()))
        .unwrap();
    assert_eq!(skills.len(), 9 + bundle_count);
    let gated = skills.iter().filter(|s| s["installState"] == "needs-install").count();
    let class_b = skills.iter().filter(|s| s["skillClass"] == "b").count();
    assert_eq!(gated, class_b);
}

/// Clean-install proof: REEV_SEEDED_HOME is a filesDir populated ONLY by the Android first-launch
/// seeding (ReevBuiltinSkills.seed from a real APK zip). No symlink, no bundle env override, no
/// fixture: the registry must find every built-in skill at `<home>/.zcode/assets/builtin_skills`.
#[test]
fn seeded_home_lists_every_builtin_skill() {
    let Ok(home) = std::env::var("REEV_SEEDED_HOME") else { return };
    assert!(std::env::var("REEV_BUILTIN_SKILLS_BUNDLE").is_err(), "unset REEV_BUILTIN_SKILLS_BUNDLE");
    let home = std::path::PathBuf::from(home);
    let dir = home.join(".zcode/assets/builtin_skills");
    assert!(!fs::symlink_metadata(&dir).unwrap().file_type().is_symlink());
    let idx: Value = serde_json::from_str(&fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
    let expected = idx["skills"].as_array().unwrap().len();
    assert_eq!(expected, 51);
    let ws = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.clone());
    let l = call(&r, "host/skill-registry/listSkills", json!({"workspacePath": ws.path().to_string_lossy().to_string()}));
    let skills = l["skills"].as_array().unwrap();
    let from_bundle: Vec<&Value> = skills.iter().filter(|s| idx["skills"].as_array().unwrap().iter().any(|b| b["id"] == s["id"])).collect();
    println!("LISTSKILLS total={} bundle_listed={}", skills.len(), from_bundle.len());
    assert_eq!(from_bundle.len(), 51);
    for b in idx["skills"].as_array().unwrap() {
        let id = b["id"].as_str().unwrap();
        assert!(dir.join(id).join("SKILL.md").is_file(), "{id} has no SKILL.md on disk");
    }
}

/// The page must show one row per skill, not a user copy and a bundled copy with two switches. The
/// winner is the user's, and the row names the scope it shadows so the page can say so.
#[test]
fn one_row_per_name_and_the_shadowed_scope_is_named() {
    let home = tempfile::tempdir().unwrap();
    let bundle = home.path().join(".zcode/assets/builtin_skills");
    fs::create_dir_all(bundle.join("pdf")).unwrap();
    fs::write(bundle.join("pdf/SKILL.md"), "---\nname: pdf\ndescription: d\n---\nbody").unwrap();
    fs::write(
        bundle.join("index.json"),
        json!({"skills":[{"id":"pdf","name":"pdf","description":"bundled","defaultEnabled":true,"skillClass":"a"}]}).to_string(),
    )
    .unwrap();
    // The user's own pdf, under a different id so both rows exist before the collapse.
    let user = home.path().join(".zcode/skills/pdf-mine");
    fs::create_dir_all(&user).unwrap();
    fs::write(
        user.join("skill.json"),
        json!({"id":"pdf-mine","name":"pdf","version":"1.0.0","description":"mine",
            "entry":{"main":"m.js"},"tools":[],"permissions":{"fs":"read"},
            "triggers":{"manual":true}}).to_string(),
    )
    .unwrap();
    fs::write(user.join("m.js"), "// js").unwrap();

    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let l = call(&r, "host/skill-registry/listSkills", json!({}));
    let rows = l["skills"].as_array().unwrap();
    let pdf: Vec<&Value> = rows.iter().filter(|s| s["name"].as_str().unwrap_or("").eq_ignore_ascii_case("pdf")).collect();
    assert_eq!(pdf.len(), 1, "one row per name: {rows:#?}");
    assert_eq!(pdf[0]["scope"], "user", "the user's copy wins: {:#?}", pdf[0]);
    assert_eq!(pdf[0]["shadowedScopes"], json!(["builtin"]));
}

/// The page's switch and the model's view must be one switch. `host/skill-registry/setSkillEnabled`
/// has to land in `v2/skills-disabled.json`, which is what `skills_live`, `Env::skills` and the Skill
/// tool read - not only in the registry's own state.json.
#[test]
fn toggling_a_skill_reaches_the_file_the_model_reads() {
    let home = tempfile::tempdir().unwrap();
    let bundle = home.path().join(".zcode/assets/builtin_skills");
    fs::create_dir_all(bundle.join("pdf")).unwrap();
    fs::write(bundle.join("pdf/SKILL.md"), "---\nname: pdf\ndescription: d\n---\nbody").unwrap();
    fs::write(
        bundle.join("index.json"),
        json!({"skills":[{"id":"pdf","name":"pdf","description":"bundled","defaultEnabled":true,"skillClass":"a"}]}).to_string(),
    )
    .unwrap();
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let disabled = home.path().join(".zcode/v2/skills-disabled.json");
    let read = || -> Vec<String> {
        fs::read_to_string(&disabled)
            .ok()
            .and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok())
            .unwrap_or_default()
    };
    assert!(!read().contains(&"builtin:pdf".to_string()), "an enabled skill is not in the disabled set");
    let res = call(&r, "host/skill-registry/setSkillEnabled", json!({"skillId": "pdf", "enabled": false}));
    assert_eq!(res["success"], true, "{res}");
    assert!(read().contains(&"builtin:pdf".to_string()), "the model's file must record the switch: {:?}", read());
    // and a fresh registry reads the same truth back
    let mut r2 = ServiceRegistry::with_defaults();
    register_all(&mut r2, home.path().to_path_buf());
    let l = call(&r2, "host/skill-registry/listSkills", json!({}));
    let row = l["skills"].as_array().unwrap().iter().find(|s| s["id"] == "pdf").cloned().expect("pdf row");
    assert_eq!(row["enabled"], false, "the page must show what the model sees: {row:#?}");
    // switching it back on clears it again
    call(&r2, "host/skill-registry/setSkillEnabled", json!({"skillId": "pdf", "enabled": true}));
    assert!(!read().contains(&"builtin:pdf".to_string()));
}

/// The migration case that can lose a real decision: the bundle ships a skill off, but the user has
/// already turned it on through the page (state.json records that). Materialising the shipped-off
/// rows into the disabled file must not overwrite the user's choice.
#[test]
fn a_user_choice_survives_the_first_materialisation() {
    let home = tempfile::tempdir().unwrap();
    let bundle = home.path().join(".zcode/assets/builtin_skills");
    for id in ["pdf", "docx"] {
        fs::create_dir_all(bundle.join(id)).unwrap();
        fs::write(bundle.join(id).join("SKILL.md"), format!("---\nname: {id}\ndescription: d\n---\nbody")).unwrap();
    }
    // both ship off; the user turned pdf on through the page before this change
    fs::write(
        bundle.join("index.json"),
        json!({"skills":[
            {"id":"pdf","name":"pdf","description":"d","defaultEnabled":false,"skillClass":"a"},
            {"id":"docx","name":"docx","description":"d","defaultEnabled":false,"skillClass":"a"}
        ]}).to_string(),
    )
    .unwrap();
    let state = home.path().join(".zcode/builtin-skills/pdf");
    fs::create_dir_all(&state).unwrap();
    fs::write(state.join("state.json"), json!({"enabled": true, "userSettings": {}}).to_string()).unwrap();

    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let l = call(&r, "host/skill-registry/listSkills", json!({}));
    let rows = l["skills"].as_array().unwrap();
    let pdf = rows.iter().find(|s| s["id"] == "pdf").expect("pdf");
    let docx = rows.iter().find(|s| s["id"] == "docx").expect("docx");
    assert_eq!(pdf["enabled"], true, "the user turned pdf on; the migration must not turn it back off: {pdf:#?}");
    assert_eq!(docx["enabled"], false, "a shipped-off skill with no user choice stays off");
    let disabled: Vec<String> = fs::read_to_string(home.path().join(".zcode/v2/skills-disabled.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    assert!(disabled.contains(&"builtin:docx".to_string()), "the shipped-off skill is materialised: {disabled:?}");
    assert!(!disabled.contains(&"builtin:pdf".to_string()), "the user's on-choice is not materialised as off: {disabled:?}");
}

/// Plugin skills use the SKILL.md format, so the registry's skill.json scanner never saw them: the
/// page could not show a plugin's skills at all. They must arrive with the plugin they came from, and
/// with an id that cannot collide with another plugin shipping the same skill name.
#[test]
fn plugin_skills_reach_the_page_with_their_plugin() {
    let home = tempfile::tempdir().unwrap();
    fs::create_dir_all(home.path().join(".zcode/cli")).unwrap();
    fs::write(
        home.path().join(".zcode/cli/config.json"),
        json!({"plugins": {"dirs": ["~/acme"]}}).to_string(),
    )
    .unwrap();
    let plugin = home.path().join("acme");
    fs::create_dir_all(plugin.join(".zcode-plugin")).unwrap();
    fs::write(plugin.join(".zcode-plugin/plugin.json"), json!({"name": "acme", "skills": ["skills"]}).to_string()).unwrap();
    fs::create_dir_all(plugin.join("skills/pdf")).unwrap();
    fs::write(plugin.join("skills/pdf/SKILL.md"), "---\nname: pdf\ndescription: from the plugin\n---\nbody").unwrap();

    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let l = call(&r, "host/skill-registry/listSkills", json!({}));
    let rows = l["skills"].as_array().unwrap();
    let row = rows.iter().find(|s| s["name"] == "pdf").unwrap_or_else(|| panic!("the plugin's skill is missing: {rows:#?}")).clone();
    assert_eq!(row["scope"], "plugin");
    assert_eq!(row["pluginName"], "acme");
    let pid = row["pluginId"].as_str().expect("pluginId").to_string();
    assert!(pid.starts_with("acme@"), "pluginId carries the marketplace: {pid}");
    assert_eq!(row["id"], format!("{pid}:pdf"));

    // and the switch reaches the model's file under the same id the model builds
    let res = call(&r, "host/skill-registry/setSkillEnabled", json!({"skillId": row["id"], "enabled": false}));
    assert_eq!(res["success"], true, "{res}");
    let disabled: Vec<String> = fs::read_to_string(home.path().join(".zcode/v2/skills-disabled.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    assert_eq!(disabled, vec![format!("plugin:{pid}:pdf")], "{disabled:?}");
    assert!(!plugin.join("skills/pdf/state.json").exists(), "a toggle must not write into the plugin's own directory");
}
