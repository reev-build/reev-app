//! AmendWorkflow, ported from `core/src/tool/handlers/amend-workflow.ts`,
//! `amend-workflow-resolve.ts`, `amend-workflow-source.ts`, `amend-workflow-retune.ts`,
//! `amend-workflow-description.ts` and `contracts/src/tools/amend-workflow.ts`.
//!
//! Revises an existing dynamic-workflow run: the predecessor is looked up once (in
//! `resolve_input`), the omitted fields (script, concurrency bound, subagent model, script-named
//! model bindings) are inherited from it, and the handler asks the run port to stop the
//! predecessor, import its finished work and start the revision. A call that changes only
//! `max_concurrency` on a live run is not a revision: it retunes the run in place.
//!
//! Lifecycle hooks mirror `workflow_create` (`validate_input`, `resolve_input`,
//! `apply_input_adjustments`, `prepare_approval`, `call_with_adjustments`); the shared helpers come
//! from `workflow_support` (this module ships no copy of them).
//!
//! PINNED behind ports (see `workflow_support`): script analysis/graph/display
//! (`WorkflowScriptAnalyzer`), the saved-file frontmatter parser (`SavedWorkflowFiles`, used only to
//! strip a `/* zcode-workflow` block), model references, and the run-side half of the TS
//! `DynamicWorkflowRunPort` that amend needs ([`WorkflowAmendPort`]).
//!
//! NOT ported here: the permission service's owner rule (a run owned by this session, not stopped
//! by the user and introducing no new provider is exempt from the confirmation). The Rust
//! `Tool::always_ask` takes no input, so the tool stays `always_ask` and the engine's permission
//! layer applies the exemption with [`is_owned_predecessor`] on the resolved input.

use crate::approval::{AskAllowAlways, ToolApprovalGate};
use crate::contract::{self, format_violations, Violation};
use crate::messaging::{budget_tokens, call_info};
use crate::ports::ModelCatalogPort;
use crate::workflow_create::{handler_failure_output, DIAGNOSTICS_NOT_EXECUTED_NOTE, EXECUTION_UNAVAILABLE_NOTE};
use crate::workflow_support::*;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const AMEND_WORKFLOW_TOOL_NAME: &str = "AmendWorkflow";

pub const AMEND_WORKFLOW_SOURCE_ERROR: &str = "Provide at most one revised script: `path` for the script file you edited (the usual form), or `script` for the whole revised script inline. Passing both is ambiguous; omit both to keep the predecessor's script unchanged.";

/// Local failure codes (log position only; the discriminator is the message prefix).
pub mod error_code {
    pub const AMEND_UNAVAILABLE: i64 = 21;
    pub const MISSING_BOUNDARIES: i64 = 22;
    pub const SUBAGENT_MODEL: i64 = 23;
    pub const SCRIPT_UNCHANGED: i64 = 24;
    pub const SCRIPT_FILE: i64 = 25;
    pub const SCRIPT_UNAVAILABLE: i64 = 26;
    pub const RETUNE_UNCHANGED: i64 = 27;
    pub const RUN_SETTLED: i64 = 28;
    pub const NOT_RETUNABLE: i64 = 29;
    /// `run_not_found` reuses the introspection table's code.
    pub const RUN_NOT_FOUND: i64 = 2;
    /// Input-level violation (both sources given): CreateWorkflow's 400.
    pub const INPUT: i64 = 400;
}

/// Zod key order of `AmendWorkflowInputSchema` (parse output follows it).
const INPUT_KEY_ORDER: [&str; 10] = [
    "run_id",
    "script",
    "path",
    "name",
    "max_concurrency",
    "subagent_model",
    "predecessor",
    "script_line_offset",
    "adjustable_settings",
    "model_bindings",
];

const LIFECYCLE_STATUSES: [&str; 5] = ["completed", "errored", "pending", "running", "stopped"];
const STOP_REASONS: [&str; 5] = ["user", "model", "provider", "interrupted", "superseded"];

fn err(code: i64, message: String) -> HandlerFailure {
    HandlerFailure { error_code: code, message }
}

// ---------------------------------------------------------------------------
// Run port (the amend half of TS `DynamicWorkflowRunPort`)
// ---------------------------------------------------------------------------

/// TS `DynamicWorkflowRunSnapshot` (the fields amend reads).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunSnapshot {
    pub name: Option<String>,
    /// Real lifecycle word, present only on terminal runs; absent reads as `running`.
    pub run_status: Option<String>,
    pub stop_reason: Option<String>,
    pub parent_session_id: Option<String>,
    /// Present only when it differs from the default concurrency.
    pub max_concurrency: Option<u64>,
    /// Canonical `providerId/modelId[$level]`.
    pub subagent_model: Option<String>,
    /// Script-named model bindings of the predecessor (name -> canonical).
    pub model_bindings: Option<Map<String, Value>>,
    pub script_path: Option<String>,
}

/// `getScript` lookup (the member is optional in the TS port).
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptLookup {
    Unsupported,
    Missing,
    Found(String),
}

/// `retuneConcurrency` answer (the member is optional in the TS port).
#[derive(Debug, Clone, PartialEq)]
pub enum RetuneAnswer {
    Unsupported,
    Ok { max_concurrency: u64, previous: u64, default_concurrency: u64 },
    Unchanged { current: Option<u64> },
    NotLive,
}

/// `amend` answer.
#[derive(Debug, Clone, PartialEq)]
pub enum AmendAnswer {
    Ok { run_id: String, superseded_run_id: Option<String> },
    /// `run_not_found` | `missing_boundaries` | anything else (reported with the raw word).
    Refused { reason: String },
}

pub trait WorkflowAmendPort: Send + Sync {
    fn get_task(&self, run_id: &str) -> Option<RunSnapshot>;
    fn get_script(&self, _run_id: &str) -> ScriptLookup {
        ScriptLookup::Unsupported
    }
    fn default_concurrency(&self) -> Option<u64> {
        None
    }
    /// Whether the host has the in-place retune control plane (TS: `typeof port.retuneConcurrency
    /// === "function"`); without it a concurrency-only call is an ordinary amend.
    fn supports_retune(&self) -> bool {
        false
    }
    fn retune_concurrency(&self, _run_id: &str, _max_concurrency: Option<u64>) -> RetuneAnswer {
        RetuneAnswer::Unsupported
    }
    /// False when the host has no amend capability (TS: `typeof port.amend !== "function"`).
    fn supports_amend(&self) -> bool {
        true
    }
    /// `request` carries the TS `DynamicWorkflowRunAmendRequest` keys (scriptText, cwd,
    /// predecessorRunId, name?, parentSessionId, toolCallId, phaseNames?, phaseAlongside?,
    /// maxConcurrency?, subagentModel?, modelBindings?, scriptPath?, trace).
    fn amend(&self, request: Value) -> Result<AmendAnswer, String>;
}

/// Adapter so the shared settings backfill (`with_workflow_adjustable_settings`) reads the amend
/// port's default concurrency.
struct DefaultOnly(Option<u64>);
impl WorkflowRunSubmitPort for DefaultOnly {
    fn submit(&self, _request: Value) -> Result<String, String> {
        Err("submit is not available through the amend port".into())
    }
    fn default_concurrency(&self) -> Option<u64> {
        self.0
    }
}

// ---------------------------------------------------------------------------
// Tool
// ---------------------------------------------------------------------------

pub struct AmendWorkflow {
    pub analyzer: Arc<dyn WorkflowScriptAnalyzer>,
    /// Only `sentinel`/`parse` are used (frontmatter stripping of a `path` script).
    pub files: Arc<dyn SavedWorkflowFiles>,
    /// TS `context.dynamicWorkflowRunPort` (absent = typecheck-only path).
    pub run_port: Option<Arc<dyn WorkflowAmendPort>>,
    pub catalog: Option<Arc<dyn ModelCatalogPort>>,
    pub skill_probe: Option<SkillProbe>,
    memo: Mutex<Option<(String, Arc<ScriptAnalysis>)>>,
}

impl AmendWorkflow {
    pub fn new(analyzer: Arc<dyn WorkflowScriptAnalyzer>, files: Arc<dyn SavedWorkflowFiles>) -> Self {
        Self { analyzer, files, run_port: None, catalog: None, skill_probe: None, memo: Mutex::new(None) }
    }
    pub fn with_run_port(mut self, p: Arc<dyn WorkflowAmendPort>) -> Self {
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
// Runtime input schema (AmendWorkflowInputSchema, strict)
// ---------------------------------------------------------------------------

fn runtime_schema() -> &'static Value {
    static S: OnceLock<Value> = OnceLock::new();
    S.get_or_init(|| {
        let mut s = contract::get(AMEND_WORKFLOW_TOOL_NAME).expect("AmendWorkflow contract").input_schema.clone();
        let props = s["properties"].as_object_mut().expect("properties");
        props.insert(
            "predecessor".into(),
            json!({
                "type": "object",
                "properties": {
                    "name": {"type": "string", "minLength": 1},
                    "status": {"type": "string", "enum": LIFECYCLE_STATUSES},
                    "stop_reason": {"type": "string", "enum": STOP_REASONS},
                    "owned_by_this_session": {"type": "boolean"},
                    "script_inherited": {"type": "boolean", "const": true},
                    "introduces_providers": {"type": "array", "items": {"type": "string", "minLength": 1}, "minItems": 1}
                },
                "required": ["status", "owned_by_this_session"],
                "additionalProperties": false
            }),
        );
        props.insert("script_line_offset".into(), json!({"type": "integer", "minimum": 0}));
        props.insert(
            "adjustable_settings".into(),
            json!({"type": "object", "properties": {"subagent_model": {"type": "boolean"}, "concurrency_ceiling": {"type": "integer", "exclusiveMinimum": 0}}, "required": ["subagent_model"], "additionalProperties": false}),
        );
        props.insert(
            "model_bindings".into(),
            json!({"type": "object", "additionalProperties": {"type": "string", "minLength": 1, "maxLength": 512}, "propertyNames": {"type": "string", "minLength": 1, "maxLength": 512}}),
        );
        s
    })
}

fn schema_violations(input: &Value) -> Vec<Violation> {
    let mut v = match contract::validate(runtime_schema(), input) {
        Ok(()) => vec![],
        Err(v) => v,
    };
    // zod `.trim().min(1)` on subagent_model: trim happens before min(1).
    if let Some(m) = input.get("subagent_model").and_then(Value::as_str) {
        if js_trim(m).is_empty() {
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
                let val = if k == "subagent_model" && val.is_string() { json!(js_trim(val.as_str().unwrap_or_default())) } else { val.clone() };
                map.insert(k.to_string(), val);
            }
        }
        Ok(Parsed { map })
    }
    fn str_of(&self, k: &str) -> Option<&str> {
        self.map.get(k).and_then(Value::as_str)
    }
    fn run_id(&self) -> &str {
        self.str_of("run_id").unwrap_or_default()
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
    /// `None` omitted, `Some(None)` null, `Some(Some(n))` a number.
    fn max_concurrency(&self) -> Option<Option<u64>> {
        self.map.get("max_concurrency").map(|v| v.as_u64())
    }
    /// `None` omitted, `Some(None)` null, `Some(Some(s))` a (trimmed) string.
    fn subagent_model(&self) -> Option<Option<&str>> {
        self.map.get("subagent_model").map(|v| v.as_str())
    }
    fn script_line_offset(&self) -> u32 {
        self.map.get("script_line_offset").and_then(Value::as_u64).unwrap_or(0) as u32
    }
    fn predecessor(&self) -> Option<&Map<String, Value>> {
        self.map.get("predecessor").and_then(Value::as_object)
    }
    fn predecessor_name(&self) -> Option<&str> {
        self.predecessor().and_then(|p| p.get("name")).and_then(Value::as_str)
    }
    fn script_inherited(&self) -> bool {
        self.predecessor().and_then(|p| p.get("script_inherited")).and_then(Value::as_bool) == Some(true)
    }
}

/// TS `isConcurrencyOnlyAmend`: only `max_concurrency` (a number or null) is set.
fn is_concurrency_only(p: &Parsed) -> bool {
    p.map.contains_key("max_concurrency")
        && !p.map.contains_key("script")
        && !p.map.contains_key("path")
        && !p.map.contains_key("subagent_model")
        && !p.map.contains_key("name")
}

/// TS `isAmendWorkflowOwnedPredecessor`: owned by this session, not stopped by the user, and
/// introducing no new provider. The engine's permission layer reads this on the resolved input.
pub fn is_owned_predecessor(predecessor: &Value) -> bool {
    let Some(f) = predecessor.as_object() else { return false };
    f.get("owned_by_this_session").and_then(Value::as_bool) == Some(true)
        && f.get("stop_reason").and_then(Value::as_str) != Some("user")
        && !f.contains_key("introduces_providers")
}

// ---------------------------------------------------------------------------
// validateInput / failures (amend-workflow-source.ts)
// ---------------------------------------------------------------------------

/// TS `validateAmendWorkflowSource`: at most one of `script` / `path`.
pub fn validate_amend_workflow_source(input: &Value) -> Result<(), HandlerFailure> {
    let Ok(p) = Parsed::parse(input) else { return Ok(()) };
    if p.script().is_some() && p.path().is_some() {
        return Err(err(error_code::INPUT, AMEND_WORKFLOW_SOURCE_ERROR.to_string()));
    }
    Ok(())
}

/// TS `scriptUnavailableFailure` (`record` | `host`).
pub fn script_unavailable_failure(run_id: &str, record: bool) -> HandlerFailure {
    let why = if record {
        format!("run {run_id} has no stored script to keep (it predates script persistence)")
    } else {
        format!("this host cannot read run {run_id}'s stored script")
    };
    err(error_code::SCRIPT_UNAVAILABLE, format!("workflow_amend_script_unavailable: {why}, so the script cannot be omitted here — pass the whole script as `script`, or its file as `path`. Nothing was stopped or created."))
}

/// TS `predecessorNotFoundFailure` (introspection `run_not_found` + the amend suffix).
pub fn predecessor_not_found_failure(run_id: &str) -> HandlerFailure {
    err(
        error_code::RUN_NOT_FOUND,
        format!("run_not_found: no workflow run with ID {run_id} exists for this project. Use ListWorkflowRuns to see the runs that do. Nothing was stopped or created: `run_id` pointed at a run that does not exist — pass an existing run's ID (see ListWorkflowRuns), or start a fresh run with CreateWorkflow."),
    )
}

fn amend_unavailable_failure() -> HandlerFailure {
    err(error_code::AMEND_UNAVAILABLE, "workflow_amend_unavailable: this session cannot amend workflow runs — workflow execution is not available here. This is a capability gap, not a status problem.".into())
}

fn amend_refusal_for(reason: &str, run_id: &str) -> HandlerFailure {
    match reason {
        "run_not_found" => predecessor_not_found_failure(run_id),
        "missing_boundaries" => err(error_code::MISSING_BOUNDARIES, format!("workflow_amend_missing_boundaries: run {run_id}'s journal predates transcript-boundary bookkeeping (or its boundaries were never recorded), so its finished asks cannot seed an amended run — there is no fallback. Submit this script as a fresh CreateWorkflow instead. Nothing was stopped or created.")),
        other => err(error_code::MISSING_BOUNDARIES, format!("workflow_amend_refused: the workflow runtime refused to amend run {run_id} (reason: {other}). Nothing was stopped or created.")),
    }
}

/// TS `resolveAmendMaxConcurrency`: omitted keeps the predecessor's, null clears, a number sets.
fn resolve_amend_max_concurrency(requested: Option<Option<u64>>, inherited: Option<u64>) -> Option<u64> {
    let resolved = match requested {
        Some(None) => return None,
        Some(Some(n)) => Some(n),
        None => inherited,
    }?;
    Some(normalize_workflow_max_concurrency(resolved as f64))
}

/// TS `describePredecessor`.
fn describe_predecessor(s: &RunSnapshot, session_id: &str) -> Map<String, Value> {
    let mut m = Map::new();
    if let Some(n) = &s.name {
        m.insert("name".into(), json!(n));
    }
    m.insert("status".into(), json!(s.run_status.clone().unwrap_or_else(|| "running".into())));
    if let Some(r) = &s.stop_reason {
        m.insert("stop_reason".into(), json!(r));
    }
    let owned = !session_id.is_empty() && s.parent_session_id.as_deref() == Some(session_id);
    m.insert("owned_by_this_session".into(), json!(owned));
    m
}

// ---------------------------------------------------------------------------
// Script source (three routes)
// ---------------------------------------------------------------------------

struct ScriptResolution {
    /// `script`, `path?`, `script_line_offset?` in that order.
    fields: Map<String, Value>,
    described: Option<String>,
    inherited: bool,
}

impl AmendWorkflow {
    /// TS `resolveKeptScriptFile`: the predecessor's script file is kept only while it still holds
    /// exactly this script.
    fn resolve_kept_script_file(&self, cwd: &Path, script_path: Option<&str>, script: &str) -> Option<(String, String, u32)> {
        let sp = script_path?;
        let f = read_workflow_script_file(self.files.as_ref(), cwd, sp, true).ok()?;
        if f.script != script {
            return None;
        }
        Some((f.path, f.described, f.body_line_offset))
    }

    /// TS `resolveAmendScript`.
    fn resolve_amend_script(&self, run_id: &str, path: Option<&str>, script: Option<&str>, cwd: &Path, port: Option<&dyn WorkflowAmendPort>, predecessor_script_path: Option<&str>) -> Result<ScriptResolution, HandlerFailure> {
        if let Some(p) = path {
            let file = read_workflow_script_file(self.files.as_ref(), cwd, p, true)
                .map_err(|m| err(error_code::SCRIPT_FILE, format!("workflow_script_file_unreadable: {m} Nothing was stopped or created.")))?;
            let mut fields = Map::new();
            fields.insert("script".into(), json!(file.script));
            fields.insert("path".into(), json!(file.path));
            if file.body_line_offset != 0 {
                fields.insert("script_line_offset".into(), json!(file.body_line_offset));
            }
            return Ok(ScriptResolution { fields, described: Some(file.described), inherited: false });
        }
        if let Some(s) = script {
            let mut fields = Map::new();
            fields.insert("script".into(), json!(s));
            return Ok(ScriptResolution { fields, described: None, inherited: false });
        }
        let Some(port) = port else { return Err(script_unavailable_failure(run_id, false)) };
        let stored = match port.get_script(run_id) {
            ScriptLookup::Unsupported => return Err(script_unavailable_failure(run_id, false)),
            ScriptLookup::Missing => return Err(script_unavailable_failure(run_id, true)),
            ScriptLookup::Found(s) if s.is_empty() => return Err(script_unavailable_failure(run_id, true)),
            ScriptLookup::Found(s) => s,
        };
        let kept = self.resolve_kept_script_file(cwd, predecessor_script_path, &stored);
        let mut fields = Map::new();
        fields.insert("script".into(), json!(stored));
        let mut described = None;
        if let Some((p, d, off)) = kept {
            fields.insert("path".into(), json!(p));
            if off != 0 {
                fields.insert("script_line_offset".into(), json!(off));
            }
            described = Some(d);
        }
        Ok(ScriptResolution { fields, described, inherited: true })
    }

    /// TS `refuseUnchangedScript`: a model-given `path` whose script equals the predecessor's.
    fn refuse_unchanged_script(&self, port: &dyn WorkflowAmendPort, p: &Parsed, resolved_script: &str, described: Option<&str>) -> Option<HandlerFailure> {
        let path = p.path()?;
        if p.map.contains_key("max_concurrency") || p.map.contains_key("subagent_model") {
            return None;
        }
        let ScriptLookup::Found(previous) = port.get_script(p.run_id()) else { return None };
        if previous != resolved_script {
            return None;
        }
        let run_id = p.run_id();
        Some(err(error_code::SCRIPT_UNCHANGED, format!("workflow_script_unchanged: {} is byte-for-byte the script run {run_id} was started with, so amending it would repeat that run exactly. Edit the file first, then call AmendWorkflow again with the same `path`; to change only the settings, pass them and omit `path`; to continue a stopped run under the same script, resuming is not available in this build (ResumeWorkflowRun is not ported yet); submit the script as a fresh run with CreateWorkflow. Nothing was stopped or created.", described.unwrap_or(path))))
    }
}

// ---------------------------------------------------------------------------
// Subagent model tri-state
// ---------------------------------------------------------------------------

struct ModelChoiceFailure {
    inherited: bool,
    text: String,
    message: String,
}

/// TS `resolveAmendSubagentModelChoice`. `requested`: `None` omitted, `Some(None)` null.
fn resolve_amend_subagent_model_choice(requested: Option<Option<&str>>, inherited: Option<&str>, catalog: Option<&dyn ModelCatalogPort>) -> Result<Option<String>, ModelChoiceFailure> {
    if let Some(None) = requested {
        return Ok(None);
    }
    let requested_text = requested.flatten();
    let Some(text) = requested_text.or(inherited) else { return Ok(None) };
    let Some(catalog) = catalog else {
        return if requested.is_none() {
            Ok(Some(text.to_string()))
        } else {
            Err(ModelChoiceFailure { inherited: false, text: text.to_string(), message: SUBAGENT_MODEL_UNAVAILABLE.to_string() })
        };
    };
    match resolve_model_reference(text, &catalog.list_models()) {
        ModelReferenceResolution::Ok { canonical, .. } => Ok(Some(canonical)),
        ModelReferenceResolution::Err { message, .. } => Err(ModelChoiceFailure { inherited: requested.is_none(), text: text.to_string(), message }),
    }
}

fn resolve_amend_subagent_model(requested: Option<Option<&str>>, inherited: Option<&str>, catalog: Option<&dyn ModelCatalogPort>) -> Result<Option<String>, HandlerFailure> {
    resolve_amend_subagent_model_choice(requested, inherited, catalog).map_err(|f| {
        let body = if f.inherited {
            format!("This amend inherited the predecessor run's subagent model (`{}`), which is no longer usable. {}\n\nPass `subagent_model: null` to run the revision on the session model instead.", f.text, f.message)
        } else {
            f.message
        };
        err(error_code::SUBAGENT_MODEL, format!("workflow_subagent_model_unresolved: {body} Nothing was stopped or created."))
    })
}

/// TS `providerOfCanonical`.
fn provider_of_canonical(model: &Value) -> Option<String> {
    let s = model.as_str()?;
    let i = s.find('/')?;
    if i > 0 {
        Some(s[..i].to_string())
    } else {
        None
    }
}

/// TS `introducedProviders`: providers the revision brings that neither the session nor the
/// predecessor used (deduplicated, alphabetical).
fn introduced_providers(input: &Map<String, Value>, snapshot: &RunSnapshot, catalog: Option<&dyn ModelCatalogPort>) -> Vec<String> {
    let mut used = std::collections::BTreeSet::new();
    if let Some(c) = catalog {
        if let Some(e) = c.list_models().into_iter().find(|e| e.current) {
            used.insert(e.provider_id);
        }
    }
    let mut prior: Vec<Value> = vec![];
    if let Some(m) = &snapshot.subagent_model {
        prior.push(json!(m));
    }
    if let Some(b) = &snapshot.model_bindings {
        prior.extend(b.values().cloned());
    }
    for m in &prior {
        if let Some(p) = provider_of_canonical(m) {
            used.insert(p);
        }
    }
    let mut next: Vec<Value> = vec![];
    if let Some(m) = input.get("subagent_model") {
        next.push(m.clone());
    }
    if let Some(Value::Object(b)) = input.get("model_bindings") {
        next.extend(b.values().cloned());
    }
    let mut out = std::collections::BTreeSet::new();
    for m in &next {
        if let Some(p) = provider_of_canonical(m) {
            if !used.contains(&p) {
                out.insert(p);
            }
        }
    }
    out.into_iter().collect()
}

// ---------------------------------------------------------------------------
// resolveInput (amend-workflow-resolve.ts)
// ---------------------------------------------------------------------------

impl AmendWorkflow {
    /// TS `resolveAmendWorkflowInput`: the one read of the run port for the whole lifecycle.
    pub fn resolve_amend_workflow_input(&self, input: &Value, cwd: &Path, session_id: &str) -> Result<Value, HandlerFailure> {
        let Ok(model) = Parsed::parse(input) else { return Ok(input.clone()) };
        let run_id = model.run_id().to_string();
        let analyze = |s: &str| self.analyze(s);

        let Some(port) = self.run_port.clone() else {
            // No port: no predecessor, no default concurrency. `null` and "inherit" collapse to
            // absent; a number passes through unchanged.
            let sub = resolve_amend_subagent_model(model.subagent_model(), None, self.catalog_ref())?;
            let script = self.resolve_amend_script(&run_id, model.path(), model.script(), cwd, None, None)?;
            let mut rest = model.map.clone();
            for k in ["predecessor", "max_concurrency", "subagent_model", "script_line_offset"] {
                rest.remove(k);
            }
            for (k, v) in script.fields {
                rest.insert(k, v);
            }
            if let Some(Some(n)) = model.max_concurrency() {
                rest.insert("max_concurrency".into(), json!(n));
            }
            if let Some(s) = sub {
                rest.insert("subagent_model".into(), json!(s));
            }
            return Ok(Value::Object(with_script_model_bindings(rest, &analyze, self.catalog_ref(), None)));
        };

        let Some(snapshot) = port.get_task(&run_id) else { return Err(predecessor_not_found_failure(&run_id)) };
        let predecessor = describe_predecessor(&snapshot, session_id);

        if let Some(route) = self.resolve_concurrency_retune_route(&model, port.as_ref(), &predecessor, snapshot.max_concurrency)? {
            return Ok(route);
        }
        let sub = resolve_amend_subagent_model(model.subagent_model(), snapshot.subagent_model.as_deref(), self.catalog_ref())?;
        let script = self.resolve_amend_script(&run_id, model.path(), model.script(), cwd, Some(port.as_ref()), snapshot.script_path.as_deref())?;
        let resolved_script = script.fields.get("script").and_then(Value::as_str).unwrap_or_default().to_string();
        if let Some(f) = self.refuse_unchanged_script(port.as_ref(), &model, &resolved_script, script.described.as_deref()) {
            return Err(f);
        }

        let mut rest = model.map.clone();
        for k in ["predecessor", "max_concurrency", "subagent_model", "script_line_offset"] {
            rest.remove(k);
        }
        for (k, v) in script.fields {
            rest.insert(k, v);
        }
        if let Some(n) = resolve_amend_max_concurrency(model.max_concurrency(), snapshot.max_concurrency) {
            rest.insert("max_concurrency".into(), json!(n));
        }
        if let Some(s) = sub {
            rest.insert("subagent_model".into(), json!(s));
        }
        let mut pred = predecessor;
        if script.inherited {
            pred.insert("script_inherited".into(), json!(true));
        }
        rest.insert("predecessor".into(), Value::Object(pred));
        // Same-named script models keep the predecessor's binding; new names resolve against the catalog.
        let mut bound = with_script_model_bindings(rest, &analyze, self.catalog_ref(), snapshot.model_bindings.as_ref());
        let introduced = introduced_providers(&bound, &snapshot, self.catalog_ref());
        if !introduced.is_empty() {
            if let Some(Value::Object(p)) = bound.get_mut("predecessor") {
                p.insert("introduces_providers".into(), json!(introduced));
            }
        }
        Ok(Value::Object(bound))
    }

    /// TS `resolveConcurrencyRetuneRoute`: a concurrency-only call on a live run normalises to an
    /// input with no script (the credential the handler and `prepare_approval` recognise).
    fn resolve_concurrency_retune_route(&self, model: &Parsed, port: &dyn WorkflowAmendPort, predecessor: &Map<String, Value>, inherited: Option<u64>) -> Result<Option<Value>, HandlerFailure> {
        if !is_concurrency_only(model) {
            return Ok(None);
        }
        let status = predecessor.get("status").and_then(Value::as_str).unwrap_or_default();
        if status != "pending" && status != "running" {
            return Ok(None);
        }
        if !port_supports_retune(port) {
            return Ok(None);
        }
        let requested = model.max_concurrency().flatten();
        let default_concurrency = port.default_concurrency();
        let current = inherited.or(default_concurrency);
        let next = match requested {
            None => default_concurrency,
            Some(n) => Some(normalize_workflow_max_concurrency(n as f64)),
        };
        if let (Some(c), Some(n)) = (current, next) {
            if c == n {
                return Err(retune_unchanged_failure(model.run_id(), Some(c), default_concurrency));
            }
        }
        let mut m = Map::new();
        m.insert("run_id".into(), json!(model.run_id()));
        m.insert("max_concurrency".into(), requested.map(|n| json!(n)).unwrap_or(Value::Null));
        m.insert("predecessor".into(), Value::Object(predecessor.clone()));
        Ok(Some(Value::Object(m)))
    }
}

/// Whether the port can retune in place. The trait default for `retune_concurrency` is
/// `Unsupported`; a port that implements it overrides [`WorkflowAmendPort::supports_retune`].
fn port_supports_retune(port: &dyn WorkflowAmendPort) -> bool {
    port.supports_retune()
}

// ---------------------------------------------------------------------------
// Retune route (amend-workflow-retune.ts)
// ---------------------------------------------------------------------------

fn describe_bound_in_force(bound: Option<u64>, default_concurrency: Option<u64>) -> String {
    match bound {
        None => match default_concurrency {
            None => "already runs at the default parallelism".to_string(),
            Some(d) => format!("already runs at the default parallelism (at most {d} subagents at once)"),
        },
        Some(b) if Some(b) == default_concurrency => match default_concurrency {
            None => "already runs at the default parallelism".to_string(),
            Some(d) => format!("already runs at the default parallelism (at most {d} subagents at once)"),
        },
        Some(1) => "already runs at most 1 subagent at once".to_string(),
        Some(b) => format!("already runs at most {b} subagents at once"),
    }
}

pub fn retune_unchanged_failure(run_id: &str, current: Option<u64>, default_concurrency: Option<u64>) -> HandlerFailure {
    err(error_code::RETUNE_UNCHANGED, format!("workflow_retune_unchanged: run {run_id} {}, so there is nothing to change. Nothing was stopped, created or changed — pass a different `max_concurrency`, or a revised script if you meant to amend the run.", describe_bound_in_force(current, default_concurrency)))
}

pub fn run_settled_failure(run_id: &str) -> HandlerFailure {
    err(error_code::RUN_SETTLED, format!("workflow_run_settled: run {run_id} settled before the new parallelism limit could take hold, so there is nothing running to retune. Nothing was stopped, created or changed — call AmendWorkflow again if you want a new run of it under that limit."))
}

pub fn not_retunable_failure(run_id: &str) -> HandlerFailure {
    err(error_code::NOT_RETUNABLE, format!("workflow_run_not_retunable: run {run_id} is not being executed by this agent, so its parallelism cannot be changed in place. Nothing was stopped, created or changed — call AmendWorkflow again if you want a new run of it under that limit."))
}

/// Model-facing reply of a successful retune. It is the only text the tool card shows for this
/// route, so it must stay self-contained and stable.
fn retune_response(run_id: &str, max_concurrency: u64, default_concurrency: u64) -> String {
    let count = if max_concurrency == 1 { "at most 1 subagent runs at once".to_string() } else { format!("at most {max_concurrency} subagents run at once") };
    let bound = if max_concurrency == default_concurrency { format!("{count} (the default)") } else { count };
    format!("Applied to the running run {run_id}; {bound}. Run {run_id} keeps running under it: nothing was stopped and no new run was started.")
}

// ---------------------------------------------------------------------------
// Handler helpers
// ---------------------------------------------------------------------------

fn compile_failure_response(p: &Parsed, diagnostics: &[WorkflowDiagnostic], location: Option<&WorkflowScriptLocation>) -> String {
    let inherited = p.script_inherited();
    let run_id = p.run_id();
    let note = match location {
        Some(l) => workflow_script_file_note(l),
        None if inherited => "NOTE: Nothing ran — pass a rewritten `script` that compiles.".to_string(),
        None => DIAGNOSTICS_NOT_EXECUTED_NOTE.to_string(),
    };
    let mut lines = vec![if inherited {
        format!("This amend kept run {run_id}'s script, inherited because you omitted both `script` and `path`, and that script no longer compiles against the current workflow facade:")
    } else {
        "The revised workflow script has errors:".to_string()
    }];
    lines.extend(format_workflow_diagnostic_lines(diagnostics, location));
    lines.push(String::new());
    lines.push(format!("{note} Run {run_id} was not touched."));
    lines.join("\n")
}

fn meta_output(diagnostics: &[WorkflowDiagnostic], ok: bool, response: String, run_id: Option<&str>, graph: Option<Value>) -> ToolOutput {
    let mut out = Map::new();
    out.insert("diagnostics".into(), Value::Array(diagnostics.iter().map(WorkflowDiagnostic::to_json).collect()));
    out.insert("ok".into(), json!(ok));
    out.insert("response".into(), json!(response));
    if let Some(id) = run_id {
        out.insert("status".into(), json!("backgrounded"));
        out.insert("backgroundTaskId".into(), json!(id));
    }
    if let Some(g) = graph {
        out.insert("causalityGraph".into(), g);
    }
    ToolOutput::ok(response).with_meta(Value::Object(out))
}

impl AmendWorkflow {
    /// TS `runConcurrencyRetune`. `Ok(None)`: the port answered `not_live` (or cannot retune), so
    /// the call describes a revision after all.
    fn run_concurrency_retune(&self, p: &Parsed) -> Result<Option<ToolOutput>, HandlerFailure> {
        let Some(port) = self.run_port.clone() else { return Ok(None) };
        if !port_supports_retune(port.as_ref()) {
            return Ok(None);
        }
        let run_id = p.run_id();
        match port.retune_concurrency(run_id, p.max_concurrency().flatten()) {
            RetuneAnswer::Ok { max_concurrency, previous, default_concurrency } => {
                let response = retune_response(run_id, max_concurrency, default_concurrency);
                let mut out = Map::new();
                out.insert("diagnostics".into(), json!([]));
                out.insert("ok".into(), json!(true));
                out.insert("response".into(), json!(response));
                out.insert("retuned".into(), json!({"runId": run_id, "maxConcurrency": max_concurrency, "previous": previous, "defaultConcurrency": default_concurrency}));
                Ok(Some(ToolOutput::ok(response).with_meta(Value::Object(out))))
            }
            RetuneAnswer::Unchanged { current } => Err(retune_unchanged_failure(run_id, current, port.default_concurrency())),
            RetuneAnswer::NotLive | RetuneAnswer::Unsupported => Ok(None),
        }
    }

    /// TS `resolveRetuneFallbackAmend` (the settle race): re-read the predecessor and, only when
    /// the amend would not have opened a window, run the revision.
    fn resolve_retune_fallback_amend(&self, p: &Parsed, cwd: &Path, session_id: &str) -> Result<Parsed, HandlerFailure> {
        let run_id = p.run_id();
        let port = self.run_port.clone();
        let snapshot = port.as_ref().and_then(|pt| pt.get_task(run_id));
        let Some(snapshot) = snapshot else { return Err(predecessor_not_found_failure(run_id)) };
        let predecessor = describe_predecessor(&snapshot, session_id);
        if !is_owned_predecessor(&Value::Object(predecessor.clone())) {
            let st = predecessor.get("status").and_then(Value::as_str).unwrap_or_default();
            return Err(if st == "pending" || st == "running" { not_retunable_failure(run_id) } else { run_settled_failure(run_id) });
        }
        let script = self.resolve_amend_script(run_id, p.path(), p.script(), cwd, port.as_deref(), snapshot.script_path.as_deref())?;
        let mut m = Map::new();
        m.insert("run_id".into(), json!(run_id));
        for (k, v) in script.fields {
            m.insert(k, v);
        }
        // Back to "a number or nothing": the call set an explicit value, there is nothing to inherit.
        if let Some(n) = resolve_amend_max_concurrency(p.max_concurrency(), None) {
            m.insert("max_concurrency".into(), json!(n));
        }
        let mut pred = predecessor;
        if script.inherited {
            pred.insert("script_inherited".into(), json!(true));
        }
        m.insert("predecessor".into(), Value::Object(pred));
        Parsed::parse(&Value::Object(m)).map_err(|v| err(error_code::INPUT, format_violations(&format!("Invalid input for {AMEND_WORKFLOW_TOOL_NAME}:"), &v)))
    }

    /// TS `amendResolvedWorkflow`.
    fn amend_resolved(&self, ctx: &ToolCtx, parsed: &Parsed, applied: Option<&Value>) -> Result<ToolOutput, HandlerFailure> {
        let run_id = parsed.run_id().to_string();
        let Some(script) = parsed.script().map(str::to_string) else { return Err(script_unavailable_failure(&run_id, false)) };
        let cwd_path = ctx.cwd();
        let cwd = cwd_path.to_string_lossy().into_owned();

        let analysis = self.analyze(&script);
        let model_bindings = read_script_model_bindings(&Value::Object(parsed.map.clone()));
        let model_diagnostics = if analysis.ok && !all_script_models_bound(&analysis, &model_bindings) {
            let inherited = self.run_port.as_ref().and_then(|p| p.get_task(&run_id)).and_then(|s| s.model_bindings);
            unresolved_script_model_diagnostics(&analysis, &model_bindings, self.catalog_ref(), inherited.as_ref())
        } else {
            vec![]
        };
        let mut diagnostics = analysis.diagnostics.clone();
        diagnostics.extend(model_diagnostics.iter().cloned());
        let ok = analysis.ok && model_diagnostics.is_empty();
        let causality_graph = self.analyzer.bound_graph(&analysis);

        // The working copy is written whatever the compile outcome; `path` already is one.
        let inline_draft: Option<PathBuf> = if parsed.path().is_none() {
            let name = resolve_workflow_draft_name(parsed.name().or(parsed.predecessor_name()), causality_graph.as_ref());
            write_workflow_draft(&cwd_path, &name, &script)
        } else {
            None
        };
        // Only a script the model wrote this call counts as a file it wrote; an inherited one does not.
        if let Some(d) = &inline_draft {
            if !parsed.script_inherited() {
                record_authored_workflow_draft(ctx, d, &script);
            }
        }
        let script_path: Option<String> = parsed.path().map(str::to_string).or_else(|| inline_draft.as_ref().map(|p| p.to_string_lossy().into_owned()));
        let location = script_path.as_ref().map(|sp| WorkflowScriptLocation {
            kind: if parsed.path().is_none() { LocationKind::Draft } else { LocationKind::Path },
            described: describe_workflow_script_path(sp, Some(&cwd)),
            line_offset: parsed.script_line_offset(),
        });

        if !ok {
            return Ok(meta_output(&diagnostics, ok, compile_failure_response(parsed, &diagnostics, location.as_ref()), None, causality_graph));
        }
        let Some(port) = self.run_port.clone() else {
            return Ok(meta_output(&diagnostics, ok, format!("The revised workflow script compiled cleanly.\n\n{EXECUTION_UNAVAILABLE_NOTE}"), None, causality_graph));
        };
        if !port.supports_amend() {
            return Err(amend_unavailable_failure());
        }

        let info = call_info(ctx);
        let mut req = Map::new();
        req.insert("scriptText".into(), json!(script));
        req.insert("cwd".into(), json!(cwd));
        req.insert("predecessorRunId".into(), json!(run_id));
        if let Some(n) = parsed.name() {
            req.insert("name".into(), json!(n));
        }
        req.insert("parentSessionId".into(), json!(info.session_id));
        req.insert("toolCallId".into(), json!(info.tool_call_id));
        if let Some(names) = create_workflow_phase_names(causality_graph.as_ref()) {
            req.insert("phaseNames".into(), json!(names));
            if let Some(a) = create_workflow_phase_alongside(causality_graph.as_ref()) {
                req.insert("phaseAlongside".into(), json!(a));
            }
        }
        // null only reaches here from a caller that bypassed normalisation: read as absent.
        if let Some(Some(m)) = parsed.max_concurrency() {
            req.insert("maxConcurrency".into(), json!(m));
        }
        let canonical = parsed.subagent_model().flatten();
        let sel = parse_workflow_subagent_model(canonical).map_err(|m| err(CREATE_WORKFLOW_FAILURE_CODE, m))?;
        if let Some(sel) = sel {
            req.insert("subagentModel".into(), sel);
        }
        if let Some(sel) = script_model_selections(&model_bindings).map_err(|m| err(CREATE_WORKFLOW_FAILURE_CODE, m))? {
            req.insert("modelBindings".into(), sel);
        }
        if let Some(sp) = &script_path {
            req.insert("scriptPath".into(), json!(sp));
        }
        req.insert("trace".into(), info.trace());

        // A port that throws is a wiring fault, not a business refusal.
        let amended = port.amend(Value::Object(req)).map_err(|m| err(CREATE_WORKFLOW_FAILURE_CODE, m))?;
        let (new_run_id, superseded_run_id) = match amended {
            AmendAnswer::Refused { reason } => return Err(amend_refusal_for(&reason, &run_id)),
            AmendAnswer::Ok { run_id, superseded_run_id } => (run_id, superseded_run_id),
        };
        let superseded = match &superseded_run_id {
            None => format!("Run {run_id} had already settled; its finished work is imported as cache."),
            Some(s) => format!("Run {s} was still running: it has been stopped and superseded, and everything it finished before the stop is imported as cache. It will not send a notification of its own."),
        };
        let started = if parsed.script_inherited() {
            format!("The script of run {run_id} started unchanged in the background as run {new_run_id}.")
        } else {
            format!("The revised script started in the background as run {new_run_id}.")
        };
        let default_concurrency = port.default_concurrency();
        let applied_settings = read_applied_workflow_settings(applied);
        let max = parsed.max_concurrency().flatten();
        let sub = parsed.subagent_model().flatten();
        let settings = describe_workflow_run_settings(
            &applied_settings,
            default_concurrency,
            &|| describe_workflow_concurrency_limit(max, default_concurrency),
            &|| describe_workflow_subagent_model(sub),
            Some(&|| describe_script_model_bindings(&model_bindings)),
        );
        let response = format!(
            "{superseded} {started} It is still running — you will be notified with the final output when it completes. Do not wait for it or poll it with TaskOutput; continue with other work unless the user asked you to wait.{settings}{}",
            location.as_ref().map(workflow_amended_script_sentence).unwrap_or_default()
        );
        Ok(meta_output(&diagnostics, ok, response, Some(&new_run_id), causality_graph))
    }
}

// ---------------------------------------------------------------------------
// Tool impl
// ---------------------------------------------------------------------------

impl Tool for AmendWorkflow {
    fn name(&self) -> &str {
        AMEND_WORKFLOW_TOOL_NAME
    }
    fn description(&self) -> String {
        contract::get(AMEND_WORKFLOW_TOOL_NAME).unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get(AMEND_WORKFLOW_TOOL_NAME).unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    /// Permission pattern sources are `["toolName"]`: no per-input target.
    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get(AMEND_WORKFLOW_TOOL_NAME).unwrap())
    }
    /// `permission.alwaysAsk: true`. The owner-rule exemption is the engine's, via [`is_owned_predecessor`].
    fn always_ask(&self) -> bool {
        true
    }
    fn ask_allow_always(&self) -> Option<AskAllowAlways> {
        Some(AskAllowAlways::Session)
    }

    fn validate_input(&self, _ctx: &ToolCtx, input: &Value) -> Result<(), HandlerFailure> {
        validate_amend_workflow_source(input)
    }

    fn resolve_input(&self, ctx: &ToolCtx, input: &Value) -> Result<Value, HandlerFailure> {
        // The skill gate runs before the predecessor lookup; a settings-only call passes it.
        if amend_workflow_needs_skill(input) {
            if let Some(refused) = require_dynamic_workflow_skill(self.skill_probe.as_ref(), AMEND_WORKFLOW_TOOL_NAME, &call_info(ctx).session_id) {
                return Err(refused);
            }
        }
        let session_id = call_info(ctx).session_id;
        let resolved = self.resolve_amend_workflow_input(input, &ctx.cwd(), &session_id)?;
        let Value::Object(map) = resolved else { return Ok(resolved) };
        // The adjustable-settings block is for shapes that open a window: those with a script.
        let default = self.run_port.as_ref().map(|p| DefaultOnly(p.default_concurrency()));
        let map = with_workflow_adjustable_settings(map, default.as_ref().map(|d| d as &dyn WorkflowRunSubmitPort), self.catalog.is_some(), &|m| m.contains_key("script"));
        Ok(Value::Object(map))
    }

    fn apply_input_adjustments(&self, _ctx: &ToolCtx, input: &Value, adjustments: &Value) -> Result<AdjustedInput, HandlerFailure> {
        apply_workflow_settings_adjustments(input, adjustments, self.catalog_ref(), error_code::SUBAGENT_MODEL, &schema_ok)
    }

    /// TS `prepareAmendWorkflowApproval`: nothing to approve without a script (the in-place retune
    /// route), a bad script, or one naming unresolved models; otherwise ask with the preview.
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
        let display = self.analyzer.display(&analysis, AMEND_WORKFLOW_TOOL_NAME);
        Some(ToolApprovalGate::Ask { display })
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        self.call_with_adjustments(ctx, input, None)
    }

    fn call_with_adjustments(&self, ctx: &ToolCtx, input: Value, applied: Option<&Value>) -> ToolResult {
        let parsed = Parsed::parse(&input)
            .map_err(|v| ToolError::InvalidInput(format_violations(&format!("Invalid input for {AMEND_WORKFLOW_TOOL_NAME}:"), &v)))?;
        let result = (|| -> Result<ToolOutput, HandlerFailure> {
            if is_concurrency_only(&parsed) {
                if let Some(out) = self.run_concurrency_retune(&parsed)? {
                    return Ok(out);
                }
                let session_id = call_info(ctx).session_id;
                let fallback = self.resolve_retune_fallback_amend(&parsed, &ctx.cwd(), &session_id)?;
                return self.amend_resolved(ctx, &fallback, applied);
            }
            self.amend_resolved(ctx, &parsed, applied)
        })();
        match result {
            Ok(o) => Ok(o),
            // Business failures are is_error outputs with {result:false,errorCode,message}.
            Err(f) => Ok(handler_failure_output(&f)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::ModelCatalogEntry;
    use crate::{ctx_for_tests, Registry};

    struct FakeAnalyzer;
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
            if a.ok {
                Some(json!({"phases": [{"id": "phase#1", "name": "Research"}, {"id": "phase#2", "name": "Review", "alongside": ["phase#1"]}], "steps": []}))
            } else {
                None
            }
        }
        fn display(&self, a: &ScriptAnalysis, tool: &str) -> Option<Value> {
            Some(json!({"kind": "create_workflow", "tool": tool, "ok": a.ok}))
        }
    }

    /// Only the sentinel/parse half is used by amend.
    struct FakeFiles;
    impl SavedWorkflowFiles for FakeFiles {
        fn resolve(&self, _c: &Path, _n: &str, _s: Option<&str>) -> Result<SavedResolved, SavedResolveFailure> {
            Err(SavedResolveFailure::NotFound)
        }
        fn list_names(&self, _c: &Path, _s: &str) -> Vec<String> {
            vec![]
        }
        fn parse(&self, source: &str) -> Result<ParsedScriptFile, ParseFailure> {
            let lines: Vec<&str> = source.lines().collect();
            let end = lines.iter().position(|l| l.trim() == "*/").ok_or(ParseFailure { reason: "unterminated".into(), detail: "no end".into() })?;
            Ok(ParsedScriptFile { script: lines[end + 1..].join("\n"), args_decl: None, body_line_offset: end as u32 + 1 })
        }
        fn validate_args(&self, _d: Option<&Value>, _a: Option<&Value>) -> Result<Value, Vec<String>> {
            Ok(json!({}))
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

    #[derive(Default)]
    struct FakePort {
        tasks: Mutex<std::collections::HashMap<String, RunSnapshot>>,
        scripts: Mutex<std::collections::HashMap<String, String>>,
        reqs: Mutex<Vec<Value>>,
        retunes: Mutex<Vec<(String, Option<u64>)>>,
        default: Option<u64>,
        script_support: bool,
        retune: Option<RetuneAnswer>,
        refuse: Option<String>,
        superseded: Option<String>,
        can_amend: bool,
    }
    impl FakePort {
        fn new() -> FakePort {
            FakePort { script_support: true, can_amend: true, default: Some(4), ..Default::default() }
        }
        fn task(self, id: &str, s: RunSnapshot) -> Self {
            self.tasks.lock().unwrap().insert(id.into(), s);
            self
        }
        fn script(self, id: &str, s: &str) -> Self {
            self.scripts.lock().unwrap().insert(id.into(), s.into());
            self
        }
    }
    impl WorkflowAmendPort for FakePort {
        fn get_task(&self, id: &str) -> Option<RunSnapshot> {
            self.tasks.lock().unwrap().get(id).cloned()
        }
        fn get_script(&self, id: &str) -> ScriptLookup {
            if !self.script_support {
                return ScriptLookup::Unsupported;
            }
            match self.scripts.lock().unwrap().get(id) {
                Some(s) => ScriptLookup::Found(s.clone()),
                None => ScriptLookup::Missing,
            }
        }
        fn default_concurrency(&self) -> Option<u64> {
            self.default
        }
        fn supports_retune(&self) -> bool {
            self.retune.is_some()
        }
        fn retune_concurrency(&self, id: &str, m: Option<u64>) -> RetuneAnswer {
            self.retunes.lock().unwrap().push((id.into(), m));
            self.retune.clone().unwrap_or(RetuneAnswer::Unsupported)
        }
        fn supports_amend(&self) -> bool {
            self.can_amend
        }
        fn amend(&self, request: Value) -> Result<AmendAnswer, String> {
            self.reqs.lock().unwrap().push(request);
            if let Some(r) = &self.refuse {
                return Ok(AmendAnswer::Refused { reason: r.clone() });
            }
            Ok(AmendAnswer::Ok { run_id: "run-2".into(), superseded_run_id: self.superseded.clone() })
        }
    }

    fn snap(parent: &str) -> RunSnapshot {
        RunSnapshot { name: Some("Plan".into()), parent_session_id: Some(parent.into()), ..Default::default() }
    }
    fn tool(port: Option<Arc<FakePort>>) -> AmendWorkflow {
        let mut t = AmendWorkflow::new(Arc::new(FakeAnalyzer), Arc::new(FakeFiles)).with_catalog(catalog());
        if let Some(p) = port {
            t = t.with_run_port(p);
        }
        t
    }
    fn ctx_session(dir: &Path) -> ToolCtx {
        let ctx = ctx_for_tests(dir);
        ctx.call.lock().unwrap().session_id = "sess-1".into();
        ctx.call.lock().unwrap().tool_call_id = "call-9".into();
        ctx
    }
    fn msg(r: Result<Value, HandlerFailure>) -> String {
        r.unwrap_err().message
    }

    #[test]
    fn source_rules() {
        let t = tool(None);
        let ctx = ctx_for_tests(Path::new("/tmp"));
        assert!(t.validate_input(&ctx, &json!({"run_id": "r"})).is_ok());
        assert!(t.validate_input(&ctx, &json!({"run_id": "r", "script": "s"})).is_ok());
        let f = t.validate_input(&ctx, &json!({"run_id": "r", "script": "s", "path": "p"})).unwrap_err();
        assert_eq!((f.error_code, f.message.as_str()), (400, AMEND_WORKFLOW_SOURCE_ERROR));
        // schema failures belong to the executor
        assert!(t.validate_input(&ctx, &json!({"script": "s", "path": "p"})).is_ok());
    }

    #[test]
    fn runtime_schema_shape() {
        assert!(Parsed::parse(&json!({"run_id": "r", "max_concurrency": null, "subagent_model": null})).is_ok());
        assert!(Parsed::parse(&json!({"run_id": "r", "max_concurrency": 0})).is_err());
        assert!(Parsed::parse(&json!({"run_id": "r", "subagent_model": "  "})).is_err());
        assert!(Parsed::parse(&json!({"run_id": "r", "resume_from": "x"})).is_err());
        assert!(Parsed::parse(&json!({"run_id": "r", "predecessor": {"status": "running", "owned_by_this_session": true}})).is_ok());
        assert!(Parsed::parse(&json!({"run_id": "r", "predecessor": {"status": "weird", "owned_by_this_session": true}})).is_err());
        assert!(Parsed::parse(&json!({"run_id": "r", "predecessor": {"status": "running", "owned_by_this_session": true, "introduces_providers": []}})).is_err());
        assert!(Parsed::parse(&json!({"script": "s"})).is_err());
        let s = tool(None).input_schema();
        for k in ["predecessor", "script_line_offset", "adjustable_settings", "model_bindings"] {
            assert!(s["properties"].get(k).is_none(), "{k}");
        }
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let e = tool(None).call(&ctx, json!({"run_id": "r", "resume_from": "x"})).unwrap_err();
        assert!(e.to_string().starts_with("invalid input: Invalid input for AmendWorkflow:"));
    }

    #[test]
    fn predecessor_not_found_never_reaches_the_script() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let t = tool(Some(Arc::new(FakePort::new())));
        // the path file does not exist either: the run lookup comes first
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "ghost", "path": "gone.dwf.ts"})));
        assert!(m.starts_with("run_not_found: no workflow run with ID ghost exists for this project."), "{m}");
        assert!(m.ends_with("or start a fresh run with CreateWorkflow."));
    }

    #[test]
    fn inline_script_resolution_inherits_settings_and_stamps_predecessor() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut s = snap("sess-1");
        s.max_concurrency = Some(7);
        s.subagent_model = Some("zai/glm-5$high".into());
        s.run_status = Some("errored".into());
        let port = Arc::new(FakePort::new().task("r1", s).script("r1", "old"));
        let t = tool(Some(port));
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new", "predecessor": {"status": "running", "owned_by_this_session": false}, "script_line_offset": 9})).unwrap();
        assert_eq!(
            out,
            json!({
                "run_id": "r1",
                "script": "new",
                "max_concurrency": 7,
                "subagent_model": "zai/glm-5$high",
                "predecessor": {"name": "Plan", "status": "errored", "owned_by_this_session": true},
                "adjustable_settings": {"subagent_model": true, "concurrency_ceiling": 4}
            })
        );
        // null clears both; explicit number is floored and not capped
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new", "max_concurrency": null, "subagent_model": null})).unwrap();
        assert!(out.get("max_concurrency").is_none() && out.get("subagent_model").is_none());
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new", "max_concurrency": 99, "subagent_model": "other/fast"})).unwrap();
        assert_eq!(out["max_concurrency"], 99);
        assert_eq!(out["subagent_model"], "other/fast");
        // a provider the session and predecessor never used is flagged (and voids the owner exemption)
        assert_eq!(out["predecessor"]["introduces_providers"], json!(["other"]));
        assert!(!is_owned_predecessor(&out["predecessor"]));
    }

    #[test]
    fn omitted_script_is_inherited_and_kept_file_is_recognised() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let file = dir.path().join("w.dwf.ts");
        std::fs::write(&file, "/* zcode-workflow\nx\n*/\nbody").unwrap();
        let mut s = snap("sess-1");
        s.script_path = Some(file.to_string_lossy().into_owned());
        let port = Arc::new(FakePort::new().task("r1", s).script("r1", "body").task("r2", snap("sess-1")).script("r2", "other body"));
        let t = tool(Some(port));
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "name": "n"})).unwrap();
        assert_eq!(out["script"], "body");
        assert_eq!(out["path"], file.to_string_lossy().as_ref());
        assert_eq!(out["script_line_offset"], 3);
        assert_eq!(out["predecessor"]["script_inherited"], true);
        // the predecessor's file no longer matches the stored script: no path, a fresh draft later
        let out = t.resolve_input(&ctx, &json!({"run_id": "r2", "name": "n"})).unwrap();
        assert!(out.get("path").is_none());
        assert_eq!(out["script"], "other body");
        // no stored script / host cannot read it
        let t2 = tool(Some(Arc::new(FakePort::new().task("r3", snap("sess-1")))));
        let m = msg(t2.resolve_input(&ctx, &json!({"run_id": "r3", "name": "n"})));
        assert_eq!(m, "workflow_amend_script_unavailable: run r3 has no stored script to keep (it predates script persistence), so the script cannot be omitted here — pass the whole script as `script`, or its file as `path`. Nothing was stopped or created.");
        let mut p = FakePort::new().task("r4", snap("sess-1"));
        p.script_support = false;
        let m = msg(tool(Some(Arc::new(p))).resolve_input(&ctx, &json!({"run_id": "r4", "name": "n"})));
        assert!(m.starts_with("workflow_amend_script_unavailable: this host cannot read run r4's stored script, so"));
        // no port at all: nothing to inherit
        let m = msg(tool(None).resolve_input(&ctx, &json!({"run_id": "r4", "name": "n"})));
        assert!(m.contains("this host cannot read run r4's stored script"));
    }

    #[test]
    fn path_source_unchanged_and_unreadable() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        std::fs::write(dir.path().join("w.dwf.ts"), "same").unwrap();
        std::fs::write(dir.path().join("e.dwf.ts"), "edited").unwrap();
        let port = Arc::new(FakePort::new().task("r1", snap("sess-1")).script("r1", "same"));
        let t = tool(Some(port));
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "w.dwf.ts"})));
        assert_eq!(m, "workflow_script_unchanged: w.dwf.ts is byte-for-byte the script run r1 was started with, so amending it would repeat that run exactly. Edit the file first, then call AmendWorkflow again with the same `path`; to change only the settings, pass them and omit `path`; to continue a stopped run under the same script, resuming is not available in this build (ResumeWorkflowRun is not ported yet); submit the script as a fresh run with CreateWorkflow. Nothing was stopped or created.");
        // a setting alongside (null counts) makes an unchanged script legitimate
        assert!(t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "w.dwf.ts", "max_concurrency": null})).is_ok());
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "e.dwf.ts"})).unwrap();
        assert_eq!(out["script"], "edited");
        assert_eq!(out["path"], dir.path().join("e.dwf.ts").to_string_lossy().as_ref());
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "gone.dwf.ts"})));
        assert!(m.starts_with("workflow_script_file_unreadable: The workflow script file gone.dwf.ts could not be read: ENOENT: no such file or directory, open '"), "{m}");
        assert!(m.ends_with("or submit the script inline. Nothing was stopped or created."));
        // a directory reads as EISDIR
        std::fs::create_dir(dir.path().join("d")).unwrap();
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "d"})));
        assert!(m.contains("EISDIR: illegal operation on a directory, read"), "{m}");
    }

    #[test]
    fn subagent_model_tristate_and_inherited_wording() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut s = snap("sess-1");
        s.subagent_model = Some("zai/gone$high".into());
        let t = tool(Some(Arc::new(FakePort::new().task("r1", s).script("r1", "old"))));
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new"})));
        assert!(m.starts_with("workflow_subagent_model_unresolved: This amend inherited the predecessor run's subagent model (`zai/gone$high`), which is no longer usable. No configured model matches"), "{m}");
        assert!(m.ends_with("Pass `subagent_model: null` to run the revision on the session model instead. Nothing was stopped or created."), "{m}");
        assert!(t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new", "subagent_model": null})).is_ok());
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new", "subagent_model": "nope"})));
        assert!(m.starts_with("workflow_subagent_model_unresolved: No configured model matches `nope`."), "{m}");
        // no catalog: a given name is refused, an inherited one is carried untouched
        let mut s = snap("sess-1");
        s.subagent_model = Some("zai/glm-5$high".into());
        let nocat = AmendWorkflow::new(Arc::new(FakeAnalyzer), Arc::new(FakeFiles)).with_run_port(Arc::new(FakePort::new().task("r1", s)));
        let m = msg(nocat.resolve_input(&ctx, &json!({"run_id": "r1", "script": "n", "subagent_model": "x"})));
        assert_eq!(m, "workflow_subagent_model_unresolved: This host cannot choose a subagent model; omit subagent_model. Nothing was stopped or created.");
        let out = nocat.resolve_input(&ctx, &json!({"run_id": "r1", "script": "n"})).unwrap();
        assert_eq!(out["subagent_model"], "zai/glm-5$high");
        assert!(out.get("adjustable_settings").is_some());
    }

    #[test]
    fn script_models_keep_predecessor_binding_and_new_names_resolve() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut s = snap("sess-1");
        s.model_bindings = Some(json!({"fast": "other/fast"}).as_object().unwrap().clone());
        let t = tool(Some(Arc::new(FakePort::new().task("r1", s))));
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "a\nMODEL:fast\nMODEL:glm-5"})).unwrap();
        assert_eq!(out["model_bindings"], json!({"fast": "other/fast", "glm-5": "zai/glm-5$high"}));
        // the predecessor's provider is not new
        assert!(out["predecessor"].get("introduces_providers").is_none());
        // the model-supplied block never survives
        let out = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "plain", "model_bindings": {"x": "y/z"}})).unwrap();
        assert!(out.get("model_bindings").is_none());
    }

    #[test]
    fn skill_gate_only_for_scripted_calls() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let probe: SkillProbe = Arc::new(|_, _| false);
        let t = tool(Some(Arc::new(FakePort::new().task("r1", snap("sess-1")).script("r1", "s")))).with_skill_probe(probe);
        let f = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "n"})).unwrap_err();
        assert_eq!(f.error_code, 428);
        assert!(f.message.starts_with("AmendWorkflow needs the `dynamic-workflows` skill loaded"));
        assert!(t.resolve_input(&ctx, &json!({"run_id": "r1", "path": "p"})).unwrap_err().error_code == 428);
        // settings-only passes the gate
        assert!(t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 2})).is_ok());
    }

    #[test]
    fn no_port_path_passes_scripts_and_flattens_tristates() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let t = tool(None);
        let out = t.resolve_input(&ctx, &json!({"run_id": "r", "script": "s", "max_concurrency": null, "subagent_model": "glm-5", "predecessor": {"status": "running", "owned_by_this_session": true}})).unwrap();
        assert_eq!(out, json!({"run_id": "r", "script": "s", "subagent_model": "zai/glm-5$high"}));
        let out = t.resolve_input(&ctx, &json!({"run_id": "r", "script": "s", "max_concurrency": 3})).unwrap();
        assert_eq!(out["max_concurrency"], 3);
        let f = t.call(&ctx, out).unwrap();
        assert_eq!(f.text, "The revised workflow script compiled cleanly.\n\nNOTE: The workflow was NOT executed — workflow execution is not available in this session, so the script was only typechecked.");
        // the working copy is still written
        assert!(dir.path().join(".zcode/workflow-drafts/Research.dwf.ts").exists());
    }

    #[test]
    fn retune_route_in_place_and_refusals() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut p = FakePort::new().task("r1", snap("sess-1"));
        p.retune = Some(RetuneAnswer::Ok { max_concurrency: 2, previous: 4, default_concurrency: 4 });
        let port = Arc::new(p);
        let t = tool(Some(port.clone()));
        let resolved = t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 2})).unwrap();
        assert_eq!(resolved, json!({"run_id": "r1", "max_concurrency": 2, "predecessor": {"name": "Plan", "status": "running", "owned_by_this_session": true}}));
        // no script: no window and no skill requirement
        assert_eq!(t.prepare_approval(&resolved), Some(ToolApprovalGate::Proceed));
        let out = t.call(&ctx, resolved).unwrap();
        assert_eq!(out.text, "Applied to the running run r1; at most 2 subagents run at once. Run r1 keeps running under it: nothing was stopped and no new run was started.");
        assert_eq!(out.meta, json!({"diagnostics": [], "ok": true, "response": out.text, "retuned": {"runId": "r1", "maxConcurrency": 2, "previous": 4, "defaultConcurrency": 4}}));
        assert_eq!(port.retunes.lock().unwrap()[0], ("r1".to_string(), Some(2)));
        assert!(port.reqs.lock().unwrap().is_empty());
        // same value as the default (no recorded bound): refused before the port is touched
        let m = msg(t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 4})));
        assert_eq!(m, "workflow_retune_unchanged: run r1 already runs at the default parallelism (at most 4 subagents at once), so there is nothing to change. Nothing was stopped, created or changed — pass a different `max_concurrency`, or a revised script if you meant to amend the run.");
        assert_eq!(port.retunes.lock().unwrap().len(), 1);
        // null with an inherited bound: back to the default, passed through as null
        let mut s = snap("sess-1");
        s.max_concurrency = Some(2);
        *port.tasks.lock().unwrap().get_mut("r1").unwrap() = s;
        let r = t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": null})).unwrap();
        assert_eq!(r["max_concurrency"], Value::Null);
        // a settled predecessor is a revision, not a retune
        let mut s = snap("sess-1");
        s.run_status = Some("completed".into());
        port.tasks.lock().unwrap().insert("r2".into(), s);
        port.scripts.lock().unwrap().insert("r2".into(), "kept".into());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r2", "max_concurrency": 2})).unwrap();
        assert_eq!(r["script"], "kept");
        // `name` or a model alongside is a revision too
        port.scripts.lock().unwrap().insert("r1".into(), "r1 script".into());
        let r = t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 3, "name": "n"})).unwrap();
        assert!(r.get("script").is_some());
    }

    #[test]
    fn retune_unchanged_from_port_and_not_live_fallback() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        // port says unchanged
        let mut p = FakePort::new().task("r1", snap("sess-1"));
        p.default = None;
        p.retune = Some(RetuneAnswer::Unchanged { current: Some(3) });
        let t = tool(Some(Arc::new(p)));
        let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 3})).unwrap();
        let out = t.call(&ctx, input).unwrap();
        assert!(out.is_error);
        assert_eq!(out.meta["errorCode"], 27);
        assert_eq!(out.meta["result"], false);
        assert!(out.text.starts_with("workflow_retune_unchanged: run r1 already runs at most 3 subagents at once, so there"));
        // not_live + own run: the call becomes a revision of the stored script
        let mut p = FakePort::new().task("r1", snap("sess-1")).script("r1", "kept");
        p.retune = Some(RetuneAnswer::NotLive);
        let port = Arc::new(p);
        let t = tool(Some(port.clone()));
        let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "max_concurrency": 2})).unwrap();
        // the run settled between the two steps
        port.tasks.lock().unwrap().get_mut("r1").unwrap().run_status = Some("completed".into());
        let out = t.call(&ctx, input).unwrap();
        assert!(!out.is_error, "{}", out.text);
        assert_eq!(out.meta["backgroundTaskId"], "run-2");
        assert!(out.text.contains("The script of run r1 started unchanged in the background as run run-2."));
        assert_eq!(port.reqs.lock().unwrap()[0]["maxConcurrency"], 2);
        // not_live + someone else's run: refused (no window was ever shown)
        let mut p = FakePort::new().task("r9", snap("other-session")).script("r9", "kept");
        p.retune = Some(RetuneAnswer::NotLive);
        let t = tool(Some(Arc::new(p)));
        let input = json!({"run_id": "r9", "max_concurrency": 2, "predecessor": {"status": "running", "owned_by_this_session": false}});
        let out = t.call(&ctx, input.clone()).unwrap();
        assert_eq!(out.meta["errorCode"], 29);
        assert!(out.text.starts_with("workflow_run_not_retunable: run r9 is not being executed by this agent"));
        let mut s = snap("other-session");
        s.run_status = Some("errored".into());
        let mut p = FakePort::new().task("r9", s);
        p.retune = Some(RetuneAnswer::NotLive);
        let out = tool(Some(Arc::new(p))).call(&ctx, input).unwrap();
        assert_eq!(out.meta["errorCode"], 28);
        assert!(out.text.starts_with("workflow_run_settled: run r9 settled before"));
    }

    #[test]
    fn prepare_approval_gates() {
        let t = tool(None);
        let ask = t.prepare_approval(&json!({"run_id": "r", "script": "ok"}));
        assert_eq!(ask, Some(ToolApprovalGate::Ask { display: Some(json!({"kind": "create_workflow", "tool": "AmendWorkflow", "ok": true})) }));
        assert_eq!(t.prepare_approval(&json!({"run_id": "r", "script": "BAD"})), Some(ToolApprovalGate::Proceed));
        assert_eq!(t.prepare_approval(&json!({"run_id": "r"})), Some(ToolApprovalGate::Proceed));
        assert_eq!(t.prepare_approval(&json!({"script": 3})), Some(ToolApprovalGate::Proceed));
        let script = "a\nMODEL:glm-5";
        assert_eq!(t.prepare_approval(&json!({"run_id": "r", "script": script})), Some(ToolApprovalGate::Proceed));
        assert!(matches!(t.prepare_approval(&json!({"run_id": "r", "script": script, "model_bindings": {"glm-5": "zai/glm-5$high"}})), Some(ToolApprovalGate::Ask { .. })));
        assert!(t.always_ask());
        assert_eq!(t.ask_allow_always(), Some(AskAllowAlways::Session));
        assert_eq!(t.permission_target(&json!({"path": "x"})), None);
    }

    #[test]
    fn compile_failure_texts() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let port = Arc::new(FakePort::new().task("r1", snap("sess-1")).script("r1", "BAD stored"));
        let t = tool(Some(port.clone()));
        let rel = ".zcode/workflow-drafts/Plan.dwf.ts";
        // inline, written by the model
        let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "line1\nBAD"})).unwrap();
        let out = t.call(&ctx, input).unwrap();
        assert!(!out.is_error);
        assert_eq!(
            out.text,
            format!("The revised workflow script has errors:\n{rel}:L2:C5 Cannot find name 'x'.\n\nNOTE: The workflow was NOT executed. The script is saved at {rel}. Edit that file in place and resubmit with `path: \"{rel}\"` — do not paste the script inline again. Run r1 was not touched.")
        );
        assert_eq!(out.meta["ok"], false);
        // the model's own draft counts as read; the port was never asked to amend
        assert!(ctx.read_files.lock().unwrap().contains_key(&dir.path().join(rel).to_string_lossy().into_owned()));
        assert!(port.reqs.lock().unwrap().is_empty());
        // inherited script that stopped compiling: says so, and is not recorded as authored
        let ctx2 = ctx_session(dir.path());
        let input = t.resolve_input(&ctx2, &json!({"run_id": "r1", "name": "Again"})).unwrap();
        let out = t.call(&ctx2, input).unwrap();
        assert!(out.text.starts_with("This amend kept run r1's script, inherited because you omitted both `script` and `path`, and that script no longer compiles against the current workflow facade:\n.zcode/workflow-drafts/Again.dwf.ts:L2:C5"), "{}", out.text);
        assert!(out.text.ends_with("Run r1 was not touched."));
        assert!(ctx2.read_files.lock().unwrap().is_empty());
    }

    #[test]
    fn amend_request_and_response() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut p = FakePort::new().task("r1", snap("sess-1")).script("r1", "old");
        p.superseded = Some("r1".into());
        let port = Arc::new(p);
        let t = tool(Some(port.clone()));
        let resolved = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "a\nMODEL:glm-5", "name": "Revised", "max_concurrency": 6, "subagent_model": "glm-5"})).unwrap();
        let applied = json!({"max_concurrency": 5});
        let out = t.call_with_adjustments(&ctx, resolved, Some(&applied)).unwrap();
        let rel = ".zcode/workflow-drafts/Revised.dwf.ts";
        assert_eq!(
            out.text,
            format!("Run r1 was still running: it has been stopped and superseded, and everything it finished before the stop is imported as cache. It will not send a notification of its own. The revised script started in the background as run run-2. It is still running — you will be notified with the final output when it completes. Do not wait for it or poll it with TaskOutput; continue with other work unless the user asked you to wait. Before approving, the user adjusted the settings in the confirmation window: at most 5 subagents run at once (the default is 4). Subagents run on zai/glm-5$high (the main agent stays on the session model). Models named in the script: \"glm-5\" = zai/glm-5$high. The revision's script is at {rel}; edit it there for a further revision.")
        );
        assert_eq!(out.meta["status"], "backgrounded");
        assert_eq!(out.meta["backgroundTaskId"], "run-2");
        let req = port.reqs.lock().unwrap()[0].clone();
        let keys: Vec<&str> = req.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, ["scriptText", "cwd", "predecessorRunId", "name", "parentSessionId", "toolCallId", "phaseNames", "phaseAlongside", "maxConcurrency", "subagentModel", "modelBindings", "scriptPath", "trace"]);
        assert_eq!(req["predecessorRunId"], "r1");
        assert_eq!(req["phaseNames"], json!(["Research", "Review"]));
        assert_eq!(req["phaseAlongside"], json!([[], [0]]));
        assert_eq!(req["maxConcurrency"], 6);
        assert_eq!(req["subagentModel"], json!({"providerId": "zai", "modelId": "glm-5", "options": {"reasoningLevel": "high"}}));
        assert_eq!(req["parentSessionId"], "sess-1");
        assert_eq!(req["scriptPath"], dir.path().join(rel).to_string_lossy().as_ref());
        // already-settled predecessor and inherited script wording; no settings sentences
        let port2 = Arc::new(FakePort::new().task("r1", snap("sess-1")).script("r1", "old"));
        let t2 = tool(Some(port2));
        let input = t2.resolve_input(&ctx, &json!({"run_id": "r1"})).unwrap();
        let out = t2.call(&ctx, input).unwrap();
        assert!(out.text.starts_with("Run r1 had already settled; its finished work is imported as cache. The script of run r1 started unchanged in the background as run run-2."), "{}", out.text);
    }

    #[test]
    fn refusals_and_wiring_faults_map_to_structured_failures() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        for (reason, code, starts) in [
            ("run_not_found", 2, "run_not_found: no workflow run with ID r1 exists"),
            ("missing_boundaries", 22, "workflow_amend_missing_boundaries: run r1's journal predates transcript-boundary bookkeeping"),
            ("weird", 22, "workflow_amend_refused: the workflow runtime refused to amend run r1 (reason: weird). Nothing was stopped or created."),
        ] {
            let mut p = FakePort::new().task("r1", snap("sess-1")).script("r1", "old");
            p.refuse = Some(reason.into());
            let t = tool(Some(Arc::new(p)));
            let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new"})).unwrap();
            let out = t.call(&ctx, input).unwrap();
            assert!(out.is_error);
            assert_eq!(out.meta["errorCode"], code, "{reason}");
            assert!(out.text.starts_with(starts), "{}", out.text);
        }
        let mut p = FakePort::new().task("r1", snap("sess-1"));
        p.can_amend = false;
        let t = tool(Some(Arc::new(p)));
        let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "new"})).unwrap();
        let out = t.call(&ctx, input).unwrap();
        assert_eq!(out.meta["errorCode"], 21);
        assert!(out.text.starts_with("workflow_amend_unavailable: this session cannot amend workflow runs"));
        // a resolved input without a script (bypassed normalisation)
        let out = tool(Some(Arc::new(FakePort::new()))).call(&ctx, json!({"run_id": "r1", "name": "n"})).unwrap();
        assert_eq!(out.meta["errorCode"], 26);
    }

    #[test]
    fn unbound_model_is_a_9011_diagnostic_naming_inherited_bindings() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let mut s = snap("sess-1");
        s.model_bindings = Some(json!({"gone": "zai/gone"}).as_object().unwrap().clone());
        let t = tool(Some(Arc::new(FakePort::new().task("r1", s).script("r1", "old"))));
        let input = t.resolve_input(&ctx, &json!({"run_id": "r1", "script": "a\nMODEL:gone"})).unwrap();
        assert!(input.get("model_bindings").is_none());
        let out = t.call(&ctx, input).unwrap();
        assert_eq!(out.meta["diagnostics"][0]["code"], 9011);
        assert!(out.text.contains("\"gone\" keeps the model the amended run bound it to, zai/gone, which cannot be used now."), "{}", out.text);
    }

    #[test]
    fn settings_adjustments_use_the_amend_code() {
        let t = tool(None);
        let ctx = ctx_for_tests(Path::new("/tmp"));
        let input = json!({"run_id": "r", "script": "s", "max_concurrency": 2});
        let r = t.apply_input_adjustments(&ctx, &input, &json!({"max_concurrency": 9, "subagent_model": "other/fast"})).unwrap();
        assert_eq!(r.input, json!({"run_id": "r", "script": "s", "max_concurrency": 9, "subagent_model": "other/fast"}));
        let f = t.apply_input_adjustments(&ctx, &input, &json!({"subagent_model": "nope"})).unwrap_err();
        assert_eq!(f.error_code, 23);
    }

    #[test]
    fn registry_lifecycle_with_always_ask() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = ctx_session(dir.path());
        let port = Arc::new(FakePort::new().task("r1", snap("sess-1")).script("r1", "old"));
        let mut reg = Registry::new();
        reg.register(Arc::new(tool(Some(port))));
        let o = reg.execute(&ctx, "AmendWorkflow", json!({"run_id": "r1", "script": "new"}));
        assert!(o.is_error && o.text.contains("denied by user"), "{}", o.text);
        ctx.allow_for_session("AmendWorkflow", None);
        let o = reg.execute(&ctx, "AmendWorkflow", json!({"run_id": "r1", "script": "new"}));
        assert!(!o.is_error, "{}", o.text);
        assert!(o.text.contains("started in the background as run run-2"));
        // both sources: business failure before any permission prompt
        let o = reg.execute(&ctx, "AmendWorkflow", json!({"run_id": "r1", "script": "s", "path": "p"}));
        assert!(o.is_error);
        assert_eq!(o.text, AMEND_WORKFLOW_SOURCE_ERROR);
        assert_eq!(o.meta["errorCode"], 400);
        // unknown run: structured failure, never a prompt
        let o = reg.execute(&ctx, "AmendWorkflow", json!({"run_id": "ghost", "script": "s"}));
        assert_eq!(o.meta["errorCode"], 2);
        // engines that run the approval hook themselves
        let resolved = reg.prepare_input(&ctx, "AmendWorkflow", &json!({"run_id": "r1", "script": "new2"})).unwrap();
        assert!(matches!(reg.get("AmendWorkflow").unwrap().prepare_approval(&resolved), Some(ToolApprovalGate::Ask { .. })));
        assert!(is_owned_predecessor(&resolved["predecessor"]));
        let o = reg.execute_resolved(&ctx, "AmendWorkflow", resolved, Some(&json!({"max_concurrency": 2})));
        assert!(o.text.contains("at most 2 subagents run at once"), "{}", o.text);
    }

    #[test]
    fn owner_rule() {
        assert!(is_owned_predecessor(&json!({"status": "running", "owned_by_this_session": true})));
        assert!(!is_owned_predecessor(&json!({"status": "running", "owned_by_this_session": false})));
        assert!(!is_owned_predecessor(&json!({"status": "stopped", "stop_reason": "user", "owned_by_this_session": true})));
        assert!(is_owned_predecessor(&json!({"status": "stopped", "stop_reason": "model", "owned_by_this_session": true})));
        assert!(!is_owned_predecessor(&json!({"status": "running", "owned_by_this_session": true, "introduces_providers": ["x"]})));
        assert!(!is_owned_predecessor(&json!(null)));
    }
}
