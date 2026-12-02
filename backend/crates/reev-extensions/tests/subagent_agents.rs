//! Plugin agent name-prefix/alias semantics + built-in agents + model overrides.
//! Mirrors subagentsService.discoverPluginAgents / applyPluginAgentOverrides /
//! createBuiltInAgents / setEnabled / setBuiltInModelOverride / setPluginAgentModelOverride.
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

fn agent_md(dir: &Path, name: &str, desc: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join(format!("{name}.md")),
        format!("---\nname: {name}\ndescription: {desc}\nmodel: sonnet\n---\nYou are {name}.\n"),
    )
    .unwrap();
}

/// home with: user agent "explore-user", plugin "demo" (id demo@mkt, enabled) with agents
/// "reviewer" (top level) + "helper" (nested dir, recursive discovery), and plugin "demo2"
/// also exposing "helper" (ambiguous bare name). Workspace agent named "reviewer" would be
/// reserved; we keep the workspace clean except one agent "ws-one".
fn setup(home: &Path, ws: &Path) {
    fs::create_dir_all(home.join(".zcode/cli")).unwrap();
    fs::create_dir_all(home.join(".zcode/plugins/installed")).unwrap();
    agent_md(&home.join(".zcode/agents"), "explore-user", "user agent");
    agent_md(&ws.join(".zcode/agents"), "ws-one", "ws agent");
    let demo = home.join(".zcode/plugins/installed/demo");
    fs::create_dir_all(demo.join(".zcode-plugin")).unwrap();
    fs::write(demo.join(".zcode-plugin/plugin.json"), json!({"name":"demo"}).to_string()).unwrap();
    agent_md(&demo.join("agents"), "reviewer", "reviews code");
    agent_md(&demo.join("agents/nested"), "helper", "helps out");
    let demo2 = home.join(".zcode/plugins/installed/demo2");
    fs::create_dir_all(demo2.join(".zcode-plugin")).unwrap();
    fs::write(demo2.join(".zcode-plugin/plugin.json"), json!({"name":"demo2"}).to_string()).unwrap();
    agent_md(&demo2.join("agents"), "helper", "helps too");
    fs::write(
        home.join(".zcode/plugins/installed_plugins.json"),
        json!({"plugins":[
            {"id":"demo@mkt","marketplace":"mkt","installPath":demo.to_string_lossy(),"enabled":true},
            {"id":"demo2@mkt","marketplace":"mkt","installPath":demo2.to_string_lossy(),"enabled":true}]}).to_string(),
    )
    .unwrap();
    fs::write(
        home.join(".zcode/cli/config.json"),
        json!({"plugins":{"enabledPlugins":{"demo@mkt":true,"demo2@mkt":true}}}).to_string(),
    )
    .unwrap();
}

#[test]
fn list_includes_builtins_and_prefixed_plugin_agents_with_aliases() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let agents = l["agents"].as_array().unwrap();
    let names: Vec<&str> = agents.iter().filter_map(|a| a["name"].as_str()).collect();
    // builtins + user + workspace + prefixed plugin agents
    assert!(names.contains(&"general-purpose") && names.contains(&"Explore"));
    assert!(names.contains(&"explore-user") && names.contains(&"ws-one"));
    assert!(names.contains(&"demo:reviewer") && names.contains(&"demo:helper") && names.contains(&"demo2:helper"));
    // unambiguous, unreserved bare name gets a runtime alias; ambiguous "helper" does not
    assert!(names.contains(&"reviewer"), "unique bare name aliased: {names:?}");
    assert!(!names.contains(&"helper"), "ambiguous bare name not aliased");
    // plugin agent fields
    let rev = agents.iter().find(|a| a["name"] == "demo:reviewer").unwrap();
    assert_eq!(rev["id"], "plugin:demo@mkt:reviewer");
    assert_eq!(rev["source"], "plugin");
    assert_eq!(rev["readOnly"], true);
    assert_eq!(rev["pluginId"], "demo@mkt");
    assert_eq!(rev["pluginName"], "demo");
    assert_eq!(rev["scope"], "user");
    // alias points at the same profile id + :alias suffix
    let alias = agents.iter().find(|a| a["name"] == "reviewer").unwrap();
    assert_eq!(alias["id"], "plugin:plugin:demo@mkt:reviewer:alias:reviewer");
    // ambiguity diagnostic for the duplicated bare name
    let diags = l["diagnostics"].as_array().unwrap();
    assert!(diags.iter().any(|d| d["code"] == "agent_ambiguous_name"
        && d["message"].as_str().unwrap().contains("helper")));
    // pluginAgents carries canonical profiles only (no aliases)
    let pa = l["pluginAgents"].as_array().unwrap();
    assert_eq!(pa.len(), 3);
    assert!(pa.iter().all(|a| a["name"].as_str().unwrap().contains(':')));
    // userAgents filters source == "user"
    let ua = l["userAgents"].as_array().unwrap();
    assert!(ua.iter().all(|a| a["source"] == "user"));
    assert!(ua.iter().any(|a| a["name"] == "explore-user"));
    assert_eq!(l["capability"]["userScopeAvailable"], true);
    // settingsUserOnly: builtins + user file agents only
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp, "mode": "settingsUserOnly"}));
    let names: Vec<&str> = l["agents"].as_array().unwrap().iter().filter_map(|a| a["name"].as_str()).collect();
    assert_eq!(names, ["general-purpose", "Explore", "explore-user"]);
}

#[test]
fn plugin_agent_overrides_disabled_state_and_rename_migration() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    let wsp = ws.path().to_string_lossy().to_string();
    // plugin agent model override replaces the file-provided default whole
    let s = call(&r, "host/subagents/setPluginAgentModelOverride", json!({
        "agentId": "plugin:demo@mkt:reviewer",
        "modelSelection": {"providerId":"zcode","modelId":"opus","options":{"reasoningLevel":"high"}}}));
    assert_eq!(s, Value::Null);
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let rev = l["agents"].as_array().unwrap().iter().find(|a| a["name"] == "demo:reviewer").unwrap().clone();
    assert_eq!(rev["modelSelection"]["modelId"], "opus");
    assert_eq!(rev["modelSelectionOverride"]["options"]["reasoningLevel"], "high");
    // the file provides only a plain `model:` string, so there is no structured default
    assert!(rev.get("defaultModelSelection").is_none());
    // clearing removes the override
    let s = call(&r, "host/subagents/setPluginAgentModelOverride", json!({
        "agentId": "plugin:demo@mkt:reviewer"}));
    assert_eq!(s, Value::Null);
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let rev = l["agents"].as_array().unwrap().iter().find(|a| a["name"] == "demo:reviewer").unwrap().clone();
    assert!(rev.get("modelSelection").is_none());
    assert!(rev.get("modelSelectionOverride").is_none());
    // invalid agent id rejected
    let s = call(&r, "host/subagents/setPluginAgentModelOverride", json!({
        "agentId": "user:user:x", "modelSelection": {"providerId":"a","modelId":"b"}}));
    assert!(s.get("error").is_some());
    // built-in override flows into the built-in agent
    let s = call(&r, "host/subagents/setBuiltInModelOverride", json!({
        "agentName": "Explore", "modelSelection": {"providerId":"zcode","modelId":"haiku"}}));
    assert_eq!(s, Value::Null);
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let ex = l["agents"].as_array().unwrap().iter().find(|a| a["name"] == "Explore").unwrap().clone();
    assert_eq!(ex["modelSelection"]["modelId"], "haiku");
    // disable a user-scope agent; plugin agents keep their disabled state by id too
    let s = call(&r, "host/subagents/setEnabled", json!({"agentId": "user:user:explore-user", "enabled": false}));
    assert_eq!(s, Value::Null);
    let s = call(&r, "host/subagents/setEnabled", json!({"agentId": "plugin:demo@mkt:reviewer", "enabled": false}));
    assert_eq!(s, Value::Null);
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let agents = l["agents"].as_array().unwrap();
    assert_eq!(agents.iter().find(|a| a["name"] == "explore-user").unwrap()["enabled"], false);
    assert_eq!(agents.iter().find(|a| a["name"] == "demo:reviewer").unwrap()["enabled"], false);
    // workspace agents are always enabled
    assert_eq!(agents.iter().find(|a| a["name"] == "ws-one").unwrap()["enabled"], true);
    // rename migrates the disabled record to the new id
    let s = call(&r, "host/subagents/updateAgent", json!({
        "agentId": "user:user:explore-user", "scope": "user",
        "config": {"name":"renamed-agent","description":"d","systemPrompt":"sp"}}));
    assert_eq!(s["agent"]["name"], "renamed-agent");
    let l = call(&r, "host/subagents/list", json!({"workspacePath": wsp}));
    let agents = l["agents"].as_array().unwrap();
    assert_eq!(agents.iter().find(|a| a["name"] == "renamed-agent").unwrap()["enabled"], false);
    // delete drops the disabled record
    let path = home.path().join(".zcode/agents/renamed-agent.md");
    let s = call(&r, "host/subagents/deleteAgent", json!({
        "filePath": path.to_string_lossy(), "agentId": "user:user:renamed-agent"}));
    assert_eq!(s, Value::Null);
    let st = std::fs::read_to_string(home.path().join(".zcode/v2/agents-state.json")).unwrap();
    assert!(!st.contains("renamed-agent"));
}

#[test]
fn create_agent_validation_and_reserved_names() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    setup(home.path(), ws.path());
    let mut r = ServiceRegistry::with_defaults();
    register_all(&mut r, home.path().to_path_buf());
    // reserved built-in name
    let s = call(&r, "host/subagents/createAgent", json!({
        "config": {"name":"Explore","description":"d","systemPrompt":"sp"}}));
    assert!(s.get("error").is_some());
    // bad name
    let s = call(&r, "host/subagents/createAgent", json!({
        "config": {"name":"no spaces","description":"d","systemPrompt":"sp"}}));
    assert!(s.get("error").is_some());
    // ok: file name is the lowercase agent name
    let s = call(&r, "host/subagents/createAgent", json!({
        "config": {"name":"My-Agent","description":"d","systemPrompt":"sp"}}));
    assert_eq!(s["agent"]["name"], "My-Agent");
    assert!(home.path().join(".zcode/agents/my-agent.md").exists());
    // duplicate create conflicts
    let s = call(&r, "host/subagents/createAgent", json!({
        "config": {"name":"my-agent","description":"d","systemPrompt":"sp"}}));
    assert!(s.get("error").is_some());
}
