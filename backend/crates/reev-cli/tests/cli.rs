use reev_agent_core::{AgentClient, AgentError, HostRequestFn, NotifyFn, RpcError};
use reev_cli::*;
use serde_json::{json, Value};

fn a(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

#[test]
fn parses_commands() {
    assert_eq!(parse_args(&a(&[])).unwrap().command, Command::Serve);
    assert_eq!(parse_args(&a(&["--version"])).unwrap().command, Command::Version);
    assert_eq!(parse_args(&a(&["doctor"])).unwrap().command, Command::Doctor);
    assert_eq!(parse_args(&a(&["app-server", "--stdio"])).unwrap().command, Command::AppServerStdio);
    assert!(parse_args(&a(&["app-server"])).is_err());
    assert!(parse_args(&a(&["bogus"])).is_err());
    assert!(parse_args(&a(&["--nope"])).is_err());
}

#[test]
fn parses_flags_both_forms() {
    let c = parse_args(&a(&["serve", "--data-dir", "/d", "--workspace=/w"])).unwrap();
    assert_eq!(c.data_dir.unwrap().to_str().unwrap(), "/d");
    assert_eq!(c.workspace.unwrap().to_str().unwrap(), "/w");
    assert!(parse_args(&a(&["--data-dir"])).is_err());
}

#[test]
fn data_dir_precedence() {
    let c = parse_args(&a(&[])).unwrap();
    let env = |k: &str| match k { "REEV_DATA_DIR" => Some("/r".into()), "ZCODE_DATA_BASE_DIR" => Some("/z".into()), "HOME" => Some("/h".into()), _ => None };
    assert_eq!(resolve_data_dir(&c, &env).unwrap().to_str().unwrap(), "/r");
    let env2 = |k: &str| if k == "HOME" { Some("/h".into()) } else { None };
    assert_eq!(resolve_data_dir(&c, &env2).unwrap().to_str().unwrap(), "/h/.reev");
    assert!(resolve_data_dir(&c, &|_| None).is_err());
    let c2 = parse_args(&a(&["--data-dir", "/x"])).unwrap();
    assert_eq!(resolve_data_dir(&c2, &env).unwrap().to_str().unwrap(), "/x");
}

#[test]
fn start_config_is_rust_only() {
    let v = start_config_json(std::path::Path::new("/d"), None);
    assert_eq!(v["agentMode"], "inproc");
    assert_eq!(v["startNode"], false);
    assert_eq!(v["workspace"], "/d/workspace");
}

struct Echo;
impl AgentClient for Echo {
    fn request(&self, m: &str, p: Value) -> Result<Value, AgentError> {
        match m {
            "echo" => Ok(p),
            "closed" => Err(AgentError::Closed("gone".into())),
            _ => Err(AgentError::Rpc(RpcError::new(RpcError::METHOD_NOT_FOUND, "nope"))),
        }
    }
    fn respond(&self, _: &Value, _: Value) {}
    fn respond_error(&self, _: &Value, _: i64, _: &str) {}
    fn set_notification_handler(&self, _: NotifyFn) {}
    fn set_request_handler(&self, _: HostRequestFn) {}
    fn close(&self) {}
}

#[test]
fn stdio_loop() {
    let input = "{\"id\":1,\"method\":\"echo\",\"params\":{\"x\":1}}\n\n{\"id\":2,\"method\":\"zzz\"}\n{\"method\":\"echo\"}\nnot json\n{\"id\":3,\"method\":\"closed\"}\n{\"id\":4}\n";
    let mut out = Vec::new();
    run_stdio(&Echo, input.as_bytes(), &mut out).unwrap();
    let lines: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(lines.len(), 5); // notification and blank line produce nothing
    assert_eq!(lines[0], json!({"jsonrpc":"2.0","id":1,"result":{"x":1}}));
    assert_eq!(lines[1]["error"]["code"], -32601);
    assert_eq!(lines[2]["error"]["code"], -32700);
    assert_eq!(lines[3]["error"]["code"], -32000);
    assert_eq!(lines[4]["error"]["code"], -32600);
}

#[test]
fn parses_skills_list() {
    assert_eq!(parse_args(&a(&["skills"])).unwrap().command, Command::SkillsList { all: false, json: false });
    assert_eq!(parse_args(&a(&["skills", "list"])).unwrap().command, Command::SkillsList { all: false, json: false });
    assert_eq!(parse_args(&a(&["skills", "list", "--all"])).unwrap().command, Command::SkillsList { all: true, json: false });
    assert_eq!(parse_args(&a(&["skills", "list", "--json"])).unwrap().command, Command::SkillsList { all: false, json: true });
    assert!(parse_args(&a(&["skills", "bogus"])).is_err());
}

fn write_skill(dir: &std::path::Path, name: &str, desc: &str) {
    let d = dir.join(name);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: {desc}\n---\nBody.\n"),
    )
    .unwrap();
}

/// The whole argument for doing this in process: a home directory and a workspace are enough. No hub
/// is started here and none could be - this test never builds a runtime - and the rows still come from
/// the same resolver the page and the Skill tool read.
#[test]
fn skills_list_reads_the_shared_resolver_with_no_hub() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let ws = home.join("ws");
    write_skill(&home.join(".zcode").join("skills"), "pdf", "Read, split and merge PDF files.");
    write_skill(&ws.join(".zcode").join("skills"), "review", "Review the current diff for bugs.");
    std::fs::create_dir_all(home.join(".zcode").join("v2")).unwrap();
    std::fs::write(home.join(".zcode").join("v2").join("skills-disabled.json"), "[\"user:pdf\"]").unwrap();

    let doc = reev_android::skills_glue::skills_list(home, Some(ws.as_path()), false);
    let names: Vec<String> = doc["skills"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["name"].as_str().map(str::to_string))
        .collect();
    assert_eq!(names, vec!["review".to_string()], "a skill the user switched off is not listed");
    assert_eq!(doc["totalDiscovered"], 2, "found counts every skill, listed counts the rows printed");
    assert_eq!(doc["cwd"].as_str().unwrap(), ws.to_str().unwrap());

    let all = reev_android::skills_glue::skills_list(home, Some(ws.as_path()), true);
    assert_eq!(all["skills"].as_array().unwrap().len(), 2, "--all lists the switched-off skill too");

    let row = &doc["skills"][0];
    let mut keys: Vec<&str> = row.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    keys.sort();
    assert_eq!(keys, vec!["description", "directory", "name", "path", "rootPath", "scope", "source"]);
    assert_eq!(row["scope"], "project");
    assert_eq!(row["source"], "workspace");

    let text = render_skills_list(&doc);
    assert!(text.starts_with("Available skills (1)\n"), "{text}");
    assert!(text.contains("- review (project/workspace)\n"), "{text}");
    assert!(text.contains("  Review the current diff for bugs.\n"), "{text}");
    assert!(text.contains("review/SKILL.md"), "{text}");
}
