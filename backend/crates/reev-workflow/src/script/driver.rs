//! Facade driver (cargo feature `quickjs`): executes a type-stripped workflow script in the
//! embedded QuickJS sandbox and drives the [`Engine`] through its facade calls, replacing the
//! reference's compile-to-graph path (analysis/lowering/interpret) for the script front end.
//!
//! Model (mirrors `graph.rs` `Interpreter::pump` semantics):
//! - facade calls get per-kind ordinal site ids (`agent#1`, `ask#1`, `read#1`, `report#1`);
//! - `agent()` is synchronous (`Engine::create_actor` is journaled, so it replays);
//! - `ask(...)` and world reads return promises backed by engine tickets; an awaited ticket
//!   suspends the script until the outcome arrives;
//! - a `drive()` call drains every runnable promise job, delivers newly settled tickets into
//!   their resolvers, and reports `Parked` when the script can make no more progress until the
//!   outer integration delivers outcomes through the engine's driver-callback API
//!   (`ask_submit_attempted` / `ask_turn_ended` / `world_read_done`);
//! - resume from a journal is a fresh `ScriptDriver` over the same script: the engine replays
//!   journaled sites deterministically and cached outcomes settle without new driver work.
//!
//! Facade surface injected (from facade/dts.ts): `agent(name?, persona?)`, `Agent.ask`,
//! `log(message)`, `report(item, artifactId?)`, and the world-read containers `files`
//! (glob/read/grep), `git` (changedFiles/diff/status/log) and `world.run`, mapped through the
//! WORLD_READ_REGISTRY ops (`git.log` → `git-log`, etc.).
//!
//! Known limits (documented per the phase-2 decision): `report(item)` stringifies through
//! JSON, so functions/class instances degrade to null instead of being compile errors;
//! `artifact.*` and `stream` are not yet injected. `hole` is: see [`ScriptDriver::parked_holes`] and
//! [`ScriptDriver::fill_hole`].

use crate::engine::{Engine, Ticket};
use crate::errors::ErrorCode;
use crate::types::{AskSpec, RunStatus};
use crate::errors::WorkflowError;
use rquickjs::{Context, Ctx, Exception, Function, Persistent, Value};
use serde_json::Value as Json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use super::qjs::{catch, js_to_json, SandboxLimits};

/// What a `drive()` call left behind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveOutcome {
    /// The script is suspended on at least one unsettled ticket (or a promise nothing will
    /// resolve — the same hang the reference engine has; the outer integration owns timeouts).
    Parked,
    /// The run settled (completed or failed); inspect `Engine::status()` / `settlement()`.
    Settled,
}

/// The JS prelude building the facade on the `__reev_*` host primitives.
const PRELUDE: &str = r#"
globalThis.log = (m) => __reev_log(String(m));
globalThis.report = (item, artifactId) => __reev_report(item, artifactId === undefined ? null : String(artifactId));
globalThis.agent = (name, persona) => {
  const id = __reev_agent(name === undefined ? null : String(name), persona === undefined ? null : persona);
  return {
    ask: (a, b) => new Promise((res, rej) =>
      b === undefined ? __reev_ask(id, null, String(a), res, rej) : __reev_ask(id, a, String(b), res, rej)),
  };
};
const __read = (op) => (...args) => new Promise((res, rej) => __reev_read(op, args, res, rej));
globalThis.files = { glob: __read("glob"), read: __read("read"), grep: __read("grep") };
globalThis.git = { changedFiles: __read("git-changed-files"), diff: __read("git-diff"), status: __read("git-status"), log: __read("git-log") };
globalThis.world = { run: __read("run") };
globalThis.__host = {
  hole: (siteId, name, prompt, evaluate, body) => {
    if (typeof body === "function") return Promise.resolve().then(() => body());
    const run = (code) => Promise.resolve().then(() => evaluate("(" + code + ")")()) ;
    const known = __reev_hole_known(siteId);
    if (known !== null && known !== undefined) return run(known);
    return new Promise((res, rej) =>
      __reev_hole(siteId, name === undefined ? null : String(name), prompt === undefined ? null : String(prompt), res, rej)
    ).then((ans) => run(ans.code));
  },
};
"#;

/// Shared mutable state the host closures capture. Everything is `Rc<RefCell<_>>`: QuickJS is
/// single-threaded, so the driver (and the engine inside it) is !Send by construction.
#[derive(Clone)]
struct Shared {
    engine: Rc<RefCell<Engine>>,
    resolvers: Rc<RefCell<HashMap<Ticket, (Persistent<Function<'static>>, Persistent<Function<'static>>)>>>,
    counters: Rc<RefCell<HashMap<&'static str, u64>>>,
    completion: Rc<RefCell<Option<Result<Json, String>>>>,
    /// Holes the script reached with nothing to run: `(site id, name, prompt)` in reach order
    /// (a site reached again while parked is listed once).
    holes: Rc<RefCell<Vec<ParkedHole>>>,
    hole_resolvers: Rc<RefCell<HashMap<String, Vec<(Persistent<Function<'static>>, Persistent<Function<'static>>)>>>>,
    /// The cell's fill table: site id -> code, answered without parking on a later reach.
    fills: Rc<RefCell<HashMap<String, String>>>,
}

/// A hole the script is waiting on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParkedHole {
    pub site_id: String,
    pub name: Option<String>,
    pub prompt: Option<String>,
}

impl Shared {
    fn site(&self, kind: &'static str) -> String {
        let mut c = self.counters.borrow_mut();
        let n = c.entry(kind).or_insert(0);
        *n += 1;
        format!("{kind}#{n}")
    }
}

/// Executes one stripped script against an engine. Owns both the QuickJS context and the
/// engine (wrapped in `Rc<RefCell<_>>` so host closures can reach it); outer integrations
/// deliver outcomes through `with_engine_mut` between `drive()` calls.
///
/// Reentrancy rule (same as the reference's synchronous driver-callback contract): the
/// engine's `Driver` callbacks fire inside `drive()`; they must not call back into this
/// ScriptDriver synchronously (the `RefCell` will panic — that is deliberate).
pub struct ScriptDriver {
    inner: Option<ScriptDriverInner>,
}

struct ScriptDriverInner {
    // Field order matters: `shared` drops before `ctx` so the persisted resolvers are released
    // while the QuickJS runtime is still alive (QuickJS asserts on GC objects outliving it).
    shared: Shared,
    ctx: Context,
    script: Option<String>,
    started: bool,
}

impl Drop for ScriptDriver {
    fn drop(&mut self) {
        if let Some(inner) = self.inner.take() {
            // A parked script leaves a live (unrooted) promise graph; release the persisted
            // resolvers and collect it before the runtime is freed, or QuickJS aborts on
            // non-empty gc_obj_list.
            inner.shared.resolvers.borrow_mut().clear();
            inner.shared.hole_resolvers.borrow_mut().clear();
            inner.ctx.with(|ctx| ctx.run_gc());
        }
    }
}

impl ScriptDriver {
    /// Build a driver around `engine`, ready to run `js` (already type-stripped). The engine's
    /// `Driver` receives `start_ask` / `start_world_read` as the script reaches those calls.
    pub fn new(engine: Engine, js: String, limits: SandboxLimits) -> Result<Self, WorkflowError> {
        let rt = rquickjs::Runtime::new().map_err(|e| WorkflowError::new(ErrorCode::DriverError, format!("quickjs runtime: {e}")))?;
        rt.set_memory_limit(limits.memory_bytes);
        rt.set_max_stack_size(limits.stack_bytes);
        let steps = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let max = limits.max_steps;
        rt.set_interrupt_handler(Some(Box::new(move || steps.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= max)));
        let ctx = Context::full(&rt).map_err(|e| WorkflowError::new(ErrorCode::DriverError, format!("quickjs context: {e}")))?;
        let shared = Shared {
            engine: Rc::new(RefCell::new(engine)),
            resolvers: Rc::new(RefCell::new(HashMap::new())),
            counters: Rc::new(RefCell::new(HashMap::new())),
            completion: Rc::new(RefCell::new(None)),
            holes: Rc::new(RefCell::new(Vec::new())),
            hole_resolvers: Rc::new(RefCell::new(HashMap::new())),
            fills: Rc::new(RefCell::new(HashMap::new())),
        };
        let driver = ScriptDriver { inner: Some(ScriptDriverInner { shared, ctx, script: Some(js), started: false }) };
        driver.install_host_fns()?;
        Ok(driver)
    }

    /// Read access to the engine between `drive()` calls.
    pub fn with_engine<R>(&self, f: impl FnOnce(&Engine) -> R) -> R {
        f(&self.inner.as_ref().expect("driver consumed").shared.engine.borrow())
    }

    /// Mutating access between `drive()` calls: this is how the outer integration delivers
    /// `ask_submit_attempted` / `ask_turn_ended` / `world_read_done` outcomes.
    pub fn with_engine_mut<R>(&self, f: impl FnOnce(&mut Engine) -> R) -> R {
        f(&mut self.inner.as_ref().expect("driver consumed").shared.engine.borrow_mut())
    }

    /// Consume the driver and hand back the engine (journal handoff for resume). Dropping the
    /// QuickJS context first releases the host closures' engine references.
    pub fn into_engine(mut self) -> Engine {
        let inner = self.inner.take().expect("driver already consumed");
        // Release persisted resolvers and collect the promise graph while the runtime is
        // alive (see Drop).
        inner.shared.resolvers.borrow_mut().clear();
        inner.shared.hole_resolvers.borrow_mut().clear();
        inner.ctx.with(|ctx| ctx.run_gc());
        let ScriptDriverInner { shared, ctx, .. } = inner;
        drop(ctx);
        Rc::try_unwrap(shared.engine).map(RefCell::into_inner).unwrap_or_else(|_| panic!("engine still shared after context drop"))
    }

    /// Holes the script is currently parked on, in reach order.
    pub fn parked_holes(&self) -> Vec<ParkedHole> {
        self.inner.as_ref().expect("driver consumed").shared.holes.borrow().clone()
    }

    /// Whether the cell remembers a fill for `site_id`.
    pub fn hole_filled(&self, site_id: &str) -> bool {
        self.inner.as_ref().expect("driver consumed").shared.fills.borrow().contains_key(site_id)
    }

    /// Deliver `{code}` to every promise parked on `site_id` and remember it in the fill table.
    /// Returns whether anything was parked there. Call `drive()` afterwards to run the body.
    pub fn fill_hole(&mut self, site_id: &str, code: &str) -> bool {
        let inner = self.inner.as_ref().expect("driver consumed");
        inner.shared.fills.borrow_mut().insert(site_id.to_string(), code.to_string());
        let waiting = inner.shared.hole_resolvers.borrow_mut().remove(site_id).unwrap_or_default();
        inner.shared.holes.borrow_mut().retain(|h| h.site_id != site_id);
        let any = !waiting.is_empty();
        inner.ctx.with(|ctx| {
            for (resolve, _reject) in waiting {
                if let Ok(f) = resolve.restore(&ctx) {
                    let o = rquickjs::Object::new(ctx.clone());
                    if let Ok(o) = o {
                        let _ = o.set("code", code);
                        let _ = f.call::<_, ()>((o.into_value(),));
                    }
                }
            }
        });
        any
    }

    /// Run the script until it settles the run or parks on unsettled tickets.
    pub fn drive(&mut self) -> Result<DriveOutcome, WorkflowError> {
        let inner = self.inner.as_mut().expect("driver consumed");
        if !inner.started {
            inner.started = true;
            // Eval the prelude and the wrapped script. Completion routes through
            // __reev_complete/__reev_fail so no promise state crosses drive() calls.
            inner.ctx.with(|ctx| {
                if let Err(e) = ctx.eval::<Value, _>(PRELUDE.as_bytes()) {
                    let msg = match e {
                        rquickjs::Error::Exception => catch(&ctx),
                        other => format!("{other}"),
                    };
                    *inner.shared.completion.borrow_mut() = Some(Err(msg));
                    return;
                }
                let js = inner.script.take().unwrap_or_default();
                let wrapped = format!("(async () => {{\n{js}\n}})().then(v => __reev_complete(v), e => __reev_fail(String((e && e.stack) || e)))");
                if let Err(e) = ctx.eval::<Value, _>(wrapped.as_bytes()) {
                    let msg = match e {
                        rquickjs::Error::Exception => catch(&ctx),
                        other => format!("{other}"),
                    };
                    *inner.shared.completion.borrow_mut() = Some(Err(msg));
                }
            });
        }
        loop {
            // 1. deliver settled tickets into their promise resolvers (pump step 1).
            let settled = inner.shared.engine.borrow_mut().drain_settled();
            let had_settled = !settled.is_empty();
            if had_settled {
                inner.ctx.with(|ctx| {
                    for (ticket, outcome) in settled {
                        let pair = inner.shared.resolvers.borrow_mut().remove(&ticket);
                        let Some((resolve, reject)) = pair else { continue };
                        match outcome {
                            Ok(v) => {
                                if let Ok(f) = resolve.restore(&ctx) {
                                    let _ = f.call::<_, ()>((json_to_js(&ctx, v),));
                                }
                            }
                            Err(e) => {
                                if let Ok(f) = reject.restore(&ctx) {
                                    let arg = Exception::from_message(ctx.clone(), &e.to_string())
                                        .map(|x| x.into_value())
                                        .unwrap_or_else(|_| Value::new_undefined(ctx.clone()));
                                    let _ = f.call::<_, ()>((arg,));
                                }
                            }
                        }
                    }
                });
            }
            // 2. run every runnable job (pump step 2).
            let drained = inner.ctx.with(|ctx| match ctx.drain_jobs() {
                Ok(()) => Ok(()),
                Err(je) => {
                    let msg = match je.into_value(&ctx).ok().and_then(|v| Exception::from_value(v).ok()) {
                        Some(ex) => ex.message().unwrap_or_else(|| "job exception".to_string()),
                        None => "job exception".to_string(),
                    };
                    Err(msg)
                }
            });
            if let Err(msg) = drained {
                *inner.shared.completion.borrow_mut() = Some(Err(msg));
            }
            // 3. completion?
            let done = inner.shared.completion.borrow_mut().take();
            if let Some(outcome) = done {
                match outcome {
                    Ok(v) => {
                        let failed = matches!(inner.shared.engine.borrow().status(), RunStatus::Errored | RunStatus::Stopped);
                        // A facade call may already have failed the run (duplicate name, caps);
                        // don't overwrite that settlement with the script's return value.
                        if !failed {
                            inner.shared.engine.borrow_mut().complete(v);
                        }
                    }
                    Err(msg) => {
                        let settled_already = matches!(inner.shared.engine.borrow().status(), RunStatus::Completed | RunStatus::Errored | RunStatus::Stopped);
                        if !settled_already {
                            inner.shared.engine.borrow_mut().fail(WorkflowError::new(ErrorCode::DriverError, format!("Script error: {msg}")));
                        }
                    }
                }
                return Ok(DriveOutcome::Settled);
            }
            // 4. nothing settled and nothing completable: the script is quiescent (no
            //    timers exist), so close the slice — cached replay releases are gate-held
            //    until the slice end (pump step 3) — and loop once more if that released
            //    anything; otherwise parked.
            if !had_settled {
                inner.shared.engine.borrow_mut().end_slice();
                if !inner.shared.engine.borrow_mut().drain_settled_peek() {
                    return Ok(DriveOutcome::Parked);
                }
            }
        }
    }

    fn install_host_fns(&self) -> Result<(), WorkflowError> {
        let inner = self.inner.as_ref().expect("driver consumed");
        let sh = &inner.shared;
        let ctx_ref = &inner.ctx;
        ctx_ref.with(|ctx| {
            let g = ctx.globals();

            let engine = sh.engine.clone();
            g.set("__reev_log", Function::new(ctx.clone(), move |msg: String| {
                engine.borrow_mut().log(&msg);
            }))?;

            let shared2 = sh.clone();
            g.set("__reev_report", Function::new(ctx.clone(), move |item: Value, artifact_id: Option<String>| {
                let site = shared2.site("report");
                shared2.engine.borrow_mut().report(&site, &js_to_json(item), artifact_id.as_deref());
            }))?;

            let shared3 = sh.clone();
            g.set("__reev_agent", Function::new(ctx.clone(), move |ctx2: Ctx, name: Option<String>, persona: Option<Value>| -> rquickjs::Result<String> {
                let site = shared3.site("agent");
                let persona_json = persona.map(|p| js_to_json(p));
                match shared3.engine.borrow_mut().create_actor(&site, name.as_deref(), persona_json.as_ref()) {
                    Ok(id) => Ok(id),
                    Err(e) => Err(Exception::throw_message(&ctx2, &e.to_string())),
                }
            }))?;

            let shared4 = sh.clone();
            g.set("__reev_ask", Function::new(ctx.clone(), move |ctx2: Ctx, actor_id: String, schema: Option<Value>, instructions: String, resolve: Persistent<Function<'static>>, reject: Persistent<Function<'static>>| -> rquickjs::Result<()> {
                let site = shared4.site("ask");
                let schema_json = schema.map(js_to_json);
                // Strip lowering emits .ask({"$schema": <json>}, instructions); unwrap it.
                let schema_json = schema_json.and_then(|mut s| s.as_object_mut().and_then(|o| o.remove("$schema")));
                let spec = AskSpec { typed: schema_json.is_some(), schema: schema_json };
                let mut eng = shared4.engine.borrow_mut();
                if let Err(e) = eng.register_ask_spec(&site, spec) {
                    return Err(Exception::throw_message(&ctx2, &e.to_string()));
                }
                let ticket = eng.ask(&site, &actor_id, &instructions);
                drop(eng);
                shared4.resolvers.borrow_mut().insert(ticket, (resolve, reject));
                Ok(())
            }))?;

            let shared5 = sh.clone();
            g.set("__reev_read", Function::new(ctx.clone(), move |op: String, args: Vec<Value>, resolve: Persistent<Function<'static>>, reject: Persistent<Function<'static>>| -> rquickjs::Result<()> {
                let site = shared5.site("read");
                let args_json: Vec<Json> = args.into_iter().map(js_to_json).collect();
                let ticket = shared5.engine.borrow_mut().world_read(&site, &op, args_json);
                shared5.resolvers.borrow_mut().insert(ticket, (resolve, reject));
                Ok(())
            }))?;

            let shared6 = sh.clone();
            g.set("__reev_hole_known", Function::new(ctx.clone(), move |site: String| -> Option<String> {
                shared6.fills.borrow().get(&site).cloned()
            }))?;

            let shared7 = sh.clone();
            g.set("__reev_hole", Function::new(ctx.clone(), move |site: String, name: Option<String>, prompt: Option<String>, resolve: Persistent<Function<'static>>, reject: Persistent<Function<'static>>| {
                {
                    let mut hs = shared7.holes.borrow_mut();
                    if !hs.iter().any(|h| h.site_id == site) {
                        hs.push(ParkedHole { site_id: site.clone(), name, prompt });
                    }
                }
                shared7.hole_resolvers.borrow_mut().entry(site).or_default().push((resolve, reject));
            }))?;

            let completion = sh.completion.clone();
            g.set("__reev_complete", Function::new(ctx.clone(), move |v: Value| {
                *completion.borrow_mut() = Some(Ok(js_to_json(v)));
            }))?;

            let completion = sh.completion.clone();
            g.set("__reev_fail", Function::new(ctx.clone(), move |msg: String| {
                *completion.borrow_mut() = Some(Err(msg));
            }))?;

            rquickjs::Result::Ok(())
        })
        .map_err(|e: rquickjs::Error| WorkflowError::new(ErrorCode::DriverError, format!("facade install: {e}")))
    }
}

/// Minimal JSON -> JS conversion for ticket resolutions (objects, arrays, scalars).
fn json_to_js<'js>(ctx: &Ctx<'js>, v: Json) -> Value<'js> {
    match v {
        Json::Null => Value::new_null(ctx.clone()),
        Json::Bool(b) => Value::new_bool(ctx.clone(), b),
        Json::Number(n) => n
            .as_i64()
            .and_then(|i| i32::try_from(i).ok())
            .map(|i| Value::new_int(ctx.clone(), i))
            .unwrap_or_else(|| Value::new_number(ctx.clone(), n.as_f64().unwrap_or(0.0))),
        Json::String(s) => rquickjs::String::from_str(ctx.clone(), &s).map(|s| s.into_value()).unwrap_or_else(|_| Value::new_undefined(ctx.clone())),
        Json::Array(items) => {
            let a = rquickjs::Array::new(ctx.clone());
            match a {
                Ok(a) => {
                    for (i, item) in items.into_iter().enumerate() {
                        let _ = a.set(i, json_to_js(ctx, item));
                    }
                    a.into_value()
                }
                Err(_) => Value::new_undefined(ctx.clone()),
            }
        }
        Json::Object(map) => {
            let o = rquickjs::Object::new(ctx.clone());
            match o {
                Ok(o) => {
                    for (k, item) in map {
                        let _ = o.set(k, json_to_js(ctx, item));
                    }
                    o.into_value()
                }
                Err(_) => Value::new_undefined(ctx.clone()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{Driver, EngineConfig};
    use crate::journal::MemoryJournal;
    use crate::types::*;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Log {
        asks: Vec<(InstanceRef, String)>,
        worlds: Vec<(InstanceRef, String, Vec<Json>)>,
        sessions: u32,
    }
    struct Mock(Arc<Mutex<Log>>);
    impl Driver for Mock {
        fn create_actor_session(&mut self, a: &ActorRef, _p: &Persona, _s: Option<&Json>) -> Result<SessionRef, String> {
            self.0.lock().unwrap().sessions += 1;
            Ok(SessionRef { id: format!("s-{}", a.key()) })
        }
        fn start_ask(&mut self, _s: &SessionRef, i: &InstanceRef, m: &AskMessage) {
            self.0.lock().unwrap().asks.push((i.clone(), m.instructions.clone()));
        }
        fn respond_to_submit(&mut self, _i: &InstanceRef, _v: &SubmitVerdict) {}
        fn cancel_ask(&mut self, _i: &InstanceRef) {}
        fn start_world_read(&mut self, i: &InstanceRef, op: &str, a: &[Json]) {
            self.0.lock().unwrap().worlds.push((i.clone(), op.to_string(), a.to_vec()));
        }
        fn emit(&mut self, _e: &Json) {}
    }

    fn validator() -> crate::engine::ValidateFn {
        Box::new(|_schema, _v| vec![])
    }

    fn artifact(d: &ScriptDriver) -> Json {
        d.with_engine(|e| match e.settlement().unwrap() {
            RunSettlement::Completed { artifact } => artifact.clone(),
            other => panic!("not completed: {other:?}"),
        })
    }

    fn error_message(d: &ScriptDriver) -> String {
        d.with_engine(|e| match e.settlement().unwrap() {
            RunSettlement::Errored { error } => error.message.clone(),
            other => panic!("not errored: {other:?}"),
        })
    }

    fn mk(js: &str) -> (ScriptDriver, Arc<Mutex<Log>>) {
        let log = Arc::new(Mutex::new(Log::default()));
        let cfg = EngineConfig::new("run-1", Caps { max_concurrency: 4 }, validator());
        let e = Engine::new(cfg, Box::new(MemoryJournal::new()), Box::new(Mock(log.clone()))).unwrap();
        (ScriptDriver::new(e, js.to_string(), SandboxLimits::default()).unwrap(), log)
    }

    #[test]
    fn ask_suspends_and_resumes() {
        let js = r#"const a = agent("helper"); const ans = await a.ask("say hi"); report({answer: ans}); return ans;"#;
        let (mut d, log) = mk(js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let (inst, instructions) = log.lock().unwrap().asks[0].clone();
        assert_eq!(instructions, "say hi");
        assert_eq!(d.with_engine(|e| e.status()), RunStatus::Running);
        d.with_engine_mut(|e| e.ask_turn_ended(&inst, "hello"));
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(d.with_engine(|e| e.status()), RunStatus::Completed);
        assert_eq!(artifact(&d), json!("hello"));
    }

    #[test]
    fn typed_ask_schema_flows_from_stripped_ts() {
        let ts = r#"interface Answer { ok: boolean }
const a = agent();
const r = await a.ask<Answer>("give");
return r.ok;"#;
        let (js_opt, diags, _hash) = crate::script::TsFrontEnd::compile(ts);
        assert!(diags.is_empty(), "{diags:?}");
        let (mut d, log) = mk(&js_opt.unwrap());
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let (inst, _) = log.lock().unwrap().asks[0].clone();
        // A typed ask settles on submit_result, not on the turn ending (turn end = nudge).
        d.with_engine_mut(|e| e.ask_submit_attempted(&inst, &json!({"ok": true})));
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!(true));
    }

    #[test]
    fn world_read_roundtrip() {
        let js = r#"const f = await files.glob("**/*.rs"); return f.length;"#;
        let (mut d, log) = mk(js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let (inst, op, args) = log.lock().unwrap().worlds[0].clone();
        assert_eq!(op, "glob");
        assert_eq!(args, vec![json!("**/*.rs")]);
        d.with_engine_mut(|e| e.world_read_done(&inst, crate::engine::WorldOutcome::Ok(json!(["a.rs", "b.rs"]))));
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!(2));
    }

    #[test]
    fn replay_from_journal_needs_no_new_driver_work() {
        let js = r#"const a = agent("h"); const ans = await a.ask("q"); return ans;"#;
        let (mut d, log) = mk(js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let (inst, _) = log.lock().unwrap().asks[0].clone();
        d.with_engine_mut(|e| e.ask_turn_ended(&inst, "cached answer"));
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        let journal = d.into_engine().into_journal();

        // Resume: fresh engine over the same journal, fresh driver, same script.
        let log2 = Arc::new(Mutex::new(Log::default()));
        let cfg = EngineConfig::new("run-1", Caps { max_concurrency: 4 }, validator());
        let e = Engine::new(cfg, journal, Box::new(Mock(log2.clone()))).unwrap();
        let mut d2 = ScriptDriver::new(e, js.to_string(), SandboxLimits::default()).unwrap();
        assert_eq!(d2.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(d2.with_engine(|e| e.status()), RunStatus::Completed);
        assert_eq!(artifact(&d2), json!("cached answer"));
        assert!(log2.lock().unwrap().asks.is_empty(), "cached ask must not re-dispatch");
    }

    #[test]
    fn duplicate_agent_name_fails_the_run() {
        let js = r#"agent("x"); agent("x");"#;
        let (mut d, _log) = mk(js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(d.with_engine(|e| e.status()), RunStatus::Errored);
        let err = error_message(&d);
        assert!(err.contains("used twice"), "{err}");
    }

    #[test]
    fn report_caps_fail_the_run_with_reference_wording() {
        let js = r#"report("x".repeat(1100000)); return 1;"#;
        let (mut d, _log) = mk(js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(d.with_engine(|e| e.status()), RunStatus::Errored);
        let err = error_message(&d);
        assert!(err.contains("1048576-byte limit"), "{err}");
    }

    fn lowered(ts: &str) -> (String, Vec<(String, String)>) {
        let (js, diags, _h, bodies) = crate::script::TsFrontEnd::compile_with_holes(ts);
        assert!(diags.is_empty(), "{diags:?}");
        (js.unwrap(), bodies)
    }

    #[test]
    fn hole_parks_then_fill_runs_body_with_local_bindings() {
        let ts = "const base = 40;\nconst v = await hole<number>(\"pick a number\", \"give me 2\");\nreturn base + v;";
        let (js, bodies) = lowered(ts);
        assert!(bodies.is_empty());
        let (mut d, _log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let parked = d.parked_holes();
        assert_eq!(parked.len(), 1);
        assert_eq!(parked[0].site_id, crate::hole::hole_site_id("pick a number"));
        assert_eq!(parked[0].name.as_deref(), Some("pick a number"));
        assert_eq!(parked[0].prompt.as_deref(), Some("give me 2"));
        assert_eq!(d.with_engine(|e| e.status()), RunStatus::Running);
        assert!(d.fill_hole(&parked[0].site_id, "async () => { return base + 2 - 40; }"));
        assert!(d.parked_holes().is_empty());
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!(42));
    }

    #[test]
    fn hole_with_body_runs_inline_and_sends_nothing() {
        let ts = "const x = await hole<number>(\"n\", \"p\", async () => {\n  return 7;\n});\nreturn x;";
        let (js, bodies) = lowered(ts);
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].0, crate::hole::hole_site_id("n"));
        assert!(bodies[0].1.starts_with("async () =>"), "{}", bodies[0].1);
        let (mut d, _log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert!(d.parked_holes().is_empty());
        assert_eq!(artifact(&d), json!(7));
    }

    #[test]
    fn hole_body_text_is_what_a_fill_delivers() {
        // The holeBodies text of an effective script, fed back as `code`, yields the same value.
        let eff = "const k = 5;\nconst v = await hole<number>(\"n\", async () => { return k * 2; });\nreturn v;";
        let (_js, bodies) = lowered(eff);
        let draft = "const k = 5;\nconst v = await hole<number>(\"n\");\nreturn v;";
        let (js, _) = lowered(draft);
        let (mut d, _log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        d.fill_hole(&bodies[0].0, &bodies[0].1);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!(10));
    }

    #[test]
    fn hole_in_a_loop_gets_each_iterations_bindings_and_later_reach_answers_from_memory() {
        let ts = "const out = [];\nfor (const i of [1, 2, 3]) { out.push(await hole<number>(\"step\", \"p\")); }\nreturn out;";
        let (js, _b) = lowered(ts);
        let (mut d, _log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let site = d.parked_holes()[0].site_id.clone();
        d.fill_hole(&site, "async () => i * 10");
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!([10, 20, 30]));
    }

    #[test]
    fn hole_without_prompt_and_trailing_comma_lower_cleanly() {
        let (js, _) = lowered("const a = await hole<string>(\"a\");\nconst b = await hole<string>(\"b\", \"p\",);\nreturn [a, b];");
        let (mut d, _log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let ps = d.parked_holes();
        assert_eq!(ps[0].prompt, None);
        d.fill_hole(&ps[0].site_id, "async () => 'x'");
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        let ps = d.parked_holes();
        assert_eq!(ps[0].prompt.as_deref(), Some("p"));
        d.fill_hole(&ps[0].site_id, "async () => 'y'");
        assert_eq!(d.drive().unwrap(), DriveOutcome::Settled);
        assert_eq!(artifact(&d), json!(["x", "y"]));
    }

    #[test]
    fn parked_hole_lets_sibling_branches_run() {
        let ts = "const a = agent(\"h\");\nconst [h, r] = await Promise.all([hole<string>(\"w\", \"p\"), a.ask(\"q\")]);\nreturn [h, r];";
        let (js, _) = lowered(ts);
        let (mut d, log) = mk(&js);
        assert_eq!(d.drive().unwrap(), DriveOutcome::Parked);
        assert_eq!(log.lock().unwrap().asks.len(), 1, "sibling ask must start while the hole is parked");
    }
}
