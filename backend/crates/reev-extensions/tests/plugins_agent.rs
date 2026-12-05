use reev_extensions::plugins_agent::{parse_source, PluginsAgent};
use serde_json::{json, Value};
use std::fs;
use std::sync::Arc;

fn call(a: &PluginsAgent, m: &str, p: Value) -> Result<Value, (String, String)> { a.handle(m, &p).expect("plugins/ method") }

#[test]
fn parse_sources() {
    assert_eq!(parse_source("anthropics/claude-plugins-official").unwrap(), json!({"source":"github","repo":"anthropics/claude-plugins-official"}));
    assert_eq!(parse_source("a/b@v2").unwrap()["ref"], "v2");
    assert_eq!(parse_source("https://github.com/a/b.git").unwrap()["repo"], "a/b");
    assert_eq!(parse_source("https://x.test/m.json").unwrap()["source"], "url");
    assert_eq!(parse_source("/sdcard/mk").unwrap()["source"], "directory");
    assert!(parse_source("nonsense").is_err());
}

#[test]
fn directory_marketplace_install_cycle_offline() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let mk = d.path().join("mk");
    fs::create_dir_all(mk.join("plugins/demo/.claude-plugin")).unwrap();
    fs::create_dir_all(mk.join("plugins/demo/skills/hello")).unwrap();
    fs::write(mk.join("plugins/demo/.claude-plugin/plugin.json"), json!({"name":"demo","version":"1.2.0","description":"Demo"}).to_string()).unwrap();
    fs::write(mk.join("plugins/demo/skills/hello/SKILL.md"), "---\nname: hello\ndescription: hi\n---\nbody").unwrap();
    fs::write(mk.join("marketplace.json"), json!({"name":"mymk","plugins":[{"name":"demo","source":"./plugins/demo","version":"1.2.0","description":"Demo","displayName":"Demo Plugin","author":{"name":"me","url":"https://m.test"}}]}).to_string()).unwrap();
    // offline: any network use fails the test (defaults are offline-refreshed with failures as diagnostics)
    let a = PluginsAgent::with_http(&home, Arc::new(|u| Err(format!("offline: {u}"))));
    let r = call(&a, "plugins/marketplace/add", json!({"workspace":{}, "source": mk.to_string_lossy()})).unwrap();
    assert_eq!(r["marketplace"]["id"], "mymk");
    assert_eq!(r["marketplace"]["pluginCount"], 1);
    let ov = call(&a, "plugins/overview", json!({})).unwrap();
    assert_eq!(ov["capability"]["supported"], true);
    let avail: Vec<_> = ov["availablePlugins"].as_array().unwrap().iter().filter(|p| p["marketplace"] == "mymk").collect();
    assert_eq!(avail.len(), 1);
    assert_eq!(avail[0]["installed"], false);
    assert_eq!(avail[0]["listing"]["displayName"], "Demo Plugin");
    assert_eq!(avail[0]["listing"]["authorUrl"], "https://m.test");
    // official markets failed offline -> warnings, not an error
    assert!(ov["diagnostics"].as_array().unwrap().len() >= 1);

    let i = call(&a, "plugins/install", json!({"pluginName":"demo","marketplace":"mymk"})).unwrap();
    assert_eq!(i["dependencyClosure"][0], "demo@mymk");
    assert_eq!(i["installedPlugins"][0]["version"], "1.2.0");
    let l = call(&a, "plugins/list", json!({})).unwrap();
    assert_eq!(l["plugins"][0]["id"], "demo@mymk");
    assert_eq!(l["plugins"][0]["enabled"], true);
    assert_eq!(l["plugins"][0]["skillRootCount"], 1);
    let ov = call(&a, "plugins/overview", json!({})).unwrap();
    assert_eq!(ov["installedPlugins"][0]["updateStatus"], "none");
    assert!(ov["availablePlugins"].as_array().unwrap().iter().any(|p| p["id"] == "demo@mymk" && p["installed"] == true));
    // roots discovery sees it (the agent really loads installed plugins)
    let cfg = reev_extensions::plugins::read_plugin_config(&home);
    assert!(reev_extensions::plugins::enabled_plugin_roots(&home, &cfg).iter().any(|r| r.plugin_id == "demo@mymk"));

    let e = call(&a, "plugins/setEnabled", json!({"pluginId":"demo@mymk","enabled":false})).unwrap();
    assert_eq!(e["plugin"]["enabled"], false);
    // reinstall (update) keeps the disabled choice
    call(&a, "plugins/update", json!({"pluginId":"demo@mymk"})).unwrap();
    assert_eq!(call(&a, "plugins/list", json!({})).unwrap()["plugins"][0]["enabled"], false);
    let c = call(&a, "plugins/configure", json!({"pluginId":"demo@mymk","options":{"k":"v"}})).unwrap();
    assert_eq!(c["plugin"]["configuredOptions"]["k"], "v");

    let u = call(&a, "plugins/uninstall", json!({"pluginId":"demo@mymk","removeCache":true})).unwrap();
    assert_eq!(u["removedPlugin"]["id"], "demo@mymk");
    assert_eq!(call(&a, "plugins/list", json!({})).unwrap()["plugins"].as_array().unwrap().len(), 0);
    let rm = call(&a, "plugins/marketplace/remove", json!({"marketplace":"mymk"})).unwrap();
    assert!(rm["marketplaces"].as_array().unwrap().iter().all(|m| m["id"] != "mymk"));
    assert!(call(&a, "plugins/marketplace/remove", json!({"marketplace":"zcode-official"})).is_err());
}

#[test]
fn url_marketplace_and_reserved_names() {
    let d = tempfile::tempdir().unwrap();
    let body = json!({"name":"remote","plugins":[{"name":"p1","source":{"source":"github","repo":"o/r"},"version":"0.1.0"}]}).to_string();
    let b2 = body.clone();
    let a = PluginsAgent::with_http(d.path(), Arc::new(move |u| if u.ends_with("m.json") { Ok(b2.clone().into_bytes()) } else { Err(format!("offline {u}")) }));
    let r = call(&a, "plugins/marketplace/add", json!({"source":"https://x.test/m.json"})).unwrap();
    assert_eq!(r["marketplace"]["id"], "remote");
    // install fails cleanly (no network for the github archive) and registers nothing
    assert!(call(&a, "plugins/install", json!({"pluginName":"p1","marketplace":"remote"})).is_err());
    assert_eq!(call(&a, "plugins/list", json!({})).unwrap()["plugins"].as_array().unwrap().len(), 0);
    // a user-added marketplace may not claim an official id
    let evil = json!({"name":"claude-plugins-official","plugins":[]}).to_string();
    let a2 = PluginsAgent::with_http(d.path(), Arc::new(move |_| Ok(evil.clone().into_bytes())));
    assert!(call(&a2, "plugins/marketplace/add", json!({"source":"https://y.test/m.json"})).is_err());
    assert!(call(&a, "plugins/install", json!({"pluginName":"Bad Name","marketplace":"remote"})).is_err());
    assert!(a.handle("session/list", &json!({})).is_none());
}

/// Hits the real network: `cargo test -p reev-extensions --test plugins_agent -- --ignored live_official`.
#[test]
#[ignore]
fn live_official_marketplaces_refresh() {
    let d = tempfile::tempdir().unwrap();
    let a = PluginsAgent::new(&d.path().join("home"));
    let r = call(&a, "plugins/marketplace/update", json!({"workspace":{}}));
    eprintln!("{}", serde_json::to_string(&r).unwrap().chars().take(1500).collect::<String>());
    let o = r.unwrap();
    assert!(o["diagnostics"].as_array().map(|a| a.is_empty()).unwrap_or(true), "{o}");
    let ov = call(&a, "plugins/overview", json!({"workspace":{}})).unwrap();
    let ids: Vec<String> = ov["marketplaces"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect();
    assert!(ids.contains(&"zcode-official".to_string()), "{ids:?}");
    assert!(!ids.contains(&"zcode-plugins-official".to_string()), "{ids:?}");
}

// ---- plugin reference catalog, suggested references, builtin restore (item 5) ----

fn put(path: &std::path::Path, body: impl AsRef<[u8]>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
}

fn put_json(path: &std::path::Path, v: Value) { put(path, v.to_string()) }

fn offline() -> Arc<reev_extensions::plugin_install::HttpGet> { Arc::new(|u: &str| Err(format!("offline: {u}"))) }

fn install_record(home: &std::path::Path, id: &str, dir: &std::path::Path) {
    let file = home.join(".zcode/plugins/installed_plugins.json");
    let mut v: Value = fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(json!({"plugins": []}));
    let mk = id.split_once('@').map(|(_, m)| m).unwrap_or("");
    v["plugins"].as_array_mut().unwrap().push(json!({
        "id": id, "marketplace": mk, "version": "1.0.0",
        "installPath": dir.to_string_lossy(), "enabled": true
    }));
    put_json(&file, v);
}

/// A plugin directory with a skill, a subagent and an MCP server, so the catalog has something to declare.
fn plugin_dir(home: &std::path::Path, name: &str) -> std::path::PathBuf {
    let dir = home.join("plug").join(name);
    put_json(&dir.join(".claude-plugin/plugin.json"), json!({"name": name, "version": "1.0.0", "description": format!("{name} tools")}));
    put(&dir.join("skills/hello/SKILL.md"), "---\nname: hello\ndescription: hi\n---\nbody");
    put(&dir.join("agents/reviewer.md"), "---\nname: reviewer\n---\nbody");
    put_json(&dir.join(".mcp.json"), json!({"mcpServers": {"db": {"command": name}}}));
    dir
}

#[test]
fn the_reference_catalog_lists_every_resolvable_plugin_with_its_capabilities() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let on = plugin_dir(home, "acme");
    let off = plugin_dir(home, "dormant");
    install_record(home, "acme@inline", &on);
    install_record(home, "dormant@inline", &off);
    put_json(&home.join(".zcode/cli/config.json"), json!({"plugins": {"enabledPlugins": {"dormant@inline": false}}}));
    let a = PluginsAgent::with_http(home, offline());

    let c = call(&a, "plugins/referenceCatalog", json!({})).unwrap();
    assert_eq!(c["authority"], "workspace");
    let entries = c["plugins"].as_array().unwrap();
    let acme = entries.iter().find(|e| e["pluginId"] == "acme@inline").expect("the installed plugin is in the catalog");
    assert_eq!(acme["name"], "acme");
    assert_eq!(acme["marketplace"], "inline");
    assert_eq!(acme["enabled"], true);
    assert_eq!(acme["skillQualifiedNames"], json!(["acme:hello"]));
    assert_eq!(acme["subagentNames"], json!(["acme:reviewer"]));
    assert_eq!(acme["mcpServerNames"], json!(["plugin:acme:db"]), "a server is namespaced by the plugin that ships it");
    assert_eq!(acme["conflictingPluginIds"], json!([]));
    assert!(acme["rootPath"].as_str().unwrap().ends_with("acme"));

    // A disabled plugin is listed, not hidden: the picker has to show it to let it be turned on.
    let dormant = entries.iter().find(|e| e["pluginId"] == "dormant@inline").expect("a disabled plugin is still listed");
    assert_eq!(dormant["enabled"], false);
    assert_eq!(dormant["mcpServerNames"], json!([]), "a disabled plugin contributes no runtime server");

    // A session-scoped request must not silently widen to the workspace catalog.
    assert!(call(&a, "plugins/referenceCatalog", json!({"sessionId": "s-1"})).is_err());
    // The category variant answers the same entries, with a category.
    let wc = call(&a, "plugins/referenceCatalogWithCategory", json!({})).unwrap();
    let wc_acme = wc["plugins"].as_array().unwrap().iter().find(|e| e["pluginId"] == "acme@inline").unwrap();
    assert_eq!(wc_acme["category"], "other");
}

#[test]
fn two_enabled_plugins_sharing_a_name_are_reported_as_a_conflict() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let a1 = plugin_dir(home, "dup");
    let a2 = home.join("plug2/dup");
    put_json(&a2.join(".claude-plugin/plugin.json"), json!({"name": "dup", "version": "1.0.0"}));
    install_record(home, "dup@inline", &a1);
    install_record(home, "dup@mymk", &a2);
    let a = PluginsAgent::with_http(home, offline());
    let c = call(&a, "plugins/referenceCatalog", json!({})).unwrap();
    let entries = c["plugins"].as_array().unwrap();
    let one = entries.iter().find(|e| e["pluginId"] == "dup@inline").unwrap();
    let two = entries.iter().find(|e| e["pluginId"] == "dup@mymk").unwrap();
    assert_eq!(one["conflictingPluginIds"], json!(["dup@mymk"]));
    assert_eq!(two["conflictingPluginIds"], json!(["dup@inline"]));
}

#[test]
fn resolving_a_suggested_reference_refuses_a_plugin_from_another_marketplace() {
    let d = tempfile::tempdir().unwrap();
    let a = PluginsAgent::with_http(d.path(), offline());
    let r = call(&a, "plugins/resolveSuggestedReference", json!({"stableId": "widget@some-random-marketplace", "operationId": "op-1"})).unwrap();
    assert_eq!(r["status"], "unavailable");
    assert_eq!(r["diagnostics"][0]["code"], "plugin_suggested_reference_untrusted_source");
    assert_eq!(r["stableId"], "widget@some-random-marketplace");
    // and nothing was installed or fetched on the strength of it
    assert!(call(&a, "plugins/list", json!({})).unwrap()["plugins"].as_array().unwrap().is_empty());
}

#[test]
fn resolving_a_suggested_reference_refreshes_the_official_marketplace_and_reports_progress() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    let manifest = json!({"name": "zcode-plugins-official", "plugins": [
        {"name": "widget", "source": {"source": "github", "repo": "o/widget"}, "version": "1.0.0",
         "description": "Widgets", "icon": "https://cdn.test/widget.png"}
    ]}).to_string();
    let http: Arc<reev_extensions::plugin_install::HttpGet> = Arc::new(move |u: &str| {
        if u.contains("official-plugin") { Ok(manifest.clone().into_bytes()) } else { Err(format!("offline: {u}")) }
    });
    let seen: Arc<std::sync::Mutex<Vec<(String, Value)>>> = Default::default();
    let sink: reev_extensions::plugins_agent::NotifySink = {
        let seen = seen.clone();
        Arc::new(move |m: &str, p: Value| seen.lock().unwrap().push((m.to_string(), p)))
    };
    let a = PluginsAgent::with_parts(home, http, Some(sink));

    let r = call(&a, "plugins/resolveSuggestedReference", json!({"stableId": "widget@zcode-plugins-official", "operationId": "op-1"})).unwrap();
    assert_eq!(r["status"], "missing", "the plugin is in the refreshed catalog but not installed: {r}");
    assert_eq!(r["pluginName"], "widget");
    assert_eq!(r["sourceTrust"], "official");
    assert_eq!(r["icon"], "https://cdn.test/widget.png");
    assert_eq!(r["description"], "Widgets");
    let notes = seen.lock().unwrap();
    assert_eq!(notes.len(), 1, "one progress notification: {notes:?}");
    assert_eq!(notes[0].0, "plugins/operationProgress");
    assert_eq!(notes[0].1, json!({"operationId": "op-1", "state": "refreshing"}));
}

#[test]
fn resolving_a_suggested_reference_that_the_catalog_never_lists_says_so() {
    let d = tempfile::tempdir().unwrap();
    let http: Arc<reev_extensions::plugin_install::HttpGet> = Arc::new(|_: &str| {
        Ok(json!({"name": "zcode-plugins-official", "plugins": []}).to_string().into_bytes())
    });
    let a = PluginsAgent::with_parts(d.path(), http, None);
    let r = call(&a, "plugins/resolveSuggestedReference", json!({"stableId": "ghost@zcode-plugins-official", "operationId": "op-2"})).unwrap();
    assert_eq!(r["status"], "unavailable");
    assert_eq!(r["diagnostics"][0]["code"], "plugin_suggested_reference_not_listed");
}

#[test]
fn restoring_a_suppressed_builtin_clears_the_suppression() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    put_json(&home.join(".zcode/cli/config.json"), json!({
        "theme": "dark",
        "plugins": {"suppressedBuiltins": ["zcode-guide@zcode-plugins-official", "other@zcode-plugins-official"], "enabledPlugins": {"x@y": true}}
    }));
    let a = PluginsAgent::with_http(home, offline());
    let r = call(&a, "plugins/restoreBuiltin", json!({"pluginId": "zcode-guide@zcode-plugins-official"})).unwrap();
    assert_eq!(r["pluginId"], "zcode-guide@zcode-plugins-official");
    assert_eq!(r["diagnostics"], json!([]));
    let cfg = reev_extensions::plugins::read_plugin_config(home);
    assert!(!cfg.suppressed("zcode-guide@zcode-plugins-official"), "the plugin is no longer suppressed");
    assert!(cfg.suppressed("other@zcode-plugins-official"), "other suppressions are untouched");
    // every other key in the user's config survives the edit
    let raw: Value = serde_json::from_str(&fs::read_to_string(home.join(".zcode/cli/config.json")).unwrap()).unwrap();
    assert_eq!(raw["theme"], "dark");
    assert_eq!(raw["plugins"]["enabledPlugins"]["x@y"], true);
}
