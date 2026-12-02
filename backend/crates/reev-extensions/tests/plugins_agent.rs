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
