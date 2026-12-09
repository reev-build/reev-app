//! Plugin-shipped MCP servers: a plugin's servers reach the session only after its MCP component was
//! reviewed and allowed, each is qualified by the plugin that shipped it, and a server the user
//! declared always wins over one a plugin brought.
use reev_extensions::mcp::effective_servers;
use serde_json::json;
use std::fs;

fn write(path: &std::path::Path, v: serde_json::Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, v.to_string()).unwrap();
}

/// A plugin's MCP servers are a security decision, not plumbing: they reach the session only after
/// that plugin's MCP component was reviewed and allowed. Until then they do not appear at all.
#[test]
fn a_plugins_servers_reach_the_session_only_after_its_mcp_component_is_approved() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("plug/acme");
    write(&dir.join(".mcp.json"), json!({"mcpServers": {"acme-db": {"command": "acme"}}}));
    write(
        &home.path().join(".zcode/plugins/installed_plugins.json"),
        json!({"plugins": [{
            "id": "acme@inline", "marketplace": "inline", "version": "1.0.0",
            "installPath": dir.to_string_lossy(), "enabled": true,
            "review": {"allow": {"hooks": false, "mcp": false, "scripts": false}, "reviewed": false}
        }]}),
    );

    // not approved: the server is not offered to the model
    let before = effective_servers(home.path(), None);
    assert!(!before.iter().any(|r| r.name.contains("acme-db")), "an unapproved plugin must contribute nothing: {before:?}");

    // approve the plugin's MCP component
    let reg = reev_extensions::bundles::Registry { root: home.path().join(".zcode/plugins") };
    reg.set_allow("acme@inline", "mcp", true).unwrap();
    let after = effective_servers(home.path(), None);
    let row = after
        .iter()
        .find(|r| r.name == "acme@inline:acme-db")
        .unwrap_or_else(|| panic!("the approved plugin's server is missing, or is not qualified by its plugin: {after:?}"));
    assert_eq!(row.source.as_str(), "plugin");
    assert_eq!(row.config["command"], "acme");

    // and it is read-only: a write aimed at the plugin's server is refused rather than silently
    // landing in the user's own config file
    let err = reev_extensions::mcp::write_servers(
        reev_extensions::mcp::Source::Plugin,
        home.path(),
        None,
        serde_json::Map::new(),
    );
    assert!(err.is_err(), "writing a plugin's server list must fail");
}

/// A server the user declared wins over a plugin's server of the same name.
#[test]
fn a_user_server_wins_over_a_plugins_server_of_the_same_name() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("plug/acme");
    write(&dir.join(".mcp.json"), json!({"mcpServers": {"db": {"command": "plugin-db"}}}));
    write(
        &home.path().join(".zcode/plugins/installed_plugins.json"),
        json!({"plugins": [{
            "id": "acme@inline", "marketplace": "inline", "version": "1.0.0",
            "installPath": dir.to_string_lossy(), "enabled": true,
            "review": {"allow": {"hooks": false, "mcp": true, "scripts": false}, "reviewed": true}
        }]}),
    );
    write(&home.path().join(".zcode/cli/config.json"), json!({"mcp": {"servers": {"db": {"command": "user-db"}}}}));
    let got = effective_servers(home.path(), None);
    let db = got.iter().find(|r| r.name == "db").unwrap();
    assert_eq!(db.config["command"], "user-db", "the user's server wins: {db:?}");
    assert!(
        !got.iter().any(|r| r.name == "acme@inline:db"),
        "and the plugin's shadowed server is not surfaced under a renamed entry either: {got:?}"
    );
}

/// Two plugins may ship servers whose names collide - including names differing only in case. Neither
/// may silently disappear; each is qualified by its plugin.
#[test]
fn two_plugins_with_colliding_server_names_both_survive() {
    let home = tempfile::tempdir().unwrap();
    let mut records = vec![];
    for (name, server) in [("acme", "db"), ("other", "DB")] {
        let dir = home.path().join("plug").join(name);
        let mut shipped = serde_json::Map::new();
        shipped.insert(server.to_string(), json!({"command": name}));
        write(&dir.join(".mcp.json"), json!({"mcpServers": shipped}));
        records.push(json!({
            "id": format!("{name}@inline"), "marketplace": "inline", "version": "1.0.0",
            "installPath": dir.to_string_lossy(), "enabled": true,
            "review": {"allow": {"hooks": false, "mcp": true, "scripts": false}, "reviewed": true}
        }));
    }
    write(&home.path().join(".zcode/plugins/installed_plugins.json"), json!({"plugins": records}));
    let got = effective_servers(home.path(), None);
    let names: Vec<&str> = got.iter().map(|r| r.name.as_str()).collect();
    assert!(names.contains(&"acme@inline:db"), "the first plugin's server is missing: {names:?}");
    assert!(names.contains(&"other@inline:DB"), "the second plugin's server was dropped on a case collision: {names:?}");
}

/// office-tools declares its server in the manifest (`mcpServers` in plugin.json), not in a
/// `.mcp.json`. Reference: adapters/src/plugins/mcp.ts:23-30 reads both. Before this, the loader read
/// only the file, so an approved office-tools contributed nothing and the review the user approved
/// listed no servers.
#[test]
fn a_server_declared_in_the_manifest_reaches_the_session_after_approval() {
    let home = tempfile::tempdir().unwrap();
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
    let r = reev_extensions::plugins_seed::seed(&home.path().join(".zcode"), &assets);
    assert!(r.seeded.iter().any(|(n, _)| n == "office-tools"), "office-tools did not seed: {r:?}");

    let id = "office-tools@zcode-plugins-official";
    let reg = reev_extensions::bundles::Registry { root: home.path().join(".zcode/plugins") };
    assert!(reg.set_allow(id, "mcp", true).unwrap());

    let got = effective_servers(home.path(), None);
    let row = got
        .iter()
        .find(|r| r.name == format!("{id}:office-tools"))
        .unwrap_or_else(|| panic!("approved office-tools contributes no server: {got:?}"));
    assert_eq!(row.config["command"], "node");

    // what the reviewer was shown at install time names the server too
    let t = fs::read_to_string(home.path().join(".zcode/plugins/installed_plugins.json")).unwrap();
    let v: serde_json::Value = serde_json::from_str(&t).unwrap();
    let rec = v["plugins"].as_array().unwrap().iter().find(|p| p["id"] == id).unwrap();
    assert_eq!(rec["review"]["executable"]["mcpServers"], json!(["office-tools"]), "{rec}");
}

/// Manifest shapes the reference accepts (mcp.ts:80-106): a path inside the root, a list, the map;
/// a path that leaves the root is refused; the manifest wins over the file on a shared name.
#[test]
fn manifest_mcp_shapes_follow_the_reference() {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    write(&r.join(".mcp.json"), json!({"mcpServers": {"a": {"command": "from-file"}, "b": {"command": "b"}}}));
    write(&r.join("extra/s.json"), json!({"c": {"command": "c"}, "skip": "not-an-object"}));
    write(
        &r.join(".zcode-plugin/plugin.json"),
        json!({"name": "p", "mcpServers": ["extra/s.json", "../escape.json", {"a": {"command": "from-manifest"}}]}),
    );
    let got = reev_extensions::bundles::bundle_mcp(r);
    let mut keys: Vec<_> = got.keys().cloned().collect();
    keys.sort();
    assert_eq!(keys, ["a", "b", "c"]);
    assert_eq!(got["a"]["command"], "from-manifest");
}

/// office-tools' args are `${ZCODE_PLUGIN_ROOT}/dist/server.cjs` and its cwd `${ZCODE_PROJECT_DIR}`.
/// Reference: adapters/src/plugins/mcp.ts:243-252 (command, args, cwd resolved), :223-239 (env
/// defaults, plugin id written last), :397-407 (the variables), :437-453 (the rest).
#[test]
fn plugin_variables_expand_to_the_install_path_and_the_workspace() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/builtin_plugins");
    reev_extensions::plugins_seed::seed(&home.path().join(".zcode"), &assets);
    let id = "office-tools@zcode-plugins-official";
    reev_extensions::bundles::Registry { root: home.path().join(".zcode/plugins") }.set_allow(id, "mcp", true).unwrap();

    let got = effective_servers(home.path(), Some(ws.path()));
    let row = got.iter().find(|r| r.name == format!("{id}:office-tools")).expect("office-tools server");
    let root = home.path().join(".zcode/plugins/cache/zcode-plugins-official/office-tools/0.1.0");
    let w = ws.path().to_string_lossy().to_string();
    assert_eq!(row.config["args"], json!([format!("{}/dist/server.cjs", root.display())]));
    assert_eq!(row.config["cwd"], json!(w));
    assert_eq!(row.config["env"]["ZCODE_WORKSPACE_ROOT"], json!(w));
    assert_eq!(row.config["env"]["ZCODE_PLUGIN_ROOT"], json!(root.to_string_lossy()));
    assert_eq!(row.config["env"]["ZCODE_PLUGIN_ID"], json!(id));
    assert_eq!(
        row.config["env"]["ZCODE_PLUGIN_DATA"],
        json!(home.path().join(".zcode/plugins/data").join(id).to_string_lossy())
    );

    // no session workspace (the status screen): the project dir is left as written, the root still expands
    let got = effective_servers(home.path(), None);
    let row = got.iter().find(|r| r.name == format!("{id}:office-tools")).unwrap();
    assert_eq!(row.config["cwd"], json!("${ZCODE_PROJECT_DIR}"));
    assert_eq!(row.config["args"][0], json!(format!("{}/dist/server.cjs", root.display())));
}

/// mcp.ts:408-416, 437-453: a session or skill variable disables the server, an unset ZCODE_ env
/// variable disables it, an unknown name outside a secret field is left as written.
#[test]
fn unresolvable_variables_follow_the_reference() {
    let home = tempfile::tempdir().unwrap();
    let dir = home.path().join("plug/p");
    write(
        &dir.join(".mcp.json"),
        json!({"mcpServers": {
            "ok": {"command": "c", "args": ["${SOMETHING_ELSE}", "${ZCODE_PLUGIN_ROOT}"]},
            "sess": {"command": "c", "args": ["${ZCODE_SESSION_ID}"]},
            "skill": {"command": "c", "args": ["${CLAUDE_SKILL_DIR}"]},
            "env": {"command": "c", "args": ["${ZCODE_REEV_TEST_UNSET_VAR}"]}
        }}),
    );
    write(
        &home.path().join(".zcode/plugins/installed_plugins.json"),
        json!({"plugins": [{
            "id": "p@inline", "marketplace": "inline", "version": "1", "installPath": dir.to_string_lossy(),
            "enabled": true, "review": {"allow": {"hooks": false, "mcp": true, "scripts": false}, "reviewed": true}
        }]}),
    );
    let got = effective_servers(home.path(), None);
    let names: Vec<_> = got.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["p@inline:ok"], "{got:?}");
    assert_eq!(got[0].config["args"], json!(["${SOMETHING_ELSE}", dir.to_string_lossy()]));
}
