//! Run host (cargo feature `quickjs`): the crate-level runner for workflow runs.
//!
//! `RunHost::submit` compiles the script (`TsFrontEnd`), builds an [`Engine`] behind an
//! `Arc<Mutex<_>>`, registers it with the process's [`EngineRegistry`] (the tools crate's `LiveRuns`),
//! writes the `started` row through the [`RunRowSink`], and spawns one runner thread per run.
//!
//! Engine sharing: the engine is shared as `Arc<Mutex<Engine>>` (`ScriptDriver::new_shared`). The
//! `ScriptDriver` itself is `!Send` (QuickJS), so the runner thread constructs and owns it; every other
//! thread (fills, cancels, the integrator's driver delivering ask outcomes) reaches the engine through the
//! shared handle and then calls `wake`. Locks are held per call, never across `drive()`.
//!
//! Runner loop: `drive()`; `Settled` ends the run; `Parked` sleeps until something wakes it: a
//! delivered outcome (`RunLink::wake`), a committed fill (`Wakers::wake`, wired as `LiveRuns::with_on_filled`),
//! or a cancel. A woken runner calls `drive()` again, whose first step drains the engine's settled tickets
//! (this is how a fill's `{code}` reaches the parked hole branch).
//!
//! Cancel: `cancel` stops the engine synchronously from the caller's thread (`Engine::stop`, which
//! journals `stop_reason` and aborts in-flight asks), then wakes the runner, which exits.
//!
//! Not covered (documented): resuming a stopped run from its journal; the hole notification to the main
//! agent (the sink sees every engine event, including `hole-reached`, through `run_delta`); row shapes beyond
//! the opaque JSON below are the integrator's.

use crate::engine::{Driver, Engine, EngineConfig, ValidateFn};
use crate::errors::{ErrorCode, WorkflowError};
use crate::journal::Journal;
use crate::script::driver::{DriveOutcome, ScriptDriver};
use crate::script::qjs::SandboxLimits;
use crate::script::TsFrontEnd;
use crate::types::{ActorRef, AskMessage, Caps, InstanceRef, Persona, RunSettlement, SessionRef, StopReason, SubmitVerdict};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Where the process keeps the engines it hosts (the tools crate's `LiveRuns` implements this).
pub trait EngineRegistry: Send + Sync {
    /// `script_path` is the draft the run was launched from, when it had one.
    fn register(&self, run_id: &str, engine: Arc<Mutex<Engine>>, script_path: Option<&str>);
    fn unregister(&self, run_id: &str);
}

/// The `started` row of a run (the integrator backs the sink with the v4_workflow service).
#[derive(Debug, Clone)]
pub struct RunStartedRow {
    pub run_id: String,
    pub name: Option<String>,
    pub parent_session_id: Option<String>,
    pub tool_call_id: Option<String>,
    pub cwd: Option<String>,
    pub script_path: Option<String>,
    pub script_text: String,
    pub script_hash: String,
    pub args: Option<Value>,
    /// The `run-launched` fields (opaque JSON).
    pub launch: Value,
}

/// Row sink. Called from the submitting thread (`run_started`) and the runner thread (the rest).
///
/// WARNING: `run_delta` fires from `Engine::record` with the engine mutex HELD. Never call back into the engine
/// (`RunLink::with_engine`, `LiveRuns`, `host.cancel`, ...) from it, and do not block: take a copy and return.
/// `run_started` and `run_settled` are called outside the engine lock.
pub trait RunRowSink: Send + Sync {
    fn run_started(&self, row: &RunStartedRow);
    /// Every engine event (`hole-reached`, `ask-*`, `run-settled`, ...) in order, as emitted.
    fn run_delta(&self, run_id: &str, event: &Value);
    /// Once, after the run settles: `{"status": "completed"|"errored"|"stopped", ...}`.
    fn run_settled(&self, run_id: &str, settlement: &Value);
}

/// No-op sink.
pub struct NullSink;
impl RunRowSink for NullSink {
    fn run_started(&self, _: &RunStartedRow) {}
    fn run_delta(&self, _: &str, _: &Value) {}
    fn run_settled(&self, _: &str, _: &Value) {}
}

#[derive(Default)]
struct SigState {
    wake: bool,
    done: bool,
}

#[derive(Default)]
struct Signal {
    st: Mutex<SigState>,
    cv: Condvar,
}

impl Signal {
    fn wake(&self) {
        lock(&self.st).wake = true;
        self.cv.notify_all();
    }
    fn finish(&self) {
        lock(&self.st).done = true;
        self.cv.notify_all();
    }
    /// Block until woken (clears the flag).
    fn wait(&self) {
        let mut g = lock(&self.st);
        while !g.wake {
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
        g.wake = false;
    }
    fn wait_done(&self, timeout: std::time::Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        let mut g = lock(&self.st);
        while !g.done {
            let now = std::time::Instant::now();
            if now >= deadline {
                return false;
            }
            g = self.cv.wait_timeout(g, deadline - now).unwrap_or_else(|e| e.into_inner()).0;
        }
        true
    }
}

/// Run-id keyed wake handles. Create it first, wire `hook()` into `LiveRuns::with_on_filled`, and give the
/// same value to the host: a fill committed by `LiveRuns` then wakes the runner that owns the script.
#[derive(Clone, Default)]
pub struct Wakers {
    map: Arc<Mutex<HashMap<String, Arc<Signal>>>>,
}

impl Wakers {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn wake(&self, run_id: &str) {
        let s = lock(&self.map).get(run_id).cloned();
        if let Some(s) = s {
            s.wake();
        }
    }
    /// `|run_id| wake(run_id)` for `LiveRuns::with_on_filled`.
    pub fn hook(&self) -> impl Fn(&str) + Send + Sync + 'static {
        let me = self.clone();
        move |id| me.wake(id)
    }
}

/// Handed to the integrator's driver factory: how outcomes reach this run from other threads.
#[derive(Clone)]
pub struct RunLink {
    run_id: String,
    parent_session_id: Option<String>,
    cwd: Option<String>,
    engine: Arc<Mutex<Option<Arc<Mutex<Engine>>>>>,
    signal: Arc<Signal>,
}

impl RunLink {
    pub fn run_id(&self) -> &str {
        &self.run_id
    }
    /// The session that launched the run (parent of the actors' child sessions).
    pub fn parent_session_id(&self) -> Option<&str> {
        self.parent_session_id.as_deref()
    }
    pub fn cwd(&self) -> Option<&str> {
        self.cwd.as_deref()
    }
    /// Lock the run's engine (None until the host has built it). Use it to deliver
    /// `ask_submit_attempted` / `ask_turn_ended` / `world_read_done`, then call [`wake`](Self::wake).
    /// Never call this from inside a `Driver` callback: the engine is locked there.
    pub fn with_engine<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        let e = lock(&self.engine).clone()?;
        let mut g = lock(&e);
        Some(f(&mut g))
    }
    /// Tell the runner to drain settled tickets and drive again.
    pub fn wake(&self) {
        self.signal.wake();
    }
}

type DriverFactory = Box<dyn Fn(&RunLink) -> Box<dyn Driver> + Send + Sync>;
type JournalFactory = Box<dyn Fn(&str) -> Box<dyn Journal> + Send + Sync>;
type ValidateFactory = Box<dyn Fn() -> ValidateFn + Send + Sync>;
type IdGen = Box<dyn Fn() -> String + Send + Sync>;

pub struct HostConfig {
    pub registry: Arc<dyn EngineRegistry>,
    pub sink: Arc<dyn RunRowSink>,
    pub wakers: Wakers,
    pub driver_factory: DriverFactory,
    pub journal_factory: JournalFactory,
    pub validate_factory: ValidateFactory,
    /// `defaultConcurrency` of the submit port; also the cap when a request names none.
    pub default_concurrency: u32,
    pub limits: SandboxLimits,
    /// Run id generator; default `dwfrun-<time hex>-<n>`.
    pub id_gen: Option<IdGen>,
}

/// `DynamicWorkflowRunSubmitRequest` (the TS keys), as the tools crate passes it.
#[derive(Debug, Clone)]
pub struct SubmitRequest {
    pub script_text: String,
    pub cwd: Option<String>,
    pub name: Option<String>,
    pub args: Option<Value>,
    pub parent_session_id: Option<String>,
    pub tool_call_id: Option<String>,
    pub script_path: Option<String>,
    pub max_concurrency: Option<u32>,
    /// `phaseNames`, `phaseAlongside`, `subagentModel`, `modelBindings`, `trace`: carried verbatim into
    /// the `run-launched` event.
    pub launch_extra: Map<String, Value>,
}

impl SubmitRequest {
    pub fn from_json(v: &Value) -> Result<Self, String> {
        let o = v.as_object().ok_or("submit request must be an object")?;
        let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        let script_text = s("scriptText").ok_or("submit request has no scriptText")?;
        let mut extra = Map::new();
        for k in ["phaseNames", "phaseAlongside", "subagentModel", "modelBindings", "trace"] {
            if let Some(x) = o.get(k).filter(|x| !x.is_null()) {
                extra.insert(k.to_string(), x.clone());
            }
        }
        Ok(SubmitRequest {
            script_text,
            cwd: s("cwd"),
            name: s("name"),
            args: o.get("args").filter(|a| !a.is_null()).cloned(),
            parent_session_id: s("parentSessionId"),
            tool_call_id: s("toolCallId"),
            script_path: s("scriptPath"),
            max_concurrency: o.get("maxConcurrency").and_then(Value::as_f64).map(|n| n.floor().max(1.0) as u32),
            launch_extra: extra,
        })
    }
}

/// Forwards every `Driver` call and tees `emit` to the sink.
struct TeeDriver {
    inner: Box<dyn Driver>,
    sink: Arc<dyn RunRowSink>,
    run_id: String,
}

impl Driver for TeeDriver {
    fn create_actor_session(&mut self, actor: &ActorRef, persona: &Persona, seed: Option<&Value>) -> Result<SessionRef, String> {
        self.inner.create_actor_session(actor, persona, seed)
    }
    fn start_ask(&mut self, session: &SessionRef, instance: &InstanceRef, message: &AskMessage) {
        self.inner.start_ask(session, instance, message)
    }
    fn respond_to_submit(&mut self, instance: &InstanceRef, verdict: &SubmitVerdict) {
        self.inner.respond_to_submit(instance, verdict)
    }
    fn cancel_ask(&mut self, instance: &InstanceRef) {
        self.inner.cancel_ask(instance)
    }
    fn start_world_read(&mut self, instance: &InstanceRef, op: &str, args: &[Value]) {
        self.inner.start_world_read(instance, op, args)
    }
    fn emit(&mut self, event: &Value) {
        self.sink.run_delta(&self.run_id, event);
        self.inner.emit(event)
    }
    fn dispose(&mut self) {
        self.inner.dispose()
    }
}

struct Live {
    engine: Arc<Mutex<Engine>>,
    signal: Arc<Signal>,
}

pub struct RunHost {
    cfg: HostConfig,
    live: Arc<Mutex<HashMap<String, Live>>>,
    seq: AtomicU64,
}

fn settlement_json(s: &RunSettlement) -> Value {
    match s {
        RunSettlement::Completed { artifact } => json!({"status": "completed", "artifact": artifact}),
        RunSettlement::Errored { error } => json!({"status": "errored", "error": error.to_json()}),
        RunSettlement::Stopped { reason, superseded_by, error } => {
            let mut m = Map::new();
            m.insert("status".into(), json!("stopped"));
            m.insert("stopReason".into(), json!(reason.as_str()));
            if let Some(b) = superseded_by {
                m.insert("supersededBy".into(), json!(b));
            }
            if let Some(e) = error {
                m.insert("error".into(), e.to_json());
            }
            Value::Object(m)
        }
    }
}

impl RunHost {
    pub fn new(cfg: HostConfig) -> Arc<Self> {
        Arc::new(RunHost { cfg, live: Arc::new(Mutex::new(HashMap::new())), seq: AtomicU64::new(0) })
    }

    /// The journal for one run: its record and its events. This is the only way to read a run the host
    /// no longer holds live, which is what an amend has to do - a predecessor is usually stopped or
    /// finished by the time someone amends it.
    pub fn journal(&self, run_id: &str) -> Box<dyn Journal> {
        (self.cfg.journal_factory)(run_id)
    }

    /// Run `f` against a live run's engine, then wake the runner. `None` when the run is not live here:
    /// callers must read that as "not live", not as a failure (a settled run has no engine to change).
    pub fn with_engine<R>(&self, run_id: &str, f: impl FnOnce(&mut Engine) -> R) -> Option<R> {
        let (engine, signal) = {
            let live = lock(&self.live);
            let l = live.get(run_id)?;
            (l.engine.clone(), l.signal.clone())
        };
        let out = f(&mut lock(&engine));
        signal.wake();
        Some(out)
    }

    pub fn default_concurrency(&self) -> u32 {
        self.cfg.default_concurrency
    }

    fn next_id(&self) -> String {
        if let Some(g) = &self.cfg.id_gen {
            return g();
        }
        let n = self.seq.fetch_add(1, Ordering::Relaxed) + 1;
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        format!("dwfrun-{t:x}-{n}")
    }

    /// Compile, create the engine, register, write the `started` row and spawn the runner.
    /// Returns the run id. A compile diagnostic refuses the submit with its message.
    pub fn submit(self: &Arc<Self>, req: SubmitRequest) -> Result<String, String> {
        let run_id = self.next_id();
        self.start(run_id, req, None)
    }

    /// Resume an unsettled run from its journal (after an app restart): the same script replays, journaled sites
    /// settle from the journal and only the unfinished work reruns. Errors: no journal for `run_id`, an already
    /// settled run, a run that is live, or a changed script hash.
    pub fn resume(self: &Arc<Self>, run_id: &str) -> Result<String, String> {
        if lock(&self.live).contains_key(run_id) {
            return Err(format!("Run {run_id} is already live."));
        }
        let journal = (self.cfg.journal_factory)(run_id);
        let rec = journal.get_run(run_id).ok_or_else(|| format!("No journal for run {run_id}."))?;
        if rec.status.map(|s| s.is_terminal()).unwrap_or(false) {
            return Err(format!("Run {run_id} already settled."));
        }
        let script_text = rec.script_text.clone().ok_or_else(|| format!("Run {run_id} has no recorded script."))?;
        let req = SubmitRequest {
            script_text,
            cwd: rec.cwd.clone(),
            name: rec.name.clone(),
            args: rec.args.clone(),
            parent_session_id: rec.parent_session_id.clone(),
            tool_call_id: rec.tool_call_id.clone(),
            script_path: None,
            max_concurrency: rec.caps.map(|c| c.max_concurrency),
            launch_extra: Map::new(),
        };
        self.start(run_id.to_string(), req, Some(journal))
    }

    fn start(self: &Arc<Self>, run_id: String, req: SubmitRequest, resume_journal: Option<Box<dyn Journal>>) -> Result<String, String> {
        let (js, diags, hash, _bodies) = TsFrontEnd::compile_with_holes(&req.script_text);
        if let Some(d) = diags.first() {
            return Err(format!("Script does not compile: {}:{}: {}", d.line, d.column, d.message));
        }
        let js = js.ok_or("Script does not compile")?;
        let max_conc = req.max_concurrency.unwrap_or(self.cfg.default_concurrency).max(1);
        let mut cfg = EngineConfig::new(run_id.clone(), Caps { max_concurrency: max_conc }, (self.cfg.validate_factory)());
        cfg.script_text = Some(req.script_text.clone());
        cfg.script_hash = Some(hash.clone());
        cfg.args = req.args.clone();
        cfg.name = req.name.clone();
        cfg.parent_session_id = req.parent_session_id.clone();
        cfg.cwd = req.cwd.clone();
        cfg.tool_call_id = req.tool_call_id.clone();
        let mut launch = req.launch_extra.clone();
        launch.insert("maxConcurrency".into(), json!(max_conc));
        if let Some(p) = &req.script_path {
            launch.insert("scriptPath".into(), json!(p));
        }
        if let Some(n) = &req.name {
            launch.insert("name".into(), json!(n));
        }
        let launch = Value::Object(launch);
        cfg.launch = Some(launch.clone());

        let signal = Arc::new(Signal::default());
        let slot: Arc<Mutex<Option<Arc<Mutex<Engine>>>>> = Arc::new(Mutex::new(None));
        let link = RunLink { run_id: run_id.clone(), parent_session_id: req.parent_session_id.clone(), cwd: req.cwd.clone(), engine: slot.clone(), signal: signal.clone() };
        let driver = TeeDriver { inner: (self.cfg.driver_factory)(&link), sink: self.cfg.sink.clone(), run_id: run_id.clone() };
        let journal = match resume_journal {
            Some(j) => j,
            None => (self.cfg.journal_factory)(&run_id),
        };
        let engine = Engine::new(cfg, journal, Box::new(driver)).map_err(|e| e.to_string())?;
        let engine = Arc::new(Mutex::new(engine));
        *lock(&slot) = Some(engine.clone());

        lock(&self.cfg.wakers.map).insert(run_id.clone(), signal.clone());
        lock(&self.live).insert(run_id.clone(), Live { engine: engine.clone(), signal: signal.clone() });
        self.cfg.registry.register(&run_id, engine.clone(), req.script_path.as_deref());
        self.cfg.sink.run_started(&RunStartedRow {
            run_id: run_id.clone(),
            name: req.name.clone(),
            parent_session_id: req.parent_session_id.clone(),
            tool_call_id: req.tool_call_id.clone(),
            cwd: req.cwd.clone(),
            script_path: req.script_path.clone(),
            script_text: req.script_text.clone(),
            script_hash: hash,
            args: req.args.clone(),
            launch,
        });

        let host = self.clone();
        let rid = run_id.clone();
        let limits = self.cfg.limits;
        let args = req.args.clone();
        let spawned = std::thread::Builder::new().name(format!("workflow-run-{run_id}")).spawn(move || {
            host.runner(&rid, engine, signal, js, args, limits);
        });
        if let Err(e) = spawned {
            self.teardown(&run_id);
            return Err(format!("Could not start the workflow runner thread: {e}"));
        }
        Ok(run_id)
    }

    fn runner(&self, run_id: &str, engine: Arc<Mutex<Engine>>, signal: Arc<Signal>, js: String, args: Option<Value>, limits: SandboxLimits) {
        let eng2 = engine.clone();
        let body = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), WorkflowError> {
            let mut driver = ScriptDriver::new_shared(engine.clone(), js, limits)?;
            if let Some(a) = &args {
                driver.set_args(a);
            }
            loop {
                if lock(&engine).settlement().is_some() {
                    break;
                }
                match driver.drive()? {
                    DriveOutcome::Settled => break,
                    DriveOutcome::Parked => {
                        if lock(&engine).settlement().is_some() {
                            break;
                        }
                        signal.wait();
                    }
                }
            }
            Ok(())
        }));
        match body {
            Ok(Ok(())) => {}
            Ok(Err(e)) => lock(&eng2).fail(e),
            Err(_) => lock(&eng2).fail(WorkflowError::new(ErrorCode::DriverError, "Script error: the workflow runner panicked")),
        }
        let settled = lock(&eng2).settlement().map(settlement_json);
        if let Some(s) = settled {
            self.cfg.sink.run_settled(run_id, &s);
        }
        self.teardown(run_id);
        signal.finish();
    }

    fn teardown(&self, run_id: &str) {
        lock(&self.live).remove(run_id);
        lock(&self.cfg.wakers.map).remove(run_id);
        self.cfg.registry.unregister(run_id);
    }

    /// Stop a live run: journals `stop_reason`, aborts in-flight asks, ends the runner. False when the
    /// run is not live (unknown or already settled and torn down).
    pub fn cancel(&self, run_id: &str, reason: StopReason) -> bool {
        let live = lock(&self.live).get(run_id).map(|l| (l.engine.clone(), l.signal.clone()));
        let Some((engine, signal)) = live else { return false };
        lock(&engine).stop(reason, None, None);
        signal.wake();
        true
    }

    pub fn is_live(&self, run_id: &str) -> bool {
        lock(&self.live).contains_key(run_id)
    }

    /// How many runs are live right now. The launch guard asks this before submitting another run:
    /// `is_live` answers about one id, and nothing else on this type answers "is the host busy".
    pub fn live_count(&self) -> usize {
        lock(&self.live).len()
    }

    /// Wait for the runner of `run_id` to finish (tests, shutdown).
    pub fn join(&self, run_id: &str, timeout: std::time::Duration) -> bool {
        let s = lock(&self.live).get(run_id).map(|l| l.signal.clone());
        match s {
            Some(s) => s.wait_done(timeout),
            None => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::MemoryJournal;
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct Reg {
        events: Mutex<Vec<String>>,
        engines: Mutex<HashMap<String, Arc<Mutex<Engine>>>>,
    }
    impl EngineRegistry for Reg {
        fn register(&self, id: &str, e: Arc<Mutex<Engine>>, p: Option<&str>) {
            lock(&self.events).push(format!("register {id} {}", p.unwrap_or("-")));
            lock(&self.engines).insert(id.to_string(), e);
        }
        fn unregister(&self, id: &str) {
            lock(&self.events).push(format!("unregister {id}"));
            lock(&self.engines).remove(id);
        }
    }

    #[derive(Default)]
    struct Sink {
        started: Mutex<Vec<RunStartedRow>>,
        deltas: Mutex<Vec<String>>,
        settled: Mutex<Vec<Value>>,
    }
    impl RunRowSink for Sink {
        fn run_started(&self, r: &RunStartedRow) {
            lock(&self.started).push(r.clone());
        }
        fn run_delta(&self, _id: &str, e: &Value) {
            lock(&self.deltas).push(e["type"].as_str().unwrap_or("").to_string());
        }
        fn run_settled(&self, _id: &str, s: &Value) {
            lock(&self.settled).push(s.clone());
        }
    }

    /// Records asks; the test delivers outcomes through the captured link.
    struct Mock {
        asks: Arc<Mutex<Vec<(InstanceRef, String)>>>,
    }
    impl Driver for Mock {
        fn create_actor_session(&mut self, a: &ActorRef, _: &Persona, _: Option<&Value>) -> Result<SessionRef, String> {
            Ok(SessionRef { id: a.key() })
        }
        fn start_ask(&mut self, _: &SessionRef, i: &InstanceRef, m: &AskMessage) {
            lock(&self.asks).push((i.clone(), m.instructions.clone()));
        }
        fn respond_to_submit(&mut self, _: &InstanceRef, _: &SubmitVerdict) {}
        fn cancel_ask(&mut self, _: &InstanceRef) {}
        fn start_world_read(&mut self, _: &InstanceRef, _: &str, _: &[Value]) {}
        fn emit(&mut self, _: &Value) {}
    }

    struct Rig {
        host: Arc<RunHost>,
        reg: Arc<Reg>,
        sink: Arc<Sink>,
        wakers: Wakers,
        asks: Arc<Mutex<Vec<(InstanceRef, String)>>>,
        link: Arc<Mutex<Option<RunLink>>>,
    }

    fn rig() -> Rig {
        rig_with(Box::new(|_| Box::new(MemoryJournal::new())))
    }

    fn rig_with(journal_factory: JournalFactory) -> Rig {
        let reg = Arc::new(Reg::default());
        let sink = Arc::new(Sink::default());
        let wakers = Wakers::new();
        let asks = Arc::new(Mutex::new(vec![]));
        let link: Arc<Mutex<Option<RunLink>>> = Arc::new(Mutex::new(None));
        let (a2, l2) = (asks.clone(), link.clone());
        let host = RunHost::new(HostConfig {
            registry: reg.clone(),
            sink: sink.clone(),
            wakers: wakers.clone(),
            driver_factory: Box::new(move |lk| {
                *lock(&l2) = Some(lk.clone());
                Box::new(Mock { asks: a2.clone() })
            }),
            journal_factory,
            validate_factory: Box::new(|| Box::new(|_, _| vec![])),
            default_concurrency: 4,
            limits: SandboxLimits::default(),
            id_gen: None,
        });
        Rig { host, reg, sink, wakers, asks, link }
    }

    fn req(script: &str) -> SubmitRequest {
        SubmitRequest::from_json(&json!({"scriptText": script, "cwd": "/w", "name": "T", "parentSessionId": "s1", "toolCallId": "tc1", "args": {"n": 2}})).unwrap()
    }

    fn until(what: &str, f: impl Fn() -> bool) {
        let t = Instant::now();
        while !f() {
            assert!(t.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn submit_runs_asks_to_completion_through_the_link() {
        let r = rig();
        let id = r.host.submit(req("const a = agent(\"h\"); const x = await a.ask(\"q\"); return [x, args.n];")).unwrap();
        assert!(r.host.is_live(&id));
        assert_eq!(lock(&r.sink.started)[0].run_id, id);
        assert_eq!(lock(&r.sink.started)[0].parent_session_id.as_deref(), Some("s1"));
        assert!(lock(&r.reg.events)[0].starts_with(&format!("register {id}")));
        until("ask", || !lock(&r.asks).is_empty());
        let (inst, q) = lock(&r.asks)[0].clone();
        assert_eq!(q, "q");
        let link = lock(&r.link).clone().unwrap();
        link.with_engine(|e| e.ask_turn_ended(&inst, "hi")).unwrap();
        link.wake();
        assert!(r.host.join(&id, Duration::from_secs(10)));
        let s = lock(&r.sink.settled)[0].clone();
        assert_eq!(s["status"], "completed");
        assert_eq!(s["artifact"], json!(["hi", 2]));
        assert!(!r.host.is_live(&id));
        assert!(lock(&r.reg.events).last().unwrap().starts_with("unregister"));
        assert!(lock(&r.sink.deltas).iter().any(|t| t == "run-started"));
    }

    #[test]
    fn compile_diagnostics_refuse_the_submit_without_registering() {
        let r = rig();
        let err = r.host.submit(req("interface A { x: Foo }\nconst a = agent(\"h\"); await a.ask<A>(\"q\");")).unwrap_err();
        assert!(err.starts_with("Script does not compile"), "{err}");
        assert!(lock(&r.reg.events).is_empty());
        assert!(lock(&r.sink.started).is_empty());
    }

    #[test]
    fn cancel_stops_with_the_reason_and_ends_the_runner() {
        let r = rig();
        let id = r.host.submit(req("const a = agent(\"h\"); await a.ask(\"q\"); return 1;")).unwrap();
        until("ask", || !lock(&r.asks).is_empty());
        assert!(r.host.cancel(&id, StopReason::User));
        assert!(r.host.join(&id, Duration::from_secs(10)));
        let s = lock(&r.sink.settled)[0].clone();
        assert_eq!(s["status"], "stopped");
        assert_eq!(s["stopReason"], "user");
        assert!(!r.host.cancel(&id, StopReason::User), "a torn-down run is not live");
    }

    #[test]
    fn a_fill_wake_resumes_a_parked_hole() {
        let r = rig();
        let id = r.host.submit(req("const k = 20;\nconst v = await hole<number>(\"n\", \"p\");\nreturn k + v;")).unwrap();
        let site = crate::hole::hole_site_id("n");
        until("hole parked", || {
            let e = lock(&r.reg.engines).get(&id).cloned();
            e.map(|e| lock(&e).open_holes().iter().any(|h| h.site_id == site)).unwrap_or(false)
        });
        assert!(lock(&r.sink.deltas).iter().any(|t| t == "hole-reached"));
        let e = lock(&r.reg.engines).get(&id).cloned().unwrap();
        let res = lock(&e).fill_hole(crate::engine_holes::HoleFill {
            site_id: site,
            code: "async () => k + 2".into(),
            script_text: "x".into(),
            script_hash: "h2".into(),
            ask_specs: Default::default(),
            site_phases: Default::default(),
            phase_names: vec![],
            holes: None,
            script_path: None,
            filled_by: None,
        });
        assert!(res.is_ok());
        r.wakers.hook()(&id);
        assert!(r.host.join(&id, Duration::from_secs(10)));
        let s = lock(&r.sink.settled)[0].clone();
        assert_eq!(s["artifact"], json!(42), "{s}");
    }

    #[test]
    fn request_keys_parse_and_extras_flow_into_launch() {
        let q = SubmitRequest::from_json(&json!({"scriptText": "x", "maxConcurrency": 0.4, "modelBindings": {"a": 1}, "phaseNames": ["p"], "scriptPath": "/d.ts"})).unwrap();
        assert_eq!(q.max_concurrency, Some(1));
        assert_eq!(q.launch_extra["modelBindings"], json!({"a": 1}));
        assert!(SubmitRequest::from_json(&json!({})).is_err());
        let r = rig();
        let id = r.host.submit(q).unwrap();
        assert!(r.host.join(&id, Duration::from_secs(10)));
        let row = lock(&r.sink.started)[0].clone();
        assert_eq!(row.launch["modelBindings"], json!({"a": 1}));
        assert_eq!(row.launch["maxConcurrency"], json!(1));
        assert_eq!(row.script_path.as_deref(), Some("/d.ts"));
        assert!(lock(&r.reg.events)[0].ends_with("/d.ts"));
    }

    #[test]
    fn resume_replays_an_unsettled_run_from_its_file_journal() {
        use crate::file_journal::{unsettled_runs, FileJournal};
        let dir = std::env::temp_dir().join(format!("host-resume-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let factory = |d: std::path::PathBuf| -> JournalFactory {
            Box::new(move |id| match FileJournal::open(&d.join(format!("{id}.jsonl"))) {
                Ok(j) => Box::new(j),
                Err(_) => Box::new(MemoryJournal::new()),
            })
        };
        let script = "const a = agent(\"h\"); const x = await a.ask(\"q\"); return [x, args.n];";
        let first = rig_with(factory(dir.clone()));
        let id = first.host.submit(req(script)).unwrap();
        until("ask", || !lock(&first.asks).is_empty());
        assert_eq!(unsettled_runs(&dir), vec![id.clone()]);
        // the "restarted app": a fresh host over the same directory
        let second = rig_with(factory(dir.clone()));
        assert_eq!(second.host.resume(&id).unwrap(), id);
        assert_eq!(lock(&second.sink.started)[0].name.as_deref(), Some("T"));
        until("re-ask", || !lock(&second.asks).is_empty());
        let (inst, q) = lock(&second.asks)[0].clone();
        assert_eq!(q, "q");
        let link = lock(&second.link).clone().unwrap();
        link.with_engine(|e| e.ask_turn_ended(&inst, "again")).unwrap();
        link.wake();
        assert!(second.host.join(&id, Duration::from_secs(10)));
        assert_eq!(lock(&second.sink.settled)[0]["artifact"], json!(["again", 2]));
        assert!(second.host.resume(&id).unwrap_err().contains("already settled"));
        assert!(second.host.resume("dwfrun-nope").unwrap_err().contains("No journal"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
