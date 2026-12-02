//! `RunHost`: the fill half of `DynamicWorkflowRunPort` (`getTask`, `getScript`, `fillHole`) over the holes machinery
//! of [`crate::hole`] and the landed engine lane. Contract: `dynamic-workflow-run-hole.port.ts` (snapshot `holes`
//! entries, `fillHole` request and result, the four refusal reasons, per-diagnostic `code` and `inFill`) and
//! `execution-engine.md` "Holes".
//!
//! Layering. The tools crate depends on this crate, so the trait and its types live here in workflow-native form; the
//! tools crate's `fill_host::FillHost` adapts a [`RunHost`] to its `FillHolePort`.
//!
//! [`HoleRunHost`] implements [`RunHost`] on top of [`HoleRunBackend`], the small seam to the run service. Deltas 2
//! and 3 have landed, so the seam maps onto real engine API:
//! - `hole_entries` -> [`crate::engine::Engine::hole_entries`] (delta 3): the snapshot projection from journaled
//!   `hole-reached` / `hole-filled` events plus the engine's in-memory parked set (delta 2's park/resolve lives in
//!   the engine's `HoleRegistry`).
//! - `commit_fill` -> [`crate::engine::Engine::fill_hole`] (delta 3): one synchronous step that writes
//!   `update_run_script`, records `hole-filled`, remembers the body and resolves every parked branch. The backend
//!   rewrites / mints the run's draft first and sets `HoleFill::script_path`.
//! - `ask_specs` reads the run's current ask-spec table: the service validates "old spec ids are a subset of new"
//!   (kept service-side per the reference) before the engine swaps tables.
//! - `run_info` / `recorded_script` read what the journal already stores.
//!
//! PINNED / INFERRED: `dynamic-workflow-run.port.ts` (the main port) was not in the reference bundle, so the snapshot
//! beyond `holes` follows the fields `FillWorkflowHole` reads (`workflow_fill.rs`). Diagnostic `code`: the lexer front
//! end carries no TypeScript checker codes, so its diagnostics get [`FRONT_END_DIAGNOSTIC_CODE`]; rule 9012 keeps 9012.
//! The request's `toolCallId` has no field on the engine's `hole-filled` event; the tool row owns it.
use crate::engine_holes::HoleFill;
use crate::hole::{collect_sites, hole_diagnostics, plan_fill, project_holes, scan_holes, splice_hole_body, FillDiagnostic, FillRefusal, HoleEntry, HoleEvent, HoleMeta, HOLE_CODE};
use crate::script::strip::{self, lex, Tok};
use crate::types::AskSpec;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

/// Placeholder `code` for front-end (lexer level) compile diagnostics until the front end reports codes of its own.
pub const FRONT_END_DIAGNOSTIC_CODE: i64 = 9000;
/// "零条时整字段缺席，≤32": the snapshot lists at most this many holes.
pub const MAX_SNAPSHOT_HOLES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoleState { Waiting, Filled }
impl HoleState {
    pub fn as_str(&self) -> &'static str { match self { HoleState::Waiting => "waiting", HoleState::Filled => "filled" } }
}

/// `DynamicWorkflowRunHole`.
#[derive(Debug, Clone, PartialEq)]
pub struct RunHoleEntry {
    pub site_id: String,
    pub ordinal: u32,
    pub name: String,
    pub type_text: String,
    pub state: HoleState,
    pub since: Option<u64>,
    pub filled_at: Option<u64>,
    pub filled_by: Option<String>,
    pub line: Option<u32>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The snapshot fields the fill path reads. `holes` is `None` when there are zero entries (TS: field absent).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RunSnapshot {
    pub name: Option<String>,
    pub description: Option<String>,
    pub run_status: Option<String>,
    pub stop_reason: Option<String>,
    pub holes: Option<Vec<RunHoleEntry>>,
    pub parent_session_id: Option<String>,
    pub script_path: Option<String>,
    pub model_bindings: Option<Value>,
}

/// `DynamicWorkflowRunFillHoleRequest`.
#[derive(Debug, Clone, Default)]
pub struct FillHoleRequest {
    pub run_id: String,
    pub hole_id: String,
    /// Statements of the hole function body, byte for byte.
    pub body: String,
    pub parent_session_id: Option<String>,
    pub tool_call_id: Option<String>,
    pub trace: Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusalReason { RunNotFound, HoleNotWaiting, CompileFailed, FillIdsUnstable }
impl RefusalReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            RefusalReason::RunNotFound => "run_not_found",
            RefusalReason::HoleNotWaiting => "hole_not_waiting",
            RefusalReason::CompileFailed => "compile_failed",
            RefusalReason::FillIdsUnstable => "fill_ids_unstable",
        }
    }
}

/// `DynamicWorkflowRunFillHoleDiagnostic`: `in_fill` true means `line`/`column` are inside the body (fill file).
#[derive(Debug, Clone, PartialEq)]
pub struct FillHoleDiagnostic {
    pub line: u32,
    pub column: u32,
    pub message: String,
    pub code: i64,
    pub in_fill: bool,
}

/// `FillWorkflowHoleResult`.
#[derive(Debug, Clone, PartialEq)]
pub enum FillHoleOutcome {
    Ok { phases_added: Vec<String>, script_path: Option<String>, script_text: String },
    Refused { reason: RefusalReason, message: String, diagnostics: Vec<FillHoleDiagnostic> },
}

pub trait RunHost: Send + Sync {
    fn get_task(&self, run_id: &str) -> Option<RunSnapshot>;
    fn get_script(&self, run_id: &str) -> Option<String>;
    fn fill_hole(&self, request: FillHoleRequest) -> FillHoleOutcome;
}

// ---------------------------------------------------------------------------
// the seam to the run service (deltas 2 and 3 landed)
// ---------------------------------------------------------------------------

/// What the journal's run record gives (exists today).
#[derive(Debug, Clone, Default)]
pub struct RunInfo {
    pub name: Option<String>,
    pub description: Option<String>,
    /// "stopped" | "completed" | "errored" | a running state.
    pub run_status: Option<String>,
    pub stop_reason: Option<String>,
    pub script_path: Option<String>,
    pub parent_session_id: Option<String>,
    pub model_bindings: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub struct FillCommitted {
    /// The run's draft, rewritten in place; the backend mints one when the run had none.
    pub script_path: Option<String>,
}

/// Why the backend could not take a fill: the engine's `FillHoleResult` (`NotWaiting` / `Settled`),
/// or a host-side failure before the engine accepted (journal / draft write).
#[derive(Debug, Clone, PartialEq)]
pub enum CommitRejection {
    /// `FillHoleResult::NotWaiting`: the hole was filled or forgotten between the check and the commit.
    NotWaiting,
    /// `FillHoleResult::Settled`: the run settled in between.
    Settled,
    /// Nothing was written; the hole is still waiting.
    Fault(String),
}

pub trait HoleRunBackend: Send + Sync {
    /// Journal read. `None` = no such run.
    fn run_info(&self, run_id: &str) -> Option<RunInfo>;
    /// The run's current script text (the effective script after earlier fills).
    fn recorded_script(&self, run_id: &str) -> Option<String>;
    /// The run's current ask-spec table (the engine's `ask_specs`): launch-config entries plus what
    /// execution registered lazily. Used only for the subset check and to keep old specs authoritative.
    fn ask_specs(&self, run_id: &str) -> HashMap<String, AskSpec>;
    /// `Engine::hole_entries(types, meta)`: snapshot hole entries projected from the journal's
    /// `hole-reached` / `hole-filled` events plus the engine's parked set. After a process death the
    /// parked set is empty, so an unfilled hole is then not reported as waiting.
    fn hole_entries(&self, run_id: &str, types: &HashMap<String, String>, meta: &HashMap<String, HoleMeta>) -> Vec<HoleEntry>;
    /// `Engine::fill_hole(fill)`: the backend first rewrites the run's draft with `fill.script_text`
    /// (minting one when the run had none, and setting `fill.script_path` to what it wrote), then calls
    /// the engine. A `Fault` before the engine's write must leave the hole waiting. `HoleRunHost`
    /// serializes fills, so the backend need not guard against a double fill.
    fn commit_fill(&self, run_id: &str, fill: HoleFill) -> Result<FillCommitted, CommitRejection>;
    fn now_ms(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
    }
}

// ---------------------------------------------------------------------------
// the host
// ---------------------------------------------------------------------------

pub struct HoleRunHost<B: HoleRunBackend> {
    backend: B,
    /// One fill at a time: the waiting check and the commit must not interleave.
    fill_lock: Mutex<()>,
}

impl<B: HoleRunBackend> HoleRunHost<B> {
    pub fn new(backend: B) -> Self {
        Self { backend, fill_lock: Mutex::new(()) }
    }
    pub fn backend(&self) -> &B {
        &self.backend
    }

    fn projected(&self, run_id: &str, script: &str) -> Vec<HoleEntry> {
        let (types, meta) = hole_facts(script);
        self.backend.hole_entries(run_id, &types, &meta)
    }
}

fn refuse(reason: RefusalReason, message: String) -> FillHoleOutcome {
    FillHoleOutcome::Refused { reason, message, diagnostics: vec![] }
}

fn unquote(raw: &str) -> Option<String> {
    let b = raw.as_bytes();
    (b.len() >= 2 && (b[0] == b'"' || b[0] == b'\'') && b[b.len() - 1] == b[0]).then(|| raw[1..raw.len() - 1].to_string())
}

/// `phase("x")` markers of a script as (byte offset, name), source order.
fn phase_markers(src: &str) -> Vec<(usize, String)> {
    let Ok(tokens) = lex(src) else { return vec![] };
    let mut out = vec![];
    for i in 0..tokens.len().saturating_sub(2) {
        let dot = i > 0 && matches!(&tokens[i - 1].tok, Tok::Punct(p) if p == ".");
        if matches!(&tokens[i].tok, Tok::Ident(x) if x == "phase") && matches!(&tokens[i + 1].tok, Tok::Punct(p) if p == "(") && !dot {
            if let Tok::Str(raw) = &tokens[i + 2].tok {
                if let Some(n) = unquote(raw) {
                    out.push((tokens[i].start, n.trim().to_string()));
                }
            }
        }
    }
    out
}

/// Phase names a script shows: `phase()` markers and hole names (a hole is a phase of its own), source order.
fn phase_names(src: &str) -> Vec<String> {
    let mut v: Vec<(usize, String)> = phase_markers(src);
    if let Ok(holes) = scan_holes(src) {
        v.extend(holes.into_iter().filter(|h| h.name_is_literal).map(|h| (h.call_start, h.name.trim().to_string())));
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// Per hole site id: type text, and the call's line plus the phase names before / after it.
fn hole_facts(script: &str) -> (HashMap<String, String>, HashMap<String, HoleMeta>) {
    let mut types = HashMap::new();
    let mut meta = HashMap::new();
    let Ok(holes) = scan_holes(script) else { return (types, meta) };
    let markers = phase_markers(script);
    for h in &holes {
        types.insert(h.site_id.clone(), h.type_text.clone());
        let before = markers.iter().rev().find(|(o, _)| *o < h.call_start).map(|m| m.1.clone());
        let after = markers.iter().find(|(o, _)| *o > h.close_paren).map(|m| m.1.clone());
        meta.insert(h.site_id.clone(), HoleMeta { line: Some(h.line), before, after });
    }
    (types, meta)
}

/// The effective script's ask-spec table ("compile output pre-registers specs"): every ask site,
/// typed when the strip lowering injected a `$schema` for that call. `typed_asks` and `collect_sites`
/// both key on the ask identifier's (line, col) of the same lex, so the match is exact.
fn ask_specs_of(script: &str) -> HashMap<String, AskSpec> {
    let mut out = HashMap::new();
    let Ok(tokens) = lex(script) else { return out };
    let (interfaces, _) = strip::parse_interfaces(&tokens);
    let mut schemas: HashMap<String, Value> = HashMap::new();
    for it in &interfaces {
        if let Ok(s) = strip::interface_schema(&it.name, &interfaces) {
            schemas.insert(it.name.clone(), s);
        }
    }
    let typed: HashMap<(u32, u32), String> = match strip::strip(script, &schemas) {
        Ok(r) => r.typed_asks.into_iter().map(|(l, c, t)| ((l, c), t)).collect(),
        Err(_) => return out,
    };
    let Ok(table) = collect_sites(script) else { return out };
    for s in table.sites.into_iter().filter(|s| s.kind == "ask") {
        let spec = match typed.get(&(s.line, s.column)).and_then(|t| schemas.get(t)) {
            Some(schema) => AskSpec { typed: true, schema: Some(schema.clone()) },
            None => AskSpec { typed: false, schema: None },
        };
        out.insert(s.id, spec);
    }
    out
}

/// The effective script's site -> lexical birth phase table: a site's phase is the last `phase()`
/// marker or hole name (a hole is a phase of its own) before it in source order. Sites before any
/// marker get no entry (the engine falls back to its current phase).
fn site_phases_of(script: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Ok(tokens) = lex(script) else { return out };
    let Ok(table) = collect_sites(script) else { return out };
    let at = |off: usize| tokens.iter().find(|t| t.start == off).map(|t| (t.line, t.col));
    let mut markers: Vec<((u32, u32), String)> = phase_markers(script).into_iter().filter_map(|(o, n)| at(o).map(|p| (p, n))).collect();
    if let Ok(holes) = scan_holes(script) {
        markers.extend(holes.into_iter().filter(|h| h.name_is_literal).filter_map(|h| at(h.call_start).map(|p| (p, h.name.trim().to_string()))));
    }
    markers.sort_by_key(|(p, _)| *p);
    for s in table.sites {
        let cur = markers.iter().filter(|(p, _)| *p < (s.line, s.column)).last().map(|(_, n)| n.clone());
        if let Some(phase) = cur {
            out.insert(s.id, phase);
        }
    }
    out
}

fn to_run_entry(e: HoleEntry) -> RunHoleEntry {
    RunHoleEntry {
        site_id: e.site_id,
        ordinal: e.ordinal,
        name: e.name,
        type_text: e.type_text,
        state: if e.state == "filled" { HoleState::Filled } else { HoleState::Waiting },
        since: e.since,
        filled_at: e.filled_at,
        filled_by: e.filled_by,
        line: e.line,
        before: e.before,
        after: e.after,
    }
}

fn map_diag(d: FillDiagnostic) -> FillHoleDiagnostic {
    FillHoleDiagnostic { line: d.line, column: d.column, message: d.message, code: FRONT_END_DIAGNOSTIC_CODE, in_fill: d.in_fill }
}

impl<B: HoleRunBackend> RunHost for HoleRunHost<B> {
    fn get_task(&self, run_id: &str) -> Option<RunSnapshot> {
        let info = self.backend.run_info(run_id)?;
        let script = self.backend.recorded_script(run_id).unwrap_or_default();
        let mut holes: Vec<RunHoleEntry> = self.projected(run_id, &script).into_iter().map(to_run_entry).collect();
        holes.truncate(MAX_SNAPSHOT_HOLES);
        Some(RunSnapshot {
            name: info.name,
            description: info.description,
            run_status: info.run_status,
            stop_reason: info.stop_reason,
            holes: (!holes.is_empty()).then_some(holes),
            parent_session_id: info.parent_session_id,
            script_path: info.script_path,
            model_bindings: info.model_bindings,
        })
    }

    fn get_script(&self, run_id: &str) -> Option<String> {
        self.backend.recorded_script(run_id)
    }

    fn fill_hole(&self, req: FillHoleRequest) -> FillHoleOutcome {
        let _one_at_a_time = self.fill_lock.lock().unwrap_or_else(|e| e.into_inner());
        let (run_id, hole_id) = (req.run_id.as_str(), req.hole_id.as_str());
        let Some(info) = self.backend.run_info(run_id) else {
            return refuse(RefusalReason::RunNotFound, format!("no workflow run with ID {run_id} exists for this project."));
        };
        match info.run_status.as_deref() {
            Some("stopped") => return refuse(RefusalReason::HoleNotWaiting, format!("run {run_id} is stopped ({}), so nothing is waiting at {hole_id}. Resume the run first.", info.stop_reason.as_deref().unwrap_or("unknown reason"))),
            Some(s @ ("completed" | "errored")) => return refuse(RefusalReason::HoleNotWaiting, format!("run {run_id} has already {s}, so nothing is waiting at {hole_id}.")),
            _ => {}
        }
        let Some(script) = self.backend.recorded_script(run_id) else {
            return refuse(RefusalReason::RunNotFound, format!("run {run_id} has no recorded script to fill."));
        };
        match self.projected(run_id, &script).iter().find(|e| e.site_id == hole_id) {
            None => return refuse(RefusalReason::HoleNotWaiting, format!("run {run_id} is not waiting at {hole_id}: no hole with that id has been reached (unknown id, or the script has not got there yet).")),
            Some(e) if e.state != "waiting" => return refuse(RefusalReason::HoleNotWaiting, format!("hole {hole_id} (\"{}\") of run {run_id} is already filled.", e.name)),
            Some(_) => {}
        }
        // splice, compile, id checks
        let plan = match plan_fill(&script, hole_id, &req.body) {
            Ok(p) => p,
            Err(FillRefusal::HoleNotFound) => return refuse(RefusalReason::HoleNotWaiting, format!("hole {hole_id} is not an open hole of run {run_id}'s script (already has a body, or the site is gone).")),
            Err(FillRefusal::Compile(ds)) => {
                return FillHoleOutcome::Refused { reason: RefusalReason::CompileFailed, message: "the effective script does not compile; nothing was recorded and the hole is still waiting.".into(), diagnostics: ds.into_iter().map(map_diag).collect() };
            }
            Err(FillRefusal::IdsUnstable(m)) => return refuse(RefusalReason::FillIdsUnstable, format!("{m}. This is a host fault, not a mistake in the body; the hole is still waiting.")),
        };
        // rule 9012 on what the fill added (lexical subset), anchored like compile diagnostics
        if let Some(sp) = splice_hole_body(&script, hole_id, &req.body) {
            let old: HashSet<String> = hole_diagnostics(&script).map(|v| v.into_iter().map(|d| d.message).collect()).unwrap_or_default();
            let (first, last) = (sp.inserted_at_line, sp.inserted_at_line + sp.body_lines.saturating_sub(1));
            let fresh: Vec<FillHoleDiagnostic> = hole_diagnostics(&sp.text)
                .unwrap_or_default()
                .into_iter()
                .filter(|d| !old.contains(&d.message))
                .map(|d| {
                    if d.line >= first && d.line <= last {
                        FillHoleDiagnostic { line: d.line - first + 1, column: d.column.saturating_sub(sp.body_indent as u32).max(1), message: d.message, code: HOLE_CODE, in_fill: true }
                    } else {
                        let line = if d.line > last { d.line.saturating_sub(sp.inserted_lines).max(1) } else { d.line };
                        FillHoleDiagnostic { line, column: d.column, message: d.message, code: HOLE_CODE, in_fill: false }
                    }
                })
                .collect();
            if !fresh.is_empty() {
                return FillHoleOutcome::Refused { reason: RefusalReason::CompileFailed, message: "the effective script breaks rule 9012; nothing was recorded and the hole is still waiting.".into(), diagnostics: fresh };
            }
        }
        // "old spec ids are a subset of new" (service-side per the reference): every spec the run
        // already registered must still have its site in the effective script. Old specs stay
        // authoritative (they carry the runtime value); sites the body adds are scanned statically.
        let old_specs = self.backend.ask_specs(run_id);
        let mut ask_specs = ask_specs_of(&plan.effective_script);
        for (id, spec) in old_specs {
            if ask_specs.contains_key(&id) {
                ask_specs.insert(id, spec);
            } else {
                return refuse(RefusalReason::FillIdsUnstable, format!("the effective script lost ask site {id} that already has a registered spec. This is a host fault, not a mistake in the body; the hole is still waiting."));
            }
        }
        let before: HashSet<String> = phase_names(&script).into_iter().collect();
        let names = phase_names(&plan.effective_script);
        let mut seen = HashSet::new();
        let phases_added: Vec<String> = names.iter().filter(|n| !before.contains(*n) && seen.insert((*n).clone())).cloned().collect();
        // Indexes into `phaseNames` still open (TS: absent when none).
        let open: HashSet<&str> = plan.open_holes.iter().map(String::as_str).collect();
        let still_open: Vec<u32> = names.iter().enumerate().filter(|(_, n)| open.contains(n.as_str())).map(|(i, _)| i as u32).collect();
        let fill = HoleFill {
            site_id: hole_id.to_string(),
            code: req.body.clone(),
            script_text: plan.effective_script.clone(),
            script_hash: plan.script_hash.clone(),
            ask_specs,
            site_phases: site_phases_of(&plan.effective_script),
            phase_names: names,
            holes: (!still_open.is_empty()).then_some(still_open),
            script_path: None, // the backend rewrites / mints the draft and sets this
            filled_by: req.parent_session_id.clone(),
        };
        match self.backend.commit_fill(run_id, fill) {
            Ok(c) => FillHoleOutcome::Ok { phases_added, script_path: c.script_path.or(info.script_path), script_text: plan.effective_script },
            Err(CommitRejection::NotWaiting) => refuse(RefusalReason::HoleNotWaiting, format!("hole {hole_id} of run {run_id} was filled or forgotten between the check and the fill; nothing was recorded.")),
            Err(CommitRejection::Settled) => refuse(RefusalReason::HoleNotWaiting, format!("run {run_id} settled between the check and the fill; nothing was recorded.")),
            // not the model's fault, nothing was resolved: report as a host fault on the id/commit path
            Err(CommitRejection::Fault(m)) => refuse(RefusalReason::FillIdsUnstable, format!("the fill could not be recorded ({m}); the hole is still waiting. Host fault.")),
        }
    }
}

/// Number of sites in a script (cheap sanity for hosts that want to log it).
pub fn site_count(script: &str) -> usize {
    collect_sites(script).map(|t| t.sites.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const SCRIPT: &str = "phase(\"intro\");\nconst a = agent(\"x\");\nconst v = await hole<string>(\"decide groups\", \"how to group\");\nphase(\"wrap up\");\nawait a.ask(\"go\");\n";

    #[derive(Default)]
    struct State {
        info: Option<RunInfo>,
        script: Option<String>,
        events: Vec<HoleEvent>,
        parked: HashSet<String>,
        specs: HashMap<String, AskSpec>,
        fills: Vec<HoleFill>,
        reject: Option<CommitRejection>,
    }
    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<State>>);
    impl Fake {
        fn hole_id() -> String { crate::hole::hole_site_id("decide groups") }
    }
    impl HoleRunBackend for Fake {
        fn run_info(&self, _: &str) -> Option<RunInfo> { self.0.lock().unwrap().info.clone() }
        fn recorded_script(&self, _: &str) -> Option<String> { self.0.lock().unwrap().script.clone() }
        fn ask_specs(&self, _: &str) -> HashMap<String, AskSpec> { self.0.lock().unwrap().specs.clone() }
        fn hole_entries(&self, _: &str, types: &HashMap<String, String>, meta: &HashMap<String, HoleMeta>) -> Vec<HoleEntry> {
            let s = self.0.lock().unwrap();
            // what Engine::hole_entries does: journal events + the parked set
            project_holes(&s.events, &s.parked, types, meta)
        }
        fn commit_fill(&self, _: &str, mut fill: HoleFill) -> Result<FillCommitted, CommitRejection> {
            let mut s = self.0.lock().unwrap();
            if let Some(r) = &s.reject {
                return Err(r.clone());
            }
            // what Engine::fill_hole does: rewrite the draft, update the script, record hole-filled,
            // release the parked branch
            let path = "/w/.zcode/workflow-drafts/r.dwf.ts".to_string();
            fill.script_path = Some(path.clone());
            s.script = Some(fill.script_text.clone());
            s.events.push(HoleEvent::Filled { site_id: fill.site_id.clone(), filled_at: 1234, filled_by: fill.filled_by.clone() });
            s.parked.remove(&fill.site_id);
            s.fills.push(fill);
            Ok(FillCommitted { script_path: Some(path) })
        }
        fn now_ms(&self) -> u64 { 1234 }
    }
    fn host(status: &str) -> (HoleRunHost<Fake>, Fake) {
        let f = Fake::default();
        let id = Fake::hole_id();
        {
            let mut s = f.0.lock().unwrap();
            s.info = Some(RunInfo { name: Some("My Run".into()), run_status: Some(status.into()), parent_session_id: Some("s1".into()), script_path: Some("/w/d.ts".into()), ..Default::default() });
            s.script = Some(SCRIPT.into());
            s.events = vec![HoleEvent::Reached { site_id: id.clone(), name: "decide groups".into(), at: 10 }];
            s.parked = [id].into();
            s.specs = [("ask#1".to_string(), AskSpec { typed: false, schema: None })].into();
        }
        (HoleRunHost::new(f.clone()), f)
    }
    fn req(body: &str) -> FillHoleRequest {
        FillHoleRequest { run_id: "r".into(), hole_id: Fake::hole_id(), body: body.into(), parent_session_id: Some("s1".into()), tool_call_id: Some("tc1".into()), trace: Value::Null }
    }

    #[test]
    fn snapshot_projects_waiting_hole_with_type_line_and_neighbour_phases() {
        let (h, _) = host("running");
        let s = h.get_task("r").unwrap();
        let e = &s.holes.as_ref().unwrap()[0];
        assert_eq!((e.name.as_str(), e.type_text.as_str(), e.state, e.ordinal, e.since), ("decide groups", "string", HoleState::Waiting, 1, Some(10)));
        assert_eq!((e.line, e.before.as_deref(), e.after.as_deref()), (Some(3), Some("intro"), Some("wrap up")));
        assert_eq!(s.parent_session_id.as_deref(), Some("s1"));
        assert_eq!(h.get_script("r").as_deref(), Some(SCRIPT));
    }
    #[test]
    fn unparked_unfilled_hole_is_not_waiting_and_zero_entries_means_no_field() {
        let (h, f) = host("running");
        f.0.lock().unwrap().parked.clear(); // process died: nothing is waiting
        assert!(h.get_task("r").unwrap().holes.is_none());
        assert!(HoleRunHost::new(Fake::default()).get_task("nope").is_none());
    }
    #[test]
    fn fill_commits_the_effective_script_and_reports_phases_added() {
        let (h, f) = host("running");
        let out = h.fill_hole(req("phase(\"grouping\");\nreturn \"g\";"));
        let FillHoleOutcome::Ok { phases_added, script_path, script_text } = out else { panic!("{out:?}") };
        assert_eq!(phases_added, vec!["grouping".to_string()]);
        assert_eq!(script_path.as_deref(), Some("/w/.zcode/workflow-drafts/r.dwf.ts"));
        assert!(script_text.contains("\"how to group\", async () => {\n  phase(\"grouping\");\n  return \"g\";\n});"));
        let s = f.0.lock().unwrap();
        assert_eq!(s.fills.len(), 1);
        let fill = &s.fills[0];
        assert_eq!((fill.site_id.as_str(), fill.code.as_str(), fill.filled_by.as_deref()), (Fake::hole_id().as_str(), "phase(\"grouping\");\nreturn \"g\";", Some("s1")));
        assert_eq!(fill.script_text, script_text);
        assert!(!fill.script_hash.is_empty());
        assert_eq!(fill.script_path.as_deref(), Some("/w/.zcode/workflow-drafts/r.dwf.ts"));
        // the run's old spec survived; the hole carries its birth phase; no tail holes stay open
        assert_eq!(fill.ask_specs.get("ask#1"), Some(&AskSpec { typed: false, schema: None }));
        assert_eq!(fill.site_phases.get(&Fake::hole_id()).map(String::as_str), Some("intro"));
        assert_eq!(fill.phase_names, vec!["intro".to_string(), "decide groups".to_string(), "grouping".to_string(), "wrap up".to_string()]);
        assert!(fill.holes.is_none());
        drop(s);
        // the snapshot now shows it filled, and a second fill is refused
        assert_eq!(h.get_task("r").unwrap().holes.unwrap()[0].state, HoleState::Filled);
        match h.fill_hole(req("return 1;")) {
            FillHoleOutcome::Refused { reason, message, .. } => { assert_eq!(reason, RefusalReason::HoleNotWaiting); assert!(message.contains("already filled")); }
            o => panic!("{o:?}"),
        }
    }
    #[test]
    fn refusals_run_not_found_stopped_unknown_hole() {
        assert!(matches!(HoleRunHost::new(Fake::default()).fill_hole(req("x")), FillHoleOutcome::Refused { reason: RefusalReason::RunNotFound, .. }));
        let (h, _) = host("stopped");
        assert!(matches!(h.fill_hole(req("return 1;")), FillHoleOutcome::Refused { reason: RefusalReason::HoleNotWaiting, ref message, .. } if message.contains("stopped")));
        let (h, _) = host("running");
        let mut r = req("return 1;");
        r.hole_id = "hole#00000000".into();
        assert!(matches!(h.fill_hole(r), FillHoleOutcome::Refused { reason: RefusalReason::HoleNotWaiting, .. }));
    }
    #[test]
    fn compile_failure_anchors_to_the_fill_with_a_code_and_changes_nothing() {
        let (h, f) = host("running");
        let out = h.fill_hole(req("const ok = 1;\nconst r = await a.ask<Missing>(\"q\");"));
        let FillHoleOutcome::Refused { reason, diagnostics, .. } = out else { panic!("{out:?}") };
        assert_eq!(reason, RefusalReason::CompileFailed);
        assert!(diagnostics.iter().any(|d| d.in_fill && d.code == FRONT_END_DIAGNOSTIC_CODE));
        assert!(f.0.lock().unwrap().fills.is_empty());
        assert!(h.get_task("r").unwrap().holes.unwrap()[0].state == HoleState::Waiting, "still waiting");
    }
    #[test]
    fn rule_9012_violation_in_the_body_is_a_compile_refusal_in_fill_coordinates() {
        let (h, f) = host("running");
        let out = h.fill_hole(req("const x = 1;\nhole<string>(\"later\", \"p\");\nreturn \"g\";"));
        let FillHoleOutcome::Refused { reason, diagnostics, .. } = out else { panic!("{out:?}") };
        assert_eq!(reason, RefusalReason::CompileFailed);
        let d = diagnostics.iter().find(|d| d.code == HOLE_CODE).expect("9012");
        assert!(d.in_fill && d.line == 2 && d.message.starts_with("hole() must be awaited"));
        assert!(f.0.lock().unwrap().fills.is_empty());
    }
    #[test]
    fn a_lost_spec_site_is_a_host_fault() {
        let (h, f) = host("running");
        f.0.lock().unwrap().specs.insert("ask#9".into(), AskSpec { typed: false, schema: None });
        let out = h.fill_hole(req("return \"g\";"));
        assert!(matches!(out, FillHoleOutcome::Refused { reason: RefusalReason::FillIdsUnstable, ref message, .. } if message.contains("ask#9")));
        assert!(f.0.lock().unwrap().fills.is_empty());
    }
    #[test]
    fn a_typed_ask_in_the_body_gets_its_schema() {
        let (h, f) = host("running");
        let out = h.fill_hole(req("const r = await a.ask<G>(\"q\");\nreturn \"g\";"));
        // G is undeclared: the front end refuses first
        assert!(matches!(out, FillHoleOutcome::Refused { reason: RefusalReason::CompileFailed, .. }));
        let body = "interface G { ok: boolean }\nconst r = await a.ask<G>(\"q\");\nreturn \"g\";";
        let out = h.fill_hole(req(body));
        let FillHoleOutcome::Ok { .. } = out else { panic!("{out:?}") };
        let s = f.0.lock().unwrap();
        let fill = &s.fills[0];
        let body_ask = format!("{}/ask#1", Fake::hole_id());
        let spec = fill.ask_specs.get(&body_ask).unwrap_or_else(|| panic!("{:?}", fill.ask_specs.keys()));
        assert!(spec.typed);
        assert_eq!(spec.schema.as_ref().and_then(|s| s.get("type")).and_then(Value::as_str), Some("object"));
        assert_eq!(fill.site_phases.get(&body_ask).map(String::as_str), Some("decide groups"));
    }
    #[test]
    fn commit_rejections_map_back_to_refusals() {
        let (h, f) = host("running");
        f.0.lock().unwrap().reject = Some(CommitRejection::NotWaiting);
        assert!(matches!(h.fill_hole(req("return 1;")), FillHoleOutcome::Refused { reason: RefusalReason::HoleNotWaiting, .. }));
        f.0.lock().unwrap().reject = Some(CommitRejection::Settled);
        assert!(matches!(h.fill_hole(req("return 1;")), FillHoleOutcome::Refused { reason: RefusalReason::HoleNotWaiting, .. }));
        f.0.lock().unwrap().reject = Some(CommitRejection::Fault("journal write failed".into()));
        assert!(matches!(h.fill_hole(req("return 1;")), FillHoleOutcome::Refused { reason: RefusalReason::FillIdsUnstable, .. }));
        f.0.lock().unwrap().reject = None;
        assert!(matches!(h.fill_hole(req("return 1;")), FillHoleOutcome::Ok { .. }));
    }
    #[test]
    fn a_nested_hole_in_the_body_is_a_phase_added_and_stays_open() {
        let (h, f) = host("running");
        let out = h.fill_hole(req("const n = await hole<string>(\"next step\", \"what next\");\nreturn n;"));
        let FillHoleOutcome::Ok { phases_added, .. } = out else { panic!("{out:?}") };
        assert_eq!(phases_added, vec!["next step".to_string()]);
        let s = f.0.lock().unwrap();
        let fill = &s.fills[0];
        let idx = fill.phase_names.iter().position(|n| n == "next step").unwrap() as u32;
        assert_eq!(fill.holes, Some(vec![idx]));
    }
}
