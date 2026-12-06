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
    /// `reev doctor [--json] [--verbose] [--deep]`: static runtime facts, no side effects. `--deep` also
    /// boots the hub and prints its self-test.
    Doctor { json: bool, verbose: bool, deep: bool },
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
    /// `--cwd <path>`: run this command from the given directory (the reference's global flag).
    pub cwd: Option<PathBuf>,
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
    let mut verbose = false;
    let mut deep = false;
    let mut cwd = None;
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
            "--verbose" => verbose = true,
            "--deep" => deep = true,
            "--version" | "-v" | "-V" => pos.push("version"),
            "--help" | "-h" => pos.push("help"),
            _ if a == "--data-dir" || a.starts_with("--data-dir=") => data_dir = Some(PathBuf::from(val("--data-dir")?)),
            _ if a == "--workspace" || a.starts_with("--workspace=") => workspace = Some(PathBuf::from(val("--workspace")?)),
            _ if a == "--cwd" || a.starts_with("--cwd=") => cwd = Some(PathBuf::from(val("--cwd")?)),
            _ if a.starts_with('-') => return Err(UsageError(format!("Unknown option '{a}'"))),
            _ => pos.push(a),
        }
        i += 1;
    }
    let command = match pos.first().copied() {
        None | Some("serve") => Command::Serve,
        Some("version") => Command::Version,
        Some("help") => Command::Help,
        Some("doctor") => Command::Doctor { json: json_out, verbose, deep },
        Some("skills") => match pos.get(1).copied() {
            None | Some("list") => Command::SkillsList { all, json: json_out },
            Some(other) => return Err(UsageError(format!("Unknown skills command: {other}"))),
        },
        Some("app-server") if stdio => Command::AppServerStdio,
        Some("app-server") => return Err(UsageError("app-server requires --stdio".into())),
        Some(other) => return Err(UsageError(format!("Unknown command: {other}"))),
    };
    Ok(Cli { command, data_dir, workspace, cwd })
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

/// Full help, in the reference's layout: usage, commands, options, then the two places we differ on purpose
/// (the default command and the usage-error exit code), so a script author finds them here and not by surprise.
pub fn help_full() -> String {
    format!("reev {VERSION}\n\n{}", help_text())
}

pub fn help_text() -> &'static str {
    "Usage:
  reev [command] [options]

With no command, reev starts the hub (WebSocket server on loopback). The Flutter app is the front end; there is no TUI.

Commands:
  serve        Run the hub on loopback (the default)
  app-server   Run the app server on stdio (`app-server --stdio`)
  doctor       Print runtime and packaging facts (`--deep` also boots the hub and runs its self-test)
  skills       List local skills (`skills list [--all] [--json]`)
  version      Print the CLI version

Options:
  -h, --help       Show help
  -v, -V, --version  Show version
  --cwd <path>     Run this command from the given directory (default: the current directory)
  --data-dir <dir> Data directory (default: $REEV_DATA_DIR, $ZCODE_DATA_BASE_DIR, then $HOME/.reev)
  --workspace <dir>  Workspace for serve and app-server (skills list uses --cwd, then the current directory)
  --json           Print machine-readable JSON where supported
  --verbose        Print extra diagnostic detail
  --all            With skills list: also list skills switched off

Exit codes:
  0  success
  1  the command ran and failed (including a bad --cwd)
  2  usage error: unknown command or option, missing value (the reference exits 1 for these as well; we keep 2 so
     a script can tell a typo from a failure)"
}

/// Directory a read-only command works from: `--cwd`, else `--workspace`, else the process's current directory.
/// Never the data directory: a project's own `.zcode/skills` must be visible from inside the project.
pub fn resolve_cwd(cli: &Cli, current_dir: &dyn Fn() -> Option<PathBuf>) -> Result<PathBuf, UsageError> {
    if let Some(c) = cli.cwd.as_ref().or(cli.workspace.as_ref()) {
        return Ok(c.clone());
    }
    current_dir().ok_or_else(|| UsageError("cannot determine the current directory: pass --cwd".into()))
}

/// The reference's wording for a `--cwd` that does not exist. Exit 1, not a usage error.
pub fn check_cwd(p: &std::path::Path) -> Result<(), String> {
    if p.is_dir() {
        Ok(())
    } else {
        Err(format!("--cwd path is not accessible: {}", p.display()))
    }
}

/// `doctor` payload: the reference's three objects (cli, runtime, packaging) with the same key names and
/// alphabetical order, so a script reading `.cli.version` or `.runtime.platform` works on both. `node` and
/// `sea` have no meaning here and are left out; `reev` carries what only we know.
pub fn doctor_report(cwd: &std::path::Path, exe: &str, data_dir: Option<&std::path::Path>) -> Value {
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        other => other,
    };
    json!({
        "cli": { "name": "reev", "processName": "reev", "version": VERSION },
        "runtime": {
            "arch": arch,
            "cwd": cwd,
            "execPath": exe,
            "platform": std::env::consts::OS,
            "processTitle": "reev",
        },
        "packaging": { "default": "rust-binary", "node": false },
        "reev": { "dataDir": data_dir },
    })
}

/// Text form of [`doctor_report`], line for line the reference's: title, version, process, platform, default
/// artifact, and with `verbose` the exec path and cwd.
pub fn render_doctor(doc: &Value, verbose: bool) -> String {
    let g = |a: &str, b: &str| doc[a][b].as_str().unwrap_or("").to_string();
    let mut out = String::from("reev doctor\n");
    out.push_str(&format!("version: {}\n", g("cli", "version")));
    out.push_str(&format!("process: {}\n", g("runtime", "processTitle")));
    out.push_str(&format!("platform: {}/{}\n", g("runtime", "platform"), g("runtime", "arch")));
    out.push_str(&format!("default artifact: {}\n", g("packaging", "default")));
    if verbose {
        out.push_str(&format!("execPath: {}\n", g("runtime", "execPath")));
        out.push_str(&format!("cwd: {}\n", g("runtime", "cwd")));
    }
    out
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
