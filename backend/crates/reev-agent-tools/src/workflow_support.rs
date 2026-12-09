//! Shared support for the workflow authoring tools (CreateWorkflow / AmendWorkflow /
//! EvalWorkflowSnippet / FillWorkflowHole). Ported from the reference handler helpers:
//! `workflow-drafts.ts`, `workflow-script-notes.ts`, `workflow-script-path.ts`,
//! `workflow-path-source.ts`, `workflow-skill-gate.ts`, `workflow-draft-read-state.ts`,
//! `model-reference.ts`, `workflow-script-models.ts`, `workflow-settings-adjustment.ts` and
//! the `contracts/src/tools/workflow-settings.ts` helpers.
//!
//! PINNED behind ports (the reference TS for these packages was never exported):
//!   * `@zcode/dynamic-workflow` (`analyzeWorkflowScript`, `AnalyzeResult`, the display / graph
//!     projections)                      -> [`WorkflowScriptAnalyzer`]
//!   * `saved-workflows/{frontmatter,store,args}.ts` -> [`SavedWorkflowFiles`]
//!   * `@zcode/shared/model-selection` (`formatModelPickerValue`, `parseModelPickerValue`,
//!     `ZCODE_MODEL_REASONING_SEPARATOR`) -> [`format_model_picker_value`] /
//!     [`parse_model_picker_value`] below, with the `providerId/modelId[$level]` form the
//!     reference comments document.

use crate::ports::{format_model_catalog_id, ModelCatalogEntry, ModelCatalogPort};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Constants (contracts/src/tools/create-workflow.ts, saved-workflow.ts, workflow-settings.ts)
// ---------------------------------------------------------------------------

pub const DYNAMIC_WORKFLOW_SKILL_NAME: &str = "dynamic-workflows";
pub const CREATE_WORKFLOW_SOURCE_ERROR: &str = "Provide exactly one workflow source: `script` for a one-off script written inline, `saved` to run a workflow saved in this project, or `path` for a script file on disk (the file a previous result named). Passing more than one, or none, is ambiguous.";
pub const CREATE_WORKFLOW_ARGS_WITHOUT_PATH_ERROR: &str = "`args` belongs to the `path` source: it carries values for the arguments a script file declares in its `/* zcode-workflow` block. For a saved workflow pass `saved.args`; an inline `script` declares no arguments, so it takes none.";
pub const SAVED_WORKFLOW_FILE_EXTENSION: &str = ".dwf.ts";
pub const WORKFLOW_DRAFTS_DIR: &str = ".zcode/workflow-drafts";
pub const SAVED_WORKFLOW_MAX_NAME_CHARS: usize = 64;
pub const WORKFLOW_MODEL_BINDINGS_MAX_ENTRIES: usize = 64;
pub const CREATE_WORKFLOW_GRAPH_MAX_PHASES: usize = 32;
/// `MODEL_UNRESOLVED_CODE` of `@zcode/dynamic-workflow` (the handler headers and the
/// `reev-workflow` service comment both name it 9011).
pub const MODEL_UNRESOLVED_CODE: i64 = 9011;
/// Error code of an input-level business failure (`CREATE_WORKFLOW_FAILURE_CODE`).
pub const CREATE_WORKFLOW_FAILURE_CODE: i64 = 400;
/// `WORKFLOW_SKILL_NOT_LOADED_CODE`.
pub const WORKFLOW_SKILL_NOT_LOADED_CODE: i64 = 428;
pub const SUBAGENT_MODEL_UNAVAILABLE: &str = "This host cannot choose a subagent model; omit subagent_model.";
pub const SCRIPT_MODELS_UNAVAILABLE: &str = "This host cannot choose models; remove `model` from the personas (the subagents then run on the run's subagent model).";
const MODEL_REFERENCE_CANDIDATE_LINES: usize = 40;
const WORKFLOW_DRAFT_MAX_SLUG_CHARS: usize = 64;
pub const WORKFLOW_DRAFT_FALLBACK_SLUG: &str = "workflow";
const WORKFLOW_DRAFT_MAX_ATTEMPTS: usize = 1_000;
const WORKFLOW_SETTINGS_MAX_MODEL_CHARS: usize = 512;
/// `ZCODE_MODEL_REASONING_SEPARATOR` (PINNED: `@zcode/shared`; the reference comments write the
/// picker form as `providerId/modelId[$level]`).
pub const MODEL_REASONING_SEPARATOR: &str = "$";

/// TS `ToolHandlerFailure`: `{ result: false, errorCode, message }`.
#[derive(Debug, Clone, PartialEq)]
pub struct HandlerFailure {
    pub error_code: i64,
    pub message: String,
}

pub fn failure(message: impl Into<String>) -> HandlerFailure {
    HandlerFailure { error_code: CREATE_WORKFLOW_FAILURE_CODE, message: message.into() }
}

// ---------------------------------------------------------------------------
// Ports (PINNED packages)
// ---------------------------------------------------------------------------

/// TS `CreateWorkflowDiagnostic`. `code` is `None` when the producing front end carries no code
/// (the Rust `reev_workflow::service::Diagnostic` has none); the JSON then omits the key.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowDiagnostic {
    pub code: Option<i64>,
    pub line: u32,
    pub column: u32,
    pub message: String,
}

impl WorkflowDiagnostic {
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        if let Some(c) = self.code {
            m.insert("code".into(), json!(c));
        }
        m.insert("column".into(), json!(self.column));
        m.insert("line".into(), json!(self.line));
        m.insert("message".into(), json!(self.message));
        Value::Object(m)
    }
}

/// TS `ModelReference` (name the script gives a subagent persona, with its first position).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelReference {
    pub name: String,
    pub line: u32,
    pub column: u32,
}

/// The slice of the TS `AnalyzeResult` the tools read. `raw` is the analyzer's own payload
/// (graphs, flow, handoff) handed back to its projections; the tools never inspect it.
#[derive(Debug, Clone, Default)]
pub struct ScriptAnalysis {
    pub ok: bool,
    pub diagnostics: Vec<WorkflowDiagnostic>,
    pub model_references: Vec<ModelReference>,
    pub raw: Value,
}

/// o123 IMPLEMENTED on [`FrontEndAnalyzer`]: `analyzeWorkflowScript` graphs come from the o121
/// recording (`ScriptFrontEnd::analyze_graphs`), `boundGraphOfAnalysis` from the o122 bounding
/// port, `displayOfAnalysis` from the frozen `create_workflow` display projection
/// (`create-workflow-display.ts`). Graph and display stay opaque JSON to the tools.
pub trait WorkflowScriptAnalyzer: Send + Sync {
    fn analyze(&self, script: &str) -> ScriptAnalysis;
    /// TS `boundGraphOfAnalysis`: the bounded causality graph; `None` when no site could be
    /// analysed.
    fn bound_graph(&self, _analysis: &ScriptAnalysis) -> Option<Value> {
        None
    }
    /// TS `displayOfAnalysis(analysis, toolName)`.
    fn display(&self, _analysis: &ScriptAnalysis, _tool_name: &str) -> Option<Value> {
        None
    }
}

/// The three tools that share the `create_workflow` display kind (TS
/// `CREATE_WORKFLOW_DISPLAY_TOOL_NAMES`; AmendWorkflow + FillWorkflowHole included so the UI's
/// single row renderer recognises fills and amendments).
pub const CREATE_WORKFLOW_DISPLAY_TOOL_NAMES: [&str; 3] = ["CreateWorkflow", "AmendWorkflow", "FillWorkflowHole"];
/// o127: warning code for non-fatal analysis notices (fanout recorded flat). Warnings ride in
/// the display's diagnostics list but never count toward errorCount and never gate `ok`.
pub const ANALYSIS_WARNING_FANOUT_FLAT: i64 = 9099;
/// o129: reference code for a fixed-name agent inside a fan-out body (an error, graph kept).
pub const ANALYSIS_ERROR_FANOUT_NAME: i64 = 9006;
/// TS `CREATE_WORKFLOW_DISPLAY_MAX_DIAGNOSTICS`.
pub const DISPLAY_MAX_DIAGNOSTICS: usize = 100;
/// TS `CREATE_WORKFLOW_DISPLAY_MAX_MESSAGE_CHARS`.
pub const DISPLAY_MAX_MESSAGE_CHARS: usize = 2048;

/// Analyzer over the Rust `reev_workflow` front end: `ok` and diagnostics are real; the model
/// references, causality graph and display are NOT ported anywhere in Rust and stay empty.
pub struct FrontEndAnalyzer<F: reev_workflow::service::ScriptFrontEnd + Send + Sync>(pub F);

impl<F: reev_workflow::service::ScriptFrontEnd + Send + Sync> WorkflowScriptAnalyzer for FrontEndAnalyzer<F> {
    fn analyze(&self, script: &str) -> ScriptAnalysis {
        let a = self.0.analyze(script, None);
        // o123: REAL recording-based graphs when the front end produces them (TsFrontEnd under
        // quickjs) and the script typechecks. The raw payload carries the serialized
        // AnalysisGraphs for bound_graph/display; the tools never inspect it.
        // None when no site could be analysed (the port contract): a script that text-compiles
        // but dies before any issue (the recording's blind spot vs the static analyzer) yields an
        // empty union and no graph, exactly like the reference's missing causality.
        // o129: 9006 clears ok but keeps the graph (reference analyze.ts withholds nothing for it)
        let keep_graph = a.ok || (a.diagnostics.is_empty() && !a.fanout_names.is_empty());
        let graphs = if keep_graph { self.0.analyze_graphs(script) } else { None }.filter(|g| {
            !g.causality.steps.is_empty() || !g.causality.lanes.is_empty() || g.flow.holes.as_ref().map(|h| !h.is_empty()).unwrap_or(false)
        });
        // o130: arms the recording never reached are missing from the graph; say so (9099 notice)
        let unreached: Vec<(u32, u32)> = graphs.as_ref().map(|g| reev_workflow::script::graphs::unreached_branch_arms(script, g)).unwrap_or_default();
        // o131: nested branch flow the analyzer does not model (sibling branch or nested
        // region in the same loop/fanout body): the recording's raw union stays; say so
        let unmodelled: Vec<(u32, u32)> = graphs
            .as_ref()
            .map(|g| reev_workflow::script::graphs::unmodelled_nested_branch_flow(script, g))
            .unwrap_or_default();
        let mut raw = json!({ "scriptHash": a.script_hash });
        if let Some(g) = graphs {
            raw["graphs"] = serde_json::to_value(g).unwrap_or(Value::Null);
        }
        ScriptAnalysis {
            ok: a.ok,
            diagnostics: a
                .diagnostics
                .iter()
                .map(|d| WorkflowDiagnostic { code: None, line: d.line, column: d.column, message: d.message.clone() })
                .chain(a.fanout_names.iter().map(|d| WorkflowDiagnostic {
                    code: Some(ANALYSIS_ERROR_FANOUT_NAME),
                    line: d.line,
                    column: d.column,
                    message: d.message.clone(),
                }))
                .chain(unreached.iter().map(|&(line, column)| WorkflowDiagnostic {
                    code: Some(ANALYSIS_WARNING_FANOUT_FLAT),
                    line,
                    column,
                    message: "this if/else branch was not reached by the analysis run: the steps inside it are missing from the graph (code 9099)".to_string(),
                }))
                .chain(unmodelled.iter().map(|&(line, column)| WorkflowDiagnostic {
                    code: Some(ANALYSIS_WARNING_FANOUT_FLAT),
                    line,
                    column,
                    message: "this if/else branch sits in a loop or fan-out body whose flow the analysis does not model (a sibling branch or nested region shares the body): its flow edges are the recording's raw union (code 9099)".to_string(),
                }))
                .chain(a.warnings.iter().map(|d| WorkflowDiagnostic {
                    code: Some(ANALYSIS_WARNING_FANOUT_FLAT),
                    line: d.line,
                    column: d.column,
                    message: d.message.clone(),
                }))
                .collect(),
            model_references: vec![],
            raw,
        }
    }

    /// TS `boundGraphOfAnalysis`: None when the analysis carries no graphs, else the o122
    /// bounded display graph serialized to the contract wire shape.
    fn bound_graph(&self, analysis: &ScriptAnalysis) -> Option<Value> {
        let graphs: reev_workflow::script::graphs::AnalysisGraphs =
            serde_json::from_value(analysis.raw.get("graphs")?.clone()).ok()?;
        let bound = reev_workflow::script::display::bound_causality_graph(
            &graphs.causality,
            Some(&graphs.flow),
            Some(&graphs.handoff),
        );
        serde_json::to_value(bound).ok()
    }

    /// TS `displayOfAnalysis` + `createCreateWorkflowDisplay`: the frozen projection —
    /// {kind:"create_workflow", ok, errorCount, diagnostics (bounded), causalityGraph?,
    /// truncated?}. `retuned` never occurs here (this path always compiles), `fill` is carried
    /// by FillWorkflowHole's own output, not the analysis.
    fn display(&self, analysis: &ScriptAnalysis, tool_name: &str) -> Option<Value> {
        if !CREATE_WORKFLOW_DISPLAY_TOOL_NAMES.contains(&tool_name) {
            return None;
        }
        let causality_graph = self.bound_graph(analysis);
        // o127: errorCount mirrors the reference (diagnostics.length there) minus our warnings —
        // reference diagnostics are all errors; 9099 entries are notices and must not read as failures.
        let error_count = analysis.diagnostics.iter().filter(|d| d.code != Some(ANALYSIS_WARNING_FANOUT_FLAT)).count();
        let bounded: Vec<Value> = analysis
            .diagnostics
            .iter()
            .take(DISPLAY_MAX_DIAGNOSTICS)
            .map(|d| {
                let message: String = d.message.chars().take(DISPLAY_MAX_MESSAGE_CHARS).collect();
                let mut m = json!({ "line": d.line, "column": d.column, "message": message });
                if let Some(code) = &d.code {
                    m["code"] = json!(code);
                }
                m
            })
            .collect();
        let truncated = error_count > bounded.len();
        let mut out = json!({
            "kind": "create_workflow",
            "ok": analysis.ok,
            "errorCount": error_count,
            "diagnostics": bounded,
        });
        if let Some(g) = causality_graph {
            out["causalityGraph"] = g;
        }
        if truncated {
            out["truncated"] = json!(true);
        }
        Some(out)
    }
}

/// A resolved saved workflow (TS `ResolvedSavedWorkflow`).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedResolved {
    pub name: String,
    pub scope: String,
    pub path: String,
    pub source: String,
    pub script: String,
    /// `meta.args` declaration.
    pub args_decl: Option<Value>,
    pub body_line_offset: u32,
}

/// TS `SavedWorkflowResolveFailure`.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedResolveFailure {
    InvalidName { detail: String },
    ParseError { path: String, detail: String },
    ReadError { path: String, detail: String },
    NotFound,
}

/// TS `parseSavedWorkflow` success.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedScriptFile {
    pub script: String,
    pub args_decl: Option<Value>,
    pub body_line_offset: u32,
}

/// TS `parseSavedWorkflow` failure (`reason`, `detail`).
#[derive(Debug, Clone, PartialEq)]
pub struct ParseFailure {
    pub reason: String,
    pub detail: String,
}

/// One save request (`saveWorkflow({cwd, name, scope, ...})`): the body is the script without a
/// metadata block, plus the metadata the block carries.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedWorkflowDraft {
    pub name: String,
    pub description: String,
    pub when_to_use: Option<String>,
    /// `args` declaration from the tool input (or from the script file's own block).
    pub args_decl: Option<Value>,
    pub script: String,
    /// `project` | `global`
    pub scope: String,
    pub overwrite: bool,
}

/// A landed save.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedWrite {
    pub path: String,
    pub scope: String,
    pub overwritten: bool,
    /// `hides_global` (a project file now shadows a global one) or `hidden_by_project` (a global
    /// save is shadowed by an existing project file).
    pub shadowing: Option<String>,
}

/// Why a save did not land. `TargetExists` is not a failure of the write: it means overwrite has
/// not been confirmed yet, and the model can retry with `overwrite: true`.
#[derive(Debug, Clone, PartialEq)]
pub enum SaveFailure {
    InvalidName(String),
    ArgsDecl(String),
    TargetExists(String),
    /// No archive on this device: the message is written for the model, not for a log.
    Unsupported(String),
    Io(String),
}

/// One row of `listSavedWorkflows`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedWorkflowRow {
    pub name: String,
    pub description: String,
    pub when_to_use: Option<String>,
    pub args_decl: Option<Value>,
    pub scope: String,
    pub path: String,
}

/// A saved file that could not be read (named so it can be fixed, never silently skipped).
/// Machine-readable reasons for an invalid saved workflow, so a surface can localize the line
/// instead of showing the host's English or throwing the reason away.
///
/// The app's Arabic catalog carries four keys for this list
/// (`workflowsHubReason{InvalidName,NotFound,ParseError,ReadError}`). The list path can only reach
/// two of them: a file that cannot be read, and a file that reads but does not parse. The other two
/// belong to the save and run commands, whose messages are prose today - recorded, not invented here.
pub const CODE_READ_ERROR: &str = "read_error";
pub const CODE_PARSE_ERROR: &str = "parse_error";

#[derive(Debug, Clone, PartialEq)]
pub struct InvalidSavedWorkflow {
    pub path: String,
    /// Prose, for logs and for the model-facing line. Never the only carrier of the reason.
    pub reason: String,
    /// One of the `CODE_*` values: what a UI branches on to pick its own localized sentence.
    pub code: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedWorkflowList {
    pub workflows: Vec<SavedWorkflowRow>,
    pub invalid: Vec<InvalidSavedWorkflow>,
}

/// PINNED: `saved-workflows/{frontmatter,store,args}.ts`.
pub trait SavedWorkflowFiles: Send + Sync {
    /// `SAVED_WORKFLOW_SENTINEL` (the metadata-block opening marker; the reference error text
    /// writes it as `/* zcode-workflow`).
    fn sentinel(&self) -> String {
        "/* zcode-workflow".to_string()
    }
    fn resolve(&self, cwd: &Path, name: &str, scope: Option<&str>) -> Result<SavedResolved, SavedResolveFailure>;
    /// Names of one archive (`listSavedWorkflows({cwd, scope}).entries`).
    fn list_names(&self, cwd: &Path, scope: &str) -> Vec<String>;
    fn parse(&self, source: &str) -> Result<ParsedScriptFile, ParseFailure>;
    /// TS `validateWorkflowArgs(declaration, args)`: validated args (defaults applied) or one
    /// error line per problem.
    fn validate_args(&self, declaration: Option<&Value>, args: Option<&Value>) -> Result<Value, Vec<String>>;

    /// `saveWorkflow({cwd, ...})`. A device with no archive returns [`SaveFailure::Unsupported`]
    /// in words the model can act on (pass the script inline instead), never a bare error.
    fn save(&self, _cwd: &Path, _draft: &SavedWorkflowDraft) -> Result<SavedWrite, SaveFailure> {
        Err(SaveFailure::Unsupported(
            "This device cannot store saved workflows: no workflow archive is configured, so nothing \
             was written. Pass the script inline to CreateWorkflow instead of saving it."
                .to_string(),
        ))
    }

    /// Both archives (`listSavedWorkflows({cwd})`), project first. The default is names only, for
    /// an implementation that has no metadata reader.
    fn list(&self, cwd: &Path) -> SavedWorkflowList {
        let mut out = SavedWorkflowList::default();
        for scope in ["project", "global"] {
            for name in self.list_names(cwd, scope) {
                out.workflows.push(SavedWorkflowRow {
                    name,
                    description: String::new(),
                    when_to_use: None,
                    args_decl: None,
                    scope: scope.to_string(),
                    path: String::new(),
                });
            }
        }
        out
    }
}

/// TS `DynamicWorkflowRunPort` submit half (`submit`, `defaultConcurrency`). Separate from
/// [`crate::ports::DynamicWorkflowRunPort`] (question resolution) so that trait stays unchanged;
/// the engine implements both on one object.
pub trait WorkflowRunSubmitPort: Send + Sync {
    /// `request` carries the TS `DynamicWorkflowRunSubmitRequest` keys (scriptText, cwd, name?,
    /// args?, parentSessionId, toolCallId, phaseNames?, phaseAlongside?, maxConcurrency?,
    /// subagentModel?, modelBindings?, scriptPath?, trace). Returns the new run id.
    fn submit(&self, request: Value) -> Result<String, String>;
    fn default_concurrency(&self) -> Option<u64> {
        None
    }
}

// ---------------------------------------------------------------------------
// JS string helpers
// ---------------------------------------------------------------------------

fn js_is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

/// JS `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_is_space)
}

/// `Math.max(1, Math.floor(value))` (TS `normalizeWorkflowMaxConcurrency`).
pub fn normalize_workflow_max_concurrency(value: f64) -> u64 {
    value.floor().max(1.0) as u64
}

// ---------------------------------------------------------------------------
// Model picker value (PINNED @zcode/shared/model-selection)
// ---------------------------------------------------------------------------

/// `formatModelPickerValue(selection)`.
pub fn format_model_picker_value(selection: &Value) -> String {
    let provider = selection["providerId"].as_str().unwrap_or_default();
    let model = selection["modelId"].as_str().unwrap_or_default();
    let level = selection.get("options").and_then(|o| o.get("reasoningLevel")).and_then(Value::as_str);
    match level {
        Some(l) => format!("{provider}/{model}{MODEL_REASONING_SEPARATOR}{l}"),
        None => format!("{provider}/{model}"),
    }
}

/// `parseModelPickerValue(value)`: `providerId/modelId[$level]`; `None` when malformed.
pub fn parse_model_picker_value(value: &str) -> Option<Value> {
    // Reference parseModelPickerValue: trim first.
    let value = value.trim();
    let slash = value.find('/')?;
    if slash == 0 {
        return None;
    }
    let provider = &value[..slash];
    let rest = &value[slash + 1..];
    if rest.is_empty() {
        return None;
    }
    // A `$` at the very start or end of the model part is not a level separator: the whole
    // string stays the modelId with no level.
    match rest.find(MODEL_REASONING_SEPARATOR) {
        Some(i) if i > 0 && i + 1 < rest.len() => Some(
            json!({ "providerId": provider, "modelId": &rest[..i], "options": { "reasoningLevel": &rest[i + 1..] } }),
        ),
        _ => Some(json!({ "providerId": provider, "modelId": rest })),
    }
}

/// TS `parseWorkflowSubagentModel`: a handler-side canonical string back to a selection; an
/// unparsable one is a wiring fault.
pub fn parse_workflow_subagent_model(canonical: Option<&str>) -> Result<Option<Value>, String> {
    let Some(c) = canonical else { return Ok(None) };
    match parse_model_picker_value(c) {
        Some(v) => Ok(Some(v)),
        None => Err(format!("workflow subagent_model reached the handler un-canonicalised: {c}")),
    }
}

/// TS `describeWorkflowSubagentModel`.
pub fn describe_workflow_subagent_model(canonical: Option<&str>) -> String {
    match canonical {
        None => String::new(),
        Some(c) => format!(" Subagents run on {c} (the main agent stays on the session model)."),
    }
}

// ---------------------------------------------------------------------------
// model-reference.ts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelRefFailure {
    NotFound,
    Ambiguous,
    OtherProvider,
    Disabled,
    ReasoningLevelUnknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModelReferenceResolution {
    Ok { selection: Value, canonical: String },
    Err { reason: ModelRefFailure, message: String },
}

fn same_token(a: &str, b: &str) -> bool {
    js_trim(a).to_lowercase() == js_trim(b).to_lowercase()
}

fn split_reasoning_level(text: &str) -> (&str, Option<&str>) {
    let search_from = text.find('/').map(|i| i + 1).unwrap_or(0);
    let index = text[search_from..].find(MODEL_REASONING_SEPARATOR).map(|i| i + search_from);
    match index {
        Some(i) if i > search_from && i < text.len() - 1 => (&text[..i], Some(&text[i + 1..])),
        _ => (text, None),
    }
}

fn is_qualified_reference(reference: &str) -> bool {
    matches!(reference.find('/'), Some(i) if i > 0)
}

fn match_entries<'a>(reference: &str, qualified: bool, entries: &'a [ModelCatalogEntry]) -> Vec<&'a ModelCatalogEntry> {
    if qualified {
        let i = reference.find('/').unwrap();
        let (p, m) = (&reference[..i], &reference[i + 1..]);
        return entries.iter().filter(|e| same_token(&e.provider_id, p) && same_token(&e.model_id, m)).collect();
    }
    entries.iter().filter(|e| same_token(&e.model_id, reference)).collect()
}

/// TS `resolveModelReference(text, entries)`.
pub fn resolve_model_reference(text: &str, entries: &[ModelCatalogEntry]) -> ModelReferenceResolution {
    let (reference, level) = split_reasoning_level(js_trim(text));
    let qualified = is_qualified_reference(reference);
    let matches = match_entries(reference, qualified, entries);
    if matches.is_empty() {
        return not_found_resolution(text, entries);
    }
    let enabled: Vec<&ModelCatalogEntry> = matches.iter().copied().filter(|e| e.disabled_reason.is_none()).collect();
    if enabled.is_empty() {
        return disabled_resolution(text, &matches);
    }
    let session_entry = entries.iter().find(|e| e.current);
    let guarded = !qualified && session_entry.is_some();
    let home: Vec<&ModelCatalogEntry> = if guarded {
        let s = session_entry.unwrap();
        enabled.iter().copied().filter(|e| same_token(&e.provider_id, &s.provider_id)).collect()
    } else {
        enabled.clone()
    };
    if guarded && home.is_empty() {
        return other_provider_resolution(text, session_entry.unwrap(), &enabled);
    }
    let entry = if home.len() == 1 { Some(home[0]) } else { home.iter().copied().find(|c| c.current) };
    let Some(entry) = entry else { return ambiguous_resolution(text, &home) };

    let options = match resolve_reasoning_options(entry, level) {
        Some(o) => o,
        None => return reasoning_level_unknown_resolution(entry, level.unwrap_or("")),
    };
    let mut selection = json!({ "providerId": entry.provider_id, "modelId": entry.model_id });
    if let Some(l) = options {
        selection["options"] = json!({ "reasoningLevel": l });
    }
    let canonical = format_model_picker_value(&selection);
    ModelReferenceResolution::Ok { selection, canonical }
}

/// `Some(None)` = `{}` (no level), `Some(Some(l))` = level, `None` = invalid level.
fn resolve_reasoning_options(entry: &ModelCatalogEntry, level: Option<&str>) -> Option<Option<String>> {
    if let Some(l) = level {
        return entry.reasoning_levels.iter().find(|c| same_token(c, l)).map(|m| Some(m.clone()));
    }
    if entry.reasoning_levels.is_empty() {
        return Some(None);
    }
    match &entry.default_reasoning_level {
        None => Some(None),
        Some(d) => Some(Some(d.clone())),
    }
}

fn not_found_resolution(text: &str, entries: &[ModelCatalogEntry]) -> ModelReferenceResolution {
    let candidates: Vec<&ModelCatalogEntry> = entries.iter().filter(|e| e.disabled_reason.is_none()).collect();
    let shown = &candidates[..candidates.len().min(MODEL_REFERENCE_CANDIDATE_LINES)];
    let overflow = candidates.len() - shown.len();
    let mut lines: Vec<String> = shown
        .iter()
        .map(|e| format!("{}{}", format_model_catalog_id(e), if e.current { " [current]" } else { "" }))
        .collect();
    if overflow > 0 {
        lines.push(format!("… and {overflow} more."));
    }
    let body = if candidates.is_empty() {
        "No models are configured on this host.".to_string()
    } else {
        let mut v = vec!["Available models:".to_string()];
        v.extend(lines);
        v.join("\n")
    };
    ModelReferenceResolution::Err {
        reason: ModelRefFailure::NotFound,
        message: format!("No configured model matches `{text}`. {body}\n\nPass one of these ids, or call ListModels."),
    }
}

fn other_provider_resolution(text: &str, session: &ModelCatalogEntry, candidates: &[&ModelCatalogEntry]) -> ModelReferenceResolution {
    let lines: Vec<String> = candidates.iter().map(|e| format_model_catalog_id(e)).collect();
    let session_provider = session.provider_label.clone().unwrap_or_else(|| session.provider_id.clone());
    ModelReferenceResolution::Err {
        reason: ModelRefFailure::OtherProvider,
        message: format!("`{text}` is not configured under the session's provider ({session_provider}), only under:\n{}\n\nA bare model name never moves the subagents to another provider. Do not pick one on your own: if you think it would help, ask the user first; once they asked for that model, pass its full `providerId/modelId`.", lines.join("\n")),
    }
}

fn ambiguous_resolution(text: &str, candidates: &[&ModelCatalogEntry]) -> ModelReferenceResolution {
    let lines: Vec<String> = candidates.iter().map(|e| format_model_catalog_id(e)).collect();
    ModelReferenceResolution::Err {
        reason: ModelRefFailure::Ambiguous,
        message: format!("`{text}` is configured under more than one provider:\n{}\n\nPass the full `providerId/modelId` of the one you want.", lines.join("\n")),
    }
}

fn disabled_resolution(text: &str, candidates: &[&ModelCatalogEntry]) -> ModelReferenceResolution {
    let lines: Vec<String> = candidates
        .iter()
        .map(|e| format!("{} — {}", format_model_catalog_id(e), e.disabled_reason.clone().unwrap_or_default()))
        .collect();
    ModelReferenceResolution::Err {
        reason: ModelRefFailure::Disabled,
        message: format!("`{text}` matches a model that cannot be used on this host:\n{}\n\nResolve that with the user, or call ListModels and pick another id.", lines.join("\n")),
    }
}

fn reasoning_level_unknown_resolution(entry: &ModelCatalogEntry, level: &str) -> ModelReferenceResolution {
    let id = format_model_catalog_id(entry);
    let levels = if entry.reasoning_levels.is_empty() {
        format!("{id} has no reasoning levels — drop the `$` suffix.")
    } else {
        format!(
            "Its levels are: {}.{}",
            entry.reasoning_levels.join(", "),
            match &entry.default_reasoning_level {
                None => String::new(),
                Some(d) => format!(" Omit the suffix to use {d}."),
            }
        )
    };
    ModelReferenceResolution::Err {
        reason: ModelRefFailure::ReasoningLevelUnknown,
        message: format!("`{level}` is not a reasoning level of {id}. {levels}"),
    }
}

// ---------------------------------------------------------------------------
// workflow-script-path.ts / workflow-script-notes.ts
// ---------------------------------------------------------------------------

/// TS `describeWorkflowScriptPath(absolute, cwd)`.
pub fn describe_workflow_script_path(absolute: &str, cwd: Option<&str>) -> String {
    let Some(cwd) = cwd.filter(|c| !c.is_empty()) else { return absolute.to_string() };
    let rel = match Path::new(absolute).strip_prefix(Path::new(cwd)) {
        Ok(r) => r.to_string_lossy().into_owned(),
        Err(_) => return absolute.to_string(),
    };
    if rel.is_empty() || rel.starts_with("..") || Path::new(&rel).is_absolute() {
        return absolute.to_string();
    }
    rel
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocationKind {
    Draft,
    Path,
}

/// TS `WorkflowScriptLocation`.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowScriptLocation {
    pub kind: LocationKind,
    pub described: String,
    pub line_offset: u32,
}

/// TS `formatWorkflowDiagnosticLines`.
pub fn format_workflow_diagnostic_lines(diagnostics: &[WorkflowDiagnostic], location: Option<&WorkflowScriptLocation>) -> Vec<String> {
    match location {
        None => diagnostics.iter().map(|d| format!("L{}:C{} {}", d.line, d.column, d.message)).collect(),
        Some(l) => diagnostics
            .iter()
            .map(|d| format!("{}:L{}:C{} {}", l.described, d.line + l.line_offset, d.column, d.message))
            .collect(),
    }
}

/// TS `workflowScriptFileNote`.
pub fn workflow_script_file_note(location: &WorkflowScriptLocation) -> String {
    let wh = match location.kind {
        LocationKind::Draft => format!("The script is saved at {}.", location.described),
        LocationKind::Path => format!("The script file is {}.", location.described),
    };
    format!("NOTE: The workflow was NOT executed. {wh} Edit that file in place and resubmit with `path: \"{}\"` — do not paste the script inline again.", location.described)
}

/// TS `workflowSavedDraftNote`.
pub fn workflow_saved_draft_note(saved_name: &str, saved_path: &str, draft: &str) -> String {
    format!("NOTE: The workflow was NOT executed. A working copy of the saved workflow '{saved_name}' ({saved_path}) was written to {draft}. Edit that copy in place and resubmit with `path: \"{draft}\"` (pass its `args` again); to change the saved definition itself, use SaveWorkflow.")
}

/// TS `workflowLaunchedScriptSentence`.
pub fn workflow_launched_script_sentence(location: &WorkflowScriptLocation) -> String {
    let wh = match location.kind {
        LocationKind::Draft => format!("The script is saved at {}", location.described),
        LocationKind::Path => format!("The script file is {}", location.described),
    };
    format!(" {wh}; to revise it later, edit that file and pass `path` to AmendWorkflow.")
}

/// TS `workflowAmendedScriptSentence`.
pub fn workflow_amended_script_sentence(location: &WorkflowScriptLocation) -> String {
    format!(" The revision's script is at {}; edit it there for a further revision.", location.described)
}

// ---------------------------------------------------------------------------
// workflow-drafts.ts
// ---------------------------------------------------------------------------

/// TS `workflowDraftSlug`.
pub fn workflow_draft_slug(name: &str) -> String {
    // whitespace runs -> "-", then drop everything outside letters/numbers/_ . -
    let mut collapsed = String::new();
    let mut in_ws = false;
    for c in js_trim(name).chars() {
        if js_is_space(c) {
            if !in_ws {
                collapsed.push('-');
            }
            in_ws = true;
        } else {
            in_ws = false;
            collapsed.push(c);
        }
    }
    let kept: String = collapsed.chars().filter(|c| is_letter_or_number(*c) || matches!(c, '_' | '.' | '-')).collect();
    let truncated: String = kept.chars().take(WORKFLOW_DRAFT_MAX_SLUG_CHARS).collect();
    let reduced = truncated.trim_matches(|c| c == '.' || c == '-').to_string();
    if reduced.is_empty() || reduced.chars().all(|c| c == '.') {
        return WORKFLOW_DRAFT_FALLBACK_SLUG.to_string();
    }
    reduced
}

fn is_letter_or_number(c: char) -> bool {
    // `\p{L}` / `\p{N}`; `char::is_alphanumeric` is Alphabetic + Numeric (N*), which is a
    // superset of L by Alphabetic-only marks, so exclude pure combining marks / Other_Alphabetic.
    regex_l_or_n(c)
}

fn regex_l_or_n(c: char) -> bool {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"^[\p{L}\p{N}]$").unwrap());
    let mut buf = [0u8; 4];
    re.is_match(c.encode_utf8(&mut buf))
}

/// TS `resolveWorkflowDraftName(name, graph)`.
pub fn resolve_workflow_draft_name(name: Option<&str>, graph: Option<&Value>) -> String {
    if let Some(n) = name {
        if !js_trim(n).is_empty() {
            return n.to_string();
        }
    }
    create_workflow_phase_names(graph).and_then(|v| v.into_iter().next()).unwrap_or_else(|| WORKFLOW_DRAFT_FALLBACK_SLUG.to_string())
}

/// Named phases of a causality graph, declaration order, capped (TS `namedPhases`).
fn named_phases(graph: Option<&Value>) -> Option<Vec<(String, String, Vec<String>)>> {
    let phases = graph?.get("phases")?.as_array()?;
    let mut out = vec![];
    for p in phases {
        let Some(name) = p.get("name").and_then(Value::as_str) else { continue };
        let id = p.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let alongside = p
            .get("alongside")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
            .unwrap_or_default();
        out.push((id, name.to_string(), alongside));
        if out.len() >= CREATE_WORKFLOW_GRAPH_MAX_PHASES {
            break;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

/// TS `createWorkflowPhaseNames`.
pub fn create_workflow_phase_names(graph: Option<&Value>) -> Option<Vec<String>> {
    named_phases(graph).map(|v| v.into_iter().map(|p| p.1).collect())
}

/// TS `createWorkflowPhaseAlongside`.
pub fn create_workflow_phase_alongside(graph: Option<&Value>) -> Option<Vec<Vec<usize>>> {
    let named = named_phases(graph)?;
    let mut any = false;
    let out: Vec<Vec<usize>> = named
        .iter()
        .enumerate()
        .map(|(self_i, (_, _, alongside))| {
            let mut idxs: Vec<usize> = vec![];
            for id in alongside {
                let Some(i) = named.iter().position(|p| &p.0 == id) else { continue };
                if i == self_i || idxs.contains(&i) {
                    continue;
                }
                idxs.push(i);
            }
            any = any || !idxs.is_empty();
            idxs
        })
        .collect();
    if any {
        Some(out)
    } else {
        None
    }
}

/// TS `writeWorkflowDraft`: best effort, never errors; `None` when no draft could be written.
pub fn write_workflow_draft(cwd: &Path, name: &str, source: &str) -> Option<PathBuf> {
    use std::io::Write;
    if cwd.as_os_str().is_empty() {
        return None;
    }
    let dir = cwd.join(WORKFLOW_DRAFTS_DIR);
    std::fs::create_dir_all(&dir).ok()?;
    // `.gitignore: *`, written once when absent.
    match std::fs::OpenOptions::new().write(true).create_new(true).open(dir.join(".gitignore")) {
        Ok(mut f) => f.write_all(b"*\n").ok()?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return None,
    }
    let slug = workflow_draft_slug(name);
    for attempt in 1..=WORKFLOW_DRAFT_MAX_ATTEMPTS {
        let file_name = if attempt == 1 { format!("{slug}{SAVED_WORKFLOW_FILE_EXTENSION}") } else { format!("{slug}-{attempt}{SAVED_WORKFLOW_FILE_EXTENSION}") };
        let file_path = dir.join(file_name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&file_path) {
            Ok(mut f) => {
                f.write_all(source.as_bytes()).ok()?;
                return Some(file_path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

/// TS `recordAuthoredWorkflowDraft`: an inline draft counts as a file the model wrote, so a
/// following Edit needs no Read. Best effort: no stat, no record.
pub fn record_authored_workflow_draft(ctx: &crate::ToolCtx, path: &Path, source: &str) {
    if std::fs::metadata(path).is_err() {
        return;
    }
    let content = source.replace("\r\n", "\n");
    crate::lock_recover(&ctx.read_files).insert(path.to_string_lossy().into_owned(), crate::hash64(&content));
}

// ---------------------------------------------------------------------------
// workflow-path-source.ts
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowScriptFile {
    pub path: String,
    pub described: String,
    pub source: String,
    pub script: String,
    /// `meta` present (a metadata block was parsed).
    pub has_meta: bool,
    pub args_decl: Option<Value>,
    pub body_line_offset: u32,
}

/// TS `resolveWorkflowScriptFilePath`.
pub fn resolve_workflow_script_file_path(cwd: &Path, input_path: &str) -> PathBuf {
    let p = Path::new(input_path);
    crate::perm::normalize(&if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) })
}

fn node_fs_error(e: &std::io::Error, path: &str) -> String {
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

fn starts_with_sentinel(source: &str, sentinel: &str) -> bool {
    for line in source.split('\n') {
        if js_trim(line).is_empty() {
            continue;
        }
        return js_trim(line) == sentinel;
    }
    false
}

/// TS `readWorkflowScriptFile`.
pub fn read_workflow_script_file(
    files: &dyn SavedWorkflowFiles,
    cwd: &Path,
    input_path: &str,
    parse_frontmatter: bool,
) -> Result<WorkflowScriptFile, String> {
    let absolute = resolve_workflow_script_file_path(cwd, input_path);
    let abs_s = absolute.to_string_lossy().into_owned();
    let described = describe_workflow_script_path(&abs_s, Some(&cwd.to_string_lossy()));
    let source = match std::fs::read(&absolute) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => {
            return Err(format!("The workflow script file {described} could not be read: {}. Pass `path` for a file that exists, or submit the script inline.", node_fs_error(&e, &abs_s)));
        }
    };
    let sentinel = files.sentinel();
    if !parse_frontmatter || !starts_with_sentinel(&source, &sentinel) {
        return Ok(WorkflowScriptFile { path: abs_s, described, script: source.clone(), source, has_meta: false, args_decl: None, body_line_offset: 0 });
    }
    match files.parse(&source) {
        Err(p) => Err(format!("The workflow script file {described} starts with a `{sentinel}` metadata block that could not be read ({}): {}. Fix the block in that file, or remove it and pass the script alone.", p.reason, p.detail)),
        Ok(parsed) => Ok(WorkflowScriptFile { path: abs_s, described, source, script: parsed.script, has_meta: true, args_decl: parsed.args_decl, body_line_offset: parsed.body_line_offset }),
    }
}

// ---------------------------------------------------------------------------
// workflow-skill-gate.ts
// ---------------------------------------------------------------------------

/// Probe for "has this session loaded skill X" (TS `context.hasLoadedSkill`); absent = gate open.
/// The session id is the second argument because the reference's probe is per-call context
/// (`context.hasLoadedSkill`), not a registration-time flag: the answer is about one session's
/// visible history, and the registry that holds these tools is shared by every session.
pub type SkillProbe = std::sync::Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// TS `requireDynamicWorkflowSkill`.
pub fn require_dynamic_workflow_skill(probe: Option<&SkillProbe>, tool_name: &str, session_id: &str) -> Option<HandlerFailure> {
    let loaded = probe.map(|p| p(DYNAMIC_WORKFLOW_SKILL_NAME, session_id)).unwrap_or(true);
    if loaded {
        return None;
    }
    Some(HandlerFailure {
        error_code: WORKFLOW_SKILL_NOT_LOADED_CODE,
        message: format!("{tool_name} needs the `{DYNAMIC_WORKFLOW_SKILL_NAME}` skill loaded in this session before it accepts a script. Call the Skill tool with skill \"{DYNAMIC_WORKFLOW_SKILL_NAME}\" first — it carries the facade declarations the script is checked against, the authoring rules and this tool's full contract — then call {tool_name} again. Nothing was started."),
    })
}

/// TS `createWorkflowNeedsSkill`.
pub fn create_workflow_needs_skill(input: &Value) -> bool {
    let Some(f) = input.as_object() else { return true };
    let runs_saved_only = f.get("saved").is_some() && f.get("script").is_none() && f.get("path").is_none();
    !runs_saved_only
}

/// TS `amendWorkflowNeedsSkill`.
pub fn amend_workflow_needs_skill(input: &Value) -> bool {
    let Some(f) = input.as_object() else { return true };
    f.get("script").is_some() || f.get("path").is_some()
}

// ---------------------------------------------------------------------------
// workflow-script-models.ts
// ---------------------------------------------------------------------------

/// Name -> canonical `providerId/modelId[$level]` (insertion ordered).
pub type ScriptModelBindings = Map<String, Value>;

fn resolve_name(name: &str, catalog: Option<&dyn ModelCatalogPort>, inherited: Option<&ScriptModelBindings>) -> Result<String, String> {
    let Some(catalog) = catalog else { return Err(SCRIPT_MODELS_UNAVAILABLE.to_string()) };
    let entries = catalog.list_models();
    if let Some(previous) = inherited.and_then(|i| i.get(name)).and_then(Value::as_str) {
        return match resolve_model_reference(previous, &entries) {
            ModelReferenceResolution::Ok { canonical, .. } => Ok(canonical),
            ModelReferenceResolution::Err { message, .. } => Err(format!("\"{name}\" keeps the model the amended run bound it to, {previous}, which cannot be used now. {message}")),
        };
    }
    match resolve_model_reference(name, &entries) {
        ModelReferenceResolution::Ok { canonical, .. } => Ok(canonical),
        ModelReferenceResolution::Err { message, .. } => Err(format!("The model \"{name}\" named in the script cannot be used: {message}")),
    }
}

/// TS `distinctModelNames`.
pub fn distinct_model_names(references: &[ModelReference]) -> Vec<String> {
    let mut seen = HashSet::new();
    references.iter().filter(|r| seen.insert(r.name.clone())).map(|r| r.name.clone()).collect()
}

/// TS `resolveScriptModelBindings`.
pub fn resolve_script_model_bindings(names: &[String], catalog: Option<&dyn ModelCatalogPort>, inherited: Option<&ScriptModelBindings>) -> ScriptModelBindings {
    let mut out = Map::new();
    for n in names {
        if let Ok(c) = resolve_name(n, catalog, inherited) {
            out.insert(n.clone(), json!(c));
        }
    }
    out
}

/// TS `readScriptModelBindings`.
pub fn read_script_model_bindings(input: &Value) -> ScriptModelBindings {
    let mut out = Map::new();
    if let Some(Value::Object(raw)) = input.get("model_bindings") {
        for (k, v) in raw {
            if v.is_string() {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

/// TS `allScriptModelsBound`.
pub fn all_script_models_bound(analysis: &ScriptAnalysis, bindings: &ScriptModelBindings) -> bool {
    analysis.model_references.iter().all(|r| bindings.contains_key(&r.name))
}

/// TS `unresolvedScriptModelDiagnostics`.
pub fn unresolved_script_model_diagnostics(
    analysis: &ScriptAnalysis,
    bindings: &ScriptModelBindings,
    catalog: Option<&dyn ModelCatalogPort>,
    inherited: Option<&ScriptModelBindings>,
) -> Vec<WorkflowDiagnostic> {
    let mut out = vec![];
    let mut reported = HashSet::new();
    for r in &analysis.model_references {
        if bindings.contains_key(&r.name) || reported.contains(&r.name) {
            continue;
        }
        reported.insert(r.name.clone());
        let message = match resolve_name(&r.name, catalog, inherited) {
            Ok(_) => format!("The model \"{}\" became available only after this call was checked; submit the script again.", r.name),
            Err(m) => m,
        };
        out.push(WorkflowDiagnostic { code: Some(MODEL_UNRESOLVED_CODE), line: r.line, column: r.column, message });
    }
    out
}

/// TS `scriptModelSelections`.
pub fn script_model_selections(bindings: &ScriptModelBindings) -> Result<Option<Value>, String> {
    if bindings.is_empty() {
        return Ok(None);
    }
    let mut out = Map::new();
    for (name, canonical) in bindings {
        let c = canonical.as_str().unwrap_or_default();
        match parse_model_picker_value(c) {
            Some(s) => {
                out.insert(name.clone(), s);
            }
            None => return Err(format!("workflow model_bindings reached the handler un-canonicalised: {name}")),
        }
    }
    Ok(Some(Value::Object(out)))
}

/// TS `describeScriptModelBindings`.
pub fn describe_script_model_bindings(bindings: &ScriptModelBindings) -> String {
    if bindings.is_empty() {
        return String::new();
    }
    let pairs: Vec<String> = bindings.iter().map(|(n, c)| format!("\"{n}\" = {}", c.as_str().unwrap_or_default())).collect();
    format!(" Models named in the script: {}.", pairs.join("; "))
}

/// TS `withScriptModelBindings`: overwrite `model_bindings` from the script's references.
pub fn with_script_model_bindings(
    input: Map<String, Value>,
    analyze: &dyn Fn(&str) -> std::sync::Arc<ScriptAnalysis>,
    catalog: Option<&dyn ModelCatalogPort>,
    inherited: Option<&ScriptModelBindings>,
) -> Map<String, Value> {
    let mut rest = input;
    rest.remove("model_bindings");
    let Some(script) = rest.get("script").and_then(Value::as_str).map(str::to_string) else { return rest };
    let analysis = analyze(&script);
    if !analysis.ok {
        return rest;
    }
    let names = distinct_model_names(&analysis.model_references);
    if names.is_empty() {
        return rest;
    }
    let bindings = resolve_script_model_bindings(&names, catalog, inherited);
    if bindings.is_empty() {
        return rest;
    }
    rest.insert("model_bindings".into(), Value::Object(bindings));
    rest
}

// ---------------------------------------------------------------------------
// workflow-settings.ts + workflow-settings-adjustment.ts
// ---------------------------------------------------------------------------

/// Parsed `WorkflowSettingsAdjustment`: each key is `None` (omitted), `Some(None)` (null),
/// or `Some(Some(v))`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsAdjustment {
    pub subagent_model: Option<Option<String>>,
    pub max_concurrency: Option<Option<u64>>,
}

impl SettingsAdjustment {
    pub fn is_empty(&self) -> bool {
        self.subagent_model.is_none() && self.max_concurrency.is_none()
    }
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        match &self.subagent_model {
            Some(Some(s)) => {
                m.insert("subagent_model".into(), json!(s));
            }
            Some(None) => {
                m.insert("subagent_model".into(), Value::Null);
            }
            None => {}
        }
        match &self.max_concurrency {
            Some(Some(n)) => {
                m.insert("max_concurrency".into(), json!(n));
            }
            Some(None) => {
                m.insert("max_concurrency".into(), Value::Null);
            }
            None => {}
        }
        Value::Object(m)
    }
}

/// TS `parseWorkflowSettingsAdjustment` (zod: `subagent_model` trimmed, 1..=512 chars or null;
/// `max_concurrency` positive integer or null; unknown keys tolerated; any bad key voids all).
pub fn parse_workflow_settings_adjustment(content: &Value) -> Option<SettingsAdjustment> {
    let obj = content.as_object()?;
    let mut adj = SettingsAdjustment::default();
    if let Some(v) = obj.get("subagent_model") {
        match v {
            Value::Null => adj.subagent_model = Some(None),
            Value::String(s) => {
                let t = js_trim(s);
                let len = t.encode_utf16().count();
                if len < 1 || len > WORKFLOW_SETTINGS_MAX_MODEL_CHARS {
                    return None;
                }
                adj.subagent_model = Some(Some(t.to_string()));
            }
            _ => return None,
        }
    }
    if let Some(v) = obj.get("max_concurrency") {
        match v {
            Value::Null => adj.max_concurrency = Some(None),
            other => {
                let n = other.as_u64().or_else(|| other.as_f64().filter(|f| f.fract() == 0.0 && *f > 0.0).map(|f| f as u64))?;
                if n < 1 {
                    return None;
                }
                adj.max_concurrency = Some(Some(n));
            }
        }
    }
    if adj.is_empty() {
        None
    } else {
        Some(adj)
    }
}

/// TS `readAppliedWorkflowSettings`.
pub fn read_applied_workflow_settings(adjustments: Option<&Value>) -> SettingsAdjustment {
    adjustments.and_then(parse_workflow_settings_adjustment).unwrap_or_default()
}

/// TS `workflowAdjustableSettings(context)`: only when the run port is present.
pub fn workflow_adjustable_settings(run_port: Option<&dyn WorkflowRunSubmitPort>, has_catalog: bool) -> Option<Value> {
    let port = run_port?;
    let mut m = Map::new();
    m.insert("subagent_model".into(), json!(has_catalog));
    if let Some(d) = port.default_concurrency() {
        m.insert("concurrency_ceiling".into(), json!(d));
    }
    Some(Value::Object(m))
}

/// TS `withWorkflowAdjustableSettings`.
pub fn with_workflow_adjustable_settings(
    input: Map<String, Value>,
    run_port: Option<&dyn WorkflowRunSubmitPort>,
    has_catalog: bool,
    include_when: &dyn Fn(&Map<String, Value>) -> bool,
) -> Map<String, Value> {
    let mut rest = input;
    rest.remove("adjustable_settings");
    let block = if include_when(&rest) { workflow_adjustable_settings(run_port, has_catalog) } else { None };
    if let Some(b) = block {
        rest.insert("adjustable_settings".into(), b);
    }
    rest
}

fn adjusted_model_failure(error_code: i64, detail: &str) -> HandlerFailure {
    HandlerFailure {
        error_code,
        message: format!("workflow_subagent_model_unresolved: the subagent model the user chose in the confirmation window cannot be used now. {detail} Nothing was started; ask the user which model to use."),
    }
}

const ADJUSTED_MODEL_WITHOUT_CATALOG: &str = "This host cannot choose a subagent model.";

/// Result of applying confirmation-window adjustments: the settled input and what changed.
#[derive(Debug, Clone, PartialEq)]
pub struct AdjustedInput {
    pub input: Value,
    pub applied: Option<Value>,
}

/// TS `applyWorkflowSettingsAdjustments`. `schema_ok` is the tool's runtime-schema check.
pub fn apply_workflow_settings_adjustments(
    input: &Value,
    adjustments: &Value,
    catalog: Option<&dyn ModelCatalogPort>,
    error_code: i64,
    schema_ok: &dyn Fn(&Value) -> bool,
) -> Result<AdjustedInput, HandlerFailure> {
    let Some(adjustment) = parse_workflow_settings_adjustment(adjustments) else {
        return Ok(AdjustedInput { input: input.clone(), applied: None });
    };
    let Some(obj) = input.as_object() else { return Ok(AdjustedInput { input: input.clone(), applied: None }) };
    let mut next = obj.clone();
    let mut applied = SettingsAdjustment::default();

    match &adjustment.subagent_model {
        Some(None) => {
            if next.contains_key("subagent_model") {
                applied.subagent_model = Some(None);
            }
            next.remove("subagent_model");
        }
        Some(Some(text)) => {
            let Some(catalog) = catalog else { return Err(adjusted_model_failure(error_code, ADJUSTED_MODEL_WITHOUT_CATALOG)) };
            match resolve_model_reference(text, &catalog.list_models()) {
                ModelReferenceResolution::Err { message, .. } => return Err(adjusted_model_failure(error_code, &message)),
                ModelReferenceResolution::Ok { canonical, .. } => {
                    if next.get("subagent_model").and_then(Value::as_str) != Some(canonical.as_str()) {
                        applied.subagent_model = Some(Some(canonical.clone()));
                    }
                    next.insert("subagent_model".into(), json!(canonical));
                }
            }
        }
        None => {}
    }
    match &adjustment.max_concurrency {
        Some(None) => {
            if next.contains_key("max_concurrency") {
                applied.max_concurrency = Some(None);
            }
            next.remove("max_concurrency");
        }
        Some(Some(n)) => {
            let bound = normalize_workflow_max_concurrency(*n as f64);
            if next.get("max_concurrency").and_then(Value::as_u64) != Some(bound) {
                applied.max_concurrency = Some(Some(bound));
            }
            next.insert("max_concurrency".into(), json!(bound));
        }
        None => {}
    }
    let next = Value::Object(next);
    if !schema_ok(&next) {
        return Err(HandlerFailure {
            error_code,
            message: "workflow_settings_adjustment_invalid: the settings adjusted in the confirmation window did not produce a valid call. Nothing was started.".to_string(),
        });
    }
    Ok(AdjustedInput { input: next, applied: if applied.is_empty() { None } else { Some(applied.to_json()) } })
}

/// TS `describeWorkflowSettingsAdjustment`.
pub fn describe_workflow_settings_adjustment(applied: &SettingsAdjustment, default_concurrency: Option<u64>) -> String {
    let mut halves: Vec<String> = vec![];
    match &applied.subagent_model {
        Some(None) => halves.push("subagents are back on the session model".to_string()),
        Some(Some(m)) => halves.push(format!("subagents run on {m} (the main agent stays on the session model)")),
        None => {}
    }
    match &applied.max_concurrency {
        Some(None) => halves.push("the limit on subagents at once is back to the default".to_string()),
        Some(Some(n)) => {
            let subject = if *n == 1 { "1 subagent runs".to_string() } else { format!("{n} subagents run") };
            halves.push(format!(
                "at most {subject} at once{}",
                match default_concurrency {
                    None => String::new(),
                    Some(d) => format!(" (the default is {d})"),
                }
            ));
        }
        None => {}
    }
    if halves.is_empty() {
        return String::new();
    }
    format!(" Before approving, the user adjusted the settings in the confirmation window: {}.", halves.join("; "))
}

/// TS `describeWorkflowRunSettings`.
pub fn describe_workflow_run_settings(
    applied: &SettingsAdjustment,
    default_concurrency: Option<u64>,
    describe_limit: &dyn Fn() -> String,
    describe_model: &dyn Fn() -> String,
    describe_script_models: Option<&dyn Fn() -> String>,
) -> String {
    [
        describe_workflow_settings_adjustment(applied, default_concurrency),
        if applied.max_concurrency.is_none() { describe_limit() } else { String::new() },
        if applied.subagent_model.is_none() { describe_model() } else { String::new() },
        describe_script_models.map(|f| f()).unwrap_or_default(),
    ]
    .concat()
}

/// TS `describeWorkflowConcurrencyLimit`.
pub fn describe_workflow_concurrency_limit(limit: Option<u64>, default_concurrency: Option<u64>) -> String {
    let Some(limit) = limit else { return String::new() };
    let subject = if limit == 1 { "1 subagent runs".to_string() } else { format!("{limit} subagents run") };
    format!(" At most {subject} at once{}.", if Some(limit) == default_concurrency { " (the default)" } else { "" })
}

#[cfg(test)]
mod skill_gate_probe_tests {
    use super::*;

    /// The probe carries the session id, not only the skill name: the answer is about one session's
    /// visible history while the registry that holds these tools is shared by every session. This
    /// pins the plumbing so a later change cannot quietly turn the gate into one global answer.
    #[test]
    fn the_gate_asks_the_probe_about_this_session() {
        let probe: SkillProbe = std::sync::Arc::new(|skill: &str, session: &str| {
            assert_eq!(skill, DYNAMIC_WORKFLOW_SKILL_NAME);
            session == "session-b"
        });
        assert!(require_dynamic_workflow_skill(Some(&probe), "CreateWorkflow", "session-b").is_none());
        let refused = require_dynamic_workflow_skill(Some(&probe), "CreateWorkflow", "session-a").unwrap();
        assert_eq!(refused.error_code, WORKFLOW_SKILL_NOT_LOADED_CODE);
        assert!(refused.message.starts_with("CreateWorkflow needs the `dynamic-workflows` skill"), "{}", refused.message);
        // No probe - a session with no Skill tool, or a bare test context - leaves the gate open:
        // the gate must never be a wall no session can satisfy.
        assert!(require_dynamic_workflow_skill(None, "CreateWorkflow", "session-a").is_none());
    }
}
