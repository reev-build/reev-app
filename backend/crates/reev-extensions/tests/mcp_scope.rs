//! MCP scope resolution: a server declared in the project has to reach the model, and it wins over a
//! user server of the same name.
use reev_extensions::mcp::effective_servers;
use serde_json::json;
use std::fs;

fn write(path: &std::path::Path, v: serde_json::Value) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, v.to_string()).unwrap();
}

#[test]
fn a_project_server_reaches_the_session_and_wins_on_the_same_name() {
    let home = tempfile::tempdir().unwrap();
    let ws = tempfile::tempdir().unwrap();
    write(
        &home.path().join(".zcode/cli/config.json"),
        json!({"mcp": {"servers": {"db": {"command": "user-db"}, "shared": {"command": "user-shared"}}}}),
    );
    write(
        &ws.path().join(".zcode/cli/config.json"),
        json!({"mcp": {"servers": {"shared": {"command": "project-shared"}, "web": {"command": "project-web"}}}}),
    );

    let got = effective_servers(home.path(), Some(ws.path()));
    assert_eq!(got.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["db", "shared", "web"]);
    let shared = got.iter().find(|r| r.name == "shared").unwrap();
    assert_eq!(shared.config["command"], "project-shared", "the project's server wins on the same name");
    assert!(shared.path.starts_with(ws.path()), "and it is read from the project, not the user config: {:?}", shared.path);
    let web = got.iter().find(|r| r.name == "web").unwrap();
    assert_eq!(web.config["command"], "project-web");
}

#[test]
fn without_a_workspace_only_the_users_servers_are_listed() {
    let home = tempfile::tempdir().unwrap();
    write(
        &home.path().join(".zcode/cli/config.json"),
        json!({"mcp": {"servers": {"db": {"command": "user-db"}}}}),
    );
    write(&home.path().join(".agents/mcp.json"), json!({"mcpServers": {"docs": {"command": "user-docs"}}}));
    let got = effective_servers(home.path(), None);
    assert_eq!(got.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["db", "docs"]);
}
