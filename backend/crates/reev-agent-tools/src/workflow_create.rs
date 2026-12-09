//! CreateWorkflow, ported from `core/src/tool/handlers/create-workflow.ts`,
//! `create-workflow-source.ts` and `contracts/src/tools/create-workflow.ts`.
//!
//! Typechecks a dynamic-workflow script and, once the user confirmed at the gate, starts the run
//! in the background through the run-submit port. Two paths, chosen by whether the port is wired:
//! with the port, a clean script plus approval submits and returns `status: "backgrounded"`; without
//! it the pre-wiring placeholder text is returned and nothing runs. A bad script never reaches the
//! gate (`prepare_approval` returns `Proceed`) and the handler answers with diagnostics.
//!
//! Lifecycle hooks the reference executor drives, mapped onto the [`Tool`] trait:
//! `validateInput` -> `validate_input`, `resolveInput` -> `resolve_input`,
//! `applyInputAdjustments` -> `apply_input_adjustments`, `prepareApproval` -> `prepare_approval`,
//! handler -> `call_with_adjustments`.
//!
//! PINNED behind ports (see `workflow_support`): script analysis/graph/display, saved-workflow
//! store + frontmatter + arg validation, `@zcode/shared` model picker strings.

use crate::approval::{AskAllowAlways, ToolApprovalGate};
use crate::contract::{self, format_violations, Violation};
use crate::messaging::{budget_tokens, call_info};
use crate::ports::ModelCatalogPort;
use crate::workflow_support::*;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const CREATE_WORKFLOW_TOOL_NAME: &str = "CreateWorkflow";

/// Reference constants of the "not executed" notes.
pub const DIAGNOSTICS_NOT_EXECUTED_NOTE: &str = "NOTE: The workflow was NOT executed — fix the errors above and resubmit.";
pub const EXECUTION_UNAVAILABLE_NOTE: &str = "NOTE: The workflow was NOT executed — workflow execution is not available in this session, so the script was only typechecked.";

/// Zod key order of `CreateWorkflowInputSchema` (parse output follows it).
const INPUT_KEY_ORDER: [&str; 10] = [
    "name",
    "script",
    "saved",
    "path",
    "args",
    "max_concurrency",
    "subagent_model",
    "script_line_offset",
    "adjustable_settings",
    "model_bindings",
];

pub struct CreateWorkflow {
    pub analyzer: Arc<dyn WorkflowScriptAnalyzer>,
    pub files: Arc<dyn SavedWorkflowFiles>,
    /// TS `context.dynamicWorkflowRunPort` (absent = placeholder path).
    pub run_port: Option<Arc<dyn WorkflowRunSubmitPort>>,
    /// TS `context.modelCatalogPort`.
    pub catalog: Option<Arc<dyn ModelCatalogPort>>,
    /// TS `context.hasLoadedSkill` (absent = skill gate open).
    pub skill_probe: Option<SkillProbe>,
    /// Single-slot memo of the last analysis (`analyzeScript`).
    memo: Mutex<Option<(String, Arc<ScriptAnalysis>)>>,
}

impl CreateWorkflow {
    pub fn new(analyzer: Arc<dyn WorkflowScriptAnalyzer>, files: Arc<dyn SavedWorkflowFiles>) -> Self {
        Self { analyzer, files, run_port: None, catalog: None, skill_probe: None, memo: Mutex::new(None) }
    }
    pub fn with_run_port(mut self, p: Arc<dyn WorkflowRunSubmitPort>) -> Self {
        self.run_port = Some(p);
        self
    }
    pub fn with_catalog(mut self, c: Arc<dyn ModelCatalogPort>) -> Self {
        self.catalog = Some(c);
        self
    }
    pub fn with_skill_probe(mut self, p: SkillProbe) -> Self {
        self.skill_probe = Some(p);
        self
    }

    /// TS `analyzeScript`: adjacent repeats hit the one-slot memo.
    fn analyze(&self, script: &str) -> Arc<ScriptAnalysis> {
        let mut m = crate::lock_recover(&self.memo);
        if let Some((s, r)) = m.as_ref() {
            if s == script {
                return r.clone();
            }
        }
        let r = Arc::new(self.analyzer.analyze(script));
        *m = Some((script.to_string(), r.clone()));
        r
    }

    fn catalog_ref(&self) -> Option<&dyn ModelCatalogPort> {
        self.catalog.as_deref()
    }
}

// ---------------------------------------------------------------------------
// Runtime input schema (CreateWorkflowInputSchema, strict)
// ---------------------------------------------------------------------------

fn runtime_schema() -> &'static Value {
    static S: OnceLock<Value> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = contract::get(CREATE_WORKFLOW_TOOL_NAME).expect("CreateWorkflow contract").input_schema.clone();
        let props = s["properties"].as_object_mut().expect("properties");
        props.insert("script_line_offset".into(), json!({"type": "integer", "minimum": 0}));
        props.insert(
            "adjustable_settings".into(),
            json!({"type": "object", "properties": {"subagent_model": {"type": "boolean"}, "concurrency_ceiling": {"type": "integer", "exclusiveMinimum": 0}}, "required": ["subagent_model"], "additionalProperties": false}),
        );
        props.insert(
            "model_bindings".into(),
            json!({"type": "object", "additionalProperties": {"type": "string", "minLength": 1, "maxLength": 512}, "propertyNames": {"type": "string", "minLength": 1, "maxLength": 512}}),
        );
        props["saved"]["properties"].as_object_mut().unwrap().insert("draft".into(), json!({"type": "string", "minLength": 1}));
        // Resolved-only, the same shape as `draft`: `resolve_input` fills it with the file it found,
        // and `call` re-validates that resolved shape, so the schema has to allow it. The
        // model-facing schema does not list it and validate_create_workflow_source refuses a call
        // that passes it.
        props["saved"]["properties"].as_object_mut().unwrap().insert("path".into(), json!({"type": "string", "minLength": 1}));
        s
    })
}

/// `CreateWorkflowInputSchema.safeParse`: strict schema plus the zod `.trim()` on
/// `subagent_model` (trim happens before `min(1)`), and the bindings entry cap.
fn schema_violations(input: &Value) -> Vec<Violation> {
    let mut v = match contract::validate(runtime_schema(), input) {
        Ok(()) => vec![],
        Err(v) => v,
    };
    if let Some(m) = input.get("subagent_model").and_then(Value::as_str) {
        let t = js_trim(m);
        if t.is_empty() {
            v.push(Violation { path: "subagent_model".into(), expected: "string of at least 1 character".into(), got: "empty string".into() });
        }
    }
    if let Some(b) = input.get("model_bindings").and_then(Value::as_object) {
        if b.len() > WORKFLOW_MODEL_BINDINGS_MAX_ENTRIES {
            v.push(Violation { path: "model_bindings".into(), expected: format!("at most {WORKFLOW_MODEL_BINDINGS_MAX_ENTRIES} model names"), got: format!("{} names", b.len()) });
        }
        for (k, val) in b {
            if js_trim(val.as_str().unwrap_or_default()).is_empty() {
                v.push(Violation { path: format!("model_bindings.{k}"), expected: "non-empty string".into(), got: "empty string".into() });
            }
        }
    }
    v
}

fn schema_ok(input: &Value) -> bool {
    schema_violations(input).is_empty()
}

/// The parsed (zod output) view of an input.
#[derive(Debug, Clone)]
struct Parsed {
    /// Parse output as an object in zod key order, `subagent_model` trimmed.
    map: Map<String, Value>,
}

impl Parsed {
    fn parse(input: &Value) -> Result<Parsed, Vec<Violation>> {
        let v = schema_violations(input);
        if !v.is_empty() {
            return Err(v);
        }
        let obj = input.as_object().cloned().unwrap_or_default();
        let mut map = Map::new();
        for k in INPUT_KEY_ORDER {
            if let Some(val) = obj.get(k) {
                let val = if k == "subagent_model" { json!(js_trim(val.as_str().unwrap_or_default())) } else { val.clone() };
                map.insert(k.to_string(), val);
            }
        }
        Ok(Parsed { map })
    }
    fn str_of(&self, k: &str) -> Option<&str> {
        self.map.get(k).and_then(Value::as_str)
    }
    fn name(&self) -> Option<&str> {
        self.str_of("name")
    }
    fn script(&self) -> Option<&str> {
        self.str_of("script")
    }
    fn path(&self) -> Option<&str> {
        self.str_of("path")
    }
    fn args(&self) -> Option<&Value> {
        self.map.get("args")
    }
    fn saved(&self) -> Option<&Map<String, Value>> {
        self.map.get("saved").and_then(Value::as_object)
    }
    fn saved_str(&self, k: &str) -> Option<&str> {
        self.saved().and_then(|s| s.get(k)).and_then(Value::as_str)
    }
    fn max_concurrency(&self) -> Option<u64> {
        self.map.get("max_concurrency").and_then(Value::as_u64)
    }
    fn subagent_model(&self) -> Option<&str> {
        self.str_of("subagent_model")
    }
    fn script_line_offset(&self) -> u32 {
        self.map.get("script_line_offset").and_then(Value::as_u64).unwrap_or(0) as u32
    }
}

fn reorder(map: Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for k in INPUT_KEY_ORDER {
        if let Some(v) = map.get(k) {
            out.insert(k.to_string(), v.clone());
        }
    }
    out
}

// ---------------------------------------------------------------------------
// validateInput / resolveInput (create-workflow-source.ts)
// ---------------------------------------------------------------------------

/// TS `validateCreateWorkflowSource`.
/// `saved.path` is a resolved fact, not a parameter. The reference's own schema comment says so
/// ("解析回填：保存文件的落点。模型不填。" - filled back by resolution, the model does not fill it) and its
/// resolve reads `name` and `scope` only, so a path passed in was accepted and then ignored: the model
/// pointed at a file and was told the workflow did not exist.
pub const CREATE_WORKFLOW_SAVED_PATH_ERROR: &str = "`saved.path` is where the saved workflow was found, not something a call can pass: a saved workflow is resolved from `saved.name` and `saved.scope`. To create a workflow from a script file, pass `path` instead.";

pub fn validate_create_workflow_source(input: &Value) -> Result<(), HandlerFailure> {
    let Ok(p) = Parsed::parse(input) else { return Ok(()) };
    let sources = [p.map.contains_key("script"), p.map.contains_key("saved"), p.map.contains_key("path")].iter().filter(|b| **b).count();
    if sources != 1 {
        return Err(failure(CREATE_WORKFLOW_SOURCE_ERROR));
    }
    if p.args().is_some() && p.path().is_none() {
        return Err(failure(CREATE_WORKFLOW_ARGS_WITHOUT_PATH_ERROR));
    }
    // Nested, so `reject_unknown`'s top-level walk does not reach it, and the runtime schema has to
    // allow it for the resolved shape: a canonical caller that passes `saved.path` is stopped here,
    // which the nested schema check cannot do. A model-facing call cannot get this far - the simple
    // schema does not declare `saved_path` and nothing forwards it any more, so `reject_unknown`
    // refuses that key at the boundary.
    if p.saved().and_then(|s| s.get("path")).is_some() {
        return Err(failure(CREATE_WORKFLOW_SAVED_PATH_ERROR));
    }
    Ok(())
}

impl CreateWorkflow {
    fn resolve_subagent_model(&self, requested: Option<&str>) -> Result<Option<String>, HandlerFailure> {
        let Some(requested) = requested else { return Ok(None) };
        let Some(catalog) = self.catalog_ref() else { return Err(failure(SUBAGENT_MODEL_UNAVAILABLE)) };
        match resolve_model_reference(requested, &catalog.list_models()) {
            ModelReferenceResolution::Ok { canonical, .. } => Ok(Some(canonical)),
            ModelReferenceResolution::Err { message, .. } => Err(failure(message)),
        }
    }

    /// TS `resolveCreateWorkflowInput`.
    pub fn resolve_create_workflow_input(&self, input: &Value, cwd: &Path) -> Result<Value, HandlerFailure> {
        let Ok(model) = Parsed::parse(input) else { return Ok(input.clone()) };
        let requested = model.max_concurrency();

        let subagent_model = self.resolve_subagent_model(model.subagent_model())?;
        let mut extra = Map::new();
        let bound_field = requested.map(|r| normalize_workflow_max_concurrency(r as f64));
        if let Some(b) = bound_field {
            extra.insert("max_concurrency".into(), json!(b));
        }
        if let Some(m) = &subagent_model {
            extra.insert("subagent_model".into(), json!(m));
        }

        if let Some(p) = model.path() {
            return self.resolve_path_source(&model, p, cwd, extra);
        }

        // Inline: identity unless the concurrency bound or the model name still needs rewriting.
        let Some(saved) = model.saved() else {
            let normalized = bound_field;
            let raw_subagent_model = input.get("subagent_model").and_then(Value::as_str);
            if normalized == requested && subagent_model.as_deref() == raw_subagent_model {
                return Ok(input.clone());
            }
            let mut m = model.map.clone();
            for (k, v) in extra {
                m.insert(k, v);
            }
            return Ok(Value::Object(reorder(m)));
        };

        let saved_name = saved.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
        let scope = saved.get("scope").and_then(Value::as_str);
        let found = match self.files.resolve(cwd, &saved_name, scope) {
            Ok(f) => f,
            Err(e) => return Err(self.describe_resolve_failure(&saved_name, e, cwd, scope)),
        };
        let validated = match self.files.validate_args(found.args_decl.as_ref(), saved.get("args")) {
            Ok(v) => v,
            Err(errors) => {
                let mut lines = vec![format!("The arguments for saved workflow '{saved_name}' are not valid:")];
                lines.extend(errors.iter().map(|e| format!("- {e}")));
                lines.push(String::new());
                lines.push(describe_args_declaration(&format!("'{}'", found.name), found.args_decl.as_ref()));
                return Err(failure(lines.join("\n")));
            }
        };

        let draft = write_workflow_draft(cwd, model.name().unwrap_or(&found.name), &found.source);
        let mut saved_out = Map::new();
        saved_out.insert("name".into(), json!(found.name));
        saved_out.insert("args".into(), validated);
        saved_out.insert("path".into(), json!(found.path));
        saved_out.insert("scope".into(), json!(found.scope));
        if let Some(d) = &draft {
            saved_out.insert("draft".into(), json!(d.to_string_lossy()));
        }
        let mut out = Map::new();
        out.insert("name".into(), json!(model.name().unwrap_or(&found.name)));
        out.insert("script".into(), json!(found.script));
        out.insert("saved".into(), Value::Object(saved_out));
        if found.body_line_offset != 0 {
            out.insert("script_line_offset".into(), json!(found.body_line_offset));
        }
        for (k, v) in extra {
            out.insert(k, v);
        }
        Ok(Value::Object(out))
    }

    /// TS `resolvePathSource`.
    fn resolve_path_source(&self, model: &Parsed, input_path: &str, cwd: &Path, extra: Map<String, Value>) -> Result<Value, HandlerFailure> {
        let file = read_workflow_script_file(self.files.as_ref(), cwd, input_path, true).map_err(failure)?;
        if !file.has_meta && model.args().is_some() {
            return Err(failure(format!("The workflow script file {} declares no arguments (it has no `/* zcode-workflow` metadata block), so it takes none. Drop `args`, or add a block declaring them.", file.described)));
        }
        let validated = match self.files.validate_args(file.args_decl.as_ref(), model.args()) {
            Ok(v) => v,
            Err(errors) => {
                let mut lines = vec![format!("The arguments for the workflow script file {} are not valid:", file.described)];
                lines.extend(errors.iter().map(|e| format!("- {e}")));
                lines.push(String::new());
                lines.push(describe_args_declaration(&file.described, file.args_decl.as_ref()));
                return Err(failure(lines.join("\n")));
            }
        };
        let mut out = Map::new();
        if let Some(n) = model.name() {
            out.insert("name".into(), json!(n));
        }
        out.insert("script".into(), json!(file.script));
        out.insert("path".into(), json!(file.path));
        if validated.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
            out.insert("args".into(), validated);
        }
        if file.body_line_offset != 0 {
            out.insert("script_line_offset".into(), json!(file.body_line_offset));
        }
        for (k, v) in extra {
            out.insert(k, v);
        }
        Ok(Value::Object(out))
    }

    fn describe_resolve_failure(&self, name: &str, found: SavedResolveFailure, cwd: &Path, scope: Option<&str>) -> HandlerFailure {
        match found {
            SavedResolveFailure::InvalidName { detail } => failure(format!("'{name}' is not a usable workflow name: {detail}")),
            SavedResolveFailure::ParseError { path, detail } => failure(
                [
                    format!("The saved workflow '{name}' at {path} could not be read: {detail}"),
                    String::new(),
                    "Its metadata block is malformed — most likely hand-edited. Fix the file, or save the workflow again.".to_string(),
                ]
                .join("\n"),
            ),
            SavedResolveFailure::ReadError { path, detail } => failure(format!("The saved workflow '{name}' at {path} could not be read: {detail}")),
            SavedResolveFailure::NotFound => {
                let headline = match scope {
                    None => format!("No saved workflow named '{name}' in this project or globally."),
                    Some(s) => format!("No {s} workflow named '{name}'."),
                };
                failure(format!("{headline}\n\n{}", self.describe_available_workflows(cwd)))
            }
        }
    }

    fn describe_available_workflows(&self, cwd: &Path) -> String {
        let mut tagged: Vec<String> = self.files.list_names(cwd, "project").into_iter().map(|n| format!("{n} (project)")).collect();
        tagged.extend(self.files.list_names(cwd, "global").into_iter().map(|n| format!("{n} (global)")));
        if tagged.is_empty() {
            return "There are no saved workflows yet, in this project or globally. Use SaveWorkflow to create one, or pass an inline `script` instead.".to_string();
        }
        format!("Available saved workflows: {}. Use ListSavedWorkflows for their descriptions.", tagged.join(", "))
    }
}

/// TS `describeArgsDeclaration`.
fn describe_args_declaration(label: &str, args: Option<&Value>) -> String {
    let declared: Vec<(&String, &Value)> = args.and_then(Value::as_object).map(|o| o.iter().collect()).unwrap_or_default();
    if declared.is_empty() {
        return format!("{label} declares no arguments.");
    }
    let mut lines = vec![format!("{label} declares:")];
    for (key, spec) in declared {
        let mut notes: Vec<String> = vec![spec.get("type").and_then(Value::as_str).unwrap_or_default().to_string()];
        notes.push(if spec.get("required").and_then(Value::as_bool) == Some(true) { "required".into() } else { "optional".into() });
        if let Some(d) = spec.get("default") {
            notes.push(format!("default {}", serde_json::to_string(d).unwrap_or_default()));
        }
        let desc = match spec.get("description").and_then(Value::as_str) {
            None => String::new(),
            Some(d) => format!(": {d}"),
        };
        lines.push(format!("- {key} ({}){desc}", notes.join(", ")));
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// handler helpers
// ---------------------------------------------------------------------------

/// TS `resolveSubmittedScriptPath`.
fn resolve_submitted_script_path(parsed: &Parsed, inline_draft: Option<&Path>) -> Option<String> {
    if let Some(p) = parsed.path() {
        return Some(p.to_string());
    }
    if parsed.saved().is_some() {
        return parsed.saved_str("draft").map(str::to_string);
    }
    inline_draft.map(|p| p.to_string_lossy().into_owned())
}

/// TS `describeScriptLocation`.
fn describe_script_location(parsed: &Parsed, inline_draft: Option<&Path>, cwd: &str) -> Option<WorkflowScriptLocation> {
    let absolute = resolve_submitted_script_path(parsed, inline_draft)?;
    Some(WorkflowScriptLocation {
        kind: if parsed.path().is_none() { LocationKind::Draft } else { LocationKind::Path },
        described: describe_workflow_script_path(&absolute, Some(cwd)),
        line_offset: parsed.script_line_offset(),
    })
}

/// TS `diagnosticsNote`.
fn diagnostics_note(parsed: &Parsed, location: Option<&WorkflowScriptLocation>, cwd: &str) -> String {
    let saved = parsed.saved();
    let Some(location) = location else {
        return if saved.is_none() {
            DIAGNOSTICS_NOT_EXECUTED_NOTE.to_string()
        } else {
            "NOTE: The workflow was NOT executed — the saved file needs fixing (edit it, or save a corrected version).".to_string()
        };
    };
    if saved.is_some() {
        let saved_path = match parsed.saved_str("path") {
            None => location.described.clone(),
            Some(p) => describe_workflow_script_path(p, Some(cwd)),
        };
        return workflow_saved_draft_note(parsed.saved_str("name").unwrap_or_default(), &saved_path, &location.described);
    }
    workflow_script_file_note(location)
}

fn failure_output(f: &HandlerFailure) -> ToolOutput {
    ToolOutput::err(f.message.clone()).with_meta(json!({"result": false, "errorCode": f.error_code, "message": f.message}))
}

// ---------------------------------------------------------------------------
// Tool impl
// ---------------------------------------------------------------------------

impl Tool for CreateWorkflow {
    fn name(&self) -> &str {
        CREATE_WORKFLOW_TOOL_NAME
    }
    fn description(&self) -> String {
        contract::get(CREATE_WORKFLOW_TOOL_NAME).unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get(CREATE_WORKFLOW_TOOL_NAME).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    /// Permission pattern sources are `["toolName"]`: no per-input target (the `path` input field
    /// is a script file, not a permission target).
    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(CREATE_WORKFLOW_TOOL_NAME).unwrap())
    }
    /// `permission.alwaysAsk: true`: every permission mode (yolo / plan included) asks first.
    fn always_ask(&self) -> bool {
        true
    }
    /// `permission.askOptions.allowAlways: "session"`.
    fn ask_allow_always(&self) -> Option<AskAllowAlways> {
        Some(AskAllowAlways::Session)
    }

    fn validate_input(&self, _ctx: &ToolCtx, input: &Value) -> Result<(), HandlerFailure> {
        validate_create_workflow_source(input)
    }

    fn resolve_input(&self, ctx: &ToolCtx, input: &Value) -> Result<Value, HandlerFailure> {
        // The skill gate runs before any resolution.
        if create_workflow_needs_skill(input) {
            if let Some(refused) = require_dynamic_workflow_skill(self.skill_probe.as_ref(), CREATE_WORKFLOW_TOOL_NAME, &call_info(ctx).session_id) {
                return Err(refused);
            }
        }
        let cwd = ctx.cwd();
        let resolved = self.resolve_create_workflow_input(input, &cwd)?;
        let Value::Object(map) = resolved else { return Ok(resolved) };
        // Script-named models resolve after normalisation (every source has `script` now).
        let analyze = |s: &str| self.analyze(s);
        let map = with_script_model_bindings(map, &analyze, self.catalog_ref(), None);
        // Settings the confirmation window can adjust, backfilled when the run port exists.
        let map = with_workflow_adjustable_settings(map, self.run_port.as_deref(), self.catalog.is_some(), &|_| true);
        Ok(Value::Object(map))
    }

    fn apply_input_adjustments(&self, _ctx: &ToolCtx, input: &Value, adjustments: &Value) -> Result<AdjustedInput, HandlerFailure> {
        apply_workflow_settings_adjustments(input, adjustments, self.catalog_ref(), CREATE_WORKFLOW_FAILURE_CODE, &schema_ok)
    }

    /// TS `prepareCreateWorkflowApproval`: a bad script, or one naming unresolved models, skips the
    /// dialog (the handler answers with diagnostics); a clean one asks, with the display preview.
    fn prepare_approval(&self, input: &Value) -> Option<ToolApprovalGate> {
        let Ok(parsed) = Parsed::parse(input) else { return Some(ToolApprovalGate::Proceed) };
        let Some(script) = parsed.script() else { return Some(ToolApprovalGate::Proceed) };
        let analysis = self.analyze(script);
        if !analysis.ok {
            return Some(ToolApprovalGate::Proceed);
        }
        if !all_script_models_bound(&analysis, &read_script_model_bindings(input)) {
            return Some(ToolApprovalGate::Proceed);
        }
        let display = self.analyzer.display(&analysis, CREATE_WORKFLOW_TOOL_NAME);
        Some(ToolApprovalGate::Ask { display })
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        self.call_with_adjustments(ctx, input, None)
    }

    fn call_with_adjustments(&self, ctx: &ToolCtx, input: Value, applied: Option<&Value>) -> ToolResult {
        // The input is already normalised by `resolve_input`: `script` is present on every source.
        let parsed = Parsed::parse(&input)
            .map_err(|v| ToolError::InvalidInput(format_violations(&format!("Invalid input for {CREATE_WORKFLOW_TOOL_NAME}:"), &v)))?;
        let Some(script) = parsed.script().map(str::to_string) else {
            return Err(ToolError::Failed("CreateWorkflow handler received input without a resolved script".into()));
        };
        let saved_present = parsed.saved().is_some();
        let cwd_path = ctx.cwd();
        let cwd = cwd_path.to_string_lossy().into_owned();

        let analysis = self.analyze(&script);
        let model_bindings = read_script_model_bindings(&input);
        let model_diagnostics =
            if analysis.ok { unresolved_script_model_diagnostics(&analysis, &model_bindings, self.catalog_ref(), None) } else { vec![] };
        let mut diagnostics = analysis.diagnostics.clone();
        diagnostics.extend(model_diagnostics.iter().cloned());
        let ok = analysis.ok && model_diagnostics.is_empty();
        let causality_graph = self.analyzer.bound_graph(&analysis);

        // The inline script's working copy is written whatever the compile outcome.
        let inline_draft: Option<PathBuf> = if !saved_present && parsed.path().is_none() {
            write_workflow_draft(&cwd_path, &resolve_workflow_draft_name(parsed.name(), causality_graph.as_ref()), &script)
        } else {
            None
        };
        if let Some(d) = &inline_draft {
            record_authored_workflow_draft(ctx, d, &script);
        }
        let location = describe_script_location(&parsed, inline_draft.as_deref(), &cwd);

        let diag_json: Vec<Value> = diagnostics.iter().map(WorkflowDiagnostic::to_json).collect();
        // TS output key order: diagnostics, ok, response, [status, backgroundTaskId], causalityGraph.
        let finish = |response: String, run_id: Option<&str>, graph: Option<Value>| -> ToolResult {
            let mut out = Map::new();
            out.insert("diagnostics".into(), Value::Array(diag_json.clone()));
            out.insert("ok".into(), json!(ok));
            out.insert("response".into(), json!(response));
            if let Some(id) = run_id {
                out.insert("status".into(), json!("backgrounded"));
                out.insert("backgroundTaskId".into(), json!(id));
            }
            if let Some(g) = graph {
                out.insert("causalityGraph".into(), g);
            }
            Ok(ToolOutput::ok(response).with_meta(Value::Object(out)))
        };

        if !ok {
            let header = match parsed.saved() {
                None => "The workflow script has errors:".to_string(),
                Some(_) => format!(
                    "The saved workflow '{}'{} has errors:",
                    parsed.saved_str("name").unwrap_or_default(),
                    match parsed.saved_str("path") {
                        None => String::new(),
                        Some(p) => format!(" ({p})"),
                    }
                ),
            };
            let mut lines = vec![header];
            lines.extend(format_workflow_diagnostic_lines(&diagnostics, location.as_ref()));
            lines.push(String::new());
            lines.push(diagnostics_note(&parsed, location.as_ref(), &cwd));
            return finish(lines.join("\n"), None, causality_graph);
        }

        let Some(port) = self.run_port.clone() else {
            return finish(format!("The workflow script compiled cleanly.\n\n{EXECUTION_UNAVAILABLE_NOTE}"), None, causality_graph);
        };

        let script_path = resolve_submitted_script_path(&parsed, inline_draft.as_deref());
        let info = call_info(ctx);

        let mut req = Map::new();
        req.insert("scriptText".into(), json!(script));
        req.insert("cwd".into(), json!(cwd));
        if let Some(n) = parsed.name() {
            req.insert("name".into(), json!(n));
        }
        let args = parsed.args().cloned().or_else(|| parsed.saved().and_then(|s| s.get("args").cloned()));
        if let Some(a) = args {
            req.insert("args".into(), a);
        }
        req.insert("parentSessionId".into(), json!(info.session_id));
        req.insert("toolCallId".into(), json!(info.tool_call_id));
        if let Some(names) = create_workflow_phase_names(causality_graph.as_ref()) {
            req.insert("phaseNames".into(), json!(names));
            if let Some(a) = create_workflow_phase_alongside(causality_graph.as_ref()) {
                req.insert("phaseAlongside".into(), json!(a));
            }
        }
        if let Some(m) = parsed.max_concurrency() {
            req.insert("maxConcurrency".into(), json!(m));
        }
        if let Some(sel) = parse_workflow_subagent_model(parsed.subagent_model()).map_err(ToolError::Failed)? {
            req.insert("subagentModel".into(), sel);
        }
        if let Some(sel) = script_model_selections(&model_bindings).map_err(ToolError::Failed)? {
            req.insert("modelBindings".into(), sel);
        }
        if let Some(p) = &script_path {
            req.insert("scriptPath".into(), json!(p));
        }
        req.insert("trace".into(), info.trace());

        // A failed submit surfaces as a failed tool call: never a success output carrying a
        // backgroundTaskId for a run that does not exist.
        let run_id = port.submit(Value::Object(req)).map_err(ToolError::Failed)?;
        let default_concurrency = port.default_concurrency();
        let applied_settings = read_applied_workflow_settings(applied);
        let settings = describe_workflow_run_settings(
            &applied_settings,
            default_concurrency,
            &|| describe_workflow_concurrency_limit(parsed.max_concurrency(), default_concurrency),
            &|| describe_workflow_subagent_model(parsed.subagent_model()),
            Some(&|| describe_script_model_bindings(&model_bindings)),
        );
        let response = format!(
            "The workflow script compiled cleanly and the run started in the background with ID: {run_id}. It is still running — you will be notified with the final output when it completes. Do not wait for it or poll it with TaskOutput; continue with other work unless the user asked you to wait.{settings}{}",
            match &location {
                None => String::new(),
                Some(l) => workflow_launched_script_sentence(l),
            }
        );
        finish(response, Some(&run_id), causality_graph)
    }
}

/// Convert a hook failure into the tool-result the registry returns for it.
pub fn handler_failure_output(f: &HandlerFailure) -> ToolOutput {
    failure_output(f)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::ModelCatalogEntry;
    use crate::{ctx_for_tests, Registry};
    use std::sync::Mutex;

    struct FakeAnalyzer {
        /// scripts containing "BAD" fail; "MODEL:<n>" references model <n>.
        graph: Option<Value>,
    }
    impl WorkflowScriptAnalyzer for FakeAnalyzer {
        fn analyze(&self, script: &str) -> ScriptAnalysis {
            let bad = script.contains("BAD");
            let mut refs = vec![];
            for (i, l) in script.lines().enumerate() {
                if let Some(n) = l.trim().strip_prefix("MODEL:") {
                    refs.push(ModelReference { name: n.to_string(), line: i as u32 + 1, column: 3 });
                }
            }
            ScriptAnalysis {
                ok: !bad,
                diagnostics: if bad { vec![WorkflowDiagnostic { code: Some(2304), line: 2, column: 5, message: "Cannot find name 'x'.".into() }] } else { vec![] },
                model_references: refs,
                raw: Value::Null,
            }
        }
        fn bound_graph(&self, a: &ScriptAnalysis) -> Option<Value> {
            if a.ok { self.graph.clone() } else { None }
        }
        fn display(&self, a: &ScriptAnalysis, tool: &str) -> Option<Value> {
            Some(json!({"kind": "create_workflow", "tool": tool, "ok": a.ok}))
        }
    }

    #[derive(Default)]
    struct FakeFiles {
        saved: Vec<SavedResolved>,
    }
    impl SavedWorkflowFiles for FakeFiles {
        fn resolve(&self, _cwd: &Path, name: &str, _scope: Option<&str>) -> Result<SavedResolved, SavedResolveFailure> {
            if name == "bad name" {
                return Err(SavedResolveFailure::InvalidName { detail: "spaces".into() });
            }
            self.saved.iter().find(|s| s.name == name).cloned().ok_or(SavedResolveFailure::NotFound)
        }
        fn list_names(&self, _cwd: &Path, scope: &str) -> Vec<String> {
            self.saved.iter().filter(|s| s.scope == scope).map(|s| s.name.clone()).collect()
        }
        fn parse(&self, source: &str) -> Result<ParsedScriptFile, ParseFailure> {
            // metadata block: first line sentinel, second `args:{...}`, then `*/`, then body
            let lines: Vec<&str> = source.lines().collect();
            let end = lines.iter().position(|l| l.trim() == "*/").ok_or(ParseFailure { reason: "unterminated".into(), detail: "no end".into() })?;
            let decl: Option<Value> = lines.get(1).and_then(|l| l.trim().strip_prefix("args:")).and_then(|j| serde_json::from_str(j).ok());
            Ok(ParsedScriptFile { script: lines[end + 1..].join("\n"), args_decl: decl, body_line_offset: end as u32 + 1 })
        }
        fn validate_args(&self, declaration: Option<&Value>, args: Option<&Value>) -> Result<Value, Vec<String>> {
            let mut out = Map::new();
            let decl = declaration.and_then(Value::as_object);
            if let Some(d) = decl {
                for (k, spec) in d {
                    match args.and_then(|a| a.get(k)) {
                        Some(v) => {
                            out.insert(k.clone(), v.clone());
                        }
                        None => match spec.get("default") {
                            Some(dv) => {
                                out.insert(k.clone(), dv.clone());
                            }
                            None if spec.get("required") == Some(&json!(true)) => return Err(vec![format!("{k} is required")]),
                            None => {}
                        },
                    }
                }
            }
            Ok(Value::Object(out))
        }
    }

    struct FakeRun {
        reqs: Mutex<Vec<Value>>,
        default: Option<u64>,
        fail: bool,
    }
    impl WorkflowRunSubmitPort for FakeRun {
        fn submit(&self, request: Value) -> Result<String, String> {
            if self.fail {
                return Err("journal unavailable".into());
            }
            self.reqs.lock().unwrap().push(request);
            Ok("run-1".into())
        }
        fn default_concurrency(&self) -> Option<u64> {
            self.default
        }
    }

    struct Cat(Vec<ModelCatalogEntry>);
    impl ModelCatalogPort for Cat {
        fn list_models(&self) -> Vec<ModelCatalogEntry> {
            self.0.clone()
        }
    }
    fn entry(p: &str, m: &str, current: bool, levels: &[&str], default: Option<&str>) -> ModelCatalogEntry {
        ModelCatalogEntry {
            provider_id: p.into(),
            model_id: m.into(),
            provider_label: None,
            reasoning_levels: levels.iter().map(|s| s.to_string()).collect(),
            default_reasoning_level: default.map(str::to_string),
            context_window: None,
            disabled_reason: None,
            current,
        }
    }
    fn catalog() -> Arc<Cat> {
        Arc::new(Cat(vec![entry("zai", "glm-5", true, &["low", "high"], Some("high")), entry("other", "fast", false, &[], None)]))
    }

    fn tool() -> CreateWorkflow {
        CreateWorkflow::new(Arc::new(FakeAnalyzer { graph: None }), Arc::new(FakeFiles::default()))
    }
    fn run(default: Option<u64>) -> Arc<FakeRun> {
        Arc::new(FakeRun { reqs: Mutex::new(vec![]), default, fail: false })
    }
    fn msg(r: Result<(), HandlerFailure>) -> String {
        r.unwrap_err().message
    }

    #[test]
    fn source_xor_and_args_rules() {
        let t = tool();
        let ctx = ctx_for_tests(Path::new("/tmp"));
        assert_eq!(msg(t.validate_input(&ctx, &json!({}))), CREATE_WORKFLOW_SOURCE_ERROR);
        assert_eq!(msg(t.validate_input(&ctx, &json!({"script": "a", "path": "b"}))), CREATE_WORKFLOW_SOURCE_ERROR);
        assert_eq!(msg(t.validate_input(&ctx, &json!({"script": "a", "args": {"x": 1}}))), CREATE_WORKFLOW_ARGS_WITHOUT_PATH_ERROR);
        assert!(t.validate_input(&ctx, &json!({"path": "b", "args": {"x": 1}})).is_ok());
        assert!(t.validate_input(&ctx, &json!({"script": "a"})).is_ok());
        // a schema failure is the executor's business, not the XOR check's
        assert!(t.validate_input(&ctx, &json!({"script": "a", "bogus": 1})).is_ok());
        let f = t.validate_input(&ctx, &json!({})).unwrap_err();
        assert_eq!(f.error_code, 400);
    }

    #[test]
    fn inline_resolve_is_identity_unless_normalising() {
        let t = tool();
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let input = json!({"script": "s", "name": "n"});
        assert_eq!(t.resolve_input(&ctx, &input).unwrap(), input);
        // no draft written by resolve for inline
        assert!(!dir.path().join(".zcode").exists());
        // concurrency is normalised (floor, min 1) and keys follow the schema order
        let out = t.resolve_input(&ctx, &json!({"max_concurrency": 7, "script": "s"})).unwrap();
        assert_eq!(out, json!({"script": "s", "max_concurrency": 7}));
        // run port present: adjustable_settings backfilled
        let t2 = tool().with_run_port(run(Some(4))).with_catalog(catalog());
        let out = t2.resolve_input(&ctx, &json!({"script": "s", "adjustable_settings": {"subagent_model": false}})).unwrap();
        assert_eq!(out["adjustable_settings"], json!({"subagent_model": true, "concurrency_ceiling": 4}));
        // no port: forged block removed
        let out = t.resolve_input(&ctx, &json!({"script": "s", "adjustable_settings": {"subagent_model": true}})).unwrap();
        assert_eq!(out, json!({"script": "s"}));
    }

    #[test]
    fn subagent_model_resolution() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = tool();
        let f = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": "glm-5"})).unwrap_err();
        assert_eq!(f.message, "This host cannot choose a subagent model; omit subagent_model.");
        let t = tool().with_catalog(catalog());
        // bare name under the session provider, default level appended, trimmed raw -> canonical rewrite
        let out = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": " GLM-5 "})).unwrap();
        assert_eq!(out["subagent_model"], "zai/glm-5$high");
        let out = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": "zai/glm-5$LOW"})).unwrap();
        assert_eq!(out["subagent_model"], "zai/glm-5$low");
        // canonical raw already -> identity
        let same = json!({"script": "s", "subagent_model": "zai/glm-5$high"});
        assert_eq!(t.resolve_input(&ctx, &same).unwrap(), same);
        let f = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": "nope"})).unwrap_err();
        assert_eq!(f.message, "No configured model matches `nope`. Available models:\nzai/glm-5 [current]\nother/fast\n\nPass one of these ids, or call ListModels.");
        let f = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": "fast"})).unwrap_err();
        assert!(f.message.starts_with("`fast` is not configured under the session's provider (zai), only under:\nother/fast\n\nA bare model name never moves"));
        let f = t.resolve_input(&ctx, &json!({"script": "s", "subagent_model": "zai/glm-5$max"})).unwrap_err();
        assert_eq!(f.message, "`max` is not a reasoning level of zai/glm-5. Its levels are: low, high. Omit the suffix to use high.");
    }

    #[test]
    fn prepare_approval_gates() {
        let t = tool().with_catalog(catalog());
        let ask = t.prepare_approval(&json!({"script": "ok"}));
        assert_eq!(ask, Some(ToolApprovalGate::Ask { display: Some(json!({"kind": "create_workflow", "tool": "CreateWorkflow", "ok": true})) }));
        // compile error: no dialog
        assert_eq!(t.prepare_approval(&json!({"script": "BAD"})), Some(ToolApprovalGate::Proceed));
        // schema-invalid input: no dialog
        assert_eq!(t.prepare_approval(&json!({"script": 3})), Some(ToolApprovalGate::Proceed));
        // no script (never reaches the hook in practice): proceed
        assert_eq!(t.prepare_approval(&json!({"path": "x"})), Some(ToolApprovalGate::Proceed));
        // names a model with no binding: no dialog; with binding: asks
        let script = "a\nMODEL:glm-5";
        assert_eq!(t.prepare_approval(&json!({"script": script})), Some(ToolApprovalGate::Proceed));
        let a = t.prepare_approval(&json!({"script": script, "model_bindings": {"glm-5": "zai/glm-5$high"}}));
        assert!(matches!(a, Some(ToolApprovalGate::Ask { .. })));
        assert_eq!(t.ask_allow_always(), Some(AskAllowAlways::Session));
        assert!(t.always_ask());
        assert_eq!(t.permission_target(&json!({"path": "x.dwf.ts"})), None);
    }

    #[test]
    fn bad_script_returns_file_line_diagnostics_and_writes_draft() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = tool().with_run_port(run(None));
        let out = t.call(&ctx, json!({"script": "line1\nBAD", "name": "Plan PR review"})).unwrap();
        assert!(!out.is_error);
        let draft = dir.path().join(".zcode/workflow-drafts/Plan-PR-review.dwf.ts");
        assert_eq!(std::fs::read_to_string(&draft).unwrap(), "line1\nBAD");
        assert_eq!(std::fs::read_to_string(dir.path().join(".zcode/workflow-drafts/.gitignore")).unwrap(), "*\n");
        let rel = ".zcode/workflow-drafts/Plan-PR-review.dwf.ts";
        assert_eq!(
            out.text,
            format!("The workflow script has errors:\n{rel}:L2:C5 Cannot find name 'x'.\n\nNOTE: The workflow was NOT executed. The script is saved at {rel}. Edit that file in place and resubmit with `path: \"{rel}\"` — do not paste the script inline again.")
        );
        assert_eq!(out.meta["ok"], false);
        assert_eq!(out.meta["diagnostics"], json!([{"code": 2304, "column": 5, "line": 2, "message": "Cannot find name 'x'."}]));
        assert!(out.meta.get("status").is_none());
        // the draft counts as read: a following Edit needs no Read
        assert!(ctx.read_files.lock().unwrap().contains_key(&draft.to_string_lossy().into_owned()));
        // second submission never overwrites: -2 suffix
        t.call(&ctx, json!({"script": "line1\nBAD", "name": "Plan PR review"})).unwrap();
        assert!(dir.path().join(".zcode/workflow-drafts/Plan-PR-review-2.dwf.ts").exists());
    }

    #[test]
    fn placeholder_without_port_and_unavailable_note() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let out = tool().call(&ctx, json!({"script": "fine", "name": "n"})).unwrap();
        assert_eq!(out.text, "The workflow script compiled cleanly.\n\nNOTE: The workflow was NOT executed — workflow execution is not available in this session, so the script was only typechecked.");
        assert_eq!(out.meta, json!({"diagnostics": [], "ok": true, "response": out.text}));
    }

    #[test]
    fn backgrounded_run_request_and_response() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        ctx.call.lock().unwrap().session_id = "sess-1".into();
        ctx.call.lock().unwrap().tool_call_id = "call-9".into();
        let graph = json!({"phases": [{"id": "phase#1", "name": "Research"}, {"id": "unphased"}, {"id": "phase#2", "name": "Review", "alongside": ["phase#1", "phase#2", "ghost"]}], "steps": []});
        let port = run(Some(4));
        let t = CreateWorkflow::new(Arc::new(FakeAnalyzer { graph: Some(graph.clone()) }), Arc::new(FakeFiles::default()))
            .with_run_port(port.clone())
            .with_catalog(catalog());
        let resolved = t.resolve_input(&ctx, &json!({"script": "a\nMODEL:glm-5", "max_concurrency": 4, "subagent_model": "glm-5"})).unwrap();
        assert_eq!(resolved["model_bindings"], json!({"glm-5": "zai/glm-5$high"}));
        let applied = json!({"max_concurrency": 6});
        let out = t.call_with_adjustments(&ctx, resolved.clone(), Some(&applied)).unwrap();
        let rel = ".zcode/workflow-drafts/Research.dwf.ts";
        assert_eq!(
            out.text,
            format!("The workflow script compiled cleanly and the run started in the background with ID: run-1. It is still running — you will be notified with the final output when it completes. Do not wait for it or poll it with TaskOutput; continue with other work unless the user asked you to wait. Before approving, the user adjusted the settings in the confirmation window: at most 6 subagents run at once (the default is 4). Subagents run on zai/glm-5$high (the main agent stays on the session model). Models named in the script: \"glm-5\" = zai/glm-5$high. The script is saved at {rel}; to revise it later, edit that file and pass `path` to AmendWorkflow.")
        );
        assert_eq!(out.meta["status"], "backgrounded");
        assert_eq!(out.meta["backgroundTaskId"], "run-1");
        assert_eq!(out.meta["causalityGraph"], graph);
        let req = port.reqs.lock().unwrap()[0].clone();
        let keys: Vec<&str> = req.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["scriptText", "cwd", "parentSessionId", "toolCallId", "phaseNames", "phaseAlongside", "maxConcurrency", "subagentModel", "modelBindings", "scriptPath", "trace"]);
        assert_eq!(req["phaseNames"], json!(["Research", "Review"]));
        assert_eq!(req["phaseAlongside"], json!([[], [0]]));
        assert_eq!(req["subagentModel"], json!({"providerId": "zai", "modelId": "glm-5", "options": {"reasoningLevel": "high"}}));
        assert_eq!(req["modelBindings"], json!({"glm-5": {"providerId": "zai", "modelId": "glm-5", "options": {"reasoningLevel": "high"}}}));
        assert_eq!(req["parentSessionId"], "sess-1");
        assert_eq!(req["scriptPath"], dir.path().join(rel).to_string_lossy().into_owned());
        assert!(req.get("name").is_none() && req.get("args").is_none());
    }

    #[test]
    fn unbound_model_is_a_9011_diagnostic_and_submit_failure_surfaces() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = tool().with_run_port(run(None)).with_catalog(catalog());
        let out = t.call(&ctx, json!({"script": "a\nMODEL:nope", "name": "n"})).unwrap();
        assert_eq!(out.meta["ok"], false);
        assert_eq!(out.meta["diagnostics"][0]["code"], 9011);
        assert_eq!(out.meta["diagnostics"][0]["line"], 2);
        assert!(out.text.contains("The model \"nope\" named in the script cannot be used: No configured model matches `nope`."));
        let failing = CreateWorkflow::new(Arc::new(FakeAnalyzer { graph: None }), Arc::new(FakeFiles::default()))
            .with_run_port(Arc::new(FakeRun { reqs: Mutex::new(vec![]), default: None, fail: true }));
        let err = failing.call(&ctx, json!({"script": "ok", "name": "n"})).unwrap_err();
        assert_eq!(err, ToolError::Failed("journal unavailable".into()));
    }

    #[test]
    fn skill_gate_refuses_scripts_but_not_saved_only() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let probe: SkillProbe = Arc::new(|_, _| false);
        let t = tool().with_skill_probe(probe);
        let f = t.resolve_input(&ctx, &json!({"script": "s"})).unwrap_err();
        assert_eq!(f.error_code, 428);
        assert_eq!(f.message, "CreateWorkflow needs the `dynamic-workflows` skill loaded in this session before it accepts a script. Call the Skill tool with skill \"dynamic-workflows\" first — it carries the facade declarations the script is checked against, the authoring rules and this tool's full contract — then call CreateWorkflow again. Nothing was started.");
        // saved-only passes the gate (then fails lookup, proving the gate did not stop it)
        let f = t.resolve_input(&ctx, &json!({"saved": {"name": "x"}})).unwrap_err();
        assert_eq!(f.error_code, 400);
        assert!(!create_workflow_needs_skill(&json!({"saved": {"name": "x"}})));
        assert!(create_workflow_needs_skill(&json!({"saved": {"name": "x"}, "path": "p"})));
        assert!(!amend_workflow_needs_skill(&json!({"max_concurrency": 2})));
    }

    fn saved(name: &str, scope: &str) -> SavedResolved {
        SavedResolved {
            name: name.into(),
            scope: scope.into(),
            path: format!("/home/u/.zcode/workflows/{name}.dwf.ts"),
            source: "/* zcode-workflow\nargs:{}\n*/\nbody".into(),
            script: "body".into(),
            args_decl: Some(json!({"topic": {"type": "string", "required": true, "description": "what to research"}, "depth": {"type": "number", "default": 2}})),
            body_line_offset: 3,
        }
    }

    #[test]
    fn saved_source_resolution_copy_and_failures() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let files = FakeFiles { saved: vec![saved("research", "global"), saved("local", "project")] };
        let t = CreateWorkflow::new(Arc::new(FakeAnalyzer { graph: None }), Arc::new(files));
        let out = t.resolve_input(&ctx, &json!({"saved": {"name": "research", "args": {"topic": "x"}}, "max_concurrency": 3})).unwrap();
        let draft = dir.path().join(".zcode/workflow-drafts/research.dwf.ts");
        assert_eq!(
            out,
            json!({
                "name": "research",
                "script": "body",
                "saved": {"name": "research", "args": {"topic": "x", "depth": 2}, "path": "/home/u/.zcode/workflows/research.dwf.ts", "scope": "global", "draft": draft.to_string_lossy()},
                "script_line_offset": 3,
                "max_concurrency": 3
            })
        );
        assert_eq!(std::fs::read_to_string(&draft).unwrap(), "/* zcode-workflow\nargs:{}\n*/\nbody");
        let f = t.resolve_input(&ctx, &json!({"saved": {"name": "research"}})).unwrap_err();
        assert_eq!(f.message, "The arguments for saved workflow 'research' are not valid:\n- topic is required\n\n'research' declares:\n- topic (string, required): what to research\n- depth (number, optional, default 2)");
        let f = t.resolve_input(&ctx, &json!({"saved": {"name": "missing"}})).unwrap_err();
        assert_eq!(f.message, "No saved workflow named 'missing' in this project or globally.\n\nAvailable saved workflows: local (project), research (global). Use ListSavedWorkflows for their descriptions.");
        let f = t.resolve_input(&ctx, &json!({"saved": {"name": "missing", "scope": "global"}})).unwrap_err();
        assert!(f.message.starts_with("No global workflow named 'missing'.\n\n"));
        let f = t.resolve_input(&ctx, &json!({"saved": {"name": "bad name"}})).unwrap_err();
        assert_eq!(f.message, "'bad name' is not a usable workflow name: spaces");
        // compile failure on a saved copy names the definition
        let bad = SavedResolved { script: "BAD".into(), ..saved("research", "global") };
        let t2 = CreateWorkflow::new(Arc::new(FakeAnalyzer { graph: None }), Arc::new(FakeFiles { saved: vec![bad] }));
        let resolved = t2.resolve_input(&ctx, &json!({"saved": {"name": "research", "args": {"topic": "x"}}})).unwrap();
        let out = t2.call(&ctx, resolved).unwrap();
        let d = ".zcode/workflow-drafts/research-2.dwf.ts";
        assert!(out.text.starts_with("The saved workflow 'research' (/home/u/.zcode/workflows/research.dwf.ts) has errors:\n"));
        // line 2 of the body is line 5 of the file (offset 3)
        assert!(out.text.contains(&format!("{d}:L5:C5 Cannot find name 'x'.")), "{}", out.text);
        assert!(out.text.contains(&format!("A working copy of the saved workflow 'research' (/home/u/.zcode/workflows/research.dwf.ts) was written to {d}.")), "{}", out.text);
    }

    #[test]
    fn path_source_reading() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        std::fs::write(dir.path().join("plain.dwf.ts"), "plain body").unwrap();
        std::fs::write(dir.path().join("meta.dwf.ts"), "/* zcode-workflow\nargs:{\"n\":{\"type\":\"number\",\"default\":5}}\n*/\nbody2").unwrap();
        let t = tool();
        let abs = dir.path().join("plain.dwf.ts").to_string_lossy().into_owned();
        let out = t.resolve_input(&ctx, &json!({"path": "plain.dwf.ts"})).unwrap();
        assert_eq!(out, json!({"script": "plain body", "path": abs}));
        let f = t.resolve_input(&ctx, &json!({"path": "plain.dwf.ts", "args": {"a": 1}})).unwrap_err();
        assert_eq!(f.message, "The workflow script file plain.dwf.ts declares no arguments (it has no `/* zcode-workflow` metadata block), so it takes none. Drop `args`, or add a block declaring them.");
        let out = t.resolve_input(&ctx, &json!({"path": "meta.dwf.ts", "name": "m"})).unwrap();
        assert_eq!(out["args"], json!({"n": 5}));
        assert_eq!(out["script"], "body2");
        assert_eq!(out["script_line_offset"], 3);
        assert_eq!(out["name"], "m");
        let f = t.resolve_input(&ctx, &json!({"path": "gone.dwf.ts"})).unwrap_err();
        assert!(f.message.starts_with("The workflow script file gone.dwf.ts could not be read: ENOENT: no such file or directory, open '"));
        assert!(f.message.ends_with("'. Pass `path` for a file that exists, or submit the script inline."));
        // the path source never writes a draft
        assert!(!dir.path().join(".zcode").exists());
    }

    #[test]
    fn settings_adjustments() {
        let t = tool().with_catalog(catalog());
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let input = json!({"script": "s", "max_concurrency": 2, "subagent_model": "zai/glm-5$high"});
        let r = t.apply_input_adjustments(&ctx, &input, &json!({"max_concurrency": 9.0, "subagent_model": "other/fast", "bogus": 1})).unwrap();
        assert_eq!(r.input, json!({"script": "s", "max_concurrency": 9, "subagent_model": "other/fast"}));
        assert_eq!(r.applied, Some(json!({"subagent_model": "other/fast", "max_concurrency": 9})));
        // null removes; same value is not "applied"
        let r = t.apply_input_adjustments(&ctx, &input, &json!({"max_concurrency": null, "subagent_model": "zai/glm-5$high"})).unwrap();
        assert_eq!(r.input, json!({"script": "s", "subagent_model": "zai/glm-5$high"}));
        assert_eq!(r.applied, Some(json!({"max_concurrency": null})));
        let r = t.apply_input_adjustments(&ctx, &input, &json!({"nothing": true})).unwrap();
        assert_eq!((r.input, r.applied), (input.clone(), None));
        let f = t.apply_input_adjustments(&ctx, &input, &json!({"subagent_model": "nope"})).unwrap_err();
        assert!(f.message.starts_with("workflow_subagent_model_unresolved: the subagent model the user chose in the confirmation window cannot be used now. No configured model matches `nope`."));
        assert!(f.message.ends_with("Nothing was started; ask the user which model to use."));
        let nocat = tool();
        let f = nocat.apply_input_adjustments(&ctx, &input, &json!({"subagent_model": "x"})).unwrap_err();
        assert!(f.message.contains("This host cannot choose a subagent model. Nothing was started"));
        // describe sentences
        let both = SettingsAdjustment { subagent_model: Some(None), max_concurrency: Some(None) };
        assert_eq!(
            describe_workflow_settings_adjustment(&both, Some(8)),
            " Before approving, the user adjusted the settings in the confirmation window: subagents are back on the session model; the limit on subagents at once is back to the default."
        );
        assert_eq!(describe_workflow_concurrency_limit(Some(1), None), " At most 1 subagent runs at once.");
        assert_eq!(describe_workflow_concurrency_limit(Some(8), Some(8)), " At most 8 subagents run at once (the default).");
    }

    #[test]
    fn draft_slug_and_names() {
        assert_eq!(workflow_draft_slug("PR review #12"), "PR-review-12");
        assert_eq!(workflow_draft_slug("  研究 流程 "), "研究-流程");
        assert_eq!(workflow_draft_slug("../../etc/passwd"), "etcpasswd");
        assert_eq!(workflow_draft_slug("..."), "workflow");
        assert_eq!(workflow_draft_slug("***"), "workflow");
        assert_eq!(workflow_draft_slug(&"a".repeat(80)).len(), 64);
        assert_eq!(resolve_workflow_draft_name(Some("  "), Some(&json!({"phases": [{"id": "p", "name": "First"}]}))), "First");
        assert_eq!(resolve_workflow_draft_name(None, None), "workflow");
        assert_eq!(resolve_workflow_draft_name(Some("keep me"), None), "keep me");
    }

    #[test]
    fn schema_runtime_shape() {
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let t = tool();
        // resolved shapes (script + saved + draft + offset) are legal at runtime
        let ok = json!({"script": "s", "saved": {"name": "n", "draft": "/d"}, "script_line_offset": 2});
        assert!(Parsed::parse(&ok).is_ok());
        assert!(Parsed::parse(&json!({"script": "s", "resume_from": "r"})).is_err());
        assert!(Parsed::parse(&json!({"script": "s", "max_concurrency": 0})).is_err());
        assert!(Parsed::parse(&json!({"script": "s", "subagent_model": "   "})).is_err());
        let e = t.call(&ctx, json!({"script": "s", "resume_from": "r"})).unwrap_err();
        assert!(e.to_string().starts_with("invalid input: Invalid input for CreateWorkflow:"));
        // model schema (what the provider sees) never lists the resolved-only fields
        let s = t.input_schema();
        for k in ["script_line_offset", "adjustable_settings", "model_bindings"] {
            assert!(s["properties"].get(k).is_none());
        }
        // `saved.path` was advertised ("Path of the saved workflow file (rare; only with saved_name)")
        // and never read: the saved source is resolved by name and scope only
        // (resolve(cwd, &saved_name, scope) below), so a model that pointed at a file got whichever
        // file that name resolved to, or "No saved workflow named ..." for a file that exists.
        let saved_props = s["properties"]["saved"]["properties"].as_object().expect("saved properties");
        assert!(!saved_props.contains_key("path"), "the canonical schema still offers saved.path: {saved_props:?}");
        let simple = (crate::simple::find("CreateWorkflow").expect("model-facing entry").schema)();
        assert!(
            simple["properties"].get("saved_path").is_none(),
            "the model-facing schema still offers saved_path: {simple}"
        );
        assert!(s["properties"]["saved"]["properties"].get("draft").is_none());
    }

    #[test]
    fn registry_runs_validate_resolve_then_call_and_always_asks() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let mut reg = Registry::new();
        reg.register(Arc::new(tool().with_run_port(run(None))));
        // yolo still asks (alwaysAsk) and the test asker denies
        let o = reg.execute(&ctx, "CreateWorkflow", json!({"script": "fine", "name": "n"}));
        assert!(o.is_error && o.text.contains("denied by user"), "{}", o.text);
        ctx.allow_for_session("CreateWorkflow", None);
        let o = reg.execute(&ctx, "CreateWorkflow", json!({"script": "fine", "name": "n"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.starts_with("The workflow script compiled cleanly and the run started in the background with ID: run-1."));
        // XOR failure comes back as a business failure before any permission prompt
        let o = reg.execute(&ctx, "CreateWorkflow", json!({"script": "s", "saved": {"name": "x"}}));
        assert!(o.is_error);
        assert_eq!(o.text, CREATE_WORKFLOW_SOURCE_ERROR);
        assert_eq!(o.meta["errorCode"], 400);
        // engines that run the approval hook themselves: prepare once, execute_resolved
        let resolved = reg.prepare_input(&ctx, "CreateWorkflow", &json!({"script": "fine", "name": "n2"})).unwrap();
        let gate = reg.get("CreateWorkflow").unwrap().prepare_approval(&resolved);
        assert!(matches!(gate, Some(ToolApprovalGate::Ask { .. })));
        let o = reg.execute_resolved(&ctx, "CreateWorkflow", resolved, Some(&json!({"max_concurrency": 2})));
        assert!(o.text.contains("at most 2 subagents run at once"), "{}", o.text);
    }

    #[test]
    fn front_end_analyzer_binds_the_rust_script_front_end() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let r = a.analyze("this is not a facade script {{{");
        // whatever the front end decides, ok/diagnostics come straight from it; a failing script
        // carries no graphs, so the bound graph is None — but the display projection (o123) is
        // real: kind + ok + errorCount even without a graph, matching createCreateWorkflowDisplay.
        assert_eq!(r.ok, r.diagnostics.is_empty());
        assert!(r.model_references.is_empty());
        assert!(a.bound_graph(&r).is_none());
        let d = a.display(&r, "CreateWorkflow").expect("display");
        assert_eq!(d["kind"], "create_workflow");
        assert_eq!(d["ok"], json!(r.ok));
        assert_eq!(d["errorCount"], json!(r.diagnostics.len()));
        assert!(d.get("causalityGraph").is_none());
        // an unknown tool name gets no display (the frozen tool-name set)
        assert!(a.display(&r, "SomeOtherTool").is_none());
    }

    /// o129: a fixed-name agent inside a fan-out is the reference's 9006 error: ok=false, one
    /// coded diagnostic counted in errorCount, and the graph is KEPT (not withheld).
    #[cfg(feature = "run-host")]
    #[test]
    fn fanout_fixed_agent_name_is_9006_error_with_graph_kept() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let script = "const items: string[] = [\"a\", \"b\"];\nconst rs = await Promise.all(items.map(async (it: string) => {\n  const w = agent(\"w\");\n  return w.ask(\"review \" + it);\n}));\nreturn rs;";
        let r = a.analyze(script);
        assert!(!r.ok);
        assert_eq!(r.diagnostics.len(), 1);
        assert_eq!(r.diagnostics[0].code, Some(9006));
        assert_eq!((r.diagnostics[0].line, r.diagnostics[0].column), (3, 13));
        assert!(a.bound_graph(&r).is_some(), "graph must be kept for 9006");
        let d = a.display(&r, "CreateWorkflow").unwrap();
        assert_eq!(d["ok"], json!(false));
        assert_eq!(d["errorCount"], json!(1));
        assert!(d.get("causalityGraph").is_some());
    }

    /// o130: an if/else arm the recording never reaches is listed as a 9099 notice (not an
    /// error: ok stays true, errorCount stays 0) so the graph does not look complete.
    #[cfg(feature = "run-host")]
    #[test]
    fn unreached_branch_arm_is_a_notice_not_an_error() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let script = "const w = agent(\"w\");\nconst first = await w.ask(\"go\");\nif (first) {\n  await w.ask(\"yes arm\");\n} else {\n  await w.ask(\"no arm\");\n}\nreturn \"done\";";
        let r = a.analyze(script);
        assert!(r.ok);
        let notices: Vec<_> = r.diagnostics.iter().filter(|d| d.code == Some(9099)).collect();
        assert_eq!(notices.len(), 1);
        assert_eq!((notices[0].line, notices[0].column), (5, 8));
        let d = a.display(&r, "CreateWorkflow").unwrap();
        assert_eq!(d["ok"], json!(true));
        assert_eq!(d["errorCount"], json!(0));
    }

    /// o131: a branch inside a loop/fanout body whose flow the analyzer does not model (here:
    /// two sibling branches share one loop body) is listed as a 9099 notice, not silently left
    /// approximate. A cleanly modelled nested branch (single branch in the body) gets none.
    #[cfg(feature = "run-host")]
    #[test]
    fn unmodelled_nested_branch_flow_is_a_notice_not_an_error() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let script = "const w = agent(\"w\");\nconst n: number = 3;\nfor (let i = 0; i < n; i++) {\n  if (i > 1) {\n    await w.ask(\"a \" + i);\n  }\n  if (i > 0) {\n    await w.ask(\"b \" + i);\n  }\n}\nreturn \"done\";";
        let r = a.analyze(script);
        assert!(r.ok);
        let notices: Vec<_> = r.diagnostics.iter().filter(|d| d.code == Some(9099) && d.message.contains("does not model")).collect();
        assert_eq!(notices.len(), 2, "both sibling branches listed: {:?}", r.diagnostics);
        assert_eq!((notices[0].line, notices[0].column), (4, 3));
        assert_eq!((notices[1].line, notices[1].column), (7, 3));
        let d = a.display(&r, "CreateWorkflow").unwrap();
        assert_eq!(d["ok"], json!(true));
        assert_eq!(d["errorCount"], json!(0));
        // one branch alone in the loop body IS modelled: no such notice
        let clean = "const w = agent(\"w\");\nconst n: number = 3;\nfor (let i = 0; i < n; i++) {\n  if (i > 1) {\n    await w.ask(\"a \" + i);\n  }\n}\nreturn \"done\";";
        let r2 = a.analyze(clean);
        assert!(r2.diagnostics.iter().all(|d| !(d.code == Some(9099) && d.message.contains("does not model"))), "{:?}", r2.diagnostics);
    }

    /// o123: display data comes from the REAL recording path (TsFrontEnd::analyze_graphs runs the
    /// script against the stub world three times and projects the journal), never a fixture.
    #[cfg(feature = "run-host")]
    #[test]
    fn analyzer_records_real_graphs_and_bounds_them() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let script = "const reviewer = agent(\"reviewer\");\nconst note = await reviewer.ask(\"Review the README\");\nreport({ note });\nreturn note;";
        let r = a.analyze(script);
        assert!(r.ok, "diagnostics: {:?}", r.diagnostics);
        assert!(r.raw.get("graphs").is_some(), "raw carries the serialized AnalysisGraphs");

        let g = a.bound_graph(&r).expect("bound graph from the real recording");
        let steps = g["steps"].as_array().expect("steps");
        let ask = steps.iter().find(|s| s["id"] == "ask#1").expect("ask#1 step");
        assert_eq!(ask["kind"], "ask");
        assert_eq!(ask["lane"], "actor#1");
        // real call-site locs (o121b), not placeholders
        assert_eq!(ask["line"], json!(2));
        assert_eq!(ask["column"], json!(29));
        let lanes = g["lanes"].as_array().expect("lanes");
        assert!(lanes.iter().any(|l| l["id"] == "actor#1" && l["name"] == "reviewer"));
        assert_eq!(g["sink"], json!(["ask#1"]));

        let d = a.display(&r, "CreateWorkflow").expect("display");
        assert_eq!(d["kind"], "create_workflow");
        assert_eq!(d["ok"], json!(true));
        assert_eq!(d["errorCount"], json!(0));
        assert!(d.get("causalityGraph").is_some(), "the approval gate card carries the graph");
    }

    #[cfg(feature = "run-host")]
    #[test]
    fn analyzer_records_branch_unions_with_honest_flags() {
        let a = FrontEndAnalyzer(reev_workflow::script::TsFrontEnd);
        let script = "const a = agent(\"x\");\nlet r;\ntry {\n  await a.ask(\"go\");\n  r = await a.ask(\"approved arm\");\n} catch (e) {\n  r = \"denied\";\n}\nreturn r;";
        let r = a.analyze(script);
        assert!(r.ok);
        let graphs = r.raw.get("graphs").expect("graphs");
        // honest labelling (the union + stub flags survive serialization for the display layer)
        assert_eq!(graphs["unionRuns"], json!(3));
        assert_eq!(graphs["stubDecided"], json!(true));
        let g = a.bound_graph(&r).expect("bound graph");
        let steps = g["steps"].as_array().expect("steps");
        assert!(steps.iter().any(|s| s["id"] == "ask#1"));
        assert!(steps.iter().any(|s| s["id"] == "ask#2"), "the approve-arm ask is in the union");
    }

    #[test]
    fn create_workflow_refuses_a_saved_path_it_would_ignore() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_for_tests(dir.path());
        let t = CreateWorkflow::new(
            Arc::new(FakeAnalyzer { graph: None }),
            Arc::new(FakeFiles { saved: vec![saved("nightly", "project")] }),
        );
        // The model cannot say where the file is: that is the resolution's answer, and the reference's
        // own schema comment says so (the model does not fill `path`). Passing it used to be accepted
        // and dropped, so the answer named a file and the tool looked up a name.
        let f = t
            .validate_input(&ctx, &json!({"saved": {"name": "nightly", "path": "/w/nightly.dwf.ts"}}))
            .unwrap_err();
        assert_eq!(f.message, CREATE_WORKFLOW_SAVED_PATH_ERROR);
        assert!(f.message.contains("pass `path`"), "the way out is named, not just the refusal: {}", f.message);
        // The resolved shape still carries it - it is true information about where the workflow lives -
        // and it still validates, which is what `call` does to it.
        let resolved = t
            .resolve_input(&ctx, &json!({"saved": {"name": "nightly", "args": {"topic": "x"}}}))
            .unwrap();
        assert_eq!(resolved["saved"]["path"], json!("/home/u/.zcode/workflows/nightly.dwf.ts"));
        assert!(schema_ok(&resolved), "the resolved shape must validate: {resolved}");
        // and the call the model can actually make is untouched
        assert!(t.validate_input(&ctx, &json!({"saved": {"name": "nightly"}})).is_ok());
    }
}
