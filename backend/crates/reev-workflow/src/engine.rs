//! Port of the dynamic-workflow engine core (`engine.ts`, `scheduler.ts`, `scheduler-submit.ts`,
//! `engine-world.ts`, `engine-report.ts`, `engine-settlement.ts`, `engine-resume.ts`).
//!
//! The reference is promise-based; this is a synchronous state machine with the same decisions:
//!  * every call that returns a promise returns a [`Ticket`]; settled tickets are collected with
//!    [`Engine::drain_settled`] in settle order;
//!  * the host calls [`Engine::end_slice`] at its await points (the reference's microtask boundary):
//!    replayed settlements parked by the settle-order gate are released then;
//!  * the driver is told what to do (`start_ask`, `start_world_read`, ...) and answers back through
//!    the `ask_*` / `world_read_done` callbacks, never re-entrantly from inside a driver call.
//!
//! Stage 1 (this file): asks (FIFO per subagent, hold rule, repair/nudge), world reads, reports,
//! phases, usage, caps retune, settlement, resume by replay. Not yet ported (later stages): amend
//! import cache, user-facing artifacts, holes, escalation events (those are driver-raised events the
//! engine only records), concurrency governor (lives in the driver).

use crate::engine_holes::{bound_hole_prompt, FillHoleResult, FilledHole, HoleFill, HoleRegistry, OpenHole, Parked};
use crate::errors::{ErrorCode, Violation, WorkflowError};
use crate::hash::{canonical_json, input_hash};
use crate::journal::{Journal, ListNodes};
use crate::replay::{read_replay_rows, recover_settle_order, ReplayOrder, Release};
use crate::types::*;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};

pub type Ticket = u64;
pub type ValidateFn = Box<dyn Fn(&Value, &Value) -> Vec<Violation> + Send>;

pub const REPORT_MAX_ITEMS_PER_RUN: usize = 65_536;
pub const REPORT_MAX_ITEM_BYTES: usize = 1_048_576;
pub const REPORT_MAX_BYTES_PER_RUN: usize = 1_073_741_824;

/// Boundary B: the engine drives the world through this. No method may call back into the engine.
pub trait Driver: Send {
    fn create_actor_session(&mut self, actor: &ActorRef, persona: &Persona, seed: Option<&Value>) -> Result<SessionRef, String>;
    fn start_ask(&mut self, session: &SessionRef, instance: &InstanceRef, message: &AskMessage);
    fn respond_to_submit(&mut self, instance: &InstanceRef, verdict: &SubmitVerdict);
    fn cancel_ask(&mut self, instance: &InstanceRef);
    fn start_world_read(&mut self, instance: &InstanceRef, op: &str, args: &[Value]);
    fn emit(&mut self, event: &Value);
    fn dispose(&mut self) {}
}

pub struct EngineConfig {
    pub run_id: String,
    pub caps: Caps,
    pub ask_specs: HashMap<String, AskSpec>,
    pub validate: ValidateFn,
    pub site_phases: HashMap<String, String>,
    pub script_text: Option<String>,
    pub script_hash: Option<String>,
    pub args: Option<Value>,
    pub name: Option<String>,
    pub parent_session_id: Option<String>,
    pub cwd: Option<String>,
    pub tool_call_id: Option<String>,
    pub resumed_from: Option<String>,
    pub inherited_tokens: Option<f64>,
    /// Fields of the `run-launched` event, emitted once on a fresh run.
    pub launch: Option<Value>,
}
impl EngineConfig {
    pub fn new(run_id: impl Into<String>, caps: Caps, validate: ValidateFn) -> Self {
        Self {
            run_id: run_id.into(),
            caps,
            ask_specs: HashMap::new(),
            validate,
            site_phases: HashMap::new(),
            script_text: None,
            script_hash: None,
            args: None,
            name: None,
            parent_session_id: None,
            cwd: None,
            tool_call_id: None,
            resumed_from: None,
            inherited_tokens: None,
            launch: None,
        }
    }
}

pub enum WorldOutcome {
    Ok(Value),
    /// A structured error the driver raised (kept as is).
    Err(WorkflowError),
    /// Any other failure: becomes `DriverError: World read failed: <op> <args>.`
    Failed(String),
}

struct AskNode {
    instance: InstanceRef,
    actor: String,
    actor_seq: u32,
    instructions: String,
    hash: String,
    spec: AskSpec,
    ticket: Ticket,
    repairs_remaining: u32,
    nudges_remaining: u32,
    settled: bool,
    dispatched: bool,
    last_stats: Option<AskStats>,
    instructions_head: Option<String>,
}

struct PendingLive {
    instance: InstanceRef,
    instructions: String,
    hash: String,
    spec: AskSpec,
    ticket: Ticket,
}

enum PendingRecorded {
    Cached(Release),
    Live { instance: InstanceRef, seq: u32, instructions: String, hash: String, spec: AskSpec, ticket: Ticket },
}

struct Actor {
    reference: ActorRef,
    persona: Persona,
    name: Option<String>,
    recorded_count: u32,
    next_admit_seq: u32,
    pending_recorded: HashMap<u32, PendingRecorded>,
    pending_live: VecDeque<PendingLive>,
    live_queue: VecDeque<String>,
    current: Option<String>,
    session: Option<SessionRef>,
}

struct PendingWorld {
    ticket: Ticket,
    kind: NodeKind,
    hash: String,
    input: Value,
    op: String,
    args: Vec<Value>,
}

pub struct Engine {
    run_id: String,
    driver: Box<dyn Driver>,
    journal: Box<dyn Journal>,
    caps: Caps,
    ask_specs: HashMap<String, AskSpec>,
    validate: ValidateFn,
    ordinals: HashMap<String, u32>,
    phase_ordinals: HashMap<String, u32>,
    current_phase: Option<String>,
    site_phases: HashMap<String, String>,
    instance_phases: HashMap<String, String>,
    actor_names: HashMap<String, String>,
    actors: HashMap<String, Actor>,
    actor_order: Vec<String>,
    live_nodes: HashMap<String, AskNode>,
    prior_transcript_asks: std::collections::HashSet<String>,
    recorded_asks: HashMap<String, u32>,
    active_asks: u32,
    pending_world: HashMap<String, PendingWorld>,
    replay: ReplayOrder,
    report_count: usize,
    report_bytes: usize,
    spent_tokens: u64,
    run_settled: bool,
    run_failure: Option<WorkflowError>,
    settlement: Option<RunSettlement>,
    next_ticket: Ticket,
    settled_buf: Vec<(Ticket, Result<Value, WorkflowError>)>,
    holes: HoleRegistry,
    clock: Box<dyn Fn() -> i64 + Send>,
}

fn head_of_instructions(instructions: &str) -> Option<String> {
    let t = instructions.trim();
    if t.is_empty() {
        return None;
    }
    Some(truncate_utf16(t, INSTRUCTIONS_HEAD_MAX_CHARS))
}

/// `String.prototype.slice(0, n)` over UTF-16 code units; a cut surrogate pair drops its lone half.
pub fn truncate_utf16(s: &str, n: usize) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    if units.len() <= n {
        return s.to_string();
    }
    let mut end = n;
    if (0xD800..0xDC00).contains(&units[end - 1]) {
        end -= 1;
    }
    String::from_utf16_lossy(&units[..end])
}

fn hash_mismatch(instance: &InstanceRef, expected: &str, got: &str) -> WorkflowError {
    WorkflowError::new(
        ErrorCode::InputHashMismatch,
        format!(
            "Replay hit at {} but inputHash differs (expected {expected}, got {got}): the script is not deterministic, so the journal cannot be replayed.",
            instance.key()
        ),
    )
    .with_mismatch(expected, got)
}

fn bound_world_read_input(op: &str, args: &[Value]) -> Value {
    let plain = json!({"op": op, "args": args});
    if let Ok(t) = serde_json::to_string(&plain) {
        if t.len() <= WORLD_READ_INPUT_MAX_BYTES {
            return plain;
        }
    }
    let preview = |v: &Value| -> Value {
        let text = match v {
            Value::String(s) => s.clone(),
            other => serde_json::to_string(other).unwrap_or_else(|_| other.to_string()),
        };
        let units = text.encode_utf16().count();
        json!(if units > 400 { format!("{}…", truncate_utf16(&text, 400)) } else { text })
    };
    json!({"op": op, "args": args.iter().take(8).map(preview).collect::<Vec<_>>(), "truncated": true})
}

impl Engine {
    pub fn new(config: EngineConfig, mut journal: Box<dyn Journal>, driver: Box<dyn Driver>) -> Result<Engine, WorkflowError> {
        let existing = journal.get_run(&config.run_id);
        let mut e = Engine {
            run_id: config.run_id.clone(),
            driver,
            journal: Box::new(crate::journal::MemoryJournal::new()), // replaced below
            caps: Caps { max_concurrency: config.caps.max_concurrency },
            ask_specs: config.ask_specs,
            validate: config.validate,
            ordinals: HashMap::new(),
            phase_ordinals: HashMap::new(),
            current_phase: None,
            site_phases: config.site_phases,
            instance_phases: HashMap::new(),
            actor_names: HashMap::new(),
            actors: HashMap::new(),
            actor_order: vec![],
            live_nodes: HashMap::new(),
            prior_transcript_asks: Default::default(),
            recorded_asks: HashMap::new(),
            active_asks: 0,
            pending_world: HashMap::new(),
            replay: ReplayOrder::empty(),
            report_count: 0,
            report_bytes: 0,
            spent_tokens: 0,
            run_settled: false,
            run_failure: None,
            settlement: None,
            next_ticket: 1,
            settled_buf: vec![],
            holes: HoleRegistry::default(),
            clock: Box::new(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)),
        };
        match existing {
            None => {
                let inherited = config.inherited_tokens.filter(|f| f.is_finite()).map(|f| f.max(0.0).floor() as u64).unwrap_or(0);
                e.spent_tokens = inherited;
                journal
                    .create_run(RunRecord {
                        run_id: config.run_id.clone(),
                        caps: Some(e.caps),
                        spent_tokens: inherited,
                        status: Some(RunStatus::Running),
                        script_text: config.script_text.clone(),
                        args: config.args.clone(),
                        name: config.name.clone(),
                        script_hash: config.script_hash.clone(),
                        parent_session_id: config.parent_session_id.clone(),
                        cwd: config.cwd.clone(),
                        tool_call_id: config.tool_call_id.clone(),
                        resumed_from: config.resumed_from.clone(),
                        ..Default::default()
                    })
                    .map_err(|m| WorkflowError::new(ErrorCode::DriverError, m))?;
                e.journal = journal;
            }
            Some(rec) => {
                if let (Some(old), Some(new)) = (&rec.script_hash, &config.script_hash) {
                    if old != new {
                        return Err(WorkflowError::new(
                            ErrorCode::ScriptHashMismatch,
                            format!(
                                "Cannot resume run {}: its script changed (recorded hash {old}, got {new}). Resume needs the byte-identical script; to run a revised script, start a new run with resume_from instead.",
                                config.run_id
                            ),
                        )
                        .with_mismatch(old.clone(), new.clone()));
                    }
                }
                e.journal = journal;
                e.restore_from_journal();
                e.spent_tokens = rec.spent_tokens;
                e.journal.update_run_status(&e.run_id, RunStatus::Running, None);
            }
        }
        let caps = e.caps;
        e.record(ev("run-started", json!({"runId": e.run_id, "caps": caps.to_json()})));
        if rec_is_fresh(&e, &config.launch) {
            if let Some(l) = config.launch {
                e.record(ev("run-launched", l));
            }
        }
        if e.spent_tokens > 0 {
            let t = e.spent_tokens;
            e.record(ev("usage-updated", json!({"spentTokens": t})));
        }
        Ok(e)
    }

    fn restore_from_journal(&mut self) {
        let (work, artifacts) = read_replay_rows(self.journal.as_ref(), &self.run_id);
        let mut all = work.clone();
        all.extend(artifacts);
        self.replay = recover_settle_order(self.journal.as_ref(), &self.run_id, &all);
        for row in &work {
            if row.kind != NodeKind::Ask {
                continue;
            }
            if let (Some(s), Some(o)) = (&row.actor_site_id, row.actor_ordinal) {
                *self.recorded_asks.entry(InstanceRef::new(s.clone(), o).key()).or_insert(0) += 1;
            }
        }
        self.report_count = self.journal.count_nodes(&self.run_id, NodeKind::Report);
        self.report_bytes = self.journal.sum_result_bytes(&self.run_id, NodeKind::Report);
    }

    // ------------------------------------------------------------------ observers

    pub fn status(&self) -> RunStatus {
        self.journal.get_run(&self.run_id).and_then(|r| r.status).unwrap_or(RunStatus::Running)
    }
    pub fn settlement(&self) -> Option<&RunSettlement> {
        self.settlement.as_ref()
    }
    pub fn caps(&self) -> Caps {
        self.caps
    }
    pub fn spent_tokens(&self) -> u64 {
        self.spent_tokens
    }
    /// Hand the journal back (to resume it with a new engine).
    pub fn into_journal(self) -> Box<dyn Journal> {
        self.journal
    }
    pub fn run_id(&self) -> &str {
        &self.run_id
    }
    /// The run's current ask-spec table (launch entries, lazily registered ones, and fill swaps).
    pub fn ask_specs(&self) -> &HashMap<String, AskSpec> {
        &self.ask_specs
    }
    pub fn journal(&self) -> &dyn Journal {
        self.journal.as_ref()
    }
    /// True when settled tickets are waiting to be drained.
    pub fn drain_settled_peek(&self) -> bool {
        !self.settled_buf.is_empty()
    }
    /// Tickets settled since the last call, in settle order.
    pub fn drain_settled(&mut self) -> Vec<(Ticket, Result<Value, WorkflowError>)> {
        std::mem::take(&mut self.settled_buf)
    }
    pub fn is_live(&self, instance: &InstanceRef) -> bool {
        self.live_nodes.get(&instance.key()).map(|n| !n.settled).unwrap_or(false)
    }

    /// The reference's microtask boundary: release replayed settlements the gate queued.
    pub fn end_slice(&mut self) {
        loop {
            let q = self.replay.take_queue();
            if q.is_empty() {
                break;
            }
            for r in q {
                self.run_release(r);
            }
        }
    }

    // ------------------------------------------------------------------ internals

    fn new_ticket(&mut self) -> Ticket {
        let t = self.next_ticket;
        self.next_ticket += 1;
        t
    }
    fn resolve(&mut self, t: Ticket, v: Value) {
        self.settled_buf.push((t, Ok(v)));
    }
    fn reject(&mut self, t: Ticket, e: WorkflowError) {
        self.settled_buf.push((t, Err(e)));
    }
    fn run_error(&self) -> WorkflowError {
        self.run_failure.clone().unwrap_or_else(|| WorkflowError::new(ErrorCode::Cancelled, "Run already settled."))
    }
    fn next_ordinal(&mut self, site_id: &str) -> u32 {
        let next = self.ordinals.get(site_id).copied().unwrap_or(0) + 1;
        self.ordinals.insert(site_id.to_string(), next);
        let phase = self.site_phases.get(site_id).cloned().or_else(|| self.current_phase.clone());
        if let Some(p) = phase {
            self.instance_phases.insert(InstanceRef::new(site_id, next).key(), p);
        }
        next
    }
    fn stamp_birth_phase(&self, mut event: Value) -> Value {
        let phase_of = |v: Option<&Value>| -> Option<String> { v.and_then(InstanceRef::from_json).and_then(|i| self.instance_phases.get(&i.key()).cloned()) };
        let t = ev_type(&event).to_string();
        let Value::Object(m) = &mut event else { return event };
        match t.as_str() {
            "actor-created" => {
                if let Some(p) = phase_of(m.get("actor")) {
                    m.insert("phaseName".into(), json!(p));
                }
            }
            "node-queued" | "hole-reached" => {
                if let Some(p) = phase_of(m.get("instance")) {
                    m.insert("phaseName".into(), json!(p));
                }
            }
            "node-dispatched" if m.contains_key("actor") => {
                let p = phase_of(m.get("instance"));
                let ap = phase_of(m.get("actor"));
                if let Some(p) = p {
                    m.insert("phaseName".into(), json!(p));
                }
                if let Some(p) = ap {
                    m.insert("actorPhaseName".into(), json!(p));
                }
            }
            "node-settled" if m.get("cached") == Some(&json!(true)) => {
                if let Some(p) = phase_of(m.get("instance")) {
                    m.insert("phaseName".into(), json!(p));
                }
            }
            _ => {}
        }
        event
    }
    fn record(&mut self, event: Value) {
        let stamped = self.stamp_birth_phase(event);
        self.journal.append_event(&self.run_id, stamped.clone());
        self.driver.emit(&stamped);
    }

    // ------------------------------------------------------------------ host API

    pub fn log(&mut self, message: &str) {
        if self.run_settled {
            return;
        }
        self.record(ev("log", json!({"message": message})));
    }

    pub fn enter_phase(&mut self, name: &str) {
        if self.run_settled {
            return;
        }
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let ordinal = self.phase_ordinals.get(trimmed).copied().unwrap_or(0) + 1;
        self.phase_ordinals.insert(trimmed.to_string(), ordinal);
        self.current_phase = Some(trimmed.to_string());
        self.record(ev("phase-entered", json!({"name": trimmed, "ordinal": ordinal})));
    }

    /// Journal a host/driver-originated event (e.g. ActorPorts' `escalation-raised`) in the
    /// same call order as the reference: the event goes through `record` so it is journaled and
    /// emitted like engine events. Engine-owned event types and settled runs are rejected.
    pub fn record_event(&mut self, event: Value) -> Result<(), String> {
        if self.run_settled {
            return Err(self
                .run_failure
                .as_ref()
                .map(|f| format!("Run already settled ({}).", f.message))
                .unwrap_or_else(|| "Run already settled.".to_string()));
        }
        const ENGINE_OWNED: &[&str] = &["actor-created", "concurrency-changed", "log", "phase-entered", "report", "usage-updated"];
        let t = ev_type(&event);
        if t.is_empty() || t.starts_with("run-") || t.starts_with("node-") || t.starts_with("hole-") || ENGINE_OWNED.contains(&t) {
            return Err(format!("Event type \"{t}\" is engine-owned or missing; use the host API instead of record_event."));
        }
        self.record(event);
        Ok(())
    }

    /// `createActor`. Err = the run failed (DuplicateActorName) or already settled.
    pub fn create_actor(&mut self, site_id: &str, name: Option<&str>, persona: Option<&Value>) -> Result<String, WorkflowError> {
        if self.run_settled {
            return Err(self.run_failure.clone().unwrap_or_else(|| WorkflowError::new(ErrorCode::Cancelled, "Run already settled; createActor is no longer accepted.")));
        }
        let ordinal = self.next_ordinal(site_id);
        let reference = InstanceRef::new(site_id, ordinal);
        let id = reference.key();
        let spec = normalize_persona(name, persona);
        if let Some(n) = spec.name.as_deref().filter(|n| !n.is_empty()) {
            if let Some(claimed) = self.actor_names.get(n) {
                let err = WorkflowError::new(
                    ErrorCode::DuplicateActorName,
                    format!(
                        "Subagent name \"{n}\" is used twice in this run ({claimed} and {id}). A named subagent is the identity an amended re-run matches its cache by, so names must be unique; give this one its own name or drop the name to make it anonymous."
                    ),
                );
                self.fail_run(err.clone());
                return Err(err);
            }
            self.actor_names.insert(n.to_string(), id.clone());
        }
        let recorded_count = self.recorded_asks.get(&id).copied().unwrap_or(0);
        self.actors.insert(
            id.clone(),
            Actor {
                reference: reference.clone(),
                persona: spec.clone(),
                name: name.map(str::to_string),
                recorded_count,
                next_admit_seq: 0,
                pending_recorded: HashMap::new(),
                pending_live: VecDeque::new(),
                live_queue: VecDeque::new(),
                current: None,
                session: None,
            },
        );
        self.actor_order.push(id.clone());
        let existing = self.journal.get_actor(&self.run_id, site_id, ordinal);
        self.journal.put_actor(ActorRecord {
            run_id: self.run_id.clone(),
            site_id: site_id.to_string(),
            ordinal,
            name: name.map(str::to_string),
            persona: Some(spec.clone()),
            session_id: existing.as_ref().and_then(|a| a.session_id.clone()),
            resolved_model: existing.and_then(|a| a.resolved_model),
        });
        let mut f = Map::new();
        f.insert("actor".into(), reference.to_json());
        if let Some(n) = name {
            f.insert("name".into(), json!(n));
        }
        f.insert("persona".into(), spec.to_json());
        self.record(ev("actor-created", Value::Object(f)));
        Ok(id)
    }

    /// Register an ask spec for a site. Compile output pre-registers specs in
    /// `EngineConfig::ask_specs`; the script front end (`script::driver`) learns a site's spec
    /// only when execution reaches it, so it registers lazily — replay re-registers the same
    /// spec at the same site, which is idempotent. A conflicting re-registration is the same
    /// class of bug as an incomplete askSpecs map and fails the run the same way.
    pub fn register_ask_spec(&mut self, site_id: &str, spec: AskSpec) -> Result<(), WorkflowError> {
        match self.ask_specs.get(site_id) {
            Some(existing) if *existing == spec => Ok(()),
            Some(existing) => {
                let err = WorkflowError::new(
                    ErrorCode::MissingAskSpec,
                    format!("Ask site {site_id} has conflicting specs across replays (script changed?): {existing:?} vs {spec:?}."),
                );
                self.fail_run(err.clone());
                Err(err)
            }
            None => {
                self.ask_specs.insert(site_id.to_string(), spec);
                Ok(())
            }
        }
    }

    pub fn ask(&mut self, site_id: &str, actor_id: &str, instructions: &str) -> Ticket {
        let ticket = self.new_ticket();
        if self.run_settled {
            let e = self.run_error();
            self.reject(ticket, e);
            return ticket;
        }
        if !self.actors.contains_key(actor_id) {
            let err = WorkflowError::new(ErrorCode::UnknownActor, format!("Unknown subagent handle: {actor_id}."));
            self.fail_run(err.clone());
            self.reject(ticket, err);
            return ticket;
        }
        let Some(spec) = self.ask_specs.get(site_id).cloned() else {
            let err = WorkflowError::new(ErrorCode::MissingAskSpec, format!("Ask site {site_id} has no spec: askSpecs is incomplete (compile output mismatch)."));
            self.fail_run(err.clone());
            self.reject(ticket, err);
            return ticket;
        };
        self.admit_ask(ticket, site_id, actor_id, instructions, spec);
        ticket
    }

    fn admit_ask(&mut self, ticket: Ticket, site_id: &str, actor_id: &str, instructions: &str, spec: AskSpec) {
        let ordinal = self.next_ordinal(site_id);
        let instance = InstanceRef::new(site_id, ordinal);
        let hash = input_hash(&Value::String(instructions.to_string()));
        if let Some(recorded) = self.journal.get_node(&self.run_id, site_id, ordinal, true) {
            if recorded.input_hash != hash {
                let err = hash_mismatch(&instance, &recorded.input_hash, &hash);
                self.fail_run(err.clone());
                self.reject(ticket, err);
                return;
            }
            let seq = recorded.actor_seq.unwrap_or(0);
            let pending = if recorded.status == NodeStatus::Running {
                PendingRecorded::Live { instance: instance.clone(), seq, instructions: instructions.to_string(), hash, spec, ticket }
            } else {
                let facts = self.cached_ask_facts(actor_id, seq, instructions);
                PendingRecorded::Cached(Release::CachedAsk { instance: instance.clone(), recorded, ticket, facts })
            };
            if let Some(a) = self.actors.get_mut(actor_id) {
                a.pending_recorded.insert(seq, pending);
            }
            self.drain_admission(actor_id);
            return;
        }
        if let Some(a) = self.actors.get_mut(actor_id) {
            a.pending_live.push_back(PendingLive { instance, instructions: instructions.to_string(), hash, spec, ticket });
        }
        self.drain_admission(actor_id);
        self.pump_all();
    }

    fn cached_ask_facts(&self, actor_id: &str, seq: u32, instructions: &str) -> Value {
        let actor = &self.actors[actor_id];
        let mut m = Map::new();
        m.insert("kind".into(), json!("ask"));
        m.insert("actor".into(), actor.reference.to_json());
        m.insert("actorSeq".into(), json!(seq));
        if let Some(h) = head_of_instructions(instructions) {
            m.insert("instructionsHead".into(), json!(h));
        }
        Value::Object(m)
    }

    fn drain_admission(&mut self, actor_id: &str) {
        loop {
            let step = {
                let Some(a) = self.actors.get_mut(actor_id) else { return };
                if let Some(rel) = a.pending_recorded.remove(&a.next_admit_seq) {
                    a.next_admit_seq += 1;
                    Some((Some(rel), None))
                } else if a.next_admit_seq >= a.recorded_count && !a.pending_live.is_empty() {
                    let p = a.pending_live.pop_front().unwrap();
                    let seq = a.next_admit_seq;
                    a.next_admit_seq += 1;
                    Some((None, Some((p, seq))))
                } else {
                    None
                }
            };
            match step {
                None => break,
                Some((Some(PendingRecorded::Cached(rel)), _)) => self.hold_release(rel),
                Some((Some(PendingRecorded::Live { instance, seq, instructions, hash, spec, ticket }), _)) => {
                    self.admit_live(&instance, actor_id, seq, &instructions, &hash, spec, ticket, true)
                }
                Some((None, Some((p, seq)))) => {
                    self.admit_live(&p.instance, actor_id, seq, &p.instructions, &p.hash, p.spec, p.ticket, false)
                }
                _ => break,
            }
        }
        self.pump_actor(actor_id);
    }

    #[allow(clippy::too_many_arguments)]
    fn admit_live(&mut self, instance: &InstanceRef, actor_id: &str, seq: u32, instructions: &str, hash: &str, spec: AskSpec, ticket: Ticket, prior_transcript: bool) {
        if prior_transcript {
            self.prior_transcript_asks.insert(instance.key());
        }
        let head = head_of_instructions(instructions);
        let node = AskNode {
            instance: instance.clone(),
            actor: actor_id.to_string(),
            actor_seq: seq,
            instructions: instructions.to_string(),
            hash: hash.to_string(),
            spec,
            ticket,
            repairs_remaining: REPAIR_ATTEMPTS,
            nudges_remaining: NUDGE_ATTEMPTS,
            settled: false,
            dispatched: false,
            last_stats: None,
            instructions_head: head.clone(),
        };
        let actor_ref = self.actors[actor_id].reference.clone();
        self.live_nodes.insert(instance.key(), node);
        let mut rec = NodeRecord::new(&self.run_id, instance, NodeKind::Ask, hash, NodeStatus::Running);
        rec.actor_site_id = Some(actor_ref.site_id.clone());
        rec.actor_ordinal = Some(actor_ref.ordinal);
        rec.actor_seq = Some(seq);
        self.journal.put_node(rec);
        if let Some(a) = self.actors.get_mut(actor_id) {
            a.live_queue.push_back(instance.key());
        }
        let mut f = Map::new();
        f.insert("instance".into(), instance.to_json());
        f.insert("kind".into(), json!("ask"));
        f.insert("actor".into(), actor_ref.to_json());
        f.insert("actorSeq".into(), json!(seq));
        if let Some(h) = head {
            f.insert("instructionsHead".into(), json!(h));
        }
        self.record(ev("node-queued", Value::Object(f)));
    }

    fn pump_all(&mut self) {
        for id in self.actor_order.clone() {
            self.pump_actor(&id);
        }
    }

    fn pump_actor(&mut self, actor_id: &str) {
        if self.run_settled || self.active_asks >= self.caps.max_concurrency {
            return;
        }
        let key = {
            let Some(a) = self.actors.get_mut(actor_id) else { return };
            if a.current.is_some() {
                return;
            }
            let Some(k) = a.live_queue.pop_front() else { return };
            a.current = Some(k.clone());
            k
        };
        self.active_asks += 1;
        self.dispatch(&key);
    }

    fn dispatch(&mut self, key: &str) {
        let Some(node) = self.live_nodes.get(key) else { return };
        let actor_id = node.actor.clone();
        let (instance, head, instructions, spec) = (node.instance.clone(), node.instructions_head.clone(), node.instructions.clone(), node.spec.clone());
        // ensure session
        let existing = self.actors[&actor_id].session.clone();
        let session = match existing {
            Some(s) => s,
            None => {
                let (aref, persona) = (self.actors[&actor_id].reference.clone(), self.actors[&actor_id].persona.clone());
                match self.driver.create_actor_session(&aref, &persona, None) {
                    Ok(s) => {
                        let resolved = self.journal.get_actor(&self.run_id, &aref.site_id, aref.ordinal).and_then(|a| a.resolved_model);
                        let name = self.actors[&actor_id].name.clone();
                        self.journal.put_actor(ActorRecord {
                            run_id: self.run_id.clone(),
                            site_id: aref.site_id.clone(),
                            ordinal: aref.ordinal,
                            name,
                            persona: Some(persona),
                            session_id: Some(s.id.clone()),
                            resolved_model: resolved,
                        });
                        self.actors.get_mut(&actor_id).unwrap().session = Some(s.clone());
                        s
                    }
                    Err(cause) => {
                        if self.run_settled || self.live_nodes.get(key).map(|n| n.settled).unwrap_or(true) {
                            return;
                        }
                        let t = cause.trim();
                        let t = if t.is_empty() { "unknown error".to_string() } else if t.encode_utf16().count() > 300 { format!("{}…", truncate_utf16(t, 300)) } else { t.to_string() };
                        self.settle_failed_key(key, WorkflowError::new(ErrorCode::DriverError, format!("Failed to create the subagent session: {t}")));
                        return;
                    }
                }
            }
        };
        if self.run_settled || self.live_nodes.get(key).map(|n| n.settled).unwrap_or(true) {
            return;
        }
        let actor = &self.actors[&actor_id];
        let mut f = Map::new();
        f.insert("instance".into(), instance.to_json());
        f.insert("kind".into(), json!("ask"));
        f.insert("actor".into(), actor.reference.to_json());
        if let Some(n) = &actor.name {
            f.insert("actorName".into(), json!(n));
        }
        if let Some(m) = &actor.persona.model {
            f.insert("actorPersonaModel".into(), json!(m));
        }
        if let Some(h) = head {
            f.insert("instructionsHead".into(), json!(h));
        }
        self.record(ev("node-dispatched", Value::Object(f)));
        self.live_nodes.get_mut(key).unwrap().dispatched = true;
        let msg = AskMessage { instructions, typed: spec.typed, schema: spec.schema };
        self.driver.start_ask(&session, &instance, &msg);
    }

    // ------------------------------------------------------------------ ask settlement

    fn node_record_for(&self, node: &AskNode, outcome: Result<&Value, &Value>) -> NodeRecord {
        let actor_ref = &self.actors[&node.actor].reference;
        let mut r = NodeRecord::new(&self.run_id, &node.instance, NodeKind::Ask, &node.hash, if outcome.is_ok() { NodeStatus::Completed } else { NodeStatus::Failed });
        r.actor_site_id = Some(actor_ref.site_id.clone());
        r.actor_ordinal = Some(actor_ref.ordinal);
        r.actor_seq = Some(node.actor_seq);
        // journal the instructions (world reads already journal their input; asks should too —
        // the o121 projection's data-edge taint reads them)
        r.input = Some(json!({"instructions": node.instructions}));
        match outcome {
            Ok(v) => r.result = Some(v.clone()),
            Err(e) => r.error = Some(e.clone()),
        }
        if let Some(s) = node.last_stats {
            r.stats = Some(self.journaled_stats(&node.instance, s));
        }
        r
    }
    fn journaled_stats(&self, instance: &InstanceRef, mut s: AskStats) -> AskStats {
        if self.prior_transcript_asks.contains(&instance.key()) {
            s.world_tool_calls = None;
        }
        s
    }

    fn settle_ok_key(&mut self, key: &str, artifact: Value) {
        let Some(node) = self.live_nodes.get_mut(key) else { return };
        if node.settled {
            return;
        }
        node.settled = true;
        let node = self.live_nodes.get(key).unwrap();
        let rec = self.node_record_for(node, Ok(&artifact));
        let (instance, ticket) = (node.instance.clone(), node.ticket);
        self.journal.put_node(rec);
        self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "ok"})));
        self.finish_live_node(key);
        self.resolve(ticket, artifact);
    }

    fn settle_failed_key(&mut self, key: &str, error: WorkflowError) {
        let Some(node) = self.live_nodes.get_mut(key) else { return };
        if node.settled {
            return;
        }
        node.settled = true;
        let node = self.live_nodes.get(key).unwrap();
        let ej = error.to_json();
        let rec = self.node_record_for(node, Err(&ej));
        let (instance, ticket) = (node.instance.clone(), node.ticket);
        self.journal.put_node(rec);
        self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "failed", "error": ej})));
        self.finish_live_node(key);
        self.reject(ticket, error);
    }

    fn finish_live_node(&mut self, key: &str) {
        let Some(node) = self.live_nodes.remove(key) else { return };
        if let Some(a) = self.actors.get_mut(&node.actor) {
            if a.current.as_deref() == Some(key) {
                a.current = None;
                self.active_asks = self.active_asks.saturating_sub(1);
            }
        }
        self.pump_all();
    }

    // ------------------------------------------------------------------ replay releases

    fn hold_release(&mut self, rel: Release) {
        let instance = match &rel {
            Release::CachedAsk { instance, .. } | Release::CachedWorld { instance, .. } => instance.clone(),
        };
        if let Some(now) = self.replay.hold(&instance, rel) {
            self.run_release(now);
        }
    }

    fn run_release(&mut self, rel: Release) {
        match rel {
            Release::CachedAsk { instance, recorded, ticket, facts } => {
                let mut f = Map::new();
                f.insert("instance".into(), instance.to_json());
                if recorded.status == NodeStatus::Completed {
                    f.insert("outcome".into(), json!("ok"));
                    f.insert("cached".into(), json!(true));
                    merge(&mut f, facts);
                    self.record(ev("node-settled", Value::Object(f)));
                    self.resolve(ticket, recorded.result.unwrap_or(Value::Null));
                } else {
                    let err = recorded.error.clone().unwrap_or(Value::Null);
                    f.insert("outcome".into(), json!("failed"));
                    f.insert("cached".into(), json!(true));
                    f.insert("error".into(), err.clone());
                    merge(&mut f, facts);
                    self.record(ev("node-settled", Value::Object(f)));
                    self.reject(ticket, WorkflowError::from_json(&err));
                }
            }
            Release::CachedWorld { instance, recorded, ticket } => {
                if recorded.status == NodeStatus::Completed {
                    self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "ok", "cached": true})));
                    self.resolve(ticket, recorded.result.unwrap_or(Value::Null));
                } else {
                    let err = recorded.error.clone().unwrap_or(Value::Null);
                    self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "failed", "cached": true, "error": err})));
                    self.reject(ticket, WorkflowError::from_json(&err));
                }
            }
        }
    }

    // ------------------------------------------------------------------ world reads

    pub fn world_read(&mut self, site_id: &str, op: &str, args: Vec<Value>) -> Ticket {
        let ticket = self.new_ticket();
        if self.run_settled {
            let e = self.run_error();
            self.reject(ticket, e);
            return ticket;
        }
        let ordinal = self.next_ordinal(site_id);
        let instance = InstanceRef::new(site_id, ordinal);
        let hash = input_hash(&json!({"op": op, "args": args}));
        let input = bound_world_read_input(op, &args);
        if let Some(recorded) = self.journal.get_node(&self.run_id, site_id, ordinal, true) {
            if recorded.input_hash != hash {
                let err = hash_mismatch(&instance, &recorded.input_hash, &hash);
                self.fail_run(err.clone());
                self.reject(ticket, err);
                return ticket;
            }
            if recorded.status != NodeStatus::Running {
                self.hold_release(Release::CachedWorld { instance, recorded, ticket });
                return ticket;
            }
        }
        let kind = if op == "run" { NodeKind::WorldRun } else { NodeKind::WorldRead };
        let mut rec = NodeRecord::new(&self.run_id, &instance, kind, &hash, NodeStatus::Running);
        rec.input = Some(input.clone());
        self.journal.put_node(rec);
        self.record(ev("node-queued", json!({"instance": instance.to_json(), "kind": kind.as_str()})));
        self.record(ev("node-dispatched", json!({"instance": instance.to_json()})));
        self.pending_world.insert(instance.key(), PendingWorld { ticket, kind, hash, input, op: op.to_string(), args: args.clone() });
        self.driver.start_world_read(&instance, op, &args);
        ticket
    }

    /// Driver callback: a world read finished.
    pub fn world_read_done(&mut self, instance: &InstanceRef, outcome: WorldOutcome) {
        let Some(p) = self.pending_world.remove(&instance.key()) else { return };
        if self.run_settled {
            let e = self.run_error();
            self.reject(p.ticket, e);
            return;
        }
        let mut rec = NodeRecord::new(&self.run_id, instance, p.kind, &p.hash, NodeStatus::Completed);
        rec.input = Some(p.input.clone());
        match outcome {
            WorldOutcome::Ok(v) => {
                rec.result = Some(v.clone());
                self.journal.put_node(rec);
                self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "ok"})));
                self.resolve(p.ticket, v);
            }
            other => {
                let err = match other {
                    WorldOutcome::Err(e) => e,
                    WorldOutcome::Failed(_) => WorkflowError::new(ErrorCode::DriverError, format!("World read failed: {} {}.", p.op, canonical_json(&Value::Array(p.args.clone())))),
                    WorldOutcome::Ok(_) => unreachable!(),
                };
                rec.status = NodeStatus::Failed;
                rec.error = Some(err.to_json());
                self.journal.put_node(rec);
                self.record(ev("node-settled", json!({"instance": instance.to_json(), "outcome": "failed", "error": err.to_json()})));
                self.reject(p.ticket, err);
            }
        }
    }

    // ------------------------------------------------------------------ report

    /// `report(item, tag?)`: fire-and-forget; caps and replay dedupe as in the reference.
    pub fn report(&mut self, site_id: &str, item: &Value, artifact_id: Option<&str>) {
        if self.run_settled {
            return;
        }
        let ordinal = self.next_ordinal(site_id);
        let instance = InstanceRef::new(site_id, ordinal);
        let serialized = serde_json::to_string(item).unwrap_or_default();
        let hash = input_hash(item);
        if let Some(recorded) = self.journal.get_node(&self.run_id, site_id, ordinal, false) {
            if recorded.input_hash != hash {
                let e = hash_mismatch(&instance, &recorded.input_hash, &hash);
                self.fail_run(e);
            }
            return;
        }
        if let Some(id) = artifact_id {
            self.fail_run(WorkflowError::new(
                ErrorCode::ArtifactUndeclared,
                format!(
                    "report() tag \"{id}\" is not a declared preset artifact (at {}). Declare it once at the top of the script, e.g. artifact.chart(\"{id}\", …), before tagging reports with it. Declared presets: (none).",
                    instance.key()
                ),
            ));
            return;
        }
        let bytes = serialized.len();
        if bytes > REPORT_MAX_ITEM_BYTES {
            self.fail_run(WorkflowError::new(
                ErrorCode::ReportCapExceeded,
                format!("report() item at {} is {bytes} bytes, over the {REPORT_MAX_ITEM_BYTES}-byte limit. Report a summary instead.", instance.key()),
            ));
            return;
        }
        if self.report_count >= REPORT_MAX_ITEMS_PER_RUN {
            self.fail_run(WorkflowError::new(
                ErrorCode::ReportCapExceeded,
                format!("This run already reported {REPORT_MAX_ITEMS_PER_RUN} items, the maximum. Report findings, not chatter."),
            ));
            return;
        }
        if self.report_bytes + bytes > REPORT_MAX_BYTES_PER_RUN {
            self.fail_run(WorkflowError::new(
                ErrorCode::ReportCapExceeded,
                format!(
                    "report() item at {} would take this run's reports to {} bytes, over the {REPORT_MAX_BYTES_PER_RUN}-byte limit per run. Report summaries, and publish large results with artifact.file.",
                    instance.key(),
                    self.report_bytes + bytes
                ),
            ));
            return;
        }
        self.report_count += 1;
        self.report_bytes += bytes;
        let mut rec = NodeRecord::new(&self.run_id, &instance, NodeKind::Report, &hash, NodeStatus::Completed);
        rec.result = Some(item.clone());
        self.journal.put_node(rec);
        self.record(ev("report", json!({"instance": instance.to_json(), "item": item})));
    }

    // ------------------------------------------------------------------ driver callbacks

    pub fn ask_submit_attempted(&mut self, instance: &InstanceRef, payload: &Value) {
        let key = instance.key();
        let Some(node) = self.live_nodes.get(&key) else { return };
        if node.settled || !node.spec.typed {
            return;
        }
        let schema = node.spec.schema.clone().unwrap_or(Value::Null);
        let (value, violations) = self.normalize_submit(&schema, payload);
        if violations.is_empty() {
            self.driver.respond_to_submit(instance, &SubmitVerdict::Accept);
            self.settle_ok_key(&key, value);
            return;
        }
        let node = self.live_nodes.get_mut(&key).unwrap();
        if node.repairs_remaining > 0 {
            node.repairs_remaining -= 1;
            let attempt = REPAIR_ATTEMPTS - node.repairs_remaining;
            self.driver.respond_to_submit(instance, &SubmitVerdict::Reject(violations.clone()));
            self.record(ev(
                "node-repairing",
                json!({"instance": instance.to_json(), "attempt": attempt, "violations": violations.iter().map(Violation::to_json).collect::<Vec<_>>()}),
            ));
            return;
        }
        self.driver.cancel_ask(instance);
        self.settle_failed_key(
            &key,
            WorkflowError::new(ErrorCode::ValidationFailed, "submit_result failed schema validation repeatedly and the repair budget is exhausted.").with_violations(violations),
        );
    }

    fn normalize_submit(&self, schema: &Value, payload: &Value) -> (Value, Vec<Violation>) {
        let direct = (self.validate)(schema, payload);
        if direct.is_empty() {
            return (payload.clone(), vec![]);
        }
        if let Value::String(s) = payload {
            if let Ok(parsed) = serde_json::from_str::<Value>(s) {
                let after = (self.validate)(schema, &parsed);
                return (parsed, after);
            }
        }
        (payload.clone(), direct)
    }

    pub fn ask_turn_ended(&mut self, instance: &InstanceRef, final_text: &str) {
        let key = instance.key();
        let Some(node) = self.live_nodes.get_mut(&key) else { return };
        if node.settled {
            return;
        }
        if !node.spec.typed {
            self.settle_ok_key(&key, Value::String(final_text.to_string()));
            return;
        }
        if node.nudges_remaining > 0 {
            node.nudges_remaining -= 1;
            self.driver.respond_to_submit(instance, &SubmitVerdict::Nudge);
            self.record(ev("node-nudged", json!({"instance": instance.to_json()})));
            return;
        }
        self.driver.cancel_ask(instance);
        self.settle_failed_key(
            &key,
            WorkflowError::new(ErrorCode::ResultNotSubmitted, "The typed ask ended without a submit_result call, so there is no result.").with_final_text(final_text),
        );
    }

    pub fn ask_progress(&mut self, instance: &InstanceRef, progress: Value) {
        if self.run_settled {
            return;
        }
        let mut f = Map::new();
        f.insert("instance".into(), instance.to_json());
        if let Value::Object(p) = progress {
            merge(&mut f, Value::Object(p));
        }
        self.record(ev("node-progress", Value::Object(f)));
    }

    pub fn ask_stats(&mut self, instance: &InstanceRef, stats: AskStats) {
        let key = instance.key();
        if let Some(n) = self.live_nodes.get_mut(&key) {
            n.last_stats = Some(stats);
        } else if let Some(mut rec) = self.journal.get_node(&self.run_id, &instance.site_id, instance.ordinal, true) {
            rec.stats = Some(self.journaled_stats(instance, stats));
            self.journal.put_node(rec);
        }
        self.spent_tokens += stats.tokens;
        self.journal.update_run_usage(&self.run_id, self.spent_tokens);
        if self.run_settled {
            return;
        }
        let t = self.spent_tokens;
        self.record(ev("usage-updated", json!({"spentTokens": t})));
    }

    pub fn ask_failed(&mut self, instance: &InstanceRef, error: WorkflowError) {
        let key = instance.key();
        if self.live_nodes.get(&key).map(|n| !n.settled).unwrap_or(false) {
            self.settle_failed_key(&key, error);
        }
    }

    pub fn ask_waiting(&mut self, instance: &InstanceRef, info: Value) {
        if self.run_settled || !self.is_live(instance) {
            return;
        }
        let mut f = Map::new();
        f.insert("instance".into(), instance.to_json());
        merge(&mut f, info);
        self.record(ev("node-waiting", Value::Object(f)));
    }
    pub fn ask_executing(&mut self, instance: &InstanceRef) {
        if self.run_settled || !self.is_live(instance) {
            return;
        }
        self.record(ev("node-executing", json!({"instance": instance.to_json()})));
    }
    pub fn concurrency_changed(&mut self, change: Value) {
        if self.run_settled {
            return;
        }
        self.record(ev("concurrency-changed", change));
    }
    pub fn run_stalled(&mut self, info: Value) {
        if self.run_settled {
            return;
        }
        self.record(ev("run-stalled", info));
    }

    /// `stopRun(ProviderStop)`: enrich the details with the stopping subagent's birth phase, then stop.
    pub fn stop_run(&mut self, mut error: WorkflowError) {
        if let Some(Value::Object(d)) = error.provider_stop.as_mut() {
            if !d.contains_key("phase") {
                if let Some(p) = d.get("subagent").and_then(Value::as_str).and_then(|s| self.instance_phases.get(s)) {
                    d.insert("phase".into(), json!(p));
                }
            }
        }
        self.stop(StopReason::Provider, Some(error), None);
    }

    /// Retune the cap of a live run; false when settled, non-finite or unchanged.
    pub fn set_max_concurrency(&mut self, n: f64) -> bool {
        if self.run_settled || !n.is_finite() {
            return false;
        }
        let previous = self.caps;
        let next = n.floor().max(1.0) as u32;
        if next == previous.max_concurrency {
            return false;
        }
        let caps = Caps { max_concurrency: next };
        self.caps = caps;
        self.journal.update_run_caps(&self.run_id, caps);
        self.record(ev("run-caps-changed", json!({"runId": self.run_id, "caps": caps.to_json(), "previous": previous.to_json()})));
        if next > previous.max_concurrency {
            self.pump_all();
        }
        true
    }

    // ------------------------------------------------------------------ settlement

    pub fn complete(&mut self, artifact: Value) {
        if self.run_settled {
            return;
        }
        self.mark_settled(None);
        self.abort_in_flight(WorkflowError::new(ErrorCode::Cancelled, "Run completed; in-flight subagent tasks were abandoned."), true);
        self.finish_run(RunStatus::Completed, RunSettlementRecord { result: Some(artifact.clone()), ..Default::default() });
        self.settlement = Some(RunSettlement::Completed { artifact });
    }

    pub fn stop(&mut self, reason: StopReason, error: Option<WorkflowError>, superseded_by: Option<String>) {
        if self.run_settled {
            return;
        }
        self.mark_settled(None);
        self.abort_in_flight(WorkflowError::new(ErrorCode::Cancelled, "Run stopped."), true);
        self.finish_run(
            RunStatus::Stopped,
            RunSettlementRecord { stop_reason: Some(reason), superseded_by: superseded_by.clone(), failure: error.as_ref().map(WorkflowError::to_json), result: None },
        );
        self.settlement = Some(RunSettlement::Stopped { reason, superseded_by, error });
    }

    pub fn fail(&mut self, error: WorkflowError) {
        self.fail_run(error);
    }

    fn fail_run(&mut self, error: WorkflowError) {
        if self.run_settled {
            return;
        }
        self.mark_settled(Some(error.clone()));
        self.abort_in_flight(error.clone(), false);
        self.finish_run(RunStatus::Errored, RunSettlementRecord { failure: Some(error.to_json()), ..Default::default() });
        self.settlement = Some(RunSettlement::Errored { error });
    }

    fn mark_settled(&mut self, failure: Option<WorkflowError>) {
        self.run_settled = true;
        if failure.is_some() {
            self.run_failure = failure;
        }
        for rel in self.replay.open() {
            self.run_release(rel);
        }
    }

    fn abort_in_flight(&mut self, error: WorkflowError, emit_cancelled: bool) {
        let keys: Vec<String> = self.live_nodes.keys().cloned().collect();
        let mut order: Vec<(String, AskNodeView)> = keys
            .into_iter()
            .filter_map(|k| self.live_nodes.get(&k).filter(|n| !n.settled).map(|n| (k, AskNodeView { instance: n.instance.clone(), dispatched: n.dispatched, ticket: n.ticket })))
            .collect();
        order.sort_by_key(|(_, v)| v.ticket);
        for (k, v) in order {
            if let Some(n) = self.live_nodes.get_mut(&k) {
                n.settled = true;
            }
            if v.dispatched {
                self.driver.cancel_ask(&v.instance);
            }
            if emit_cancelled {
                self.record(ev("node-settled", json!({"instance": v.instance.to_json(), "outcome": "cancelled"})));
            }
            self.reject(v.ticket, error.clone());
        }
        self.live_nodes.clear();
        self.active_asks = 0;
        // Tickets that never reached a driver (queued behind the FIFO or a world read in flight)
        // are rejected too, so a host awaiting them terminates.
        let mut stranded: Vec<Ticket> = vec![];
        for a in self.actors.values_mut() {
            stranded.extend(a.pending_live.drain(..).map(|p| p.ticket));
            for (_, p) in a.pending_recorded.drain() {
                match p {
                    PendingRecorded::Live { ticket, .. } => stranded.push(ticket),
                    PendingRecorded::Cached(_) => {}
                }
            }
        }
        stranded.extend(self.pending_world.drain().map(|(_, p)| p.ticket));
        stranded.extend(self.holes.drain_parked());
        stranded.sort_unstable();
        for t in stranded {
            self.reject(t, error.clone());
        }
    }

    fn finish_run(&mut self, status: RunStatus, s: RunSettlementRecord) {
        self.journal.update_run_status(&self.run_id, status, Some(s.clone()));
        let mut f = Map::new();
        f.insert("status".into(), json!(status.as_str()));
        if let Some(r) = s.stop_reason {
            f.insert("stopReason".into(), json!(r.as_str()));
        }
        if let Some(b) = &s.superseded_by {
            f.insert("supersededBy".into(), json!(b));
        }
        if let Some(e) = &s.failure {
            f.insert("error".into(), e.clone());
        }
        self.record(ev("run-settled", Value::Object(f)));
        self.driver.dispose();
    }

    // ------------------------------------------------------------------ holes

    /// Test / host seam: the clock behind `since` and `filledAt` (epoch ms).
    /// Analysis recording only: fail a live ask outright (the deny stub policy; the real drivers
    /// use the typed callbacks above). No-op for an unknown or settled instance.
    pub fn fail_node(&mut self, instance: &InstanceRef, error: WorkflowError) {
        let key = instance.key();
        if self.live_nodes.get(&key).map(|n| !n.settled).unwrap_or(false) {
            self.settle_failed_key(&key, error);
        }
    }

    /// Analysis recording only: resolve every branch parked on an open hole with a stub value
    /// WITHOUT recording a fill, so the hole stays open in the projected graph and the script can
    /// continue past it. Returns the stubbed site ids.
    pub fn stub_open_holes(&mut self) -> Vec<String> {
        let sites: Vec<String> = self.holes.open().into_iter().map(|h| h.site_id).collect();
        for s in &sites {
            for t in self.holes.stub_release(s) {
                // A real fill answers {code}; the analysis stub fills with a value-shaped hole.
                self.resolve(t, json!({"code": "() => undefined"}));
            }
        }
        sites
    }

    pub fn set_clock(&mut self, f: impl Fn() -> i64 + Send + 'static) {
        self.clock = Box::new(f);
    }

    /// Boundary A `hole`: mint the site's next ordinal (stamping the birth phase), park the branch,
    /// then record `hole-reached`. Parking comes first so a synchronous fill from an `emit` listener
    /// finds the branch. The ticket resolves with `{"code": <text>}` when the hole is filled. A site
    /// already filled in this life answers at once from memory: no park, no event.
    pub fn hole(&mut self, site_id: &str, name: &str, prompt: Option<&str>) -> Ticket {
        let ticket = self.new_ticket();
        if self.run_settled {
            let e = self.run_error();
            self.reject(ticket, e);
            return ticket;
        }
        let ordinal = self.next_ordinal(site_id);
        if let Some(code) = self.holes.remembered(site_id).map(str::to_string) {
            self.resolve(ticket, json!({"code": code}));
            return ticket;
        }
        let instance = InstanceRef::new(site_id, ordinal);
        let since = (self.clock)();
        self.holes.park(Parked { instance: instance.clone(), name: name.to_string(), since, ticket });
        let mut f = Map::new();
        f.insert("instance".into(), instance.to_json());
        f.insert("name".into(), json!(name));
        if let Some(p) = prompt {
            f.insert("prompt".into(), json!(bound_hole_prompt(p)));
        }
        self.record(ev("hole-reached", Value::Object(f)));
        ticket
    }

    /// Fill a hole in one synchronous step: swap the ask-spec and site-phase tables for the effective
    /// script's, write the script (text and hash together), record `hole-filled`, remember the code,
    /// and resolve every branch parked on the site. `NotWaiting` / `Settled` write and emit nothing.
    pub fn fill_hole(&mut self, fill: HoleFill) -> FillHoleResult {
        if self.run_settled {
            return FillHoleResult::Settled;
        }
        if !self.holes.is_waiting_or_filled(&fill.site_id) {
            return FillHoleResult::NotWaiting;
        }
        self.ask_specs = fill.ask_specs;
        self.site_phases = fill.site_phases;
        self.journal.update_run_script(&self.run_id, &fill.script_text, &fill.script_hash);
        let filled_at = (self.clock)();
        let mut f = Map::new();
        f.insert("siteId".into(), json!(fill.site_id));
        f.insert("filledAt".into(), json!(filled_at));
        if let Some(b) = &fill.filled_by {
            f.insert("filledBy".into(), json!(b));
        }
        f.insert("phaseNames".into(), json!(fill.phase_names));
        if let Some(h) = &fill.holes {
            f.insert("holes".into(), json!(h));
        }
        if let Some(p) = &fill.script_path {
            f.insert("scriptPath".into(), json!(p));
        }
        self.record(ev("hole-filled", Value::Object(f)));
        for t in self.holes.release(&fill.site_id, &fill.code, filled_at, fill.filled_by) {
            self.resolve(t, json!({"code": fill.code}));
        }
        FillHoleResult::Ok
    }

    pub fn open_holes(&self) -> Vec<OpenHole> {
        self.holes.open()
    }
    pub fn filled_holes(&self) -> Vec<FilledHole> {
        self.holes.filled_list()
    }

    /// `holes` of the run snapshot: projected from the journaled `hole-reached` / `hole-filled`
    /// events plus the engine's parked set, so after a process death an unfilled hole is not reported
    /// waiting. `types` / `meta` come from the script scan (see `hole::project_holes`).
    pub fn hole_entries(&self, types: &HashMap<String, String>, meta: &HashMap<String, crate::hole::HoleMeta>) -> Vec<crate::hole::HoleEntry> {
        hole_entries_from(self.journal.as_ref(), &self.run_id, &self.holes, types, meta)
    }

    /// Rows of a kind, for hosts that render run detail.
    pub fn nodes(&self, kinds: &[NodeKind], with_result: bool) -> Vec<NodeRecord> {
        self.journal.list_nodes(&self.run_id, &ListNodes::kinds(kinds, with_result))
    }
}

struct AskNodeView {
    instance: InstanceRef,
    dispatched: bool,
    ticket: Ticket,
}

fn merge(m: &mut Map<String, Value>, v: Value) {
    if let Value::Object(o) = v {
        for (k, x) in o {
            m.insert(k, x);
        }
    }
}

fn rec_is_fresh(e: &Engine, _launch: &Option<Value>) -> bool {
    // `run-launched` is emitted once, right after the first `run-started`: a fresh run has no
    // journaled work and no earlier events.
    e.journal.list_events(&e.run_id, &crate::journal::ListEvents::all()).len() == 1
}

/// Project `holes` from a journal's events and a registry's parked set.
pub fn hole_entries_from(journal: &dyn Journal, run_id: &str, reg: &HoleRegistry, types: &HashMap<String, String>, meta: &HashMap<String, crate::hole::HoleMeta>) -> Vec<crate::hole::HoleEntry> {
    use crate::hole::HoleEvent;
    let mut events: Vec<HoleEvent> = vec![];
    for s in journal.list_events(run_id, &crate::journal::ListEvents::all()) {
        let at = s.time_created.unwrap_or(0).max(0) as u64;
        match ev_type(&s.event) {
            "hole-reached" => {
                let (Some(i), Some(n)) = (s.event.get("instance").and_then(InstanceRef::from_json), s.event.get("name").and_then(Value::as_str)) else { continue };
                events.push(HoleEvent::Reached { site_id: i.site_id, name: n.to_string(), at });
            }
            "hole-filled" => {
                let Some(id) = s.event.get("siteId").and_then(Value::as_str) else { continue };
                let filled_at = s.event.get("filledAt").and_then(Value::as_u64).unwrap_or(at);
                let by = s.event.get("filledBy").and_then(Value::as_str).map(str::to_string);
                events.push(HoleEvent::Filled { site_id: id.to_string(), filled_at, filled_by: by });
            }
            _ => {}
        }
    }
    let parked: std::collections::HashSet<String> = reg.open().into_iter().map(|h| h.site_id).collect();
    crate::hole::project_holes(&events, &parked, types, meta)
}
