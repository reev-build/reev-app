//! Plugin root resolution: config reading, official cache scan, enabled-record
//! resolution, manifest-driven roots. Mirrors skillsService/commandsService/
//! subagentsService plugin discovery + plugins/officialPluginCache.ts.
use reev_extensions::plugins;
use serde_json::json;
use std::fs;
use std::path::Path;

fn write_manifest(root: &Path, name: &str, extra: serde_json::Value) {
    let dir = root.join(".zcode-plugin");
    fs::create_dir_all(&dir).unwrap();
    let mut m = json!({"name": name});
    m.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    fs::write(dir.join("plugin.json"), m.to_string()).unwrap();
}

fn setup_storage(home: &Path) -> std::path::PathBuf {
    // hub layout: plugin storage is <home>/.zcode/plugins
    let root = home.join(".zcode").join("plugins");
    fs::create_dir_all(&root).unwrap();
    root
}

#[test]
fn official_cache_scan_skips_transient_and_sorts_numeric_desc() {
    let d = tempfile::tempdir().unwrap();
    let storage = d.path();
    for v in ["1.2.0", "1.10.0", "1.9.0", "1.10.0.backup", "x.tmp-1", "y.seed-lock"] {
        fs::create_dir_all(storage.join("cache/zcode-plugins-official/acme").join(v)).unwrap();
    }
    fs::create_dir_all(storage.join("cache/zcode-plugins-official/beta/0.1")).unwrap();
    fs::write(storage.join("cache/zcode-plugins-official/stray-file"), "x").unwrap();
    let roots = plugins::scan_official_plugin_cache_roots(storage);
    assert_eq!(roots.len(), 2);
    assert_eq!(roots[0].name, "acme");
    let versions: Vec<String> = roots[0]
        .version_roots
        .iter()
        .map(|p| p.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(versions, ["1.10.0", "1.9.0", "1.2.0"]);
    assert_eq!(roots[1].name, "beta");
}

#[test]
fn enabled_plugin_roots_resolution() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let storage = setup_storage(home);
    // official cache plugin (default-enabled id) at two versions
    write_manifest(&storage.join("cache/zcode-plugins-official/zcode-guide/2.0.0"), "zcode-guide", json!({}));
    write_manifest(&storage.join("cache/zcode-plugins-official/zcode-guide/1.0.0"), "zcode-guide", json!({}));
    // official cache plugin NOT in the default set
    write_manifest(&storage.join("cache/zcode-plugins-official/extra/1.0.0"), "extra", json!({}));
    // installed marketplace record
    let inst = storage.join("installed/acme");
    write_manifest(&inst, "acme", json!({}));
    fs::write(
        storage.join("installed_plugins.json"),
        json!({"plugins":[{"id":"acme@mkt","marketplace":"mkt","installPath":inst.to_string_lossy()}]}).to_string(),
    )
    .unwrap();
    let cfg = plugins::read_plugin_config(home);
    // no enabledPlugins: only the default-enabled official plugin resolves, latest version
    let roots = plugins::enabled_plugin_roots(home, &cfg);
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].plugin_id, "zcode-guide@zcode-plugins-official");
    assert!(roots[0].root.ends_with("2.0.0"));
    // enable the installed + extra plugins explicitly
    fs::create_dir_all(home.join(".zcode").join("cli")).unwrap();
    fs::write(
        home.join(".zcode").join("cli").join("config.json"),
        json!({"plugins":{"enabledPlugins":{"acme@mkt":true,"extra@zcode-plugins-official":true}}}).to_string(),
    )
    .unwrap();
    let cfg = plugins::read_plugin_config(home);
    let roots = plugins::enabled_plugin_roots(home, &cfg);
    assert_eq!(roots.len(), 3);
    // explicit disable beats the default-enabled set; suppression removes an official plugin
    fs::create_dir_all(home.join(".zcode").join("cli")).unwrap();
    fs::write(
        home.join(".zcode").join("cli").join("config.json"),
        json!({"plugins":{"enabledPlugins":{"zcode-guide@zcode-plugins-official":false},"suppressedBuiltins":["extra@zcode-plugins-official"]}}).to_string(),
    )
    .unwrap();
    let cfg = plugins::read_plugin_config(home);
    assert!(plugins::enabled_plugin_roots(home, &cfg).is_empty());
    // plugins.enabled=false disables the whole surface
    fs::create_dir_all(home.join(".zcode").join("cli")).unwrap();
    fs::write(
        home.join(".zcode").join("cli").join("config.json"),
        json!({"plugins":{"enabled":false,"enabledPlugins":{"acme@mkt":true}}}).to_string(),
    )
    .unwrap();
    let cfg = plugins::read_plugin_config(home);
    assert!(plugins::enabled_plugin_roots(home, &cfg).is_empty());
}

#[test]
fn manifest_driven_roots() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let storage = setup_storage(home);
    let root = storage.join("cache/zcode-plugins-official/zcode-guide/1.0.0");
    // manifest lists custom dirs; an absolute path must be rejected; default skills dir exists but is ignored
    write_manifest(&root, "zcode-guide", json!({"skills":["skills-x","/abs/nope"],"commands":"cmds","agents":["agents","more-agents"]}));
    fs::create_dir_all(root.join("skills-x")).unwrap();
    fs::create_dir_all(root.join("skills")).unwrap();
    fs::create_dir_all(root.join("cmds")).unwrap();
    fs::create_dir_all(root.join("agents")).unwrap();
    fs::create_dir_all(root.join("more-agents")).unwrap();
    let cfg = plugins::read_plugin_config(home);
    let roots = plugins::enabled_plugin_roots(home, &cfg);
    assert_eq!(roots.len(), 1);
    let pr = &roots[0];
    assert_eq!(pr.skill_roots(), vec![root.join("skills-x")]);
    assert_eq!(pr.command_roots(), vec![root.join("cmds")]);
    assert_eq!(pr.agent_roots(), vec![root.join("agents"), root.join("more-agents")]);
    // absent skills field → default <root>/skills
    write_manifest(&root, "zcode-guide", json!({}));
    assert_eq!(pr.skill_roots(), vec![root.join("skills")]);
    // explicit empty list → no roots
    write_manifest(&root, "zcode-guide", json!({"skills":[]}));
    assert!(pr.skill_roots().is_empty());
    // manifest escapes are rejected
    write_manifest(&root, "zcode-guide", json!({"skills":["../escape"]}));
    assert!(pr.skill_roots().is_empty());
}

#[test]
fn plugin_skills_flow_into_rpc_list() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let storage = setup_storage(home);
    let root = storage.join("cache/zcode-plugins-official/zcode-guide/1.0.0");
    write_manifest(&root, "zcode-guide", json!({}));
    fs::create_dir_all(root.join("skills").join("guide")).unwrap();
    fs::write(
        root.join("skills").join("guide").join("SKILL.md"),
        "---\nname: guide\ndescription: g\n---\nbody",
    )
    .unwrap();
    let reg = reev_protocol::services::ServiceRegistry::with_defaults();
    let mut reg = reg;
    reev_extensions::rpc::register_all(&mut reg, home.to_path_buf());
    let r = reg.dispatch("host/skills/list", json!({})).expect("method").expect("ok");
    let skills = r["skills"].as_array().unwrap();
    // The scope is `plugin:<pluginId>`, and a plugin id is `<name>@<source>`: the row names the plugin and
    // the registry it came from, which is what keeps two plugins shipping one skill name apart. Assert the
    // shape rather than today's literal, so a second plugin or a second source does not make this test
    // assert something untrue; the id pins the exact string, because the id is what setEnabled and the
    // tools switch on.
    let plugin_row = |s: &serde_json::Value| -> bool {
        let scope = s["scope"].as_str().unwrap_or_default();
        let id = s["id"].as_str().unwrap_or_default();
        scope.starts_with("plugin:")
            && scope.contains("zcode-guide")
            && id.starts_with(&format!("{scope}:"))
            && id.ends_with(":guide")
    };
    let guide = skills.iter().find(|s| s["name"] == "guide").expect("the plugin's skill is listed");
    assert!(plugin_row(guide), "unexpected row for guide: {guide}");
    assert_eq!(guide["id"], "plugin:zcode-guide@zcode-plugins-official:guide");
    // suppressed → gone
    fs::create_dir_all(home.join(".zcode").join("cli")).unwrap();
    fs::write(
        home.join(".zcode").join("cli").join("config.json"),
        json!({"plugins":{"suppressedBuiltins":["zcode-guide@zcode-plugins-official"]}}).to_string(),
    )
    .unwrap();
    let r = reg.dispatch("host/skills/list", json!({})).expect("method").expect("ok");
    assert!(!r["skills"].as_array().unwrap().iter().any(|s| plugin_row(s)));
}

#[test]
fn command_roots_default_to_the_conventional_directory() {
    // The reference resolves a plugin's command roots exactly as it resolves its skill roots: the
    // manifest list when the field is there, `<root>/commands` when the field is absent and the
    // directory exists. Before this, a bundle shipping commands/ with no manifest key had those files
    // drawn by the UI and loaded by nothing.
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let storage = setup_storage(home);
    let root = storage.join("cache/zcode-plugins-official/zcode-guide/1.0.0");
    fs::create_dir_all(root.join("commands")).unwrap();
    fs::write(root.join("commands/deploy.md"), "---\ndescription: ships it\n---\nrun").unwrap();

    // Field absent: the conventional directory is the root.
    write_manifest(&root, "zcode-guide", json!({}));
    let cfg = plugins::read_plugin_config(home);
    let roots = plugins::enabled_plugin_roots(home, &cfg);
    assert_eq!(roots[0].command_roots(), vec![root.join("commands")]);

    // Declared and empty is not the same as absent: no fallback.
    write_manifest(&root, "zcode-guide", json!({"commands": []}));
    assert!(roots[0].command_roots().is_empty());

    // Declared but resolving to nothing: no fallback either.
    write_manifest(&root, "zcode-guide", json!({"commands": "/abs/nope"}));
    assert!(roots[0].command_roots().is_empty());
}
