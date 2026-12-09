//! FillWorkflowHole, ported from `core/src/tool/handlers/fill-workflow-hole.ts`,
//! `fill-workflow-hole-resolve.ts`, `fill-workflow-hole-splice.ts`,
//! `fill-workflow-hole-description.ts` and `contracts/src/tools/fill-workflow-hole.ts`.
//!
//! Supplies the body of a hole a RUNNING dynamic-workflow run is waiting at. Starts nothing: the
//! splice, compile, site-stability check and draft rewrite all live behind [`FillHolePort`]
//! (`port.fillHole` in the reference). The handler writes an inline body to a fill file first,
//! calls the port, anchors diagnostics to the file they landed in and, on success, mints the
//! display payload from the effective script the port returns.
//!
//! PINNED (not in the closure, behind ports): the `DynamicWorkflowRunPort` fill half
//! ([`FillHolePort`]; its field shapes are INFERRED from how the reference reads them), the
//! analyzer package's `spliceHoleBody`/`collectSites` ([`HoleSplicer`], used only for the approval
//! preview), and analysis/graph/display ([`WorkflowScriptAnalyzer`]). `recordReadFileStateMetadata`
//! (resume hydration) is not ported.

use crate::approval::{AskAllowAlways, ToolApprovalGate};
use crate::contract::{self, format_violations, Violation};
use crate::messaging::{budget_tokens, call_info};
use crate::workflow_support::*;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

pub const FILL_WORKFLOW_HOLE_TOOL_NAME: &str = "FillWorkflowHole";

pub const FILL_WORKFLOW_HOLE_SOURCE_ERROR: &str = "Provide exactly one body source: `script` for the hole's statements written inline, or `path` for a file holding them (usually the fill file a rejected attempt was saved to). Passing both, or neither, is ambiguous.";

/// `FILL_WORKFLOW_HOLE_ERROR_CODE`.
pub const FILL_UNAVAILABLE: i64 = 31;
pub const HOLE_NOT_WAITING: i64 = 32;
pub const FILL_UNCHANGED: i64 = 33;
pub const FILL_FILE: i64 = 34;
pub const IDS_UNSTABLE: i64 = 35;
pub const BODY_UNAVAILABLE: i64 = 36;
/// Input-level violation code (same 400 as CreateWorkflow / AmendWorkflow).
pub const FILL_WORKFLOW_HOLE_INPUT_FAILURE_CODE: i64 = 400;
/// `WORKFLOW_RUN_INTROSPECTION_ERROR_CODE.RUN_NOT_FOUND`.
pub const RUN_NOT_FOUND_CODE: i64 = 2;

// ---------------------------------------------------------------------------
// Ports
// ---------------------------------------------------------------------------

/// One entry of the run snapshot's `holes` table.
#[derive(Debug, Clone, PartialEq)]
pub struct RunHole {
    pub site_id: String,
    pub name: String,
    /// The hole's type argument as written (`Verdict`, `string[]`).
    pub type_text: String,
    pub line: Option<u32>,
    /// Phase names before / after the hole call (notification copy); absent when the compiled script does not say.
    pub before: Option<String>,
    pub after: Option<String>,
    /// `"waiting"` or filled.
    pub state: String,
}

/// The `DynamicWorkflowRunSnapshot` fields this tool reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FillRunSnapshot {
    pub name: Option<String>,
    pub description: Option<String>,
    /// `runStatus`: "stopped" | "completed" | "errored" | running states.
    pub run_status: Option<String>,
    pub stop_reason: Option<String>,
    /// `None` = an older host with no holes table (the port decides).
    pub holes: Option<Vec<RunHole>>,
    pub parent_session_id: Option<String>,
    pub script_path: Option<String>,
    pub model_bindings: Option<Value>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FillDiagnostic {
    /// Required, as in `DynamicWorkflowRunFillHoleDiagnostic.code`.
    pub code: i64,
    pub line: u32,
    pub column: u32,
    pub message: String,
    /// The diagnostic lies inside the fill body (anchored to the fill file).
    pub in_fill: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FillHoleResult {
    Ok { script_text: String, phases_added: Vec<String>, script_path: Option<String> },
    /// `reason` is `compile_failed` (with diagnostics) or a refusal key (`run_not_found`,
    /// `hole_not_waiting`, `fill_ids_unstable`, anything else).
    Refused { reason: String, message: String, diagnostics: Vec<FillDiagnostic> },
}

/// TS `DynamicWorkflowRunPort` fill half (`getTask`, `getScript`, `fillHole`).
pub trait FillHolePort: Send + Sync {
    fn get_task(&self, run_id: &str) -> Option<FillRunSnapshot>;
    fn get_script(&self, run_id: &str) -> Option<String>;
    /// `request` keys: runId, holeId, body, parentSessionId, toolCallId, trace.
    fn fill_hole(&self, request: Value) -> FillHoleResult;
}

/// Analyzer package `spliceHoleBody(text, collectSites(program), siteId, body)?.text`. Pinned.
pub trait HoleSplicer: Send + Sync {
    /// `None` when the hole is unknown, already filled or the site table cannot be built.
    fn splice(&self, script: &str, hole_site_id: &str, body: &str) -> Option<String>;
}

// ---------------------------------------------------------------------------
// Tool
// ---------------------------------------------------------------------------

struct Preview {
    run_id: String,
    hole_id: String,
    body: String,
    effective_script: String,
    model_bindings: Value,
}

pub struct FillWorkflowHole {
    pub analyzer: Arc<dyn WorkflowScriptAnalyzer>,
    pub port: Option<Arc<dyn FillHolePort>>,
    pub splicer: Option<Arc<dyn HoleSplicer>>,
    pub skill_probe: Option<SkillProbe>,
    /// Single slot: the effective script `resolve_input` spliced for `prepare_approval`.
    preview: Mutex<Option<Preview>>,
    /// Last rejected body per (session, run, hole): a `path` resubmission of the same bytes is
    /// `fill_unchanged`.
    rejected: Mutex<HashMap<String, String>>,
}

impl FillWorkflowHole {
    pub fn new(analyzer: Arc<dyn WorkflowScriptAnalyzer>) -> Self {
        Self { analyzer, port: None, splicer: None, skill_probe: None, preview: Mutex::new(None), rejected: Mutex::new(HashMap::new()) }
    }
    pub fn with_port(mut self, p: Arc<dyn FillHolePort>) -> Self {
        self.port = Some(p);
        self
    }
    pub fn with_splicer(mut self, s: Arc<dyn HoleSplicer>) -> Self {
        self.splicer = Some(s);
        self
    }
    pub fn with_skill_probe(mut self, p: SkillProbe) -> Self {
        self.skill_probe = Some(p);
        self
    }
}

fn rejection_key(session: &str, run_id: &str, hole_id: &str) -> String {
    format!("{session}\u{0}{run_id}\u{0}{hole_id}")
}

/// `isFillWorkflowHoleOwnedRun`: the permission service's owner rule (a run of this session that
/// the user did not stop). Takes the unparsed tool input.
pub fn is_fill_workflow_hole_owned_run(hole: &Value) -> bool {
    hole.get("owned_by_this_session") == Some(&Value::Bool(true))
}

// ---------------------------------------------------------------------------
// Runtime schema (FillWorkflowHoleInputSchema, strict, `hole` backfilled)
// ---------------------------------------------------------------------------

fn runtime_schema() -> &'static Value {
    static S: OnceLock<Value> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = contract::get(FILL_WORKFLOW_HOLE_TOOL_NAME).expect("FillWorkflowHole contract").input_schema.clone();
        let props = s["properties"].as_object_mut().expect("properties");
        props.insert(
            "hole".into(),
            json!({"type": "object", "properties": {
                "name": {"type": "string", "minLength": 1},
                "type": {"type": "string", "minLength": 1},
                "draft_path": {"type": "string", "minLength": 1},
                "line": {"type": "integer", "exclusiveMinimum": 0},
                "owned_by_this_session": {"type": "boolean"}
            }, "required": ["name", "type", "owned_by_this_session"], "additionalProperties": false}),
        );
        s
    })
}

fn parse(input: &Value) -> Result<Map<String, Value>, Vec<Violation>> {
    contract::validate(runtime_schema(), input)?;
    Ok(input.as_object().cloned().unwrap_or_default())
}

fn failure_out(f: &HandlerFailure) -> ToolResult {
    Ok(crate::workflow_create::handler_failure_output(f))
}

fn fail(code: i64, message: String) -> HandlerFailure {
    HandlerFailure { error_code: code, message }
}

fn run_not_found(run_id: &str) -> HandlerFailure {
    fail(RUN_NOT_FOUND_CODE, format!("run_not_found: no workflow run with ID {run_id} exists for this project. Use ListWorkflowRuns to see the runs that do."))
}

fn not_waiting(detail: &str) -> HandlerFailure {
    fail(HOLE_NOT_WAITING, format!("hole_not_waiting: {detail} Nothing was filled."))
}

/// `validateFillWorkflowHoleSource`: exactly one of `script` / `path`, for the model's input only.
pub fn validate_fill_workflow_hole_source(input: &Value) -> Result<(), HandlerFailure> {
    let Ok(p) = parse(input) else { return Ok(()) };
    let n = [p.contains_key("script"), p.contains_key("path")].iter().filter(|b| **b).count();
    if n == 1 {
        Ok(())
    } else {
        Err(fail(FILL_WORKFLOW_HOLE_INPUT_FAILURE_CODE, FILL_WORKFLOW_HOLE_SOURCE_ERROR.to_string()))
    }
}

/// `findWaitingHole`: `Ok(None)` = no holes table (the port decides).
fn find_waiting_hole(snap: &FillRunSnapshot, run_id: &str, hole_id: &str) -> Result<Option<RunHole>, HandlerFailure> {
    match snap.run_status.as_deref() {
        Some("stopped") => {
            return Err(not_waiting(&format!(
                "run {run_id} is stopped ({}), so nothing is waiting at {hole_id}. Resuming a stopped run is not available in this build (ResumeWorkflowRun is not ported yet); start a fresh run from the same script with CreateWorkflow instead; it re-executes every step, including the ones that already ran.",
                snap.stop_reason.as_deref().unwrap_or("unknown reason")
            )))
        }
        Some(s @ ("completed" | "errored")) => return Err(not_waiting(&format!("run {run_id} has already {s}, so nothing is waiting at {hole_id}."))),
        _ => {}
    }
    let Some(holes) = &snap.holes else { return Ok(None) };
    let Some(entry) = holes.iter().find(|h| h.site_id == hole_id) else {
        return Err(not_waiting(&format!(
            "run {run_id} is not waiting at {hole_id}: no hole with that id has been reached (unknown id, or the script has not got there yet). GetWorkflowRun lists the holes it is waiting at."
        )));
    };
    if entry.state != "waiting" {
        return Err(not_waiting(&format!(
            "hole {hole_id} (\"{}\") of run {run_id} is already filled; the branch has resumed with that body. To change what it does, edit the run's draft and use AmendWorkflow.",
            entry.name
        )));
    }
    Ok(Some(entry.clone()))
}

fn fill_file_failure(detail: &str) -> HandlerFailure {
    fail(FILL_FILE, format!("workflow_fill_file_unreadable: {detail}. Pass `path` for the fill file a previous result named, or submit the body inline as `script`. Nothing was filled."))
}

struct FillBody {
    script: String,
    /// Absolute path when the body came from `path`.
    path: Option<String>,
    described: Option<String>,
}

/// `resolveFillBody`: `path` is read byte for byte (no metadata stripping: a fill file holds the
/// statements themselves).
fn resolve_fill_body(model: &Map<String, Value>, cwd: &Path) -> Result<FillBody, HandlerFailure> {
    if let Some(p) = model.get("path").and_then(Value::as_str) {
        let absolute = resolve_workflow_script_file_path(cwd, p);
        let abs_s = absolute.to_string_lossy().into_owned();
        let described = describe_workflow_script_path(&abs_s, Some(&cwd.to_string_lossy()));
        return match std::fs::read(&absolute) {
            Ok(b) => {
                let script = String::from_utf8_lossy(&b).into_owned();
                if script.is_empty() {
                    return Err(fill_file_failure(&format!("{described} is empty")));
                }
                Ok(FillBody { script, path: Some(abs_s), described: Some(described) })
            }
            Err(e) => Err(fill_file_failure(&format!("{described} could not be read: {}", node_fs_error_text(&e, &abs_s)))),
        };
    }
    if let Some(s) = model.get("script").and_then(Value::as_str) {
        return Ok(FillBody { script: s.to_string(), path: None, described: None });
    }
    Err(fail(BODY_UNAVAILABLE, format!("workflow_fill_body_unavailable: {FILL_WORKFLOW_HOLE_SOURCE_ERROR}")))
}

fn node_fs_error_text(e: &std::io::Error, path: &str) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => format!("ENOENT: no such file or directory, open '{path}'"),
        std::io::ErrorKind::PermissionDenied => format!("EACCES: permission denied, open '{path}'"),
        _ => {
            if Path::new(path).is_dir() {
                "EISDIR: illegal operation on a directory, read".to_string()
            } else {
                e.to_string()
            }
        }
    }
}

/// `describeHole`: the `hole` facts block. `owned_by_this_session` folds both conditions (run
/// launched by this session AND not stopped by the user).
fn describe_hole(snap: &FillRunSnapshot, entry: &RunHole, session_id: &str) -> Value {
    let owned = !session_id.is_empty() && snap.parent_session_id.as_deref() == Some(session_id) && snap.stop_reason.as_deref() != Some("user");
    let mut h = Map::new();
    h.insert("name".into(), json!(entry.name));
    h.insert("type".into(), json!(entry.type_text));
    if let Some(p) = &snap.script_path {
        h.insert("draft_path".into(), json!(p));
    }
    if let Some(l) = entry.line {
        h.insert("line".into(), json!(l));
    }
    h.insert("owned_by_this_session".into(), json!(owned));
    Value::Object(h)
}

impl FillWorkflowHole {
    /// `resolveFillWorkflowHoleInput`: the only port read of the lifecycle.
    fn resolve_fill_input(&self, ctx: &ToolCtx, input: &Value) -> Result<Value, HandlerFailure> {
        let Ok(mut model) = parse(input) else { return Ok(input.clone()) };
        let cwd = ctx.cwd();
        // A forged `hole` is overwritten unconditionally.
        model.remove("hole");
        let run_id = model.get("run_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let hole_id = model.get("hole_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let merge = |model: Map<String, Value>, body: &FillBody, hole: Option<Value>| -> Value {
            let mut out = model;
            out.insert("script".into(), json!(body.script));
            if let Some(p) = &body.path {
                out.insert("path".into(), json!(p));
            }
            if let Some(h) = hole {
                out.insert("hole".into(), h);
            }
            Value::Object(out)
        };
        let Some(port) = self.port.clone() else {
            let body = resolve_fill_body(&model, &cwd)?;
            return Ok(merge(model, &body, None));
        };
        let Some(snap) = port.get_task(&run_id) else {
            let base = run_not_found(&run_id);
            return Err(HandlerFailure {
                error_code: base.error_code,
                message: format!("{} Nothing was filled: `run_id` pointed at a run that does not exist \u{2014} take it from the hole notification or from ListWorkflowRuns.", base.message),
            });
        };
        let waiting = find_waiting_hole(&snap, &run_id, &hole_id)?;
        let body = resolve_fill_body(&model, &cwd)?;
        let session = call_info(ctx).session_id;
        if model.contains_key("path") {
            let rejected = crate::lock_recover(&self.rejected).get(&rejection_key(&session, &run_id, &hole_id)).cloned();
            if rejected.as_deref() == Some(body.script.as_str()) {
                let described = body.described.clone().or_else(|| model.get("path").and_then(Value::as_str).map(str::to_string)).unwrap_or_default();
                return Err(fail(
                    FILL_UNCHANGED,
                    format!("fill_unchanged: {described} is byte-for-byte the body that was just rejected for hole {hole_id} of run {run_id}, so resubmitting it would fail the same way. Edit the file first (the diagnostics name the lines), then call FillWorkflowHole again with the same `path`. Nothing was filled."),
                ));
            }
        }
        let hole = waiting.as_ref().map(|w| describe_hole(&snap, w, &session));
        self.remember_preview(port.as_ref(), &run_id, &hole_id, &body.script, &snap);
        Ok(merge(model, &body, hole))
    }

    /// `rememberFillPreview`: any failure only means no preview.
    fn remember_preview(&self, port: &dyn FillHolePort, run_id: &str, hole_id: &str, body: &str, snap: &FillRunSnapshot) {
        *crate::lock_recover(&self.preview) = None;
        let Some(splicer) = &self.splicer else { return };
        let Some(stored) = port.get_script(run_id).filter(|s| !s.is_empty()) else { return };
        let Some(effective) = splicer.splice(&stored, hole_id, body) else { return };
        *crate::lock_recover(&self.preview) = Some(Preview {
            run_id: run_id.to_string(),
            hole_id: hole_id.to_string(),
            body: body.to_string(),
            effective_script: effective,
            model_bindings: snap.model_bindings.clone().unwrap_or_else(|| json!({})),
        });
    }

    fn take_preview(&self, run_id: &str, hole_id: &str, body: &str) -> Option<(String, Value)> {
        let p = crate::lock_recover(&self.preview);
        let p = p.as_ref()?;
        if p.run_id != run_id || p.hole_id != hole_id || p.body != body {
            return None;
        }
        Some((p.effective_script.clone(), p.model_bindings.clone()))
    }
}

// ---------------------------------------------------------------------------
// Handler helpers
// ---------------------------------------------------------------------------

fn fill_block(input: &Map<String, Value>) -> Value {
    let hole_id = input.get("hole_id").and_then(Value::as_str).unwrap_or_default();
    let hole = input.get("hole");
    let mut b = Map::new();
    b.insert("siteId".into(), json!(hole_id));
    b.insert("name".into(), json!(hole.and_then(|h| h.get("name")).and_then(Value::as_str).unwrap_or(hole_id)));
    if let Some(p) = hole.and_then(|h| h.get("draft_path")) {
        b.insert("draftPath".into(), p.clone());
    }
    if let Some(l) = hole.and_then(|h| h.get("line")) {
        b.insert("line".into(), l.clone());
    }
    Value::Object(b)
}

fn format_fill_diagnostic_lines(diags: &[FillDiagnostic], fill_file: Option<&str>, draft_file: Option<&str>) -> Vec<String> {
    diags
        .iter()
        .map(|d| {
            let anchor = if d.in_fill { fill_file } else { draft_file };
            let r#where = format!("L{}:C{}", d.line, d.column);
            match anchor {
                None => format!("{} {}", r#where, d.message),
                Some(a) => format!("{a}:{} {}", r#where, d.message),
            }
        })
        .collect()
}

struct FillFileLocation {
    /// `true` = an inline body just saved ("saved at"); `false` = the model's own `path`.
    draft: bool,
    described: String,
}

fn compile_failure_response(input: &Map<String, Value>, diags: &[FillDiagnostic], fill_file: Option<&FillFileLocation>, cwd: &str) -> String {
    let lead = match fill_file {
        None => "The fill could not be saved to a file; fix the body below and resubmit it inline.".to_string(),
        Some(f) if f.draft => format!("The fill is saved at {}. Edit that file in place and resubmit with `path`; do not paste it inline again.", f.described),
        Some(f) => format!("The fill file is {}. Edit that file in place and resubmit with `path`.", f.described),
    };
    let draft_file = input.get("hole").and_then(|h| h.get("draft_path")).and_then(Value::as_str).map(|p| describe_workflow_script_path(p, Some(cwd)));
    let outside = diags.iter().any(|d| !d.in_fill);
    let note = outside.then(|| {
        format!(
            "The lines outside the fill are in the run's recorded script{}: this tool cannot change them, and editing the draft on disk does not change what the fill is compiled into. Fix them with AmendWorkflow (pass the corrected script, or its `path`); the revised run will reach the hole and ask again.",
            match &draft_file {
                None => String::new(),
                Some(d) => format!(" ({d} as the run launched it)"),
            }
        )
    });
    let hole_id = input.get("hole_id").and_then(Value::as_str).unwrap_or_default();
    let run_id = input.get("run_id").and_then(Value::as_str).unwrap_or_default();
    let mut lines = vec![lead, "The effective script does not compile:".to_string()];
    lines.extend(format_fill_diagnostic_lines(diags, fill_file.map(|f| f.described.as_str()), draft_file.as_deref()));
    if let Some(n) = note {
        lines.push(n);
    }
    lines.push(String::new());
    lines.push(format!("NOTE: Nothing was spliced or journaled \u{2014} hole {hole_id} of run {run_id} is still waiting for its body."));
    lines.join("\n")
}

/// `fillRefusalFor`.
fn fill_refusal_for(reason: &str, message: &str, run_id: &str) -> HandlerFailure {
    match reason {
        "run_not_found" => run_not_found(run_id),
        "hole_not_waiting" => fail(HOLE_NOT_WAITING, format!("hole_not_waiting: {message}")),
        "fill_ids_unstable" => fail(
            IDS_UNSTABLE,
            format!("fill_ids_unstable: {message} This is a host fault, not a problem with your body: the hole is still waiting. Report it to the user rather than rewriting the body."),
        ),
        _ => fail(HOLE_NOT_WAITING, format!("workflow_fill_refused: {message} (reason: {reason})")),
    }
}

// ---------------------------------------------------------------------------
// Tool impl
// ---------------------------------------------------------------------------

impl Tool for FillWorkflowHole {
    fn name(&self) -> &str {
        FILL_WORKFLOW_HOLE_TOOL_NAME
    }
    fn description(&self) -> String {
        contract::get(FILL_WORKFLOW_HOLE_TOOL_NAME).unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get(FILL_WORKFLOW_HOLE_TOOL_NAME).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    /// `patternSources: ["toolName"]`: no per-input target.
    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(FILL_WORKFLOW_HOLE_TOOL_NAME).unwrap())
    }
    /// `permission.alwaysAsk: true` (a run of this session is let through by the permission
    /// service's owner rule, see [`is_fill_workflow_hole_owned_run`]).
    fn always_ask(&self) -> bool {
        true
    }
    fn ask_allow_always(&self) -> Option<AskAllowAlways> {
        Some(AskAllowAlways::Session)
    }

    fn validate_input(&self, _ctx: &ToolCtx, input: &Value) -> Result<(), HandlerFailure> {
        validate_fill_workflow_hole_source(input)
    }

    fn resolve_input(&self, ctx: &ToolCtx, input: &Value) -> Result<Value, HandlerFailure> {
        // The skill gate runs before the run is resolved: a fill is always script writing.
        if let Some(refused) = require_dynamic_workflow_skill(self.skill_probe.as_ref(), FILL_WORKFLOW_HOLE_TOOL_NAME, &call_info(ctx).session_id) {
            return Err(refused);
        }
        self.resolve_fill_input(ctx, input)
    }

    /// `prepareFillWorkflowHoleApproval`: the effective script's graph; an uncompilable effective
    /// script, or one naming models outside the run's binding table, skips the dialog.
    fn prepare_approval(&self, input: &Value) -> Option<ToolApprovalGate> {
        let ask = Some(ToolApprovalGate::Ask { display: None });
        let Ok(p) = parse(input) else { return ask };
        let Some(body) = p.get("script").and_then(Value::as_str) else { return ask };
        let run_id = p.get("run_id").and_then(Value::as_str).unwrap_or_default();
        let hole_id = p.get("hole_id").and_then(Value::as_str).unwrap_or_default();
        let Some((effective, bindings)) = self.take_preview(run_id, hole_id, body) else { return ask };
        let analysis = self.analyzer.analyze(&effective);
        let bound = read_script_model_bindings(&json!({"model_bindings": bindings}));
        if !analysis.ok || !all_script_models_bound(&analysis, &bound) {
            return Some(ToolApprovalGate::Proceed);
        }
        let display = self.analyzer.display(&analysis, FILL_WORKFLOW_HOLE_TOOL_NAME);
        Some(ToolApprovalGate::Ask { display })
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let parsed = parse(&input)
            .map_err(|v| ToolError::InvalidInput(format_violations(&format!("Invalid input for {FILL_WORKFLOW_HOLE_TOOL_NAME}:"), &v)))?;
        let run_id = parsed.get("run_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let hole_id = parsed.get("hole_id").and_then(Value::as_str).unwrap_or_default().to_string();
        let Some(port) = self.port.clone() else {
            return failure_out(&fail(
                FILL_UNAVAILABLE,
                "workflow_fill_unavailable: this session cannot fill workflow holes \u{2014} workflow execution is not available here. This is a capability gap, not a bad hole id.".to_string(),
            ));
        };
        // `resolve_input` always settles the body into `script` (`path` read into bytes).
        let Some(body) = parsed.get("script").and_then(Value::as_str).map(str::to_string) else {
            return failure_out(&fail(
                BODY_UNAVAILABLE,
                "workflow_fill_body_unavailable: the call reached the handler without a resolved body. Pass `script` or `path`. Nothing was filled.".to_string(),
            ));
        };
        let cwd_path = ctx.cwd();
        let cwd = cwd_path.to_string_lossy().into_owned();
        let info = call_info(ctx);
        let hole = parsed.get("hole");

        // An inline body is written to the fill file BEFORE the compile result is read; a `path`
        // submission mints nothing (that file is already the working copy).
        let fill_file: Option<FillFileLocation> = if !parsed.contains_key("path") {
            let draft_path = hole.and_then(|h| h.get("draft_path")).and_then(Value::as_str);
            let run_slug = match draft_path {
                Some(d) => {
                    let base = Path::new(d).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    base.strip_suffix(SAVED_WORKFLOW_FILE_EXTENSION).map(str::to_string).unwrap_or(base)
                }
                None => {
                    let snap = port.get_task(&run_id);
                    let name = snap.as_ref().and_then(|s| s.name.clone().or_else(|| s.description.clone())).unwrap_or_else(|| "workflow".to_string());
                    workflow_draft_slug(&name)
                }
            };
            let hole_slug = workflow_draft_slug(hole.and_then(|h| h.get("name")).and_then(Value::as_str).unwrap_or(&hole_id));
            write_workflow_draft(&cwd_path, &format!("{run_slug}.{hole_slug}"), &body).map(|written| {
                record_authored_workflow_draft(ctx, &written, &body);
                FillFileLocation { draft: true, described: describe_workflow_script_path(&written.to_string_lossy(), Some(&cwd)) }
            })
        } else {
            let p = parsed.get("path").and_then(Value::as_str).unwrap_or_default();
            Some(FillFileLocation { draft: false, described: describe_workflow_script_path(p, Some(&cwd)) })
        };

        let result = port.fill_hole(json!({
            "runId": run_id,
            "holeId": hole_id,
            "body": body,
            "parentSessionId": info.session_id,
            "toolCallId": info.tool_call_id,
            "trace": info.trace(),
        }));

        match result {
            FillHoleResult::Refused { reason, message, diagnostics } => {
                if reason != "compile_failed" {
                    return failure_out(&fill_refusal_for(&reason, &message, &run_id));
                }
                // Remember the rejected bytes: the same bytes handed back via `path` = forgot to edit.
                crate::lock_recover(&self.rejected).insert(rejection_key(&info.session_id, &run_id, &hole_id), body.clone());
                let diag_json: Vec<Value> = diagnostics
                    .iter()
                    .map(|d| WorkflowDiagnostic { code: Some(d.code), line: d.line, column: d.column, message: d.message.clone() }.to_json())
                    .collect();
                let response = compile_failure_response(&parsed, &diagnostics, fill_file.as_ref(), &cwd);
                let mut out = Map::new();
                out.insert("fill".into(), fill_block(&parsed));
                out.insert("diagnostics".into(), Value::Array(diag_json));
                out.insert("ok".into(), json!(false));
                out.insert("response".into(), json!(response));
                Ok(ToolOutput::ok(response).with_meta(Value::Object(out)))
            }
            FillHoleResult::Ok { script_text, phases_added, script_path } => {
                // Display comes from the EFFECTIVE script the port stored (body spliced in).
                let analysis = self.analyzer.analyze(&script_text);
                let graph = self.analyzer.bound_graph(&analysis);
                let hole_name = hole.and_then(|h| h.get("name")).and_then(Value::as_str).unwrap_or(&hole_id).to_string();
                let phases = if phases_added.is_empty() {
                    "It added no phases.".to_string()
                } else {
                    format!("It added the phase{} {}.", if phases_added.len() == 1 { "" } else { "s" }, phases_added.join(", "))
                };
                let draft = match &script_path {
                    None => "The run has no draft file, so a later revision must pass the whole script to AmendWorkflow.".to_string(),
                    Some(p) => format!(
                        "The run's draft {} now holds the effective script: edit that file and pass `path` to AmendWorkflow for any later revision.",
                        describe_workflow_script_path(p, Some(&cwd))
                    ),
                };
                let response = format!(
                    "The fill joined run {run_id} at hole \"{hole_name}\" ({hole_id}); the branch parked there has resumed and the run keeps going in the background. {phases} {draft} Do not wait for the run or poll it with TaskOutput; you will be notified when it completes."
                );
                let mut out = Map::new();
                out.insert("fill".into(), fill_block(&parsed));
                out.insert("diagnostics".into(), json!([]));
                out.insert("ok".into(), json!(true));
                out.insert("response".into(), json!(response));
                if let Some(g) = graph {
                    out.insert("causalityGraph".into(), g);
                }
                Ok(ToolOutput::ok(response).with_meta(Value::Object(out)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry};

    struct An;
    impl WorkflowScriptAnalyzer for An {
        fn analyze(&self, script: &str) -> ScriptAnalysis {
            let bad = script.contains("BAD");
            ScriptAnalysis {
                ok: !bad,
                diagnostics: vec![],
                model_references: vec![],
                raw: Value::Null,
            }
        }
        fn bound_graph(&self, a: &ScriptAnalysis) -> Option<Value> {
            a.ok.then(|| json!({"phases": []}))
        }
        fn display(&self, a: &ScriptAnalysis, tool: &str) -> Option<Value> {
            Some(json!({"kind": "fill", "tool": tool, "ok": a.ok}))
        }
    }
    struct Sp;
    impl HoleSplicer for Sp {
        fn splice(&self, script: &str, hole: &str, body: &str) -> Option<String> {
            (hole == "hole#a").then(|| format!("{script}\n{body}"))
        }
    }
    struct Port {
        snap: Mutex<Option<FillRunSnapshot>>,
        result: Mutex<FillHoleResult>,
        reqs: Mutex<Vec<Value>>,
    }
    impl FillHolePort for Port {
        fn get_task(&self, _: &str) -> Option<FillRunSnapshot> {
            self.snap.lock().unwrap().clone()
        }
        fn get_script(&self, _: &str) -> Option<String> {
            Some("parent".into())
        }
        fn fill_hole(&self, r: Value) -> FillHoleResult {
            self.reqs.lock().unwrap().push(r);
            self.result.lock().unwrap().clone()
        }
    }
    fn snap() -> FillRunSnapshot {
        FillRunSnapshot {
            name: Some("My Run".into()),
            run_status: Some("running".into()),
            holes: Some(vec![RunHole { site_id: "hole#a".into(), name: "pick groups".into(), type_text: "Verdict".into(), line: Some(7), before: None, after: None, state: "waiting".into() }]),
            parent_session_id: Some("s1".into()),
            script_path: None,
            ..Default::default()
        }
    }
    fn port(result: FillHoleResult) -> Arc<Port> {
        Arc::new(Port { snap: Mutex::new(Some(snap())), result: Mutex::new(result), reqs: Mutex::new(vec![]) })
    }
    fn okres() -> FillHoleResult {
        FillHoleResult::Ok { script_text: "eff".into(), phases_added: vec!["A".into(), "B".into()], script_path: None }
    }
    fn tool(p: Arc<Port>) -> FillWorkflowHole {
        FillWorkflowHole::new(Arc::new(An)).with_port(p).with_splicer(Arc::new(Sp))
    }

    #[test]
    fn source_xor_and_contract_surface() {
        let t = tool(port(okres()));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        for bad in [json!({"run_id": "r", "hole_id": "h"}), json!({"run_id": "r", "hole_id": "h", "script": "a", "path": "b"})] {
            let e = t.validate_input(&ctx, &bad).unwrap_err();
            assert_eq!(e.message, FILL_WORKFLOW_HOLE_SOURCE_ERROR);
            assert_eq!(e.error_code, 400);
        }
        assert!(t.validate_input(&ctx, &json!({"run_id": "r", "hole_id": "h", "script": "a"})).is_ok());
        assert!(t.always_ask());
        assert_eq!(t.ask_allow_always(), Some(AskAllowAlways::Session));
        assert_eq!(t.permission_target(&json!({})), None);
        assert!(t.description().contains("Supplies the body of a hole"));
    }

    #[test]
    fn resolve_backfills_hole_overwrites_forgery_and_sets_preview() {
        let t = tool(port(okres()));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        ctx.call.lock().unwrap().session_id = "s1".into();
        let out = t
            .resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "return 1;"}))
            .unwrap();
        assert_eq!(out["hole"], json!({"name": "pick groups", "type": "Verdict", "line": 7, "owned_by_this_session": true}));
        // other session: not owned
        ctx.call.lock().unwrap().session_id = "s2".into();
        let out = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "x"})).unwrap();
        assert_eq!(out["hole"]["owned_by_this_session"], false);
        assert!(!is_fill_workflow_hole_owned_run(&out["hole"]));
        // forged hole overwritten
        let forged = json!({"run_id": "r", "hole_id": "hole#a", "script": "x", "hole": {"name": "n", "type": "t", "owned_by_this_session": true}});
        let out = t.resolve_input(&ctx, &forged).unwrap();
        assert_eq!(out["hole"]["name"], "pick groups");
    }

    #[test]
    fn resolve_refusals() {
        let p = port(okres());
        let t = tool(p.clone());
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let inp = json!({"run_id": "r", "hole_id": "hole#a", "script": "x"});
        let mut s = snap();
        s.run_status = Some("stopped".into());
        s.stop_reason = Some("user".into());
        *p.snap.lock().unwrap() = Some(s);
        let e = t.resolve_input(&ctx, &inp).unwrap_err();
        assert_eq!(e.error_code, 32);
        // Device-path honesty: ResumeWorkflowRun is not ported, so the text must not name it.
        assert_eq!(e.message, "hole_not_waiting: run r is stopped (user), so nothing is waiting at hole#a. Resuming a stopped run is not available in this build (ResumeWorkflowRun is not ported yet); start a fresh run from the same script with CreateWorkflow instead; it re-executes every step, including the ones that already ran. Nothing was filled.");
        let mut s = snap();
        s.run_status = Some("completed".into());
        *p.snap.lock().unwrap() = Some(s);
        assert_eq!(t.resolve_input(&ctx, &inp).unwrap_err().message, "hole_not_waiting: run r has already completed, so nothing is waiting at hole#a. Nothing was filled.");
        *p.snap.lock().unwrap() = Some(snap());
        let e = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#zz", "script": "x"})).unwrap_err();
        assert!(e.message.starts_with("hole_not_waiting: run r is not waiting at hole#zz: no hole with that id has been reached"));
        let mut s = snap();
        s.holes.as_mut().unwrap()[0].state = "filled".into();
        *p.snap.lock().unwrap() = Some(s);
        assert!(t.resolve_input(&ctx, &inp).unwrap_err().message.contains("is already filled; the branch has resumed with that body."));
        *p.snap.lock().unwrap() = None;
        let e = t.resolve_input(&ctx, &inp).unwrap_err();
        assert_eq!(e.error_code, 2);
        assert!(e.message.starts_with("run_not_found: no workflow run with ID r exists for this project. Use ListWorkflowRuns to see the runs that do. Nothing was filled:"));
    }

    #[test]
    fn path_body_is_read_verbatim_empty_and_missing_fail() {
        let t = tool(port(okres()));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        std::fs::write(dir.path().join("f.dwf.ts"), "return 2;\n").unwrap();
        std::fs::write(dir.path().join("e.dwf.ts"), "").unwrap();
        let out = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "path": "f.dwf.ts"})).unwrap();
        assert_eq!(out["script"], "return 2;\n");
        assert!(out["path"].as_str().unwrap().ends_with("f.dwf.ts"));
        let e = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "path": "e.dwf.ts"})).unwrap_err();
        assert_eq!(e.error_code, 34);
        assert_eq!(e.message, "workflow_fill_file_unreadable: e.dwf.ts is empty. Pass `path` for the fill file a previous result named, or submit the body inline as `script`. Nothing was filled.");
        let e = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "path": "nope.ts"})).unwrap_err();
        assert!(e.message.contains("could not be read: ENOENT"));
    }

    #[test]
    fn approval_uses_the_preview_and_skips_dead_dialogs() {
        let t = tool(port(okres()));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "ok"})).unwrap();
        assert_eq!(t.prepare_approval(&r), Some(ToolApprovalGate::Ask { display: Some(json!({"kind": "fill", "tool": "FillWorkflowHole", "ok": true})) }));
        let r = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "BAD"})).unwrap();
        assert_eq!(t.prepare_approval(&r), Some(ToolApprovalGate::Proceed));
        // no preview slot match: plain ask
        assert_eq!(t.prepare_approval(&json!({"run_id": "r", "hole_id": "hole#a", "script": "other"})), Some(ToolApprovalGate::Ask { display: None }));
    }

    #[test]
    fn success_output_and_fill_file() {
        let p = port(okres());
        let t = tool(p.clone());
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "return 1;"})).unwrap();
        let out = t.call(&ctx, r).unwrap();
        assert_eq!(
            out.text,
            "The fill joined run r at hole \"pick groups\" (hole#a); the branch parked there has resumed and the run keeps going in the background. It added the phases A, B. The run has no draft file, so a later revision must pass the whole script to AmendWorkflow. Do not wait for the run or poll it with TaskOutput; you will be notified when it completes."
        );
        assert_eq!(out.meta["ok"], true);
        assert_eq!(out.meta["fill"], json!({"siteId": "hole#a", "name": "pick groups", "line": 7}));
        assert_eq!(out.meta["causalityGraph"], json!({"phases": []}));
        assert!(out.meta.get("status").is_none());
        assert_eq!(p.reqs.lock().unwrap()[0]["body"], "return 1;");
        // inline body was written to <run-name>.<hole>.dwf.ts
        assert!(dir.path().join(".zcode/workflow-drafts/My-Run.pick-groups.dwf.ts").exists());
    }

    #[test]
    fn compile_failure_anchors_diagnostics_and_flags_unchanged_resubmit() {
        let diags = vec![
            FillDiagnostic { code: 2304, line: 2, column: 3, message: "Cannot find name 'x'.".into(), in_fill: true },
            FillDiagnostic { code: 9005, line: 9, column: 1, message: "outside".into(), in_fill: false },
        ];
        let p = port(FillHoleResult::Refused { reason: "compile_failed".into(), message: "m".into(), diagnostics: diags });
        let t = tool(p);
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "x"})).unwrap();
        let out = t.call(&ctx, r).unwrap();
        assert_eq!(out.meta["ok"], false);
        let fill = ".zcode/workflow-drafts/My-Run.pick-groups.dwf.ts";
        assert!(out.text.starts_with(&format!("The fill is saved at {fill}. Edit that file in place and resubmit with `path`; do not paste it inline again.\nThe effective script does not compile:\n{fill}:L2:C3 Cannot find name 'x'.\nL9:C1 outside\nThe lines outside the fill are in the run's recorded script: this tool cannot change them")));
        assert!(out.text.ends_with("\n\nNOTE: Nothing was spliced or journaled \u{2014} hole hole#a of run r is still waiting for its body."));
        assert_eq!(out.meta["diagnostics"][0], json!({"code": 2304, "column": 3, "line": 2, "message": "Cannot find name 'x'."}));
        // resubmitting the same bytes through `path` is fill_unchanged
        let e = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "path": fill})).unwrap_err();
        assert_eq!(e.error_code, 33);
        assert!(e.message.starts_with("fill_unchanged: .zcode/workflow-drafts/My-Run.pick-groups.dwf.ts is byte-for-byte the body that was just rejected for hole hole#a of run r"));
    }

    #[test]
    fn port_refusals_and_missing_port() {
        let p = port(FillHoleResult::Refused { reason: "fill_ids_unstable".into(), message: "ids moved.".into(), diagnostics: vec![] });
        let t = tool(p.clone());
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "x"})).unwrap();
        let out = t.call(&ctx, r.clone()).unwrap();
        assert!(out.is_error);
        assert_eq!(out.text, "fill_ids_unstable: ids moved. This is a host fault, not a problem with your body: the hole is still waiting. Report it to the user rather than rewriting the body.");
        assert_eq!(out.meta["errorCode"], 35);
        *p.result.lock().unwrap() = FillHoleResult::Refused { reason: "weird".into(), message: "boom".into(), diagnostics: vec![] };
        assert_eq!(t.call(&ctx, r.clone()).unwrap().text, "workflow_fill_refused: boom (reason: weird)");
        let bare = FillWorkflowHole::new(Arc::new(An));
        let out = bare.call(&ctx, r).unwrap();
        assert_eq!(out.meta["errorCode"], 31);
        assert!(out.text.starts_with("workflow_fill_unavailable: this session cannot fill workflow holes"));
    }

    #[test]
    fn skill_gate_runs_before_run_resolution() {
        let t = tool(port(okres())).with_skill_probe(Arc::new(|_, _| false));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let e = t.resolve_input(&ctx, &json!({"run_id": "r", "hole_id": "hole#a", "script": "x"})).unwrap_err();
        assert_eq!(e.error_code, 428);
    }

    #[test]
    fn registry_runs_source_check_then_asks() {
        let mut reg = Registry::new();
        reg.register(Arc::new(tool(port(okres()))));
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let o = reg.execute(&ctx, "FillWorkflowHole", json!({"run_id": "r", "hole_id": "h"}));
        assert!(o.is_error);
        assert_eq!(o.text, FILL_WORKFLOW_HOLE_SOURCE_ERROR);
    }
}

#[cfg(test)]
mod picker_tests {
    use crate::workflow_support::parse_model_picker_value;
    use serde_json::json;
    #[test]
    fn trims_and_keeps_edge_dollar_in_model_id() {
        assert_eq!(parse_model_picker_value("  p/m$high \n").unwrap(), json!({"providerId": "p", "modelId": "m", "options": {"reasoningLevel": "high"}}));
        assert_eq!(parse_model_picker_value("p/m$").unwrap(), json!({"providerId": "p", "modelId": "m$"}));
        assert_eq!(parse_model_picker_value("p/$x").unwrap(), json!({"providerId": "p", "modelId": "$x"}));
        assert!(parse_model_picker_value("/m").is_none());
        assert!(parse_model_picker_value("nomodel").is_none());
        assert!(parse_model_picker_value("p/").is_none());
    }
}
