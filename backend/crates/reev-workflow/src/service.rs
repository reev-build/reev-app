//! Run-service gates: port of `resumeDynamicWorkflowRun` (gate order), `startSavedWorkflowRun` and
//! `amendWorkflowRunSettings`. Everything with side effects (session turns, background tracking,
//! script analysis, saved-workflow store, model catalog, the run port) is behind a trait, so the
//! gate order and the reason codes are testable and the host supplies the rest.
//!
//! Gate orders are the reference's, step for step; each refusal returns before any side effect.

use crate::journal::Journal;
use crate::types::{RunRecord, RunStatus, StopReason};
use serde_json::{json, Map, Value};

pub const COMPILE_DIAGNOSTICS_MAX_CHARS: usize = 2_000;

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct Analysis {
    pub ok: bool,
    pub diagnostics: Vec<Diagnostic>,
    /// Hash of the compiled script (what `RunRecord.script_hash` stores).
    pub script_hash: String,
    /// o127: non-fatal notices (e.g. unhandled Array.map fanout recorded flat). Warnings never
    /// gate `ok`; they surface in the create_workflow display with code 9099.
    pub warnings: Vec<Diagnostic>,
    /// o129: reference code 9006 errors (fixed-name agent in a fan-out body). They clear `ok`
    /// but do NOT withhold the graph (reference analyze.ts).
    pub fanout_names: Vec<Diagnostic>,
    /// Models the script names that could not be bound to the catalog (code 9011 in the reference).
    pub unbound_models: Vec<Diagnostic>,
    /// Name → canonical model for the script's named models.
    pub model_bindings: Option<Value>,
}

/// The script front end (graph-JSON now, QuickJS TypeScript later).
pub trait ScriptFrontEnd {
    fn analyze(&self, script: &str, inherited_bindings: Option<&Value>) -> Analysis;
    /// o123: the o121 recording-based graph analysis. `None` when this front end has no graph
    /// production (the default) or the script could not be recorded.
    fn analyze_graphs(&self, _script: &str) -> Option<crate::script::graphs::AnalysisGraphs> {
        None
    }
}

/// Model catalog: `resolve` turns user text into a canonical `provider/model` id or a message.
pub trait ModelCatalog {
    fn resolve(&self, text: &str) -> Result<String, String>;
}

pub const SUBAGENT_MODEL_UNAVAILABLE: &str =
    "The subagent model cannot be chosen here: no model catalog is available in this session.";

fn truncate_chars(s: String, max: usize) -> String {
    if s.encode_utf16().count() > max {
        format!("{}…", crate::engine::truncate_utf16(&s, max - 1))
    } else {
        s
    }
}

fn diag_lines(heading: &str, ds: &[Diagnostic]) -> String {
    let mut lines = vec![heading.to_string()];
    lines.extend(ds.iter().map(|d| format!("L{}:C{} {}", d.line, d.column, d.message)));
    truncate_chars(lines.join("\n"), COMPILE_DIAGNOSTICS_MAX_CHARS)
}
pub fn bounded_compile_diagnostics(heading: &str, ds: &[Diagnostic]) -> String {
    diag_lines(heading, ds)
}
pub fn bounded_resume_diagnostics(run_id: &str, ds: &[Diagnostic]) -> String {
    diag_lines(&format!("The stored script of run {run_id} no longer compiles against the current workflow facade:"), ds)
}

// ---------------------------------------------------------------------------- resume

#[derive(Debug, Clone, PartialEq)]
pub enum ResumeRefusal {
    NotFound,
    AlreadyRunning,
    Superseded,
    NotResumable,
    ScriptMissing,
    CompileFailed(String),
    ScriptMismatch,
}
impl ResumeRefusal {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::AlreadyRunning => "already_running",
            Self::Superseded => "superseded",
            Self::NotResumable => "not_resumable",
            Self::ScriptMissing => "script_missing",
            Self::CompileFailed(_) => "compile_failed",
            Self::ScriptMismatch => "script_mismatch",
        }
    }
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("ok".into(), json!(false));
        m.insert("reason".into(), json!(self.reason()));
        if let Self::CompileFailed(msg) = self {
            m.insert("message".into(), json!(msg));
        }
        Value::Object(m)
    }
}

/// Resume predicate: only `stopped` runs, whatever the reason, except superseded ones.
pub fn is_resumable(status: RunStatus, stop_reason: Option<StopReason>) -> bool {
    status == RunStatus::Stopped && stop_reason != Some(StopReason::Superseded)
}

/// Gate order: not_found, already_running, superseded, not_resumable, script_missing,
/// compile_failed, script_mismatch. Ok carries the record to resume.
pub fn resume_gate(journal: &dyn Journal, live_running: bool, run_id: &str, fe: &dyn ScriptFrontEnd) -> Result<RunRecord, ResumeRefusal> {
    let Some(rec) = journal.get_run(run_id) else { return Err(ResumeRefusal::NotFound) };
    if live_running {
        return Err(ResumeRefusal::AlreadyRunning);
    }
    let status = rec.status.unwrap_or(RunStatus::Running);
    if status == RunStatus::Stopped && rec.stop_reason == Some(StopReason::Superseded) {
        return Err(ResumeRefusal::Superseded);
    }
    if !is_resumable(status, rec.stop_reason) {
        return Err(ResumeRefusal::NotResumable);
    }
    let Some(script) = rec.script_text.clone() else { return Err(ResumeRefusal::ScriptMissing) };
    let a = fe.analyze(&script, None);
    if !a.ok || !a.diagnostics.is_empty() {
        return Err(ResumeRefusal::CompileFailed(bounded_resume_diagnostics(run_id, &a.diagnostics)));
    }
    if let Some(h) = &rec.script_hash {
        if h != &a.script_hash {
            return Err(ResumeRefusal::ScriptMismatch);
        }
    }
    Ok(rec)
}

// ---------------------------------------------------------------------------- shared

#[derive(Debug, Clone, PartialEq)]
pub struct Rejected<R> {
    pub reason: R,
    pub message: Option<String>,
}
fn rej<R>(reason: R, message: impl Into<Option<String>>) -> Rejected<R> {
    Rejected { reason, message: message.into() }
}

/// `max(1, floor(n))`.
pub fn normalize_max_concurrency(v: f64) -> u32 {
    v.floor().max(1.0) as u32
}

/// Three-state bound: number (normalized), null (lifted: none), omitted (inherit as is).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tri<T> {
    Omitted,
    Null,
    Value(T),
}

pub fn resolve_amend_max_concurrency(requested: Tri<f64>, inherited: Option<u32>) -> Option<u32> {
    match requested {
        Tri::Null => None,
        Tri::Value(v) => Some(normalize_max_concurrency(v)),
        Tri::Omitted => inherited.map(|i| normalize_max_concurrency(i as f64)),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelChoiceFailure {
    pub inherited: bool,
    pub text: String,
    pub message: String,
}

/// Subagent model tri-state against the catalog. Ok(None) = run on the session model.
pub fn resolve_amend_subagent_model(requested: Tri<&str>, inherited: Option<&str>, catalog: Option<&dyn ModelCatalog>) -> Result<Option<String>, ModelChoiceFailure> {
    let (text, was_requested) = match requested {
        Tri::Null => return Ok(None),
        Tri::Value(t) => (t.to_string(), true),
        Tri::Omitted => match inherited {
            None => return Ok(None),
            Some(t) => (t.to_string(), false),
        },
    };
    match catalog {
        None => {
            if !was_requested {
                Ok(Some(text))
            } else {
                Err(ModelChoiceFailure { inherited: false, text, message: SUBAGENT_MODEL_UNAVAILABLE.into() })
            }
        }
        Some(c) => c.resolve(&text).map(Some).map_err(|message| ModelChoiceFailure { inherited: !was_requested, text, message }),
    }
}

// ---------------------------------------------------------------------------- start saved

#[derive(Debug, Clone, PartialEq)]
pub enum StartRefusal {
    InvalidName,
    NotFound,
    InvalidArgs,
    CompileFailed,
    SessionBusy,
    StartFailed,
}
impl StartRefusal {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidName => "invalid_name",
            Self::NotFound => "not_found",
            Self::InvalidArgs => "invalid_args",
            Self::CompileFailed => "compile_failed",
            Self::SessionBusy => "session_busy",
            Self::StartFailed => "start_failed",
        }
    }
}

pub enum SavedLookup {
    Found(SavedWorkflow),
    InvalidName(String),
    NotFound,
    /// File present but unreadable/unparsable.
    Unreadable { path: String, detail: String },
}
#[derive(Debug, Clone)]
pub struct SavedWorkflow {
    pub name: String,
    pub scope: String,
    pub path: String,
    pub script: String,
    pub description: String,
    pub args_schema: Option<Value>,
}
pub trait SavedStore {
    fn resolve(&self, name: &str, scope: Option<&str>) -> SavedLookup;
    /// Validated args (defaults applied) or one error line per problem.
    fn validate_args(&self, schema: Option<&Value>, args: Option<&Value>) -> Result<Value, Vec<String>>;
}

#[derive(Debug, Clone)]
pub struct SubmitRequest {
    pub script_text: String,
    pub name: String,
    pub args: Option<Value>,
    pub tool_call_id: String,
    pub model_bindings: Option<Value>,
}
pub trait RunPort {
    fn submit(&mut self, req: SubmitRequest) -> Result<String, String>;
}

/// Host-side effects around a launch. All best-effort after submit (the reference logs and keeps ok).
pub trait LaunchHost {
    fn has_active_or_queued_turn_work(&self) -> bool {
        false
    }
    fn mint_id(&mut self) -> String;
    fn before_submit(&mut self, _name: &str) {}
    fn after_submit(&mut self, _run_id: &str, _tool_call_id: &str, _launch_text: &str, _saved: &SavedWorkflow, _args: &Value) -> Result<(), String> {
        Ok(())
    }
}

pub fn build_launch_message_text(name: &str, scope: &str, run_id: &str, args: &Value) -> String {
    let mut lines = vec![format!("Started the saved workflow \"{name}\" ({scope}) from the workflows hub as run {run_id}.")];
    if args.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
        lines.push(String::new());
        lines.push("Arguments:".into());
        lines.push("```json".into());
        lines.push(serde_json::to_string_pretty(args).unwrap_or_default());
        lines.push("```".into());
    }
    lines.push(String::new());
    lines.push("Progress and results arrive as background notifications; do not start it again.".into());
    lines.join("\n")
}

#[allow(clippy::too_many_arguments)]
pub fn start_saved_workflow(
    store: &dyn SavedStore,
    fe: &dyn ScriptFrontEnd,
    port: Option<&mut dyn RunPort>,
    host: &mut dyn LaunchHost,
    name: &str,
    scope: Option<&str>,
    args: Option<&Value>,
) -> Result<(String, String), Rejected<StartRefusal>> {
    if host.has_active_or_queued_turn_work() {
        return Err(rej(StartRefusal::SessionBusy, None));
    }
    let found = match store.resolve(name, scope) {
        SavedLookup::Found(f) => f,
        SavedLookup::InvalidName(d) => return Err(rej(StartRefusal::InvalidName, format!("'{name}' is not a usable workflow name: {d}"))),
        SavedLookup::NotFound => {
            let m = match scope {
                None => format!("No saved workflow named '{name}' in this project or globally."),
                Some(s) => format!("No {s} workflow named '{name}'."),
            };
            return Err(rej(StartRefusal::NotFound, m));
        }
        SavedLookup::Unreadable { path, detail } => {
            return Err(rej(StartRefusal::NotFound, format!("The saved workflow '{name}' at {path} could not be read: {detail}")))
        }
    };
    let validated = match store.validate_args(found.args_schema.as_ref(), args) {
        Ok(v) => v,
        Err(errors) => {
            let mut lines = vec![format!("The arguments for saved workflow '{}' are not valid:", found.name)];
            lines.extend(errors.iter().map(|e| format!("- {e}")));
            return Err(rej(StartRefusal::InvalidArgs, lines.join("\n")));
        }
    };
    let analysis = fe.analyze(&found.script, None);
    let mut diags = analysis.diagnostics.clone();
    if analysis.ok {
        diags.extend(analysis.unbound_models.clone());
    }
    if !analysis.ok || !diags.is_empty() {
        return Err(rej(StartRefusal::CompileFailed, bounded_compile_diagnostics(&format!("The saved workflow '{}' has errors:", found.name), &diags)));
    }
    // From here on: zero side effects until the port exists.
    let Some(port) = port else { return Err(rej(StartRefusal::StartFailed, "dynamic workflow port unavailable".to_string())) };
    host.before_submit(&found.name);
    let tool_call_id = format!("launch-{}", host.mint_id());
    let has_args = validated.as_object().map(|o| !o.is_empty()).unwrap_or(false);
    let run_id = port
        .submit(SubmitRequest {
            script_text: found.script.clone(),
            name: found.name.clone(),
            args: if has_args { Some(validated.clone()) } else { None },
            tool_call_id: tool_call_id.clone(),
            model_bindings: analysis.model_bindings.clone(),
        })
        .map_err(|m| rej(StartRefusal::StartFailed, m))?;
    let text = build_launch_message_text(&found.name, &found.scope, &run_id, &validated);
    // Failures after submit never roll back: the run is in flight and cancellable.
    let _ = host.after_submit(&run_id, &tool_call_id, &text, &found, &validated);
    Ok((run_id, tool_call_id))
}

// ---------------------------------------------------------------------------- amend settings

#[derive(Debug, Clone, PartialEq)]
pub enum AmendRefusal {
    NotFound,
    NotConfigurable,
    Unchanged,
    ScriptMissing,
    ModelUnavailable,
    CompileFailed,
    MissingBoundaries,
    StartFailed,
}
impl AmendRefusal {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::NotConfigurable => "not_configurable",
            Self::Unchanged => "unchanged",
            Self::ScriptMissing => "script_missing",
            Self::ModelUnavailable => "model_unavailable",
            Self::CompileFailed => "compile_failed",
            Self::MissingBoundaries => "missing_boundaries",
            Self::StartFailed => "start_failed",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunSnapshot {
    pub parent_session_id: Option<String>,
    pub run_status: Option<RunStatus>,
    pub superseded_by: Option<String>,
    pub name: Option<String>,
    pub subagent_model: Option<String>,
    pub max_concurrency: Option<u32>,
    pub model_bindings: Option<Value>,
}

pub enum RetuneAnswer {
    Ok { previous: u32, max_concurrency: u32, default_concurrency: u32 },
    Unchanged,
    Refused,
}
pub enum AmendAnswer {
    Ok { run_id: String, superseded_run_id: Option<String> },
    RunNotFound,
    MissingBoundaries,
}
#[derive(Debug, Clone)]
pub struct AmendRequest {
    pub script_text: String,
    pub predecessor_run_id: String,
    pub tool_call_id: String,
    pub max_concurrency: Option<u32>,
    pub subagent_model: Option<String>,
    pub model_bindings: Option<Value>,
    pub inherit_args: bool,
}
pub trait AmendPort {
    fn get_task(&self, run_id: &str) -> Option<RunSnapshot>;
    fn get_script(&self, run_id: &str) -> Option<String>;
    fn default_concurrency(&self) -> Option<u32>;
    fn retune_concurrency(&mut self, run_id: &str, max_concurrency: Option<u32>) -> Option<RetuneAnswer>;
    fn amend(&mut self, req: AmendRequest) -> Result<AmendAnswer, String>;
}

pub struct AmendInput<'a> {
    pub run_id: &'a str,
    pub subagent_model: Tri<&'a str>,
    pub max_concurrency: Tri<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AmendOk {
    pub run_id: String,
    pub tool_call_id: String,
    pub superseded_run_id: Option<String>,
    /// True when the bound was retuned in place (no new run).
    pub retuned: bool,
}

pub fn amend_workflow_run_settings(
    port: Option<&mut dyn AmendPort>,
    fe: &dyn ScriptFrontEnd,
    catalog: Option<&dyn ModelCatalog>,
    session_id: &str,
    mint_id: &mut dyn FnMut() -> String,
    input: AmendInput,
) -> Result<AmendOk, Rejected<AmendRefusal>> {
    let Some(port) = port else { return Err(rej(AmendRefusal::StartFailed, "dynamic workflow amend unavailable".to_string())) };
    let Some(snapshot) = port.get_task(input.run_id) else { return Err(rej(AmendRefusal::NotFound, None)) };
    if snapshot.parent_session_id.as_deref() != Some(session_id) {
        return Err(rej(AmendRefusal::NotFound, None));
    }
    if snapshot.run_status == Some(RunStatus::Completed) || snapshot.superseded_by.is_some() {
        return Err(rej(AmendRefusal::NotConfigurable, None));
    }
    let model = resolve_amend_subagent_model(input.subagent_model, snapshot.subagent_model.as_deref(), catalog)
        .map_err(|f| rej(AmendRefusal::ModelUnavailable, if catalog.is_some() { Some(f.message) } else { None }))?;
    let default = port.default_concurrency();
    let bound = resolve_amend_max_concurrency(input.max_concurrency, snapshot.max_concurrency);
    let next_bound = match bound {
        Some(b) if Some(b) != default => Some(b),
        _ => None,
    };
    let model_changed = model != snapshot.subagent_model;
    let bound_changed = next_bound != snapshot.max_concurrency;
    if !model_changed && !bound_changed {
        return Err(rej(AmendRefusal::Unchanged, None));
    }
    if bound_changed && !model_changed {
        let requested = match input.max_concurrency {
            Tri::Value(v) => Some(normalize_max_concurrency(v)),
            _ => None,
        };
        match port.retune_concurrency(input.run_id, requested) {
            Some(RetuneAnswer::Ok { .. }) => {
                return Ok(AmendOk { run_id: input.run_id.to_string(), tool_call_id: format!("settings-{}", mint_id()), superseded_run_id: None, retuned: true })
            }
            Some(RetuneAnswer::Unchanged) => return Err(rej(AmendRefusal::Unchanged, None)),
            _ => {}
        }
    }
    let script = match port.get_script(input.run_id) {
        Some(s) if !s.is_empty() => s,
        _ => return Err(rej(AmendRefusal::ScriptMissing, None)),
    };
    let analysis = fe.analyze(&script, snapshot.model_bindings.as_ref());
    if !analysis.ok || !analysis.diagnostics.is_empty() {
        return Err(rej(AmendRefusal::CompileFailed, bounded_compile_diagnostics(&format!("The stored script of run {} has errors:", input.run_id), &analysis.diagnostics)));
    }
    if !analysis.unbound_models.is_empty() {
        return Err(rej(
            AmendRefusal::ModelUnavailable,
            bounded_compile_diagnostics(&format!("The models named in the script of run {} cannot be used now:", input.run_id), &analysis.unbound_models),
        ));
    }
    let tool_call_id = format!("settings-{}", mint_id());
    let answer = port
        .amend(AmendRequest {
            script_text: script,
            predecessor_run_id: input.run_id.to_string(),
            tool_call_id: tool_call_id.clone(),
            max_concurrency: next_bound,
            subagent_model: model,
            model_bindings: analysis.model_bindings,
            inherit_args: true,
        })
        .map_err(|m| rej(AmendRefusal::StartFailed, m))?;
    match answer {
        AmendAnswer::Ok { run_id, superseded_run_id } => Ok(AmendOk { run_id, tool_call_id, superseded_run_id, retuned: false }),
        AmendAnswer::RunNotFound => Err(rej(AmendRefusal::NotFound, None)),
        AmendAnswer::MissingBoundaries => Err(rej(AmendRefusal::MissingBoundaries, None)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::MemoryJournal;
    use crate::types::RunRecord;

    struct Fe {
        ok: bool,
        hash: &'static str,
        unbound: bool,
    }
    impl ScriptFrontEnd for Fe {
        fn analyze(&self, _s: &str, _b: Option<&Value>) -> Analysis {
            Analysis {
                ok: self.ok,
                diagnostics: if self.ok { vec![] } else { vec![Diagnostic { line: 2, column: 5, message: "خطأ في السكربت".into() }] },
                script_hash: self.hash.into(),
                warnings: vec![],
                fanout_names: vec![],
                unbound_models: if self.unbound { vec![Diagnostic { line: 1, column: 1, message: "unbound".into() }] } else { vec![] },
                model_bindings: None,
            }
        }
    }

    fn rec(status: RunStatus, reason: Option<StopReason>, script: Option<&str>, hash: Option<&str>) -> RunRecord {
        RunRecord { run_id: "r".into(), status: Some(status), stop_reason: reason, script_text: script.map(Into::into), script_hash: hash.map(Into::into), ..Default::default() }
    }
    fn gate(r: Option<RunRecord>, live: bool, fe: &Fe) -> Result<RunRecord, ResumeRefusal> {
        let mut j = MemoryJournal::new();
        if let Some(r) = r {
            let mut r2 = r.clone();
            r2.status = Some(RunStatus::Running);
            r2.stop_reason = None;
            j.create_run(r2).unwrap();
            if r.status != Some(RunStatus::Running) {
                j.update_run_status("r", r.status.unwrap(), Some(crate::types::RunSettlementRecord { stop_reason: r.stop_reason, ..Default::default() }));
            }
        }
        resume_gate(&j, live, "r", fe)
    }

    #[test]
    fn resume_gate_order() {
        let ok = Fe { ok: true, hash: "h", unbound: false };
        assert_eq!(gate(None, false, &ok).unwrap_err(), ResumeRefusal::NotFound);
        let s = rec(RunStatus::Stopped, Some(StopReason::User), Some("x"), Some("h"));
        assert_eq!(gate(Some(s.clone()), true, &ok).unwrap_err(), ResumeRefusal::AlreadyRunning);
        assert_eq!(gate(Some(rec(RunStatus::Stopped, Some(StopReason::Superseded), Some("x"), None)), false, &ok).unwrap_err(), ResumeRefusal::Superseded);
        assert_eq!(gate(Some(rec(RunStatus::Errored, None, Some("x"), None)), false, &ok).unwrap_err(), ResumeRefusal::NotResumable);
        assert_eq!(gate(Some(rec(RunStatus::Stopped, Some(StopReason::User), None, None)), false, &ok).unwrap_err(), ResumeRefusal::ScriptMissing);
        let bad = Fe { ok: false, hash: "h", unbound: false };
        match gate(Some(s.clone()), false, &bad).unwrap_err() {
            ResumeRefusal::CompileFailed(m) => assert!(m.contains("L2:C5 خطأ في السكربت") && m.starts_with("The stored script of run r no longer compiles")),
            e => panic!("{e:?}"),
        }
        let other = Fe { ok: true, hash: "zzz", unbound: false };
        assert_eq!(gate(Some(s.clone()), false, &other).unwrap_err(), ResumeRefusal::ScriptMismatch);
        assert!(gate(Some(s), false, &ok).is_ok());
    }

    #[test]
    fn diagnostics_are_bounded_at_2000_units() {
        let ds: Vec<Diagnostic> = (0..200).map(|i| Diagnostic { line: i, column: 1, message: "م".repeat(30) }).collect();
        let m = bounded_compile_diagnostics("h", &ds);
        assert_eq!(m.encode_utf16().count(), COMPILE_DIAGNOSTICS_MAX_CHARS);
        assert!(m.ends_with('…'));
    }

    #[test]
    fn tri_state_bounds_and_models() {
        assert_eq!(resolve_amend_max_concurrency(Tri::Null, Some(3)), None);
        assert_eq!(resolve_amend_max_concurrency(Tri::Omitted, Some(3)), Some(3));
        assert_eq!(resolve_amend_max_concurrency(Tri::Value(0.4), None), Some(1));
        assert_eq!(resolve_amend_max_concurrency(Tri::Value(40.9), Some(3)), Some(40));
        assert_eq!(resolve_amend_subagent_model(Tri::Null, Some("a/b"), None), Ok(None));
        assert_eq!(resolve_amend_subagent_model(Tri::Omitted, Some("a/b"), None), Ok(Some("a/b".into())));
        assert!(resolve_amend_subagent_model(Tri::Value("x"), None, None).is_err());
        struct C;
        impl ModelCatalog for C {
            fn resolve(&self, t: &str) -> Result<String, String> {
                if t == "good" { Ok("p/good".into()) } else { Err("nope".into()) }
            }
        }
        assert_eq!(resolve_amend_subagent_model(Tri::Value("good"), None, Some(&C)), Ok(Some("p/good".into())));
        let e = resolve_amend_subagent_model(Tri::Omitted, Some("old"), Some(&C)).unwrap_err();
        assert!(e.inherited && e.message == "nope");
    }

    struct Store(bool);
    impl SavedStore for Store {
        fn resolve(&self, name: &str, _s: Option<&str>) -> SavedLookup {
            match name {
                "bad name" => SavedLookup::InvalidName("spaces".into()),
                "missing" => SavedLookup::NotFound,
                "broken" => SavedLookup::Unreadable { path: "/p".into(), detail: "parse".into() },
                _ => SavedLookup::Found(SavedWorkflow { name: name.into(), scope: "project".into(), path: "/p".into(), script: "s".into(), description: String::new(), args_schema: None }),
            }
        }
        fn validate_args(&self, _s: Option<&Value>, a: Option<&Value>) -> Result<Value, Vec<String>> {
            if self.0 { Err(vec!["x is required".into()]) } else { Ok(a.cloned().unwrap_or(json!({}))) }
        }
    }
    struct Port(Vec<SubmitRequest>, bool);
    impl RunPort for Port {
        fn submit(&mut self, r: SubmitRequest) -> Result<String, String> {
            if self.1 { return Err("boom".into()) }
            self.0.push(r);
            Ok("run-9".into())
        }
    }
    struct Host(bool, u32);
    impl LaunchHost for Host {
        fn has_active_or_queued_turn_work(&self) -> bool { self.0 }
        fn mint_id(&mut self) -> String { self.1 += 1; format!("id{}", self.1) }
        fn after_submit(&mut self, _: &str, _: &str, _: &str, _: &SavedWorkflow, _: &Value) -> Result<(), String> { Err("bookkeeping".into()) }
    }

    #[test]
    fn start_saved_gates_and_success() {
        let fe = Fe { ok: true, hash: "h", unbound: false };
        let mut port = Port(vec![], false);
        let r = |name: &str, scope, st: &Store, fe: &Fe, p: Option<&mut dyn RunPort>, busy| start_saved_workflow(st, fe, p, &mut Host(busy, 0), name, scope, Some(&json!({"k": "قيمة"})));
        assert_eq!(r("a", None, &Store(false), &fe, Some(&mut port), true).unwrap_err().reason, StartRefusal::SessionBusy);
        let e = r("bad name", None, &Store(false), &fe, Some(&mut port), false).unwrap_err();
        assert_eq!((e.reason, e.message.unwrap()), (StartRefusal::InvalidName, "'bad name' is not a usable workflow name: spaces".into()));
        assert_eq!(r("missing", Some("global"), &Store(false), &fe, Some(&mut port), false).unwrap_err().message.unwrap(), "No global workflow named 'missing'.");
        assert!(r("broken", None, &Store(false), &fe, Some(&mut port), false).unwrap_err().message.unwrap().contains("could not be read: parse"));
        let e = r("a", None, &Store(true), &fe, Some(&mut port), false).unwrap_err();
        assert_eq!(e.message.unwrap(), "The arguments for saved workflow 'a' are not valid:\n- x is required");
        let bad = Fe { ok: false, hash: "h", unbound: false };
        assert_eq!(r("a", None, &Store(false), &bad, Some(&mut port), false).unwrap_err().reason, StartRefusal::CompileFailed);
        let unb = Fe { ok: true, hash: "h", unbound: true };
        assert_eq!(r("a", None, &Store(false), &unb, Some(&mut port), false).unwrap_err().reason, StartRefusal::CompileFailed);
        assert_eq!(r("a", None, &Store(false), &fe, None, false).unwrap_err().reason, StartRefusal::StartFailed);
        assert!(port.0.is_empty(), "no side effects before the port is reached");
        let (run, call) = r("a", None, &Store(false), &fe, Some(&mut port), false).unwrap();
        assert_eq!((run.as_str(), call.as_str()), ("run-9", "launch-id1"));
        assert_eq!(port.0[0].args, Some(json!({"k": "قيمة"})));
        let mut failing = Port(vec![], true);
        assert_eq!(r("a", None, &Store(false), &fe, Some(&mut failing), false).unwrap_err().message.unwrap(), "boom");
    }

    #[test]
    fn launch_text_matches_reference() {
        let t = build_launch_message_text("n", "project", "r1", &json!({}));
        assert_eq!(t, "Started the saved workflow \"n\" (project) from the workflows hub as run r1.\n\nProgress and results arrive as background notifications; do not start it again.");
        assert!(build_launch_message_text("n", "project", "r1", &json!({"a": 1})).contains("Arguments:\n```json\n{\n  \"a\": 1\n}\n```"));
    }

    struct AP {
        snap: Option<RunSnapshot>,
        script: Option<String>,
        retune: u8,
        amended: Vec<AmendRequest>,
    }
    impl AmendPort for AP {
        fn get_task(&self, _: &str) -> Option<RunSnapshot> { self.snap.clone() }
        fn get_script(&self, _: &str) -> Option<String> { self.script.clone() }
        fn default_concurrency(&self) -> Option<u32> { Some(8) }
        fn retune_concurrency(&mut self, _: &str, _: Option<u32>) -> Option<RetuneAnswer> {
            match self.retune { 0 => Some(RetuneAnswer::Ok { previous: 8, max_concurrency: 2, default_concurrency: 8 }), 1 => Some(RetuneAnswer::Unchanged), _ => None }
        }
        fn amend(&mut self, r: AmendRequest) -> Result<AmendAnswer, String> {
            self.amended.push(r);
            Ok(AmendAnswer::Ok { run_id: "new".into(), superseded_run_id: Some("old".into()) })
        }
    }
    fn snap() -> RunSnapshot {
        RunSnapshot { parent_session_id: Some("S".into()), run_status: Some(RunStatus::Running), ..Default::default() }
    }
    fn amend(p: &mut AP, fe: &Fe, m: Tri<&str>, c: Tri<f64>) -> Result<AmendOk, Rejected<AmendRefusal>> {
        let mut n = 0;
        amend_workflow_run_settings(Some(p), fe, None, "S", &mut || { n += 1; format!("u{n}") }, AmendInput { run_id: "old", subagent_model: m, max_concurrency: c })
    }

    #[test]
    fn amend_settings_gates() {
        let fe = Fe { ok: true, hash: "h", unbound: false };
        let mk = |snap| AP { snap, script: Some("s".into()), retune: 2, amended: vec![] };
        assert_eq!(amend(&mut mk(None), &fe, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::NotFound);
        let mut other = snap();
        other.parent_session_id = Some("X".into());
        assert_eq!(amend(&mut mk(Some(other)), &fe, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::NotFound);
        let mut done = snap();
        done.run_status = Some(RunStatus::Completed);
        assert_eq!(amend(&mut mk(Some(done)), &fe, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::NotConfigurable);
        // omitted + inherited None: nothing changes
        assert_eq!(amend(&mut mk(Some(snap())), &fe, Tri::Omitted, Tri::Omitted).unwrap_err().reason, AmendRefusal::Unchanged);
        // value equal to the default folds to "no bound": unchanged
        assert_eq!(amend(&mut mk(Some(snap())), &fe, Tri::Omitted, Tri::Value(8.0)).unwrap_err().reason, AmendRefusal::Unchanged);
        // bound-only change retunes in place
        let mut p = mk(Some(snap()));
        p.retune = 0;
        let ok = amend(&mut p, &fe, Tri::Omitted, Tri::Value(2.0)).unwrap();
        assert!(ok.retuned && ok.run_id == "old" && ok.tool_call_id == "settings-u1" && p.amended.is_empty());
        // retune refused falls through to amend, which needs a script
        let mut p = mk(Some(snap()));
        p.script = None;
        assert_eq!(amend(&mut p, &fe, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::ScriptMissing);
        let bad = Fe { ok: false, hash: "h", unbound: false };
        assert_eq!(amend(&mut mk(Some(snap())), &bad, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::CompileFailed);
        let unb = Fe { ok: true, hash: "h", unbound: true };
        assert_eq!(amend(&mut mk(Some(snap())), &unb, Tri::Omitted, Tri::Value(2.0)).unwrap_err().reason, AmendRefusal::ModelUnavailable);
        let mut p = mk(Some(snap()));
        let ok = amend(&mut p, &fe, Tri::Omitted, Tri::Value(2.0)).unwrap();
        assert_eq!((ok.run_id.as_str(), ok.superseded_run_id.as_deref(), ok.retuned), ("new", Some("old"), false));
        assert!(p.amended[0].inherit_args && p.amended[0].max_concurrency == Some(2));
        // a requested model with no catalog is unavailable
        assert_eq!(amend(&mut mk(Some(snap())), &fe, Tri::Value("m"), Tri::Omitted).unwrap_err().reason, AmendRefusal::ModelUnavailable);
    }
}
