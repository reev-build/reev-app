//! CLI core: argument dispatch, config resolution, stdio JSON-RPC loop. No Node anywhere.
//! Pure logic lives here so it is testable without a device; `main.rs` wires the hub runtime.
use reev_agent_core::{AgentClient, AgentError};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Version,
    Help,
    Doctor,
    /// Hub (WebSocket) server on loopback.
    Serve,
    /// Legacy `app-server --stdio` entry: JSON-RPC lines on stdin/stdout, served by the in-process engine.
    AppServerStdio,
    /// `reev skills list [--all] [--json]`: the catalog the page, the mention popup and the Skill tool
    /// read, printed without a hub.
    SkillsList { all: bool, json: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cli {
    pub command: Command,
    pub data_dir: Option<PathBuf>,
    pub workspace: Option<PathBuf>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct UsageError(pub String);

/// Parse argv (without the program name).
pub fn parse_args(args: &[String]) -> Result<Cli, UsageError> {
    let mut data_dir = None;
    let mut workspace = None;
    let mut stdio = false;
    let mut all = false;
    let mut json_out = false;
    let mut pos: Vec<&str> = vec![];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut val = |name: &str| -> Result<String, UsageError> {
            if let Some((_, v)) = a.split_once('=') {
                return Ok(v.to_string());
            }
            i += 1;
            args.get(i).cloned().ok_or_else(|| UsageError(format!("{name} needs a value")))
        };
        match a {
            "--stdio" => stdio = true,
            "--all" => all = true,
            "--json" => json_out = true,
            "--version" | "-V" => pos.push("version"),
            "--help" | "-h" => pos.push("help"),
            _ if a == "--data-dir" || a.starts_with("--data-dir=") => data_dir = Some(PathBuf::from(val("--data-dir")?)),
            _ if a == "--workspace" || a.starts_with("--workspace=") => workspace = Some(PathBuf::from(val("--workspace")?)),
            _ if a.starts_with('-') => return Err(UsageError(format!("unknown flag {a}"))),
            _ => pos.push(a),
        }
        i += 1;
    }
    let command = match pos.first().copied() {
        None | Some("serve") => Command::Serve,
        Some("version") => Command::Version,
        Some("help") => Command::Help,
        Some("doctor") => Command::Doctor,
        Some("skills") => match pos.get(1).copied() {
            None | Some("list") => Command::SkillsList { all, json: json_out },
            Some(other) => return Err(UsageError(format!("unknown skills command {other}"))),
        },
        Some("app-server") if stdio => Command::AppServerStdio,
        Some("app-server") => return Err(UsageError("app-server requires --stdio".into())),
        Some(other) => return Err(UsageError(format!("unknown command {other}"))),
    };
    Ok(Cli { command, data_dir, workspace })
}

/// Data dir precedence: --data-dir, REEV_DATA_DIR, ZCODE_DATA_BASE_DIR, $HOME/.reev.
pub fn resolve_data_dir(cli: &Cli, env: &dyn Fn(&str) -> Option<String>) -> Result<PathBuf, UsageError> {
    if let Some(d) = &cli.data_dir {
        return Ok(d.clone());
    }
    for k in ["REEV_DATA_DIR", "ZCODE_DATA_BASE_DIR"] {
        if let Some(v) = env(k).filter(|v| !v.trim().is_empty()) {
            return Ok(PathBuf::from(v.trim()));
        }
    }
    env("HOME")
        .filter(|v| !v.trim().is_empty())
        .map(|h| PathBuf::from(h.trim()).join(".reev"))
        .ok_or_else(|| UsageError("no data dir: pass --data-dir or set REEV_DATA_DIR/HOME".into()))
}

/// JSON StartConfig for reev-android's HubRuntime. Always Rust-only: agentMode=inproc, startNode=false.
pub fn start_config_json(data_dir: &std::path::Path, workspace: Option<&std::path::Path>) -> Value {
    let ws = workspace.map(|w| w.to_path_buf()).unwrap_or_else(|| data_dir.join("workspace"));
    json!({
        "filesDir": data_dir,
        "cacheDir": data_dir.join("cache"),
        "nativeDir": data_dir.join("native"),
        "workspace": ws,
        "agentMode": "inproc",
        "startNode": false,
    })
}

/// One request line -> one response line (JSON-RPC 2.0 shaped).
pub fn handle_line(agent: &dyn AgentClient, line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}}).to_string()),
    };
    let id = v.get("id").cloned().unwrap_or(Value::Null);
    let Some(method) = v.get("method").and_then(Value::as_str) else {
        return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32600,"message":"missing method"}}).to_string());
    };
    let params = v.get("params").cloned().unwrap_or(Value::Null);
    let out = match agent.request(method, params) {
        Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
        Err(AgentError::Rpc(e)) => json!({"jsonrpc":"2.0","id":id,"error":{"code":e.code,"message":e.message}}),
        Err(AgentError::Closed(m)) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32000,"message":format!("closed: {m}")}}),
    };
    // notifications (no id) get no reply
    if v.get("id").is_none() {
        return None;
    }
    Some(out.to_string())
}

pub fn run_stdio(agent: &dyn AgentClient, input: impl BufRead, mut out: impl Write) -> std::io::Result<()> {
    for line in input.lines() {
        if let Some(r) = handle_line(agent, &line?) {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

pub fn help_text() -> &'static str {
    "reev <serve|doctor|version|help|skills> [--data-dir DIR] [--workspace DIR]\nreev skills list [--all] [--json]\nreev app-server --stdio"
}

/// `reev skills list` text, in the reference CLI's form: a count line, then per skill
/// `- <qualifiedName> (<scope>/<source>; alias <name>)`, or `- <name> (<scope>/<source>)` when the name
/// is already unambiguous, an indented description and an indented SKILL.md path. Pure, so the shape is
/// asserted without a device.
pub fn render_skills_list(doc: &Value) -> String {
    let empty = Vec::new();
    let skills = doc["skills"].as_array().unwrap_or(&empty);
    let mut out = format!("Available skills ({})\n", skills.len());
    for s in skills {
        let name = s["name"].as_str().unwrap_or("");
        let scope = s["scope"].as_str().unwrap_or("");
        let source = s["source"].as_str().unwrap_or("");
        match s["qualifiedName"].as_str() {
            Some(q) => out.push_str(&format!("- {q} ({scope}/{source}; alias {name})\n")),
            None => out.push_str(&format!("- {name} ({scope}/{source})\n")),
        }
        let desc = s["description"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if !desc.is_empty() {
            out.push_str(&format!("  {desc}\n"));
        }
        if let Some(p) = s["path"].as_str() {
            out.push_str(&format!("  {p}\n"));
        }
    }
    out
}
