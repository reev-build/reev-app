//! EvalWorkflowSnippet, ported from `core/src/tool/handlers/eval-workflow-snippet.ts`,
//! `eval-workflow-snippet-description.ts` and `contracts/src/tools/eval-workflow-snippet.ts`.
//!
//! The authoring test bench: compile and synchronously run a small dynamic-workflow snippet
//! (world reads + pure logic) through the host's execution face, fully ephemerally. Two paths,
//! chosen by whether the snippet port is wired:
//!   1. port present: compile + run, answer `{ok, diagnostics, logs, response, durationMs}`;
//!   2. port absent: an honest business failure (`ok: false`, "NOT executed"), never a pretend run.
//!
//! Lifecycle hooks (mapped like `workflow_create`): `validateInput` -> `validate_input` (exactly
//! one of `code` / `path`), `resolveInput` -> `resolve_input` (skill gate, then `path` is read
//! whole into `code`), `prepareApproval` -> `prepare_approval`, handler -> `call`.
//!
//! DOCUMENTED ASSUMPTIONS / PINNED (not in the exported reference closure):
//!   * `serializeWorkflowArtifact` (core): per the `get-workflow-run` contract comment a string
//!     artifact is returned as is, everything else as pretty JSON (2-space indent). `None` (the
//!     script returned no value) is the "undefined" case.
//!   * The `DynamicWorkflowSnippetPort` (bootstrap's compile + sandbox + world-read face) is a
//!     trait here ([`DynamicWorkflowSnippetPort`]); no stock implementation exists in Rust yet.
//!     `@zcode/dynamic-workflow` `createWorkflowProgram` / `collectDiagnostics` / `collectSites` /
//!     `collectWorldRunCommands` / `SNIPPET_FACADE_DTS` are not ported, so the approval gate is
//!     a CONSERVATIVE token scan ([`snippet_may_run_commands`]): any plausible `world.run`
//!     mention asks. False positives (an extra ask) are accepted, false negatives are not. The
//!     reference additionally lets a snippet that does not compile skip the ask; the scan cannot
//!     tell, so such a snippet asks only when it also mentions `world.run`.
//!   * The `/* zcode-workflow` sentinel and the model picker format are only used through
//!     `workflow_support` (the snippet itself never parses a metadata block: `path` is read whole).

use crate::approval::ToolApprovalGate;
use crate::contract::{self, format_violations};
use crate::messaging::{budget_tokens, call_info};
use crate::workflow_support::*;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

pub const EVAL_WORKFLOW_SNIPPET_TOOL_NAME: &str = "EvalWorkflowSnippet";
/// Wall clock default / bounds of the snippet (contract constants).
pub const EVAL_WORKFLOW_SNIPPET_DEFAULT_TIMEOUT_MS: u64 = 60_000;
pub const EVAL_WORKFLOW_SNIPPET_MAX_TIMEOUT_MS: u64 = 600_000;
pub const EVAL_WORKFLOW_SNIPPET_MIN_TIMEOUT_MS: u64 = 1_000;
/// Bounds of the captured logs (the service truncates; the tool only renders).
pub const EVAL_WORKFLOW_SNIPPET_MAX_LOGS: usize = 100;
pub const EVAL_WORKFLOW_SNIPPET_MAX_LOG_CHARS: usize = 2_048;
pub const EVAL_WORKFLOW_SNIPPET_MAX_ARTIFACT_BYTES: usize = 256 * 1024;
/// Outer tool timeout: the inner `timeoutMs` always arrives first.
pub const EVAL_WORKFLOW_SNIPPET_TOOL_TIMEOUT_MS: u64 = 660_000;

pub const EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR: &str = "Provide exactly one snippet source: `code` for the snippet inline, or `path` for a file holding it. Passing both, or neither, is ambiguous.";
pub const NOT_EXECUTED_NOTE: &str = "NOTE: The snippet was NOT executed — fix the errors above and call the tool again.";
pub const UNAVAILABLE_NOTE: &str = "NOTE: The snippet was NOT executed — snippet evaluation is not available in this session.";
pub const EVAL_WORKFLOW_SNIPPET_FAILURE_CODE: i64 = 400;

/// Zod key order of the input schema (parse output follows it).
const INPUT_KEY_ORDER: [&str; 3] = ["code", "path", "timeoutMs"];

/// TS `EVAL_WORKFLOW_SNIPPET_TOOL_DESCRIPTION` (the contract dump carries the same text).
pub fn eval_workflow_snippet_description() -> String {
    contract::get(EVAL_WORKFLOW_SNIPPET_TOOL_NAME).unwrap().provider_description()
}

// ---------------------------------------------------------------------------
// Port (TS `DynamicWorkflowSnippetPort`)
// ---------------------------------------------------------------------------

/// TS `evalSnippet` request.
#[derive(Debug, Clone)]
pub struct SnippetRequest {
    pub code: String,
    pub cwd: String,
    pub timeout_ms: u64,
    /// `resolveTraceContext` (traceId/spanId/parentSpanId/sessionId/turnId).
    pub trace: Value,
    /// The session's cancel flag (TS `abortSignal`): the host kills the sandbox when it flips.
    pub cancel: Arc<AtomicBool>,
}

/// TS `error` of a failed snippet run (`code` is the engine's structured code, `message` its text).
#[derive(Debug, Clone, PartialEq)]
pub struct SnippetError {
    pub code: String,
    pub message: String,
}

/// TS `evalSnippet` result union (`kind`: diagnostics | failed | completed).
#[derive(Debug, Clone, PartialEq)]
pub enum SnippetResult {
    /// The snippet did not compile.
    Diagnostics(Vec<WorkflowDiagnostic>),
    /// Timeout / throw / cap. `logs` are the `log()` events captured before the failure.
    Failed { error: SnippetError, logs: Vec<String>, logs_truncated: bool },
    /// Ran to a return. `artifact` is `None` when the snippet returned no value.
    Completed { artifact: Option<Value>, logs: Vec<String>, logs_truncated: bool },
}

pub trait DynamicWorkflowSnippetPort: Send + Sync {
    /// `Err` is a port failure (surfaces as a failed tool call with that final message).
    fn eval_snippet(&self, request: SnippetRequest) -> Result<SnippetResult, String>;
}

// ---------------------------------------------------------------------------
// Saved-workflow files stub: `path` reads never parse a metadata block
// ---------------------------------------------------------------------------

/// `read_workflow_script_file(.., parse_frontmatter = false)` only needs the sentinel text; the
/// snippet never resolves or parses saved workflows.
struct NoSavedFiles;
impl SavedWorkflowFiles for NoSavedFiles {
    fn resolve(&self, _cwd: &Path, _name: &str, _scope: Option<&str>) -> Result<SavedResolved, SavedResolveFailure> {
        Err(SavedResolveFailure::NotFound)
    }
    fn list_names(&self, _cwd: &Path, _scope: &str) -> Vec<String> {
        vec![]
    }
    fn parse(&self, _source: &str) -> Result<ParsedScriptFile, ParseFailure> {
        Err(ParseFailure { reason: "unsupported".into(), detail: "snippets carry no metadata block".into() })
    }
    fn validate_args(&self, _declaration: Option<&Value>, _args: Option<&Value>) -> Result<Value, Vec<String>> {
        Ok(json!({}))
    }
}

// ---------------------------------------------------------------------------
// Tool
// ---------------------------------------------------------------------------

pub struct EvalWorkflowSnippet {
    /// TS `context.dynamicWorkflowSnippetPort` (absent = honest "not available" failure).
    pub port: Option<Arc<dyn DynamicWorkflowSnippetPort>>,
    /// TS `context.hasLoadedSkill` (absent = skill gate open).
    pub skill_probe: Option<SkillProbe>,
}

impl Default for EvalWorkflowSnippet {
    fn default() -> Self {
        Self::new()
    }
}

impl EvalWorkflowSnippet {
    pub fn new() -> Self {
        Self { port: None, skill_probe: None }
    }
    pub fn with_port(mut self, p: Arc<dyn DynamicWorkflowSnippetPort>) -> Self {
        self.port = Some(p);
        self
    }
    pub fn with_skill_probe(mut self, p: SkillProbe) -> Self {
        self.skill_probe = Some(p);
        self
    }
}

/// `EvalWorkflowSnippetInputSchema.safeParse` (strict; min/max from the contract dump).
fn schema_violations(input: &Value) -> Vec<contract::Violation> {
    match contract::validate(&contract::get(EVAL_WORKFLOW_SNIPPET_TOOL_NAME).expect("EvalWorkflowSnippet contract").input_schema, input) {
        Ok(()) => vec![],
        Err(v) => v,
    }
}

/// The parsed (zod output) view: keys in schema order.
struct Parsed {
    map: Map<String, Value>,
}

impl Parsed {
    fn parse(input: &Value) -> Result<Parsed, Vec<contract::Violation>> {
        let v = schema_violations(input);
        if !v.is_empty() {
            return Err(v);
        }
        let obj = input.as_object().cloned().unwrap_or_default();
        let mut map = Map::new();
        for k in INPUT_KEY_ORDER {
            if let Some(val) = obj.get(k) {
                map.insert(k.to_string(), val.clone());
            }
        }
        Ok(Parsed { map })
    }
    fn code(&self) -> Option<&str> {
        self.map.get("code").and_then(Value::as_str)
    }
    fn path(&self) -> Option<&str> {
        self.map.get("path").and_then(Value::as_str)
    }
    fn timeout_ms(&self) -> Option<u64> {
        self.map.get("timeoutMs").and_then(Value::as_u64)
    }
}

/// TS `validateEvalWorkflowSnippetInput`: exactly one source, only for MODEL input (after
/// normalisation both `code` and `path` together is the legal executed shape).
pub fn validate_eval_workflow_snippet_input(input: &Value) -> Result<(), HandlerFailure> {
    let Ok(p) = Parsed::parse(input) else { return Ok(()) };
    if p.code().is_some() == p.path().is_some() {
        return Err(failure(EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR));
    }
    Ok(())
}

/// TS `resolveEvalWorkflowSnippetInput`: `path` is read whole (no metadata block) into `code`;
/// the path becomes absolute so the approval gate and the handler see the same bytes.
pub fn resolve_eval_workflow_snippet_input(input: &Value, cwd: &Path) -> Result<Value, HandlerFailure> {
    let Ok(p) = Parsed::parse(input) else { return Ok(input.clone()) };
    let Some(path) = p.path() else { return Ok(input.clone()) };
    let file = read_workflow_script_file(&NoSavedFiles, cwd, path, false).map_err(failure)?;
    let mut map = p.map.clone();
    map.insert("code".into(), json!(file.source));
    map.insert("path".into(), json!(file.path));
    let mut out = Map::new();
    for k in INPUT_KEY_ORDER {
        if let Some(v) = map.get(k) {
            out.insert(k.to_string(), v.clone());
        }
    }
    Ok(Value::Object(out))
}

/// TS `serializeWorkflowArtifact` (ASSUMPTION, see header): string as is, anything else pretty
/// JSON; `None` = no value.
pub fn serialize_workflow_artifact(artifact: Option<&Value>) -> Option<String> {
    match artifact? {
        Value::String(s) => Some(s.clone()),
        v => Some(serde_json::to_string_pretty(v).unwrap_or_else(|_| "null".into())),
    }
}

/// TS `renderLogs`: logs go into `response` (the model face only sees `response`).
fn render_logs(logs: &[String], truncated: bool) -> Vec<String> {
    if logs.is_empty() {
        return vec![];
    }
    let mut out = vec![String::new(), "Logs:".to_string()];
    out.extend(logs.iter().map(|m| format!("- {m}")));
    if truncated {
        out.push("- … (logs truncated)".to_string());
    }
    out
}

// ---------------------------------------------------------------------------
// Conservative approval scan (stand-in for collectWorldRunCommands)
// ---------------------------------------------------------------------------

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Skip whitespace and JS comments starting at byte `i`.
fn skip_trivia(s: &str, mut i: usize) -> usize {
    loop {
        let rest = &s[i..];
        let trimmed = rest.trim_start();
        i += rest.len() - trimmed.len();
        let rest = &s[i..];
        if rest.starts_with("//") {
            i += rest.find('\n').map(|n| n + 1).unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            i += rest[2..].find("*/").map(|n| n + 4).unwrap_or(rest.len());
        } else {
            return i;
        }
    }
}

fn ident_at(s: &str, i: usize) -> &str {
    let rest = &s[i..];
    let end = rest.char_indices().find(|(_, c)| !is_ident_char(*c)).map(|(n, _)| n).unwrap_or(rest.len());
    &rest[..end]
}

/// Whether the snippet plausibly carries a `world.run` command. Conservative by construction:
/// asks when any of these holds (comments and strings are NOT excluded, so a mention in either
/// is a false positive, which is accepted):
///   * a `.run` / `?.run` member access on any receiver;
///   * the string literal `"run"` / `'run'` / `` `run` `` (computed access);
///   * a string literal `"world"` / `'world'` / `` `world` `` (`globalThis["world"]`);
///   * the identifier `world` used in any way other than `world.<name other than run>`
///     (aliasing, destructuring, passing it on, `world[...]`).
pub fn snippet_may_run_commands(code: &str) -> bool {
    for q in ['"', '\'', '`'] {
        for lit in ["run", "world"] {
            if code.contains(&format!("{q}{lit}{q}")) {
                return true;
            }
        }
    }
    let mut from = 0;
    while let Some(off) = code[from..].find("run") {
        let at = from + off;
        from = at + 3;
        let prev = code[..at].chars().next_back();
        let boundary_before = !prev.map(is_ident_char).unwrap_or(false);
        let boundary_after = !code[at + 3..].chars().next().map(is_ident_char).unwrap_or(false);
        if !boundary_before || !boundary_after {
            continue;
        }
        let before = code[..at].trim_end();
        if before.ends_with('.') {
            return true;
        }
    }
    let mut from = 0;
    while let Some(off) = code[from..].find("world") {
        let at = from + off;
        from = at + 5;
        let prev = code[..at].chars().next_back();
        if prev.map(is_ident_char).unwrap_or(false) || code[at + 5..].chars().next().map(is_ident_char).unwrap_or(false) {
            continue;
        }
        let after = skip_trivia(code, at + 5);
        let rest = &code[after..];
        let member = if let Some(r) = rest.strip_prefix("?.") {
            Some(code.len() - r.len())
        } else if rest.starts_with('.') && !rest.starts_with("...") {
            Some(after + 1)
        } else {
            None
        };
        match member {
            None => return true,
            Some(m) => {
                let name_at = skip_trivia(code, m);
                let name = ident_at(code, name_at);
                if name.is_empty() || name == "run" {
                    return true;
                }
            }
        }
    }
    false
}

fn failure_output(f: &HandlerFailure) -> ToolOutput {
    ToolOutput::err(f.message.clone()).with_meta(json!({"result": false, "errorCode": f.error_code, "message": f.message}))
}

fn output(ok: bool, diagnostics: &[WorkflowDiagnostic], logs: &[String], response: String, duration_ms: u64) -> ToolOutput {
    // TS output key order: ok, diagnostics, logs, response, durationMs.
    let meta = json!({
        "ok": ok,
        "diagnostics": diagnostics.iter().map(WorkflowDiagnostic::to_json).collect::<Vec<_>>(),
        "logs": logs,
        "response": response,
        "durationMs": duration_ms,
    });
    // One run, two fields: `ok` in the meta and `is_error` on the output. They must agree, because
    // whichever one a caller reads is what it believes. A failed run (diagnostics, timeout, throw)
    // is a failed call, not a successful call that happens to carry an error in its meta.
    let mut o = ToolOutput::ok(response).with_meta(meta);
    if !ok {
        o.is_error = true;
    }
    o
}

impl Tool for EvalWorkflowSnippet {
    fn name(&self) -> &str {
        EVAL_WORKFLOW_SNIPPET_TOOL_NAME
    }
    fn description(&self) -> String {
        eval_workflow_snippet_description()
    }
    fn input_schema(&self) -> Value {
        contract::get(EVAL_WORKFLOW_SNIPPET_TOOL_NAME).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    /// `patternSources: ["toolName"]`: the input is code text, no path subject.
    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(EVAL_WORKFLOW_SNIPPET_TOOL_NAME).unwrap())
    }

    fn validate_input(&self, _ctx: &ToolCtx, input: &Value) -> Result<(), HandlerFailure> {
        validate_eval_workflow_snippet_input(input)
    }

    fn resolve_input(&self, ctx: &ToolCtx, input: &Value) -> Result<Value, HandlerFailure> {
        // The skill gate runs before the `path` read.
        if let Some(refused) = require_dynamic_workflow_skill(self.skill_probe.as_ref(), EVAL_WORKFLOW_SNIPPET_TOOL_NAME, &call_info(ctx).session_id) {
            return Err(refused);
        }
        resolve_eval_workflow_snippet_input(input, &ctx.cwd())
    }

    /// TS `prepareEvalWorkflowSnippetApproval`: ask only for a snippet carrying world.run commands
    /// (conservative scan, see header); everything else proceeds silently. Never `alwaysAsk`:
    /// always-allow rules and yolo mode work as for Bash.
    fn prepare_approval(&self, input: &Value) -> Option<ToolApprovalGate> {
        let Ok(parsed) = Parsed::parse(input) else { return Some(ToolApprovalGate::Proceed) };
        let Some(code) = parsed.code() else { return Some(ToolApprovalGate::Proceed) };
        if snippet_may_run_commands(code) {
            Some(ToolApprovalGate::Ask { display: None })
        } else {
            Some(ToolApprovalGate::Proceed)
        }
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let parsed = Parsed::parse(&input)
            .map_err(|v| ToolError::InvalidInput(format_violations(&format!("Invalid input for {EVAL_WORKFLOW_SNIPPET_TOOL_NAME}:"), &v)))?;
        let Some(code) = parsed.code().map(str::to_string) else {
            // Unreachable through the lifecycle: validate rejects "neither", resolve reads `path` into `code`.
            return Err(ToolError::Failed("EvalWorkflowSnippet handler received input without resolved code".into()));
        };
        let cwd_path = ctx.cwd();
        let cwd = cwd_path.to_string_lossy().into_owned();
        // A file-backed snippet reports diagnostics by FILE line (no metadata block: offset 0).
        let location = parsed.path().map(|p| WorkflowScriptLocation {
            kind: LocationKind::Path,
            described: describe_workflow_script_path(p, Some(&cwd)),
            line_offset: 0,
        });
        let started = Instant::now();

        let Some(port) = self.port.clone() else {
            return Ok(output(false, &[], &[], UNAVAILABLE_NOTE.to_string(), 0));
        };

        // The tool runs TypeScript, as its description says, and QuickJS is a JavaScript engine: a
        // type annotation used to reach the sandbox as a SyntaxError the user did not write. Strip
        // through the same front end CreateWorkflow uses, and report its diagnostics here rather
        // than letting the sandbox misname the mistake.
        let (compiled, strip_diagnostics, _hash) = reev_workflow::script::TsFrontEnd::compile(&code);
        if !strip_diagnostics.is_empty() || compiled.is_none() {
            let diagnostics: Vec<WorkflowDiagnostic> = strip_diagnostics
                .iter()
                .map(|d| WorkflowDiagnostic { code: None, line: d.line, column: d.column, message: d.message.clone() })
                .collect();
            let mut lines = vec!["The snippet has errors:".to_string()];
            lines.extend(format_workflow_diagnostic_lines(&diagnostics, location.as_ref()));
            lines.push(String::new());
            lines.push(NOT_EXECUTED_NOTE.to_string());
            return Ok(output(false, &diagnostics, &[], lines.join("\n"), started.elapsed().as_millis() as u64));
        }
        let code = compiled.unwrap_or(code);

        let info = call_info(ctx);
        let result = port
            .eval_snippet(SnippetRequest {
                code,
                cwd,
                timeout_ms: parsed.timeout_ms().unwrap_or(EVAL_WORKFLOW_SNIPPET_DEFAULT_TIMEOUT_MS),
                trace: info.trace(),
                cancel: ctx.cancel.clone(),
            })
            .map_err(ToolError::Failed)?;
        let duration_ms = started.elapsed().as_millis() as u64;

        match result {
            SnippetResult::Diagnostics(diagnostics) => {
                let mut lines = vec!["The snippet has errors:".to_string()];
                lines.extend(format_workflow_diagnostic_lines(&diagnostics, location.as_ref()));
                lines.push(String::new());
                lines.push(NOT_EXECUTED_NOTE.to_string());
                Ok(output(false, &diagnostics, &[], lines.join("\n"), duration_ms))
            }
            SnippetResult::Failed { error, logs, logs_truncated } => {
                let mut lines = vec![format!("The snippet failed ({}): {}", error.code, error.message)];
                lines.extend(render_logs(&logs, logs_truncated));
                Ok(output(false, &[], &logs, lines.join("\n"), duration_ms))
            }
            SnippetResult::Completed { artifact, logs, logs_truncated } => {
                let serialized = serialize_workflow_artifact(artifact.as_ref());
                let mut lines = vec![
                    format!("The snippet completed in {duration_ms}ms."),
                    match serialized {
                        None => "It returned no value.".to_string(),
                        Some(s) => format!("Return value:\n{s}"),
                    },
                ];
                lines.extend(render_logs(&logs, logs_truncated));
                Ok(output(true, &[], &logs, lines.join("\n"), duration_ms))
            }
        }
    }
}

/// Convert a hook failure into the tool-result the registry returns for it
/// (`{result:false, errorCode, message}` meta, `is_error` output).
pub fn handler_failure_output(f: &HandlerFailure) -> ToolOutput {
    failure_output(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};
    use std::sync::Mutex;

    struct FakePort {
        reqs: Mutex<Vec<SnippetRequest>>,
        result: Mutex<Result<SnippetResult, String>>,
    }
    impl FakePort {
        fn new(r: Result<SnippetResult, String>) -> Arc<FakePort> {
            Arc::new(FakePort { reqs: Mutex::new(vec![]), result: Mutex::new(r) })
        }
    }
    impl DynamicWorkflowSnippetPort for FakePort {
        fn eval_snippet(&self, request: SnippetRequest) -> Result<SnippetResult, String> {
            self.reqs.lock().unwrap().push(request);
            self.result.lock().unwrap().clone()
        }
    }
    fn completed(artifact: Option<Value>, logs: &[&str], trunc: bool) -> SnippetResult {
        SnippetResult::Completed { artifact, logs: logs.iter().map(|s| s.to_string()).collect(), logs_truncated: trunc }
    }
    fn msg(r: Result<(), HandlerFailure>) -> String {
        r.unwrap_err().message
    }

    /// The tool runs TypeScript (its description says so) and QuickJS is a JavaScript engine, so a
    /// type annotation has to be stripped before the request or the sandbox reports a SyntaxError
    /// the user did not write. The strip preserves line structure, which is what lets the
    /// diagnostics point at the model's own line rather than at a rewritten one.
    #[test]
    fn a_typescript_snippet_reaches_the_port_as_javascript_on_the_same_lines() {
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let port = FakePort::new(Ok(completed(Some(json!(2)), &[], false)));
        let src = "const n: number = 4;\nconst label: string = 'x';\nreturn n;";
        let o = EvalWorkflowSnippet::new().with_port(port.clone())
            .call(&ctx, json!({"code": src}))
            .unwrap();
        let reqs = port.reqs.lock().unwrap();
        let sent = &reqs[0].code;
        assert!(!sent.contains(": number") && !sent.contains(": string"), "a type annotation reached the sandbox: {sent}");
        assert_eq!(sent.lines().count(), src.lines().count(), "the strip changed the line structure: {sent}");
        assert_eq!(o.meta["ok"], json!(true));
    }

    /// A snippet the front end rejects is reported as diagnostics and never reaches the sandbox, so
    /// the model sees its own line and column instead of a runtime error from a mangled script.
    #[test]
    fn a_snippet_the_strip_rejects_reports_diagnostics_and_runs_nothing() {
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let port = FakePort::new(Ok(completed(None, &[], false)));
        let src = "interface A { x: number }\ninterface A { y: string }\nreturn 1;";
        let o = EvalWorkflowSnippet::new().with_port(port.clone())
            .call(&ctx, json!({"code": src}))
            .unwrap();
        assert!(port.reqs.lock().unwrap().is_empty(), "a rejected snippet still reached the sandbox");
        assert_eq!(o.meta["ok"], json!(false));
        let diags = o.meta["diagnostics"].as_array().cloned().unwrap_or_default();
        assert!(!diags.is_empty(), "no diagnostic came back: {}", o.text);
        assert_eq!(diags[0]["line"], json!(2), "the diagnostic does not point at the duplicate's line: {:?}", diags[0]);
    }

    /// Two fields describe one run: `is_error` on the output and `ok` in the meta. A failed run must
    /// not disagree with itself, because whichever field a caller reads decides what it believes.
    #[test]
    fn a_failed_snippet_says_so_in_both_fields() {
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let port = FakePort::new(Ok(SnippetResult::Failed {
            error: SnippetError { code: "timeout".into(), message: "the snippet timed out".into() },
            logs: vec![],
            logs_truncated: false,
        }));
        let o = EvalWorkflowSnippet::new().with_port(port).call(&ctx, json!({"code": "await 1", "timeoutMs": 1000})).unwrap();
        assert_eq!(o.meta["ok"], json!(false));
        assert!(o.is_error, "is_error and meta.ok disagree about the same run: {}", o.text);
        // a completed run agrees the other way
        let port = FakePort::new(Ok(completed(Some(json!(1)), &[], false)));
        let o = EvalWorkflowSnippet::new().with_port(port).call(&ctx, json!({"code": "1"})).unwrap();
        assert_eq!(o.meta["ok"], json!(true));
        assert!(!o.is_error, "{}", o.text);
    }

    #[test]
    fn source_xor() {
        let t = EvalWorkflowSnippet::new();
        let ctx = ctx_for_tests(Path::new("/tmp"));
        assert_eq!(msg(t.validate_input(&ctx, &json!({}))), EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR);
        assert_eq!(msg(t.validate_input(&ctx, &json!({"code": "a", "path": "b"}))), EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR);
        assert!(t.validate_input(&ctx, &json!({"code": "a"})).is_ok());
        assert!(t.validate_input(&ctx, &json!({"path": "b", "timeoutMs": 5000})).is_ok());
        // schema failures are the executor's business, not the XOR check's
        assert!(t.validate_input(&ctx, &json!({"code": "a", "bogus": 1})).is_ok());
        assert_eq!(t.validate_input(&ctx, &json!({})).unwrap_err().error_code, 400);
    }

    #[test]
    fn schema_bounds() {
        assert!(Parsed::parse(&json!({"code": ""})).is_err());
        assert!(Parsed::parse(&json!({"code": "a", "timeoutMs": 999})).is_err());
        assert!(Parsed::parse(&json!({"code": "a", "timeoutMs": 600_001})).is_err());
        assert!(Parsed::parse(&json!({"code": "a", "timeoutMs": 1.5})).is_err());
        assert!(Parsed::parse(&json!({"code": "a", "timeoutMs": 1000})).is_ok());
        assert!(Parsed::parse(&json!({"code": "a", "timeoutMs": 600_000})).is_ok());
        // resolved shape (code + path together) is legal at runtime
        assert!(Parsed::parse(&json!({"code": "a", "path": "/x"})).is_ok());
        let t = EvalWorkflowSnippet::new();
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let e = t.call(&ctx, json!({"code": "a", "extra": 1})).unwrap_err();
        assert!(e.to_string().starts_with("invalid input: Invalid input for EvalWorkflowSnippet:"));
    }

    #[test]
    fn resolve_reads_path_whole_and_absolutises() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = EvalWorkflowSnippet::new();
        // inline: identity
        let inline = json!({"code": "return 1;", "timeoutMs": 2000});
        assert_eq!(t.resolve_input(&ctx, &inline).unwrap(), inline);
        // a file that begins with the sentinel is code, not a metadata block
        let body = "/* zcode-workflow\nname: x\n*/\nreturn 2;\n";
        std::fs::write(dir.path().join("s.ts"), body).unwrap();
        let out = t.resolve_input(&ctx, &json!({"path": "s.ts", "timeoutMs": 3000})).unwrap();
        let abs = crate::perm::normalize(&dir.path().join("s.ts")).to_string_lossy().into_owned();
        assert_eq!(out, json!({"code": body, "path": abs, "timeoutMs": 3000}));
        assert_eq!(out.as_object().unwrap().keys().collect::<Vec<_>>(), ["code", "path", "timeoutMs"]);
        // Arabic content survives byte for byte
        std::fs::write(dir.path().join("ع.ts"), "log(`تم`);").unwrap();
        let out = t.resolve_input(&ctx, &json!({"path": "ع.ts"})).unwrap();
        assert_eq!(out["code"], "log(`تم`);");
    }

    #[test]
    fn resolve_failures_mimic_node_fs_errors() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = EvalWorkflowSnippet::new();
        let f = t.resolve_input(&ctx, &json!({"path": "nope.ts"})).unwrap_err();
        assert_eq!(f.error_code, 400);
        assert_eq!(
            f.message,
            "The workflow script file nope.ts could not be read: ENOENT: no such file or directory, open '".to_string()
                + &crate::perm::normalize(&dir.path().join("nope.ts")).to_string_lossy()
                + "'. Pass `path` for a file that exists, or submit the script inline."
        );
        std::fs::create_dir(dir.path().join("d")).unwrap();
        let f = t.resolve_input(&ctx, &json!({"path": "d"})).unwrap_err();
        assert!(f.message.contains("EISDIR: illegal operation on a directory, read"), "{}", f.message);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.path().join("locked.ts");
            std::fs::write(&p, "x").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000)).unwrap();
            // root ignores mode bits; only assert when the read really fails
            if std::fs::read(&p).is_err() {
                let f = t.resolve_input(&ctx, &json!({"path": "locked.ts"})).unwrap_err();
                assert!(f.message.contains("EACCES: permission denied, open '"), "{}", f.message);
            }
        }
    }

    #[test]
    fn skill_gate_runs_before_the_path_read() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let probe: SkillProbe = Arc::new(|_, _| false);
        let t = EvalWorkflowSnippet::new().with_skill_probe(probe);
        // the file does not exist, yet the refusal is the skill gate's
        let f = t.resolve_input(&ctx, &json!({"path": "nope.ts"})).unwrap_err();
        assert_eq!(f.error_code, 428);
        assert!(f.message.starts_with("EvalWorkflowSnippet needs the `dynamic-workflows` skill loaded"), "{}", f.message);
        let loaded: SkillProbe = Arc::new(|n, _| n == "dynamic-workflows");
        let t = EvalWorkflowSnippet::new().with_skill_probe(loaded);
        assert!(t.resolve_input(&ctx, &json!({"code": "1"})).is_ok());
    }

    #[test]
    fn no_port_is_an_honest_failure() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let o = EvalWorkflowSnippet::new().call(&ctx, json!({"code": "return 1;"})).unwrap();
        // Moved, not loosened: the meta already said ok:false, and a snippet that could not run is a
        // failed call. The flag now agrees with the meta instead of contradicting it.
        assert!(o.is_error);
        assert_eq!(o.text, UNAVAILABLE_NOTE);
        assert_eq!(o.meta, json!({"ok": false, "diagnostics": [], "logs": [], "response": UNAVAILABLE_NOTE, "durationMs": 0}));
    }

    #[test]
    fn completed_renders_value_and_logs() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let port = FakePort::new(Ok(completed(Some(json!({"n": 1, "s": ["a"]})), &["one", "two"], true)));
        let t = EvalWorkflowSnippet::new().with_port(port.clone());
        let o = t.call(&ctx, json!({"code": "return {n:1}", "timeoutMs": 5000})).unwrap();
        assert!(!o.is_error);
        assert!(o.text.starts_with("The snippet completed in "), "{}", o.text);
        assert!(o.text.contains("ms.\nReturn value:\n{\n  \"n\": 1,\n  \"s\": [\n    \"a\"\n  ]\n}\n\nLogs:\n- one\n- two\n- … (logs truncated)"), "{}", o.text);
        assert_eq!(o.meta["ok"], true);
        assert_eq!(o.meta["logs"], json!(["one", "two"]));
        assert_eq!(o.meta["response"], o.text);
        assert_eq!(o.meta.as_object().unwrap().keys().collect::<Vec<_>>(), ["ok", "diagnostics", "logs", "response", "durationMs"]);
        // request: code, cwd, caller timeout, shared cancel flag
        let r = port.reqs.lock().unwrap()[0].clone();
        assert_eq!((r.code.as_str(), r.timeout_ms), ("return {n:1}", 5000));
        assert_eq!(r.cwd, dir.path().to_string_lossy());
        assert!(Arc::ptr_eq(&r.cancel, &ctx.cancel));
        // default timeout when omitted
        t.call(&ctx, json!({"code": "x"})).unwrap();
        assert_eq!(port.reqs.lock().unwrap()[1].timeout_ms, 60_000);
    }

    #[test]
    fn artifact_serialisation_cases() {
        assert_eq!(serialize_workflow_artifact(None), None);
        assert_eq!(serialize_workflow_artifact(Some(&json!("plain"))), Some("plain".into()));
        assert_eq!(serialize_workflow_artifact(Some(&json!(3))), Some("3".into()));
        assert_eq!(serialize_workflow_artifact(Some(&Value::Null)), Some("null".into()));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = EvalWorkflowSnippet::new().with_port(FakePort::new(Ok(completed(None, &[], false))));
        let o = t.call(&ctx, json!({"code": "x"})).unwrap();
        assert!(o.text.ends_with("ms.\nIt returned no value."), "{}", o.text);
        assert_eq!(o.meta["ok"], true);
    }

    #[test]
    fn failed_run_reports_code_and_logs() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let r = SnippetResult::Failed {
            error: SnippetError { code: "timeout".into(), message: "snippet exceeded 1000ms".into() },
            logs: vec!["before".into()],
            logs_truncated: false,
        };
        let o = EvalWorkflowSnippet::new().with_port(FakePort::new(Ok(r))).call(&ctx, json!({"code": "x"})).unwrap();
        // Same move: the run failed, the meta says ok:false, so the flag says error too.
        assert!(o.is_error);
        assert_eq!(o.text, "The snippet failed (timeout): snippet exceeded 1000ms\n\nLogs:\n- before");
        assert_eq!(o.meta["ok"], false);
        assert_eq!(o.meta["logs"], json!(["before"]));
        // no logs: no Logs section
        let r = SnippetResult::Failed { error: SnippetError { code: "thrown".into(), message: "boom".into() }, logs: vec![], logs_truncated: false };
        let o = EvalWorkflowSnippet::new().with_port(FakePort::new(Ok(r))).call(&ctx, json!({"code": "x"})).unwrap();
        assert_eq!(o.text, "The snippet failed (thrown): boom");
        assert!(o.is_error, "a thrown snippet is a failed call");
    }

    #[test]
    fn diagnostics_inline_and_file_lines() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let d = vec![WorkflowDiagnostic { code: Some(2304), line: 2, column: 5, message: "Cannot find name 'x'.".into() }];
        let t = EvalWorkflowSnippet::new().with_port(FakePort::new(Ok(SnippetResult::Diagnostics(d.clone()))));
        let o = t.call(&ctx, json!({"code": "a\nb"})).unwrap();
        assert_eq!(o.text, format!("The snippet has errors:\nL2:C5 Cannot find name 'x'.\n\n{NOT_EXECUTED_NOTE}"));
        assert_eq!(o.meta["diagnostics"], json!([{"code": 2304, "column": 5, "line": 2, "message": "Cannot find name 'x'."}]));
        assert_eq!(o.meta["ok"], false);
        // path source: `{described}:L{line}:C{col}`, relative to cwd, offset 0
        let abs = dir.path().join("s.ts").to_string_lossy().into_owned();
        let o = t.call(&ctx, json!({"code": "a\nb", "path": abs})).unwrap();
        assert_eq!(o.text, format!("The snippet has errors:\ns.ts:L2:C5 Cannot find name 'x'.\n\n{NOT_EXECUTED_NOTE}"));
        // diagnostics array itself is unchanged by the location
        assert_eq!(o.meta["diagnostics"][0]["line"], 2);
    }

    #[test]
    fn port_failure_surfaces_as_failed_call() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = EvalWorkflowSnippet::new().with_port(FakePort::new(Err("sandbox crashed".into())));
        let e = t.call(&ctx, json!({"code": "x"})).unwrap_err();
        assert_eq!(e, ToolError::Failed("sandbox crashed".into()));
    }

    #[test]
    fn approval_gate_is_a_conservative_scan() {
        let ask = |code: &str| snippet_may_run_commands(code);
        // asks
        assert!(ask("const r = await world.run({cmd: 'ls'});"));
        assert!(ask("await world . run (x)"));
        assert!(ask("world?.run(x)"));
        assert!(ask("world\n  .run(x)"));
        assert!(ask("world /* c */ . /* d */ run(x)"));
        assert!(ask("world['run'](x)"));
        assert!(ask("world[k](x)"));
        assert!(ask("const w = world; w.run(1)"));
        assert!(ask("const { run } = world;"));
        assert!(ask("helper(world)"));
        assert!(ask("globalThis[\"world\"]"));
        assert!(ask("obj.run(1)"));
        assert!(ask("x?.run(1)"));
        assert!(ask("const k = `run`;"));
        // quiet: pure reads / logic
        assert!(!ask("const f = await world.files.glob('**/*.ts'); return f.length;"));
        assert!(!ask("const g = await world.git.status(); log(g);"));
        assert!(!ask("return [1,2,3].map(x => x * 2);"));
        assert!(!ask("const runner = 1; const hello_world = 2; return runner + hello_world;"));
        assert!(!ask("const rerun = 1; return rerun;"));
        assert!(!ask("function run() { return 1 } return run();"));
        // the gate over the input shape
        let t = EvalWorkflowSnippet::new();
        assert_eq!(t.prepare_approval(&json!({"code": "return 1;"})), Some(ToolApprovalGate::Proceed));
        assert_eq!(t.prepare_approval(&json!({"code": "world.run({cmd:'x'})"})), Some(ToolApprovalGate::Ask { display: None }));
        // invalid / unresolved shapes proceed to the handler
        assert_eq!(t.prepare_approval(&json!({"bogus": 1})), Some(ToolApprovalGate::Proceed));
        assert_eq!(t.prepare_approval(&json!({"path": "x"})), Some(ToolApprovalGate::Proceed));
    }

    #[test]
    fn tool_metadata_matches_the_contract() {
        let t = EvalWorkflowSnippet::new();
        assert_eq!(t.name(), "EvalWorkflowSnippet");
        assert!(t.description().contains("Pass `code` (inline) or `path`"));
        assert!(!t.always_ask(), "snippets follow the standard permission flow, not alwaysAsk");
        assert_eq!(t.ask_allow_always(), None);
        assert_eq!(t.permission_target(&json!({"path": "x"})), None);
        assert_eq!(t.max_output_tokens(), Some(6000));
        assert_eq!(t.input_schema()["additionalProperties"], false);
    }

    #[test]
    fn registry_lifecycle_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let port = FakePort::new(Ok(completed(Some(json!("ok")), &[], false)));
        let mut reg = Registry::new();
        reg.register(Arc::new(EvalWorkflowSnippet::new().with_port(port.clone())));
        // XOR failure: business failure with meta, before anything runs
        let o = reg.execute(&ctx, "EvalWorkflowSnippet", json!({"code": "a", "path": "b"}));
        assert!(o.is_error);
        assert_eq!(o.text, EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR);
        assert_eq!(o.meta, json!({"result": false, "errorCode": 400, "message": EVAL_WORKFLOW_SNIPPET_SOURCE_ERROR}));
        assert!(port.reqs.lock().unwrap().is_empty());
        // missing file: handler failure mapping
        let o = reg.execute(&ctx, "EvalWorkflowSnippet", json!({"path": "missing.ts"}));
        assert!(o.is_error && o.text.contains("ENOENT: no such file or directory, open '"), "{}", o.text);
        assert_eq!(o.meta["errorCode"], 400);
        // inline run
        let o = reg.execute(&ctx, "EvalWorkflowSnippet", json!({"code": "return 'ok'"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("Return value:\nok"), "{}", o.text);
        // path run: the file's bytes reach the port; prepare once then execute_resolved
        std::fs::write(dir.path().join("p.ts"), "world.run({cmd:'echo'})").unwrap();
        let resolved = reg.prepare_input(&ctx, "EvalWorkflowSnippet", &json!({"path": "p.ts"})).unwrap();
        assert_eq!(resolved["code"], "world.run({cmd:'echo'})");
        let gate = reg.get("EvalWorkflowSnippet").unwrap().prepare_approval(&resolved);
        assert!(matches!(gate, Some(ToolApprovalGate::Ask { .. })));
        let o = reg.execute_resolved(&ctx, "EvalWorkflowSnippet", resolved, None);
        assert!(!o.is_error, "{}", o.text);
        assert_eq!(port.reqs.lock().unwrap().last().unwrap().code, "world.run({cmd:'echo'})");
    }
}
