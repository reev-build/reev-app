//! The workflow actors' [`Driver`] (cargo feature `quickjs`, built over [`crate::host::RunLink`]).
//!
//! Contract (settled with the engine lane):
//! * `create_actor_session` = ONE persistent child session per actor, a child of the run's parent session
//!   (depth 1), honoring the persona's system prompt / model pin and the `seed` transcript (amend carry).
//!   Not the subagent runner: no per-ask child, no child-slot cap.
//! * `start_ask` = one turn on that child with `message.instructions` passed through untouched; the turn
//!   ending is the outcome signal. The engine guarantees one in-flight `start_ask` per actor (FIFO).
//! * Outcomes are delivered from a worker thread through `RunLink::with_engine` + `wake`, never inside a
//!   Driver call: untyped, turn end -> `ask_turn_ended(instance, final_text)`; typed, the model's
//!   `submit_result` -> `ask_submit_attempted(instance, payload)` and the engine's verdict comes back through
//!   `respond_to_submit` (Accept / Reject / Nudge) to the blocked tool call; a turn that ends with no submit
//!   -> `ask_turn_ended`. Failure -> `ask_failed`; a permanent provider error -> `stop_run(ProviderStop)` with
//!   `subagent` = the instance key. Stats are PER-CALL increments (the engine accumulates).
//! * `cancel_ask` stops the child's turn and clears its queue; nothing is delivered back.
//! * World reads run on a worker through [`WorldReader`] and land via `world_read_done`.
//!
//! `submit_result` / `escalate` run over the engine lane's [`SubmitBridge`] / [`EscalateBridge`]
//! (`ports.rs`), owned per run by [`ActorPorts`]: the driver feeds them `ask_started`, `on_verdict` (from
//! `respond_to_submit`) and `ask_cancelled` / `ask_finished`; the actor's tool calls reach them through
//! `ActorPorts::submit_respond` / `escalate` (the tools crate wraps those as per-session ports). A typed ask
//! the engine already accepted is not also reported with `ask_turn_ended`.
//!
//! The session machinery sits behind [`ActorTurns`] (the app implements it over the agent engine's
//! `create_session_ex` / `run_actor_turn` / `stop`), so this module has no dependency on the agent core.

use crate::engine::{Driver, WorldOutcome};
use crate::ports::{EscalateBridge, EscalateOutcome, PortSubmitVerdict, ResolveOutcome, SubmitBridge};
use crate::errors::{ErrorCode, WorkflowError};
use crate::host::RunLink;
use crate::types::{ActorRef, AskMessage, AskStats, InstanceRef, Persona, SessionRef, SubmitVerdict};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How a turn ended.
#[derive(Debug, Clone, PartialEq)]
pub enum TurnEnd {
    /// The turn ran to its natural end.
    Ended,
    /// Stopped by cancel/stop: nothing is delivered to the engine.
    Interrupted,
    /// The turn failed; delivered as `ask_failed`.
    Failed(WorkflowError),
    /// A permanent provider error (auth, quota, ...): stops the whole run.
    ProviderStop(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnOutcome {
    /// The raw last assistant text of the turn.
    pub final_text: String,
    /// Per-call increments (not cumulative).
    pub stats: AskStats,
    pub end: TurnEnd,
}

pub struct TurnRequest {
    pub child_session_id: String,
    pub instance_key: String,
    /// `message.instructions`, untouched.
    pub instructions: String,
    pub typed: bool,
    pub schema: Option<Value>,
}

/// The session machinery the app provides.
pub trait ActorTurns: Send + Sync {
    /// Create the actor's persistent child session under `parent` (inheriting the parent's mode).
    fn create_child(&self, parent: &str, cwd: Option<&str>, persona: &Persona, seed: Option<&Value>) -> Result<String, String>;
    /// Send `req.instructions` to the child and block until the turn ends.
    fn run_turn(&self, req: &TurnRequest) -> TurnOutcome;
    /// `session/stop` with the queue cleared.
    fn stop(&self, child_session_id: &str);
    /// The run settled: stop the child and close its session (the transcript stays retrievable). Defaults to `stop`.
    fn close(&self, child_session_id: &str) {
        self.stop(child_session_id)
    }
}

/// World reads (`files.*`, `git.*`, `world.run`) executed for the run.
pub trait WorldReader: Send + Sync {
    fn read(&self, op: &str, args: &[Value]) -> WorldOutcome;
}

struct AskCtl {
    child: String,
    cancelled: Arc<AtomicBool>,
}

/// Process-level index of live runs' actor ports: how the global `submit_result` / `escalate` /
/// `ResolveWorkflowQuestion` tool ports find the run an actor session belongs to.
#[derive(Clone, Default)]
pub struct ActorRegistry {
    by_session: Arc<Mutex<HashMap<String, Arc<ActorPorts>>>>,
    by_run: Arc<Mutex<HashMap<String, Arc<ActorPorts>>>>,
}

impl ActorRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn for_session(&self, session_id: &str) -> Option<Arc<ActorPorts>> {
        lock(&self.by_session).get(session_id).cloned()
    }
    /// `submit_result` for the actor session `session_id`.
    pub fn submit_respond(&self, session_id: &str, payload: &Value) -> Result<PortSubmitVerdict, String> {
        match self.for_session(session_id) {
            Some(p) => p.submit_respond(session_id, payload),
            None => Err("this session is not a workflow actor".to_string()),
        }
    }
    pub fn escalate(&self, session_id: &str, question: &str, context: Option<&str>) -> Result<EscalateOutcome, String> {
        match self.for_session(session_id) {
            Some(p) => p.escalate(session_id, question, context),
            None => Err("this session is not a workflow actor".to_string()),
        }
    }
    /// Route an answer to whichever live run parked `qid`. `Refused` carries the most specific refusal.
    pub fn resolve_question(&self, qid: &str, answer: &str) -> ResolveOutcome {
        let runs: Vec<Arc<ActorPorts>> = lock(&self.by_run).values().cloned().collect();
        let mut refusal: Option<ResolveOutcome> = None;
        for p in runs {
            match p.resolve_question(qid, answer) {
                r @ ResolveOutcome::Resolved { .. } => return r,
                r @ ResolveOutcome::Refused { reason, .. } => {
                    if reason != "unknown_question" || refusal.is_none() {
                        refusal = Some(r);
                    }
                }
            }
        }
        refusal.unwrap_or_else(|| ResolveOutcome::Refused { reason: "run_not_in_flight", message: format!("No live workflow run is waiting on question {qid}.") })
    }
    pub fn pending_questions(&self) -> Vec<Value> {
        lock(&self.by_run).values().flat_map(|p| p.pending_questions()).collect()
    }
}

/// Journals a driver-raised event (`escalation-raised`) for the run.
pub type RecordFn = Arc<dyn Fn(Value) -> Result<(), String> + Send + Sync>;

struct ActorInfo {
    key: String,
    name: Option<String>,
}

/// The run's `submit_result` / `escalate` plumbing, shared between the [`ActorDriver`] and the actors' tools.
pub struct ActorPorts {
    link: RunLink,
    pub submit: SubmitBridge,
    pub escalate: EscalateBridge,
    actors: Mutex<HashMap<String, ActorInfo>>,
    record: RecordFn,
    registry: ActorRegistry,
}

impl ActorPorts {
    /// `record` journals `escalation-raised` (and must not lock the run's engine from the calling thread).
    pub fn new(link: RunLink, record: RecordFn, registry: ActorRegistry) -> Arc<Self> {
        let run_id = link.run_id().to_string();
        let me = Arc::new(Self { link, submit: SubmitBridge::new(), escalate: EscalateBridge::new(run_id.clone()), actors: Mutex::new(HashMap::new()), record, registry });
        lock(&me.registry.by_run).insert(run_id, me.clone());
        me
    }

    /// Drop the run (and its sessions) from the registry once it has settled.
    fn retire(&self) {
        lock(&self.registry.by_run).remove(self.link.run_id());
        let sessions: Vec<String> = lock(&self.actors).keys().cloned().collect();
        let mut by = lock(&self.registry.by_session);
        for s in sessions {
            by.remove(&s);
        }
    }

    pub fn run_id(&self) -> &str {
        self.link.run_id()
    }

    /// Whether `session_id` is one of this run's actor sessions.
    pub fn owns(&self, session_id: &str) -> bool {
        lock(&self.actors).contains_key(session_id)
    }

    /// The actor's `submit_result`: report to the engine and block for its verdict. The engine lock is held
    /// only for the synchronous report.
    pub fn submit_respond(&self, session_id: &str, payload: &Value) -> Result<PortSubmitVerdict, String> {
        let out = self.link.with_engine(|e| self.submit.respond(session_id, payload, e));
        self.link.wake();
        out.unwrap_or_else(|| Err("the workflow run is not live".to_string()))
    }

    /// The actor's `escalate`: parks until the main agent answers (no engine lock held while waiting).
    pub fn escalate(&self, session_id: &str, question: &str, context: Option<&str>) -> Result<EscalateOutcome, String> {
        let (key, name) = {
            let a = lock(&self.actors);
            let Some(i) = a.get(session_id) else {
                return Ok(EscalateOutcome::Refused { reason: "no_active_ask", message: crate::ports::ESCALATION_NO_ACTIVE_ASK.to_string() });
            };
            (i.key.clone(), i.name.clone())
        };
        let asked_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let rec = self.record.clone();
        self.escalate.escalate(session_id, &key, name.as_deref(), question, context, asked_at, &mut |ev| rec(ev))
    }

    /// `DynamicWorkflowRunPort.resolve_question` for this run.
    pub fn resolve_question(&self, qid: &str, answer: &str) -> ResolveOutcome {
        self.escalate.resolve(qid, answer)
    }

    pub fn pending_questions(&self) -> Vec<Value> {
        self.escalate.pending_questions()
    }
}

pub struct ActorDriver {
    link: RunLink,
    turns: Arc<dyn ActorTurns>,
    world: Arc<dyn WorldReader>,
    ports: Arc<ActorPorts>,
    children: HashMap<String, String>,
    asks: HashMap<String, AskCtl>,
}

impl ActorDriver {
    pub fn new(link: RunLink, turns: Arc<dyn ActorTurns>, world: Arc<dyn WorldReader>, ports: Arc<ActorPorts>) -> Self {
        Self { link, turns, world, ports, children: HashMap::new(), asks: HashMap::new() }
    }
}

impl Driver for ActorDriver {
    fn create_actor_session(&mut self, actor: &ActorRef, persona: &Persona, seed: Option<&Value>) -> Result<SessionRef, String> {
        let parent = self.link.parent_session_id().ok_or("the workflow run has no parent session")?.to_string();
        let id = self.turns.create_child(&parent, self.link.cwd(), persona, seed)?;
        self.children.insert(actor.key(), id.clone());
        lock(&self.ports.actors).insert(id.clone(), ActorInfo { key: actor.key(), name: persona.name.clone() });
        lock(&self.ports.registry.by_session).insert(id.clone(), self.ports.clone());
        Ok(SessionRef { id })
    }

    fn start_ask(&mut self, session: &SessionRef, instance: &InstanceRef, message: &AskMessage) {
        let key = instance.key();
        let cancelled = Arc::new(AtomicBool::new(false));
        self.asks.insert(key.clone(), AskCtl { child: session.id.clone(), cancelled: cancelled.clone() });
        self.ports.submit.ask_started(&session.id, instance, message.typed);
        self.ports.escalate.ask_started(&session.id);
        let req = TurnRequest {
            child_session_id: session.id.clone(),
            instance_key: key.clone(),
            instructions: message.instructions.clone(),
            typed: message.typed,
            schema: message.schema.clone(),
        };
        let (link, turns, ports, inst) = (self.link.clone(), self.turns.clone(), self.ports.clone(), instance.clone());
        let spawned = std::thread::Builder::new().name(format!("workflow-ask-{key}")).spawn(move || {
            let out = turns.run_turn(&req);
            ports.escalate.ask_finished(&req.child_session_id);
            if cancelled.load(Ordering::SeqCst) || out.end == TurnEnd::Interrupted {
                return;
            }
            let accepted = req.typed && ports.submit.was_accepted(&req.child_session_id);
            link.with_engine(|e| {
                e.ask_stats(&inst, out.stats);
                match out.end {
                    TurnEnd::Interrupted => {}
                    // an accepted submit_result already settled the ask: no turn-end report
                    TurnEnd::Ended if accepted => {}
                    TurnEnd::Ended => e.ask_turn_ended(&inst, &out.final_text),
                    TurnEnd::Failed(err) => e.ask_failed(&inst, err),
                    TurnEnd::ProviderStop(msg) => {
                        let mut err = WorkflowError::new(ErrorCode::ProviderStop, msg);
                        err.provider_stop = Some(json!({"subagent": inst.key()}));
                        e.stop_run(err);
                    }
                }
            });
            link.wake();
        });
        if spawned.is_err() {
            // no thread: fail the ask from a fresh short-lived path is impossible without one; the engine's
            // own stall handling surfaces it. Drop the control so a later cancel is a no-op.
            self.asks.remove(&instance.key());
        }
    }

    fn respond_to_submit(&mut self, instance: &InstanceRef, verdict: &SubmitVerdict) {
        if let Some(c) = self.asks.get(&instance.key()) {
            self.ports.submit.on_verdict(&c.child, instance, verdict);
        }
    }

    fn cancel_ask(&mut self, instance: &InstanceRef) {
        if let Some(c) = self.asks.remove(&instance.key()) {
            c.cancelled.store(true, Ordering::SeqCst);
            self.ports.submit.ask_cancelled(instance);
            self.ports.escalate.ask_finished(&c.child);
            self.turns.stop(&c.child);
        }
    }

    fn start_world_read(&mut self, instance: &InstanceRef, op: &str, args: &[Value]) {
        let (link, world, inst, op, args) = (self.link.clone(), self.world.clone(), instance.clone(), op.to_string(), args.to_vec());
        let _ = std::thread::Builder::new().name("workflow-world-read".into()).spawn(move || {
            let out = world.read(&op, &args);
            link.with_engine(|e| e.world_read_done(&inst, out));
            link.wake();
        });
    }

    fn emit(&mut self, _event: &Value) {}

    fn dispose(&mut self) {
        for child in self.children.values() {
            self.turns.close(child);
        }
        self.asks.clear();
        self.ports.retire();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::{EngineRegistry, HostConfig, RunHost, SubmitRequest, Wakers};
    use crate::journal::MemoryJournal;
    use crate::script::qjs::SandboxLimits;
    use std::time::Duration;

    struct Reg;
    impl EngineRegistry for Reg {
        fn register(&self, _: &str, _: Arc<Mutex<crate::engine::Engine>>, _: Option<&str>) {}
        fn unregister(&self, _: &str) {}
    }

    #[derive(Default)]
    struct Fake {
        ports: Mutex<Option<Arc<ActorPorts>>>,
        registry: Mutex<Option<ActorRegistry>>,
        escalate_on: Mutex<Option<String>>,
        created: Mutex<Vec<(String, String)>>,
        stopped: Mutex<Vec<String>>,
        turns: Mutex<Vec<String>>,
        /// instructions -> behavior
        provider_stop_on: Mutex<Option<String>>,
        block: Mutex<Option<Arc<(Mutex<bool>, std::sync::Condvar)>>>,
    }
    impl ActorTurns for Fake {
        fn create_child(&self, parent: &str, _cwd: Option<&str>, persona: &Persona, _seed: Option<&Value>) -> Result<String, String> {
            let id = format!("ses_child{}", lock(&self.created).len() + 1);
            lock(&self.created).push((parent.to_string(), persona.name.clone().unwrap_or_default()));
            Ok(id)
        }
        fn run_turn(&self, req: &TurnRequest) -> TurnOutcome {
            lock(&self.turns).push(req.instructions.clone());
            let gate = lock(&self.block).clone();
            if let Some(g) = gate {
                let mut open = lock(&g.0);
                while !*open {
                    open = g.1.wait(open).unwrap();
                }
            }
            let stats = AskStats { tokens: 7, tool_calls: 1, turns: 1, world_tool_calls: None };
            if lock(&self.provider_stop_on).as_deref() == Some(req.instructions.as_str()) {
                return TurnOutcome { final_text: String::new(), stats, end: TurnEnd::ProviderStop("quota exceeded".into()) };
            }
            if lock(&self.escalate_on).as_deref() == Some(req.instructions.as_str()) {
                let reg = lock(&self.registry).clone().unwrap();
                let out = reg.escalate(&req.child_session_id, "which store?", Some("tried both"));
                let text = match out {
                    Ok(EscalateOutcome::Answered { answer, qid }) => format!("{qid}: {answer}"),
                    other => format!("{other:?}"),
                };
                return TurnOutcome { final_text: text, stats, end: TurnEnd::Ended };
            }
            if req.typed {
                let ports = lock(&self.ports).clone().unwrap();
                let v = ports.submit_respond(&req.child_session_id, &json!({"ok": true}));
                return TurnOutcome { final_text: format!("verdict {v:?}"), stats, end: TurnEnd::Ended };
            }
            TurnOutcome { final_text: format!("answer to: {}", req.instructions), stats, end: TurnEnd::Ended }
        }
        fn stop(&self, child: &str) {
            lock(&self.stopped).push(child.to_string());
        }
    }

    struct World;
    impl WorldReader for World {
        fn read(&self, op: &str, args: &[Value]) -> WorldOutcome {
            WorldOutcome::Ok(json!([op, args]))
        }
    }

    fn submit(h: &Arc<RunHost>, script: &str) -> String {
        h.submit(SubmitRequest::from_json(&json!({"scriptText": script, "parentSessionId": "ses_parent", "cwd": "/w"})).unwrap()).unwrap()
    }

    /// Records settlements.
    #[derive(Default)]
    struct Rec(Mutex<Vec<Value>>);
    impl crate::host::RunRowSink for Rec {
        fn run_started(&self, _: &crate::host::RunStartedRow) {}
        fn run_delta(&self, _: &str, _: &Value) {}
        fn run_settled(&self, _: &str, s: &Value) {
            lock(&self.0).push(s.clone());
        }
    }

    fn host_rec(fake: Arc<Fake>) -> (Arc<RunHost>, Arc<Rec>) {
        let rec = Arc::new(Rec::default());
        let f2 = fake.clone();
        let h = RunHost::new(HostConfig {
            registry: Arc::new(Reg),
            sink: rec.clone(),
            wakers: Wakers::new(),
            driver_factory: Box::new(move |link| {
                let reg = ActorRegistry::new();
                *lock(&f2.registry) = Some(reg.clone());
                let ports = ActorPorts::new(link.clone(), Arc::new(|_| Ok(())), reg);
                *lock(&f2.ports) = Some(ports.clone());
                Box::new(ActorDriver::new(link.clone(), f2.clone(), Arc::new(World), ports))
            }),
            journal_factory: Box::new(|_| Box::new(MemoryJournal::new())),
            validate_factory: Box::new(|| Box::new(|_, _| vec![])),
            default_concurrency: 4,
            limits: SandboxLimits::default(),
            id_gen: None,
        });
        (h, rec)
    }

    #[test]
    fn untyped_ask_runs_one_child_turn_and_completes_with_the_final_text() {
        let fake = Arc::new(Fake::default());
        let (h, rec) = host_rec(fake.clone());
        let id = submit(&h, "const a = agent(\"poet\", {system: \"be brief\"});\nconst r1 = await a.ask(\"one\");\nconst r2 = await a.ask(\"two\");\nreturn [r1, r2];");
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["status"], "completed", "{s}");
        assert_eq!(s["artifact"], json!(["answer to: one", "answer to: two"]));
        assert_eq!(*lock(&fake.created), vec![("ses_parent".to_string(), "poet".to_string())], "one persistent child, parent = the run's parent session");
        assert_eq!(*lock(&fake.turns), vec!["one".to_string(), "two".to_string()]);
        assert_eq!(*lock(&fake.stopped), vec!["ses_child1".to_string()], "dispose releases the child once");
    }

    #[test]
    fn typed_ask_submit_result_round_trips_through_the_engine_verdict() {
        let fake = Arc::new(Fake::default());
        let (h, rec) = host_rec(fake.clone());
        let id = submit(&h, "interface R { ok: boolean }\nconst a = agent(\"x\");\nconst r = await a.ask<R>(\"give\");\nreturn r.ok;");
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["status"], "completed", "{s}");
        assert_eq!(s["artifact"], json!(true));
    }

    #[test]
    fn permanent_provider_error_stops_the_run_with_the_subagent_key() {
        let fake = Arc::new(Fake::default());
        *lock(&fake.provider_stop_on) = Some("boom".into());
        let (h, rec) = host_rec(fake.clone());
        let id = submit(&h, "const a = agent(\"x\");\nawait a.ask(\"boom\");\nreturn 1;");
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["status"], "stopped", "{s}");
        assert_eq!(s["stopReason"], "provider");
    }

    #[test]
    fn world_read_lands_through_world_read_done() {
        let fake = Arc::new(Fake::default());
        let (h, rec) = host_rec(fake);
        let id = submit(&h, "const f = await files.glob(\"*.rs\");\nreturn f;");
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["artifact"], json!(["glob", ["*.rs"]]), "{s}");
    }

    #[test]
    fn cancel_stops_the_child_turn_and_delivers_nothing_back() {
        let fake = Arc::new(Fake::default());
        let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
        *lock(&fake.block) = Some(gate.clone());
        let (h, rec) = host_rec(fake.clone());
        let id = submit(&h, "const a = agent(\"x\");\nawait a.ask(\"slow\");\nreturn 1;");
        let t = std::time::Instant::now();
        while lock(&fake.turns).is_empty() {
            assert!(t.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(h.cancel(&id, crate::types::StopReason::User));
        assert!(h.join(&id, Duration::from_secs(10)));
        // release the blocked turn: its outcome must be dropped
        *lock(&gate.0) = true;
        gate.1.notify_all();
        std::thread::sleep(Duration::from_millis(100));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["status"], "stopped");
        assert_eq!(lock(&rec.0).len(), 1);
        assert!(lock(&fake.stopped).contains(&"ses_child1".to_string()));
    }

    #[test]
    fn a_run_without_a_parent_session_fails_actor_creation() {
        let fake = Arc::new(Fake::default());
        let (h, rec) = host_rec(fake);
        let id = h.submit(SubmitRequest::from_json(&json!({"scriptText": "const a = agent(\"x\"); await a.ask(\"q\"); return 1;"})).unwrap()).unwrap();
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["status"], "errored", "{s}");
    }

    #[test]
    fn escalate_parks_until_the_main_agent_answers_through_the_registry() {
        let fake = Arc::new(Fake::default());
        *lock(&fake.escalate_on) = Some("ask me".into());
        let (h, rec) = host_rec(fake.clone());
        let id = submit(&h, "const a = agent(\"x\");\nconst r = await a.ask(\"ask me\");\nreturn r;");
        let t = std::time::Instant::now();
        let reg = loop {
            if let Some(r) = lock(&fake.registry).clone() {
                if !r.pending_questions().is_empty() {
                    break r;
                }
            }
            assert!(t.elapsed() < Duration::from_secs(10), "question never parked");
            std::thread::sleep(Duration::from_millis(5));
        };
        let q = reg.pending_questions()[0].clone();
        let qid = q["qid"].as_str().unwrap().to_string();
        assert!(matches!(reg.resolve_question("dwfq-nope-9", "x"), ResolveOutcome::Refused { .. }));
        assert!(matches!(reg.resolve_question(&qid, "use the cache"), ResolveOutcome::Resolved { .. }));
        assert!(h.join(&id, Duration::from_secs(10)));
        let s = lock(&rec.0)[0].clone();
        assert_eq!(s["artifact"], json!(format!("{qid}: use the cache")), "{s}");
        assert!(reg.pending_questions().is_empty());
        assert!(reg.for_session("ses_child1").is_none(), "retired with the run");
    }
}
