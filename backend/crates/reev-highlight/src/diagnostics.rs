//! Per-save diagnostics: run configured checker commands, parse their JSON/text output, and fall back to
//! tree-sitter syntax errors when no checker applies or a checker cannot run.
use crate::highlight::{syntax_issues, Lang};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
    Hint,
}

/// Lines and columns are 1-based as printed by the tools; the app converts. Paths are as the checker printed them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
    pub severity: Severity,
    pub code: Option<String>,
    pub message: String,
    /// checker name, or "syntax" for the tree-sitter fallback
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    CargoJson,
    RuffJson,
    EslintJson,
    DartJson,
    TscText,
}

#[derive(Debug, Clone)]
pub struct Checker {
    pub name: String,
    pub program: String,
    /// `{file}` is replaced by the saved file path; everything else is passed as is (no shell).
    pub args: Vec<String>,
    pub format: OutputFormat,
    pub extensions: Vec<String>,
    pub timeout: Duration,
    /// Checker output covers the whole project (cargo, tsc); keep only diagnostics for the saved file.
    pub project_wide: bool,
}

impl Checker {
    pub fn cargo_check() -> Self {
        Self { name: "cargo".into(), program: "cargo".into(), args: vec!["check".into(), "--message-format=json".into(), "--quiet".into()], format: OutputFormat::CargoJson, extensions: vec!["rs".into()], timeout: Duration::from_secs(120), project_wide: true }
    }
    pub fn ruff() -> Self {
        Self { name: "ruff".into(), program: "ruff".into(), args: vec!["check".into(), "--output-format=json".into(), "{file}".into()], format: OutputFormat::RuffJson, extensions: vec!["py".into()], timeout: Duration::from_secs(30), project_wide: false }
    }
    pub fn eslint() -> Self {
        Self { name: "eslint".into(), program: "eslint".into(), args: vec!["-f".into(), "json".into(), "{file}".into()], format: OutputFormat::EslintJson, extensions: ["js", "jsx", "mjs", "ts", "tsx"].map(String::from).into(), timeout: Duration::from_secs(60), project_wide: false }
    }
    pub fn dart_analyze() -> Self {
        Self { name: "dart".into(), program: "dart".into(), args: vec!["analyze".into(), "--format=json".into(), "{file}".into()], format: OutputFormat::DartJson, extensions: vec!["dart".into()], timeout: Duration::from_secs(90), project_wide: false }
    }
    pub fn tsc() -> Self {
        Self { name: "tsc".into(), program: "tsc".into(), args: vec!["--noEmit".into(), "--pretty".into(), "false".into()], format: OutputFormat::TscText, extensions: ["ts", "tsx"].map(String::from).into(), timeout: Duration::from_secs(120), project_wide: true }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunStatus {
    Ok,
    /// Program not found / not executable.
    Unavailable(String),
    TimedOut,
    /// Ran, but output was not parseable in the expected format.
    BadOutput(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckerRun {
    pub checker: String,
    pub status: RunStatus,
    pub millis: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiagnosticsResult {
    pub diagnostics: Vec<Diagnostic>,
    pub runs: Vec<CheckerRun>,
    /// Tree-sitter syntax errors were used because no checker produced a usable result.
    pub fallback_used: bool,
}

fn sev(s: &str) -> Severity {
    match s.to_ascii_lowercase().as_str() {
        "error" | "error: internal compiler error" | "failure-note" => Severity::Error,
        "warning" => Severity::Warning,
        "info" | "information" | "note" => Severity::Info,
        _ => Severity::Hint,
    }
}
fn u(v: &Value, k: &str) -> u32 {
    v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as u32
}
fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

pub fn parse_cargo_json(out: &str) -> Result<Vec<Diagnostic>, String> {
    let mut res = vec![];
    let mut any = false;
    for line in out.lines().filter(|l| l.trim_start().starts_with('{')) {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        any = true;
        if v["reason"] != "compiler-message" {
            continue;
        }
        let m = &v["message"];
        let level = s(m, "level");
        if level == "failure-note" || level.is_empty() {
            continue;
        }
        let spans = m["spans"].as_array().cloned().unwrap_or_default();
        let Some(sp) = spans.iter().find(|x| x["is_primary"] == true).or(spans.first()) else { continue };
        res.push(Diagnostic {
            file: s(sp, "file_name"),
            line: u(sp, "line_start"),
            col: u(sp, "column_start"),
            end_line: u(sp, "line_end"),
            end_col: u(sp, "column_end"),
            severity: sev(&level),
            code: m["code"]["code"].as_str().map(String::from),
            message: s(m, "message"),
            source: "cargo".into(),
        });
    }
    if !any && !out.trim().is_empty() {
        return Err("no JSON lines".into());
    }
    Ok(res)
}

pub fn parse_ruff_json(out: &str) -> Result<Vec<Diagnostic>, String> {
    let v: Value = serde_json::from_str(out).map_err(|e| e.to_string())?;
    let arr = v.as_array().ok_or("expected array")?;
    Ok(arr
        .iter()
        .map(|d| Diagnostic {
            file: s(d, "filename"),
            line: u(&d["location"], "row"),
            col: u(&d["location"], "column"),
            end_line: u(&d["end_location"], "row"),
            end_col: u(&d["end_location"], "column"),
            severity: if d["code"].as_str().is_some_and(|c| c.starts_with('E') || c == "F821" || c.starts_with("F8")) || d["code"].is_null() { Severity::Error } else { Severity::Warning },
            code: d["code"].as_str().map(String::from),
            message: s(d, "message"),
            source: "ruff".into(),
        })
        .collect())
}

pub fn parse_eslint_json(out: &str) -> Result<Vec<Diagnostic>, String> {
    let v: Value = serde_json::from_str(out).map_err(|e| e.to_string())?;
    let files = v.as_array().ok_or("expected array")?;
    let mut res = vec![];
    for f in files {
        for m in f["messages"].as_array().cloned().unwrap_or_default() {
            res.push(Diagnostic {
                file: s(f, "filePath"),
                line: u(&m, "line"),
                col: u(&m, "column"),
                end_line: m.get("endLine").map(|_| u(&m, "endLine")).unwrap_or(u(&m, "line")),
                end_col: m.get("endColumn").map(|_| u(&m, "endColumn")).unwrap_or(u(&m, "column")),
                severity: if m["severity"] == 2 || m["fatal"] == true { Severity::Error } else { Severity::Warning },
                code: m["ruleId"].as_str().map(String::from),
                message: s(&m, "message"),
                source: "eslint".into(),
            });
        }
    }
    Ok(res)
}

pub fn parse_dart_json(out: &str) -> Result<Vec<Diagnostic>, String> {
    // dart prints a banner line before the JSON on some SDKs: start at the first '{'
    let start = out.find('{').ok_or("no JSON object")?;
    let v: Value = serde_json::from_str(&out[start..]).map_err(|e| e.to_string())?;
    let arr = v["diagnostics"].as_array().ok_or("missing diagnostics")?;
    Ok(arr
        .iter()
        .map(|d| {
            let r = &d["location"]["range"];
            Diagnostic {
                file: s(&d["location"], "file"),
                line: u(&r["start"], "line"),
                col: u(&r["start"], "column"),
                end_line: u(&r["end"], "line"),
                end_col: u(&r["end"], "column"),
                severity: sev(&s(d, "severity")),
                code: d["code"].as_str().map(String::from),
                message: s(d, "problemMessage"),
                source: "dart".into(),
            }
        })
        .collect())
}

/// `path(line,col): error TS1005: message`
pub fn parse_tsc_text(out: &str) -> Result<Vec<Diagnostic>, String> {
    let mut res = vec![];
    for line in out.lines() {
        let Some(open) = line.find('(') else { continue };
        let Some(close) = line[open..].find("): ") else { continue };
        let close = open + close;
        let coords: Vec<&str> = line[open + 1..close].split(',').collect();
        let (Some(l), Some(c)) = (coords.first().and_then(|x| x.parse().ok()), coords.get(1).and_then(|x| x.parse().ok())) else { continue };
        let rest = &line[close + 3..];
        let Some((head, msg)) = rest.split_once(": ") else { continue };
        let mut it = head.split_whitespace();
        let (kind, code) = (it.next().unwrap_or(""), it.next().map(String::from));
        res.push(Diagnostic { file: line[..open].to_string(), line: l, end_line: l, col: c, end_col: c, severity: sev(kind), code, message: msg.to_string(), source: "tsc".into() });
    }
    Ok(res)
}

fn parse(format: OutputFormat, out: &str) -> Result<Vec<Diagnostic>, String> {
    match format {
        OutputFormat::CargoJson => parse_cargo_json(out),
        OutputFormat::RuffJson => parse_ruff_json(out),
        OutputFormat::EslintJson => parse_eslint_json(out),
        OutputFormat::DartJson => parse_dart_json(out),
        OutputFormat::TscText => parse_tsc_text(out),
    }
}

fn same_file(diag_file: &str, cwd: &Path, saved: &Path) -> bool {
    let d = Path::new(diag_file);
    let d = if d.is_absolute() { d.to_path_buf() } else { cwd.join(d) };
    let norm = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    norm(&d) == norm(saved)
}

fn run_checker(c: &Checker, cwd: &Path, file: &Path) -> (CheckerRun, Option<Vec<Diagnostic>>) {
    let t0 = Instant::now();
    let args: Vec<String> = c.args.iter().map(|a| a.replace("{file}", &file.to_string_lossy())).collect();
    let mut child = match Command::new(&c.program).args(&args).current_dir(cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(ch) => ch,
        Err(e) => return (CheckerRun { checker: c.name.clone(), status: RunStatus::Unavailable(e.to_string()), millis: 0 }, None),
    };
    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = stdout.read_to_end(&mut b);
        let _ = tx.send(b);
    });
    let deadline = Instant::now() + c.timeout;
    let timed_out = loop {
        match child.try_wait() {
            Ok(Some(_)) => break false,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break true;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break false,
        }
    };
    let millis = t0.elapsed().as_millis() as u64;
    if timed_out {
        // grandchildren may keep the pipe open after the kill; never wait for the reader here
        return (CheckerRun { checker: c.name.clone(), status: RunStatus::TimedOut, millis }, None);
    }
    let out = String::from_utf8_lossy(&rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()).to_string();
    // exit status is ignored on purpose: linters exit non-zero when they find problems
    match parse(c.format, &out) {
        Ok(mut d) => {
            if c.project_wide {
                d.retain(|x| same_file(&x.file, cwd, file));
            }
            (CheckerRun { checker: c.name.clone(), status: RunStatus::Ok, millis }, Some(d))
        }
        Err(e) => (CheckerRun { checker: c.name.clone(), status: RunStatus::BadOutput(e), millis }, None),
    }
}

/// Run every checker that applies to the saved file; if none produced a usable result, fall back to tree-sitter
/// syntax errors (when the language is known). `text` is the saved content used for the fallback.
pub fn diagnostics_for_save(file: &Path, text: &str, cwd: &Path, checkers: &[Checker]) -> DiagnosticsResult {
    let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let mut res = DiagnosticsResult::default();
    let mut usable = false;
    for c in checkers.iter().filter(|c| c.extensions.iter().any(|e| *e == ext)) {
        let (run, d) = run_checker(c, cwd, file);
        res.runs.push(run);
        if let Some(d) = d {
            usable = true;
            res.diagnostics.extend(d);
        }
    }
    if !usable {
        if let Some(lang) = Lang::from_extension(&ext) {
            res.fallback_used = true;
            let name = file.to_string_lossy().to_string();
            res.diagnostics.extend(syntax_issues(lang, text, 50).into_iter().map(|i| Diagnostic { file: name.clone(), line: i.line + 1, col: i.col + 1, end_line: i.end_line + 1, end_col: i.end_col + 1, severity: Severity::Error, code: None, message: i.message, source: "syntax".into() }));
        }
    }
    res.diagnostics.sort_by(|a, b| (a.file.as_str(), a.line, a.col).cmp(&(b.file.as_str(), b.line, b.col)));
    res
}
