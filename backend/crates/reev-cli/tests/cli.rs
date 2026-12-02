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
