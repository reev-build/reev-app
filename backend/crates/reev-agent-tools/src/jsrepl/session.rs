//! `JsReplSession`: the NodeReplSession port (`core/src/repl/node-repl-session.ts` +
//! `executors.ts` route B + `node-repl-runtime-helpers.ts`), on embedded QuickJS.
//!
//! One session per zcode session; the QuickJS context is the persistent `globalThis` and
//! survives across `run()` calls. Top-level await via the async-IIFE wrap; top-level
//! declarations persist via `instrument.rs`.
//!
//! Forced deviations from the Node reference (no-Node ruling), all documented:
//! - `require`/`importModule` throw a clear error — there are no Node/npm modules to load.
//! - `process`, `Buffer`, `URL`, `URLSearchParams`, `TextEncoder`, `TextDecoder` and
//!   `structuredClone` are not injected yet; `queueMicrotask` is a `Promise.resolve().then`
//!   shim. The restricted-process facade is a Node concern and is dropped.
//! - Timers are deterministic: cell execution is single-threaded, so when the main promise
//!   pends and only timers remain, the driver sleeps to the earliest fire time and fires due
//!   callbacks itself (real `setTimeout` ordering and delays, no host event loop).
//! - vm's per-eval sync budget is an interrupt-handler deadline refreshed before every
//!   synchronous segment; async waiting is bounded by the caller's cancel flag (the
//!   AbortSignal counterpart), like the reference.
//! - Typed-array stringify mirrors Node `inspect(value, { maxArrayLength: 100 })` in shape
//!   (single line), implemented in the JS shim for exact `String(value)` semantics.
//! - CUA identity recording is dropped (desktop-only).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rquickjs::function::{Args, Rest};
use rquickjs::{Ctx, Exception, Function, Object, Persistent, Runtime, Value};
use serde_json::{json, Map, Value as Json};

/// Collected image (`nodeRepl.emitImage`).
#[derive(Debug, Clone, PartialEq)]
pub struct ReplImage {
    pub base64: String,
    pub mime_type: String,
}

/// Structured SDK result block (`nodeRepl.emitStructuredResult`).
pub type StructuredResult = Json;

/// TS `NodeReplRunResult`. Empty optional fields stay empty, like the reference's omission.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReplRunResult {
    pub result: Option<String>,
    pub logs: String,
    pub error: Option<ReplError>,
    pub images: Vec<ReplImage>,
    /// Indices into `images` confirmed to come from an explicit `tab.screenshot()` this run.
    pub browser_screenshot_image_indices: Vec<usize>,
    pub structured_results: Vec<StructuredResult>,
    pub response_meta: Map<String, Json>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplError {
    pub name: String,
    pub message: String,
    pub stack: Option<String>,
}

/// Per-run sink (TS `NodeReplWriteSink`).
#[derive(Default)]
pub(crate) struct Sink {
    pub(crate) buffer: String,
    pub(crate) images: Vec<ReplImage>,
    pub(crate) browser_screenshots: Vec<ReplImage>,
    pub(crate) structured_results: Vec<StructuredResult>,
    pub(crate) response_meta: Map<String, Json>,
}

impl Sink {
    fn write(&mut self, text: &str) {
        if !self.buffer.is_empty() {
            self.buffer.push('\n');
        }
        self.buffer.push_str(text);
    }
}

struct Timer {
    fire_at: Instant,
    interval: Option<u64>,
    callback: Persistent<Function<'static>>,
    args: Vec<Persistent<Value<'static>>>,
}

#[derive(Default)]
struct Timers {
    next_id: u64,
    live: BTreeMap<u64, Timer>,
}

/// Shared mutable state the installed globals close over (kept out of `self` so the context
/// closure never borrows two disjoint fields of the session at once).
struct Shared {
    sink: Rc<RefCell<Option<Rc<RefCell<Sink>>>>>,
    timers: Rc<RefCell<Timers>>,
    /// Deadline for the current synchronous segment; the interrupt handler compares against
    /// it. Refreshed before every eval/drain/fire so only synchronous execution is budgeted.
    sync_deadline: Rc<Cell<Instant>>,
    /// Kernel generation (bumped on every reset); browser bindings capture the value at
    /// install time and throw once it moves on.
    generation: Rc<Cell<u64>>,
    request_meta: Rc<RefCell<Json>>,
    sync_timeout_ms: Rc<Cell<u64>>,
    /// Broker endpoint (socket, token) resolved once per session; None = browser use off.
    broker: Option<(String, String)>,
    /// Kernel generation the browser runtime was installed for (0 = not yet).
    browser_installed: Rc<Cell<u64>>,
}

pub struct JsReplSession {
    runtime: Runtime,
    context: rquickjs::Context,
    shared: Shared,
    disposed: bool,
}

const KERNEL_RESET_SUFFIX: &str =
    "; kernel reset, all previous bindings were cleared; reinitialize browser/tab bindings before rerunning";

impl JsReplSession {
    pub fn new() -> Result<Self, String> {
        let endpoint = crate::browser::repl_bridge::BrokerTransport::from_env().ok().map(|t| t.endpoint());
        Self::with_broker_endpoint(endpoint)
    }

    /// Session bound to an explicit browser broker endpoint (socket path, token).
    pub fn with_broker_endpoint(broker: Option<(String, String)>) -> Result<Self, String> {
        let runtime = Runtime::new().map_err(|e| format!("quickjs runtime: {e}"))?;
        // generous REPL budget: screenshots and page snapshots live here as strings
        runtime.set_memory_limit(64 * 1024 * 1024);
        runtime.set_max_stack_size(1024 * 1024);
        // Disarmed until the first run refreshes it; a past deadline would make the
        // interrupt handler abort the install evals in build_context.
        let sync_deadline = Rc::new(Cell::new(Instant::now() + Duration::from_secs(3600 * 24 * 365)));
        let sd = sync_deadline.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || Instant::now() >= sd.get())));
        let shared = Shared {
            sink: Rc::new(RefCell::new(None)),
            timers: Rc::new(RefCell::new(Timers::default())),
            sync_deadline,
            generation: Rc::new(Cell::new(1)),
            request_meta: Rc::new(RefCell::new(json!({}))),
            sync_timeout_ms: Rc::new(Cell::new(30_000)),
            broker,
            browser_installed: Rc::new(Cell::new(0)),
        };
        let context = Self::build_context(&runtime, &shared)?;
        Ok(Self { runtime, context, shared, disposed: false })
    }

    fn build_context(runtime: &Runtime, shared: &Shared) -> Result<rquickjs::Context, String> {
        // Disarm the sync budget while installing globals: an armed/expired deadline makes
        // the interrupt handler abort the install evals.
        shared.sync_deadline.set(Instant::now() + Duration::from_secs(3600 * 24 * 365));
        let context =
            rquickjs::Context::full(runtime).map_err(|e| format!("quickjs context: {e}"))?;
        context.with(|ctx| {
            install_shims(&ctx);
            install_console(&ctx, &shared.sink);
            install_node_repl_api(&ctx, &shared.sink);
            install_timers(&ctx, &shared.timers);
            install_module_stubs(&ctx);
        });
        Ok(context)
    }

    /// Installs `agent.browsers` for the current kernel generation. Deferred to the first
    /// run so the documentation root from request meta is known (the reference builds its
    /// injected globals with the live tool context).
    fn ensure_browser_runtime(&self) -> Result<(), String> {
        let shared = &self.shared;
        let Some(endpoint) = shared.broker.clone() else { return Ok(()) };
        if shared.browser_installed.get() == shared.generation.get() {
            return Ok(());
        }
        let bs = crate::jsrepl::browser::BrowserShared {
            sink: shared.sink.clone(),
            generation: shared.generation.clone(),
            request_meta: shared.request_meta.clone(),
            sync_deadline: shared.sync_deadline.clone(),
            sync_timeout_ms: shared.sync_timeout_ms.clone(),
            broker: endpoint,
        };
        shared.sync_deadline.set(Instant::now() + Duration::from_secs(3600 * 24 * 365));
        let mut err = None;
        self.context.with(|ctx| {
            if let Err(e) = crate::jsrepl::browser::install_browser_runtime(&ctx, &bs) {
                err = Some(e);
            }
        });
        match err {
            Some(e) => Err(e),
            None => {
                shared.browser_installed.set(shared.generation.get());
                Ok(())
            }
        }
    }

    /// Kernel reset (TS: cancel/timeout discards the whole context; timers of the old
    /// generation are cleared and bindings rebuilt). Persistent handles are dropped before
    /// the context so the QuickJS gc_obj_list invariant holds.
    fn reset_kernel(&mut self) -> Result<(), String> {
        self.shared.timers.borrow_mut().live.clear();
        self.shared.generation.set(self.shared.generation.get() + 1);
        self.context = Self::build_context(&self.runtime, &self.shared)?;
        Ok(())
    }

    /// Public kernel reset (new generation, bindings rebuilt); the snippet port uses it to
    /// guarantee a fresh generation before a scoped eval.
    pub fn reset(&mut self) -> Result<(), String> {
        self.reset_kernel()
    }

    /// TS `dispose`.
    pub fn dispose(&mut self) {
        self.disposed = true;
        self.shared.timers.borrow_mut().live.clear();
        *self.shared.sink.borrow_mut() = None;
    }

    /// TS `run(code, { signal, requestMeta, syncTimeoutMs })`. `cancel` mirrors the
    /// AbortSignal race: checked between synchronous segments and while waiting on timers.
    pub fn run(
        &mut self,
        code: &str,
        sync_timeout_ms: u64,
        request_meta: Json,
        cancel: Option<&Arc<AtomicBool>>,
    ) -> ReplRunResult {
        if self.disposed {
            return ReplRunResult {
                logs: String::new(),
                error: Some(ReplError {
                    name: "DisposedError".into(),
                    message: "REPL session 已释放".into(),
                    stack: None,
                }),
                ..Default::default()
            };
        }
        let sink = Rc::new(RefCell::new(Sink::default()));
        *self.shared.sink.borrow_mut() = Some(sink.clone());
        *self.shared.request_meta.borrow_mut() = request_meta.clone();
        self.shared.sync_timeout_ms.set(sync_timeout_ms);
        self.context.with(|ctx| {
            if let Ok(api) = ctx.globals().get::<_, Object>("nodeRepl") {
                let _ = api.set("requestMeta", json_to_js(&ctx, &request_meta));
            }
        });

        let install_err = self.ensure_browser_runtime().err();
        let rewritten = crate::jsrepl::instrument::rewrite_dynamic_imports_for_repl(code);
        let instrumented = crate::jsrepl::instrument::instrument_for_context_persistence(&rewritten);
        let wrapped = format!("(async () => {{\n{instrumented}\n}})()");

        let shared = &self.shared;
        let mut outcome_error: Option<ReplError> = install_err.map(|m| ReplError {
            name: "Error".into(),
            message: format!("browser runtime install failed: {m}"),
            stack: None,
        });
        let mut completion: Option<String> = None;

        self.context.with(|ctx| {
            refresh_deadline(shared, sync_timeout_ms);
            match ctx.eval::<Value, _>(wrapped.into_bytes()) {
                Err(_) => outcome_error = Some(normalize_caught(&ctx, sync_timeout_ms)),
                Ok(v) => match v.as_promise() {
                    None => {
                        // IIFE always yields a promise; a plain value here is defensive
                        completion = stringify_result(&ctx, v);
                    }
                    Some(promise) => loop {
                        refresh_deadline(shared, sync_timeout_ms);
                        if cancelled(cancel) {
                            outcome_error = Some(ReplError {
                                name: "AbortError".into(),
                                message: "aborted".into(),
                                stack: None,
                            });
                            break;
                        }
                        if ctx.drain_jobs().is_err() {
                            outcome_error = Some(normalize_caught(&ctx, sync_timeout_ms));
                            break;
                        }
                        match promise.result::<Value>() {
                            Some(Ok(v)) => {
                                completion = stringify_result(&ctx, v);
                                break;
                            }
                            Some(Err(_)) => {
                                outcome_error = Some(normalize_caught(&ctx, sync_timeout_ms));
                                break;
                            }
                            None => {}
                        }
                        if cancelled(cancel) {
                            outcome_error = Some(ReplError {
                                name: "AbortError".into(),
                                message: "aborted".into(),
                                stack: None,
                            });
                            break;
                        }
                        match fire_due_timers(&ctx, shared) {
                            FireOutcome::Fired => continue,
                            FireOutcome::Next(at) => wait_until(at, cancel),
                            FireOutcome::Idle => break, // parked with nothing runnable
                        }
                        if cancelled(cancel) {
                            outcome_error = Some(ReplError {
                                name: "AbortError".into(),
                                message: "aborted".into(),
                                stack: None,
                            });
                            break;
                        }
                    },
                },
            }
        });

        let sink_done = std::mem::take(&mut *sink.borrow_mut());
        *self.shared.sink.borrow_mut() = None;
        self.context.with(|ctx| {
            if let Ok(api) = ctx.globals().get::<_, Object>("nodeRepl") {
                let _ = api.set("requestMeta", json_to_js(&ctx, &json!({})));
            }
        });

        let indices =
            browser_screenshot_indices(&sink_done.images, &sink_done.browser_screenshots);
        if let Some(mut err) = outcome_error {
            // TS: AbortError / TimeoutError / "Script execution timed out" → kernel reset.
            if err.name == "AbortError"
                || err.name == "TimeoutError"
                || err.message.contains("Script execution timed out")
            {
                if !self.disposed {
                    let _ = self.reset_kernel();
                    err.message = format!("{}{}", err.message, KERNEL_RESET_SUFFIX);
                }
            }
            return ReplRunResult {
                logs: sink_done.buffer,
                error: Some(err),
                images: sink_done.images,
                browser_screenshot_image_indices: indices,
                structured_results: sink_done.structured_results,
                response_meta: sink_done.response_meta,
                ..Default::default()
            };
        }
        ReplRunResult {
            result: completion,
            logs: sink_done.buffer,
            images: sink_done.images,
            browser_screenshot_image_indices: indices,
            structured_results: sink_done.structured_results,
            response_meta: sink_done.response_meta,
            ..Default::default()
        }
    }

    /// Browser transport meta merge (TS `mergeResponseMeta`): zcode/toolSurface objects are
    /// shallow-merged so later reads don't clobber an earlier side-effect's fields.
    pub fn merge_response_meta(&mut self, meta: Map<String, Json>) {
        let borrow = self.shared.sink.borrow();
        let Some(cell) = borrow.as_ref() else { return };
        merge_meta_into(&mut cell.borrow_mut(), meta);
    }

    /// TS `recordBrowserScreenshot`.
    pub fn record_browser_screenshot(&mut self, image: ReplImage) {
        let borrow = self.shared.sink.borrow();
        if let Some(cell) = borrow.as_ref() {
            cell.borrow_mut().browser_screenshots.push(image);
        }
    }
}

/// zcode/toolSurface objects are shallow-merged so later reads don't clobber an earlier
/// side-effect's fields; everything else overwrites.
pub(crate) fn merge_meta_into(sink: &mut Sink, mut meta: Map<String, Json>) {
    let key = "zcode/toolSurface";
    let cur = sink.response_meta.get(key).cloned();
    let nxt = meta.get(key).cloned();
    if let (Some(Json::Object(c)), Some(Json::Object(n))) = (cur, nxt) {
        let mut merged = c;
        for (k, v) in n {
            merged.insert(k, v);
        }
        meta.insert(key.into(), Json::Object(merged));
    }
    for (k, v) in meta {
        sink.response_meta.insert(k, v);
    }
}

fn cancelled(cancel: Option<&Arc<AtomicBool>>) -> bool {
    cancel.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false)
}

fn refresh_deadline(shared: &Shared, sync_timeout_ms: u64) {
    shared
        .sync_deadline
        .set(Instant::now() + Duration::from_millis(sync_timeout_ms.max(1)));
}

fn wait_until(at: Instant, cancel: Option<&Arc<AtomicBool>>) {
    while Instant::now() < at {
        if cancelled(cancel) {
            return;
        }
        let slice = (at - Instant::now()).min(Duration::from_millis(5));
        std::thread::sleep(slice);
    }
}

enum FireOutcome {
    Fired,
    Next(Instant),
    Idle,
}

/// Fire every due timer; report whether any fired, else the next fire time, else idle.
fn fire_due_timers(ctx: &Ctx<'_>, shared: &Shared) -> FireOutcome {
    let mut fired_any = false;
    loop {
        let due = {
            let timers = shared.timers.borrow();
            let now = Instant::now();
            timers.live.iter().find(|(_, t)| t.fire_at <= now).map(|(id, _)| *id)
        };
        let Some(id) = due else { break };
        // Restored values borrow only from `ctx` (the Persistent store owns the
        // underlying refs), so they outlive the timers borrow below.
        enum Slot<'js> {
            Fire(Function<'js>, Vec<Value<'js>>, Option<u64>),
            Drop,
        }
        let slot = {
            let timers = shared.timers.borrow();
            match timers.live.get(&id) {
                Some(t) => match t.callback.clone().restore(ctx) {
                    Ok(f) => {
                        let args: Vec<Value> = t
                            .args
                            .iter()
                            .filter_map(|a| a.clone().restore(ctx).ok())
                            .collect();
                        Slot::Fire(f, args, t.interval)
                    }
                    Err(_) => Slot::Drop,
                },
                None => Slot::Drop,
            }
        };
        match slot {
            Slot::Drop => {
                shared.timers.borrow_mut().live.remove(&id);
            }
            Slot::Fire(f, args, interval) => {
                // refresh the sync budget around user code
                refresh_deadline(shared, 30_000);
                let mut call_args = Args::new(ctx.clone(), args.len());
                let _ = call_args.push_args(args);
                let _ = f.call_arg::<Value>(call_args);
                let mut timers = shared.timers.borrow_mut();
                match interval {
                    Some(ms) => {
                        if let Some(t) = timers.live.get_mut(&id) {
                            t.fire_at = Instant::now() + Duration::from_millis(ms);
                        }
                    }
                    None => {
                        timers.live.remove(&id);
                    }
                }
                fired_any = true;
            }
        }
    }
    let timers = shared.timers.borrow();
    if fired_any {
        FireOutcome::Fired
    } else if timers.live.is_empty() {
        FireOutcome::Idle
    } else {
        FireOutcome::Next(timers.live.values().map(|t| t.fire_at).min().unwrap())
    }
}

/// TS `browserScreenshotIndexResult`: payload-multiset matching (mimeType \0 base64),
/// first-come first-served.
fn browser_screenshot_indices(images: &[ReplImage], shots: &[ReplImage]) -> Vec<usize> {
    if images.is_empty() || shots.is_empty() {
        return vec![];
    }
    let mut remaining: BTreeMap<String, usize> = BTreeMap::new();
    for s in shots {
        *remaining.entry(format!("{}\u{0}{}", s.mime_type, s.base64)).or_insert(0) += 1;
    }
    let mut out = vec![];
    for (i, img) in images.iter().enumerate() {
        let key = format!("{}\u{0}{}", img.mime_type, img.base64);
        let left = remaining.get(&key).copied().unwrap_or(0);
        if left == 0 {
            continue;
        }
        out.push(i);
        remaining.insert(key, left - 1);
    }
    out
}

/// TS `normalizeReplError`: duck-typed name/message/stack extraction. QuickJS's interrupt
/// surfaces as an "interrupted" internal error — reported with the reference's vm-budget
/// wording so the reset trigger (`message.includes("Script execution timed out")`) matches.
fn normalize_caught<'js>(ctx: &Ctx<'js>, sync_timeout_ms: u64) -> ReplError {
    normalize_error_value(ctx, ctx.catch(), sync_timeout_ms)
}

fn normalize_error_value<'js>(ctx: &Ctx<'js>, v: Value<'js>, sync_timeout_ms: u64) -> ReplError {
    if v.is_exception() || v.is_error() {
        if let Ok(ex) = Exception::from_value(v.clone()) {
            let msg = ex.message().unwrap_or_default();
            if msg.contains("interrupted") {
                return ReplError {
                    name: "Error".into(),
                    message: format!("Script execution timed out after {sync_timeout_ms}ms"),
                    stack: None,
                };
            }
            return ReplError {
                name: ex_name(&ex),
                message: msg,
                stack: ex.stack().map(|s| s.to_string()),
            };
        }
    }
    if v.is_object() {
        if let Ok(o) = v.get::<Object>() {
            let name: Option<String> = o.get("name").ok().flatten();
            let message: Option<String> = o.get("message").ok().flatten();
            let stack: Option<String> = o.get("stack").ok().flatten();
            return ReplError {
                name: name.unwrap_or_else(|| "Error".into()),
                message: message.unwrap_or_else(|| js_string(ctx, v.clone())),
                stack,
            };
        }
    }
    ReplError { name: "Error".into(), message: js_string(ctx, v), stack: None }
}

fn ex_name(ex: &Exception<'_>) -> String {
    let o = ex.as_object();
    let name: Result<Option<String>, _> = o.get("name");
    name.ok().flatten().unwrap_or_else(|| "Error".into())
}

/// Exact `String(v)` via the injected shim.
fn js_string<'js>(ctx: &Ctx<'js>, v: Value<'js>) -> String {
    let f: Result<Function, _> = ctx.globals().get("__reev_string");
    match f {
        Ok(f) => f.call::<_, String>((v,)).unwrap_or_else(|_| "[unprintable]".into()),
        Err(_) => "[unprintable]".into(),
    }
}

/// TS `stringifyReplResult`, via the in-context JS shim for exact JS semantics.
fn stringify_result<'js>(ctx: &Ctx<'js>, v: Value<'js>) -> Option<String> {
    let f: Function = ctx.globals().get("__reev_stringify").ok()?;
    let out = f.call::<_, Value>((v,)).ok()?;
    if out.is_undefined() {
        return None;
    }
    out.get::<String>().ok()
}

/// serde_json → JS value (via JSON.parse for object/array fidelity).
fn json_to_js<'js>(ctx: &Ctx<'js>, v: &Json) -> Value<'js> {
    let s = serde_json::to_string(v).unwrap_or_else(|_| "null".into());
    let quoted = serde_json::to_string(&s).unwrap();
    ctx.eval::<Value, _>(format!("JSON.parse({quoted})").into_bytes())
        .unwrap_or_else(|_| Value::new_undefined(ctx.clone()))
}

// ---------- installed globals ----------

/// Pure-JS layer: stringify helper (TS stringifyReplResult), String export, queueMicrotask.
fn install_shims(ctx: &Ctx<'_>) {
    let _ = ctx.eval::<(), _>(
        r#"
globalThis.__reev_string = String;
globalThis.__reev_stringify = function (v) {
  if (v === undefined) return undefined;
  if (typeof v === "string") return v;
  if (ArrayBuffer.isView(v) && !(v instanceof DataView)) {
    const name = v.constructor && v.constructor.name ? v.constructor.name : "Uint8Array";
    const n = Math.min(v.length, 100);
    const parts = [];
    for (let i = 0; i < n; i++) parts.push(String(v[i]));
    let s = name + "(" + v.length + ") [ " + parts.join(", ");
    if (v.length > 100) s += ", … " + (v.length - 100) + " more items";
    return s + " ]";
  }
  try {
    const j = JSON.stringify(v, null, 2);
    return j === undefined ? String(v) : j;
  } catch {
    return String(v);
  }
};
globalThis.queueMicrotask = function (cb) { Promise.resolve().then(cb); };
globalThis.globalThis = globalThis;

"#
        .as_bytes(),
    );
}

/// console tee (TS: log/info/warn/error/debug → emit into the current sink).
fn install_console(ctx: &Ctx<'_>, sink: &Rc<RefCell<Option<Rc<RefCell<Sink>>>>>) {
    let s = sink.clone();
    let emit = Function::new(ctx.clone(), move |text: String| {
        if let Some(cell) = s.borrow().as_ref() {
            cell.borrow_mut().write(&text);
        }
    })
    .expect("fn");
    {
        ctx.globals().set("__reev_console_write", emit).expect("set");
        let _ = ctx.eval::<(), _>(
            r#"
(function () {
  const w = globalThis.__reev_console_write;
  const fmt = (args) => args.map((a) => typeof a === "string" ? a : (globalThis.__reev_stringify(a) ?? "undefined")).join(" ");
  const tee = (...args) => w(fmt(args));
  globalThis.console = { log: tee, info: tee, warn: tee, error: tee, debug: tee };
})();

"#
            .as_bytes(),
        );
    }
}

/// nodeRepl API (TS buildContext's nodeReplApi): cwd/homeDir/tmpDir/requestMeta/
/// write/emitImage/emitStructuredResult/setResponseMeta. Validation wordings verbatim.
fn install_node_repl_api(ctx: &Ctx<'_>, sink: &Rc<RefCell<Option<Rc<RefCell<Sink>>>>>) {
    let cwd =
        std::env::current_dir().map(|p| p.display().to_string()).unwrap_or_else(|_| ".".into());
    let home = std::env::var("HOME").unwrap_or_default();
    let tmp = std::env::temp_dir().display().to_string();

    let s = sink.clone();
    let push_image = Function::new(ctx.clone(), move |base64: String, mime: String| {
        if let Some(cell) = s.borrow().as_ref() {
            cell.borrow_mut().images.push(ReplImage { base64, mime_type: mime });
        }
    })
    .expect("fn");
    let s = sink.clone();
    let push_structured = Function::new(ctx.clone(), move |json: String| {
        if let Some(cell) = s.borrow().as_ref() {
            if let Ok(v) = serde_json::from_str::<Json>(&json) {
                cell.borrow_mut().structured_results.push(v);
            }
        }
    })
    .expect("fn");
    let s = sink.clone();
    let merge_meta = Function::new(ctx.clone(), move |json: String| {
        if let Some(cell) = s.borrow().as_ref() {
            if let Ok(Json::Object(m)) = serde_json::from_str::<Json>(&json) {
                let mut b = cell.borrow_mut();
                for (k, v) in m {
                    b.response_meta.insert(k, v);
                }
            }
        }
    })
    .expect("fn");

    {
        let g = ctx.globals();
        g.set("__reev_emit_image", push_image).expect("set");
        g.set("__reev_emit_structured", push_structured).expect("set");
        g.set("__reev_merge_meta", merge_meta).expect("set");
        let script = format!(
            r#"
(function () {{
  const b64encode = (bytes) => {{
    const A = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let out = "";
    const arr = Array.from(bytes);
    for (let i = 0; i < arr.length; i += 3) {{
      const a = arr[i], b = i + 1 < arr.length ? arr[i + 1] : undefined, c = i + 2 < arr.length ? arr[i + 2] : undefined;
      const n = (a << 16) | ((b ?? 0) << 8) | (c ?? 0);
      out += A[(n >> 18) & 63] + A[(n >> 12) & 63] + (b === undefined ? "=" : A[(n >> 6) & 63]) + (c === undefined ? "=" : A[n & 63]);
    }}
    return out;
  }};
  globalThis.nodeRepl = {{
    cwd: {cwd},
    homeDir: {home},
    tmpDir: {tmp},
    requestMeta: {{}},
    write: (text) => globalThis.__reev_console_write(String(text)),
    emitImage: (image) => {{
      const direct = (ArrayBuffer.isView(image) && !(image instanceof DataView)) || Array.isArray(image) ? image : null;
      const rec = direct !== null ? {{ bytes: direct }} : (image ?? {{}});
      let base64 = null;
      let dataUrlMimeType = undefined;
      if (typeof rec.dataUrl === "string") {{
        const m = /^data:([^;,]+);base64,(.+)$/u.exec(rec.dataUrl);
        if (m) {{ dataUrlMimeType = m[1]; base64 = m[2]; }}
      }} else if (typeof rec.base64 === "string" && rec.base64.length > 0) {{
        base64 = rec.base64;
      }} else if (rec.bytes != null) {{
        try {{ base64 = b64encode(rec.bytes); }} catch {{ base64 = null; }}
      }}
      if (!base64) {{
        throw new TypeError("nodeRepl.emitImage requires bytes, dataUrl, {{ base64 }}, or {{ bytes }}; e.g. emitImage(await tab.screenshot())");
      }}
      const mimeType = typeof rec.mimeType === "string" && rec.mimeType ? rec.mimeType : (dataUrlMimeType ?? "image/png");
      globalThis.__reev_emit_image(base64, mimeType);
    }},
    emitStructuredResult: (result) => {{
      if (!result || typeof result !== "object" || Array.isArray(result)) {{
        throw new TypeError("nodeRepl.emitStructuredResult requires a result object");
      }}
      if (!Array.isArray(result.content)) {{
        throw new TypeError("nodeRepl.emitStructuredResult requires a content array");
      }}
      for (const block of result.content) {{
        if (!block || typeof block !== "object" || typeof block.type !== "string") {{
          throw new TypeError("nodeRepl.emitStructuredResult content blocks require a type");
        }}
      }}
      globalThis.__reev_emit_structured(JSON.stringify(result));
    }},
    setResponseMeta: (meta) => {{
      if (!meta || typeof meta !== "object" || Array.isArray(meta)) {{
        throw new TypeError("nodeRepl.setResponseMeta requires a plain object");
      }}
      globalThis.__reev_merge_meta(JSON.stringify(meta));
    }},
  }};
}})();
"#,
            cwd = serde_json::to_string(&cwd).unwrap(),
            home = serde_json::to_string(&home).unwrap(),
            tmp = serde_json::to_string(&tmp).unwrap(),
        );
        let _ = ctx.eval::<(), _>(script.into_bytes());
    }
}

/// setTimeout/clearTimeout/setInterval/clearInterval, scoped per kernel generation.
fn install_timers(ctx: &Ctx<'_>, timers: &Rc<RefCell<Timers>>) {
    fn register_timer(
        timers: &Rc<RefCell<Timers>>,
        interval: bool,
        cb: Persistent<Function<'static>>,
        delay: Option<f64>,
        rest: Rest<Persistent<Value<'static>>>,
    ) -> rquickjs::Result<u64> {
        let ms = delay.unwrap_or(0.0);
        let ms = if ms.is_nan() || ms < 0.0 { 0u64 } else { ms as u64 };
        let args: Vec<_> = rest.0;
        let mut tm = timers.borrow_mut();
        tm.next_id += 1;
        let id = tm.next_id;
        tm.live.insert(
            id,
            Timer {
                fire_at: Instant::now() + Duration::from_millis(ms),
                interval: if interval { Some(ms.max(1)) } else { None },
                callback: cb,
                args,
            },
        );
        Ok(id)
    }
    let make = |interval: bool| {
        let t = timers.clone();
        Function::new(ctx.clone(), move |cb, delay, rest| {
            register_timer(&t, interval, cb, delay, rest)
        })
        .expect("fn")
    };
    let set_timeout = make(false);
    let set_interval = make(true);
    let t = timers.clone();
    let clear = Function::new(ctx.clone(), move |id: Option<u64>| {
        if let Some(id) = id {
            t.borrow_mut().live.remove(&id);
        }
    })
    .expect("fn");
    {
        let g = ctx.globals();
        g.set("setTimeout", set_timeout).expect("set");
        g.set("setInterval", set_interval).expect("set");
        g.set("clearTimeout", clear.clone()).expect("set");
        g.set("clearInterval", clear).expect("set");
    }
}

/// require/importModule: no modules under the no-Node ruling — clear error that says what to use
/// instead. The opening is unchanged ("<kind> is not available in the embedded REPL") so a line
/// the model has already seen still matches, and one text names both stubs because the model may
/// try either.
fn install_module_stubs(ctx: &Ctx<'_>) {
    {
        let _ = ctx.eval::<(), _>(
            r#"
(function () {
  const unavailable = (kind) => () => {
    throw new Error(kind + " is not available in the embedded REPL: this build runs QuickJS with no package registry and no builtin modules, so neither require nor importModule exists. Use the Read/Write/Edit tools for files, Bash for shell commands, WebFetch for HTTP; this REPL is for plain JavaScript.");
  };
  globalThis.require = unavailable("require");
  globalThis.importModule = unavailable("importModule");
})();

"#
            .as_bytes(),
        );
    }
}

#[cfg(all(test, feature = "quickjs"))]
mod tests {
    use super::*;

    fn session() -> JsReplSession {
        JsReplSession::new().expect("session")
    }

    fn run(s: &mut JsReplSession, code: &str) -> ReplRunResult {
        s.run(code, 30_000, json!({}), None)
    }

    #[test]
    fn persists_bindings_across_runs() {
        let mut s = session();
        let r = run(&mut s, "globalThis.x = 41");
        assert!(r.error.is_none(), "{:?}", r.error);
        let r = run(&mut s, "x + 1");
        assert_eq!(r.result.as_deref(), Some("42"));
        assert!(r.error.is_none());
    }

    #[test]
    fn let_declarations_persist_via_instrumentation() {
        let mut s = session();
        let r = run(&mut s, "let y = 10; const z = 5;");
        assert!(r.error.is_none(), "{:?}", r.error);
        let r = run(&mut s, "y * z");
        assert_eq!(r.result.as_deref(), Some("50"));
    }

    #[test]
    fn completion_values_stringify_like_js() {
        let mut s = session();
        let r = run(&mut s, "({ a: 1, b: [2, 3] })");
        assert_eq!(r.result.as_deref(), Some("{\n  \"a\": 1,\n  \"b\": [\n    2,\n    3\n  ]\n}"));
        let r = run(&mut s, "1 + 1");
        assert_eq!(r.result.as_deref(), Some("2"));
        let r = run(&mut s, "undefined");
        assert_eq!(r.result, None);
    }

    #[test]
    fn arabic_strings_round_trip() {
        let mut s = session();
        let r = run(&mut s, "'مرحبا بالعالم'");
        assert_eq!(r.result.as_deref(), Some("مرحبا بالعالم"));
        let r = run(&mut s, "({ رسالة: 'اختبار', طول: 5 })");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.result.as_deref().unwrap().contains("رسالة"));
    }

    #[test]
    fn console_tee_collects_logs() {
        let mut s = session();
        let r = run(&mut s, "console.log('مرحبا', 1); console.log({ a: 1 });");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert!(r.logs.contains("مرحبا 1"), "{}", r.logs);
        assert!(r.logs.contains("{\n  \"a\": 1\n}"), "{}", r.logs);
    }

    #[test]
    fn noderepl_write_and_response_meta() {
        let mut s = session();
        let r = run(
            &mut s,
            "nodeRepl.write('hello'); nodeRepl.setResponseMeta({ a: 1 }); nodeRepl.setResponseMeta({ b: 'ثانٍ' });",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.logs, "hello");
        assert_eq!(r.response_meta.get("a"), Some(&json!(1)));
        assert_eq!(r.response_meta.get("b"), Some(&json!("ثانٍ")));
    }

    #[test]
    fn emit_image_variants() {
        let mut s = session();
        let r = run(&mut s, "nodeRepl.emitImage({ base64: 'QUJD', mimeType: 'image/png' })");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(
            r.images,
            vec![ReplImage { base64: "QUJD".into(), mime_type: "image/png".into() }]
        );
        let r = run(&mut s, "nodeRepl.emitImage({ dataUrl: 'data:image/jpeg;base64,RA==' })");
        assert_eq!(
            r.images,
            vec![ReplImage { base64: "RA==".into(), mime_type: "image/jpeg".into() }]
        );
        let r = run(&mut s, "nodeRepl.emitImage({ bytes: [65, 66, 67] })");
        assert_eq!(
            r.images,
            vec![ReplImage { base64: "QUJD".into(), mime_type: "image/png".into() }]
        );
    }

    #[test]
    fn emit_structured_result_validates() {
        let mut s = session();
        let r = run(
            &mut s,
            "nodeRepl.emitStructuredResult({ content: [{ type: 'text', text: 'hi' }], answer: 42 })",
        );
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.structured_results.len(), 1);
        assert_eq!(r.structured_results[0]["answer"], json!(42));

        let r = run(&mut s, "nodeRepl.emitStructuredResult([1])");
        let e = r.error.expect("error");
        assert_eq!(e.name, "TypeError");
        assert_eq!(e.message, "nodeRepl.emitStructuredResult requires a result object");

        let r = run(&mut s, "nodeRepl.emitStructuredResult({})");
        let e = r.error.expect("error");
        assert_eq!(e.message, "nodeRepl.emitStructuredResult requires a content array");

        let r = run(&mut s, "nodeRepl.emitStructuredResult({ content: [{}] })");
        let e = r.error.expect("error");
        assert_eq!(e.message, "nodeRepl.emitStructuredResult content blocks require a type");
    }

    #[test]
    fn emit_image_typeerror_wording_verbatim() {
        let mut s = session();
        let r = run(&mut s, "nodeRepl.emitImage()");
        let e = r.error.expect("error");
        assert_eq!(e.name, "TypeError");
        assert_eq!(
            e.message,
            "nodeRepl.emitImage requires bytes, dataUrl, { base64 }, or { bytes }; e.g. emitImage(await tab.screenshot())"
        );
        let r = run(&mut s, "nodeRepl.setResponseMeta([])");
        let e = r.error.expect("error");
        assert_eq!(e.message, "nodeRepl.setResponseMeta requires a plain object");
    }

    #[test]
    fn set_timeout_await_completes() {
        let mut s = session();
        let r = run(&mut s, "await new Promise((r) => setTimeout(r, 5)); 'done'");
        assert!(r.error.is_none(), "{:?}", r.error);
        assert_eq!(r.result.as_deref(), Some("done"));
    }

    #[test]
    fn set_timeout_args_pass_through() {
        let mut s = session();
        let r = run(
            &mut s,
            "await new Promise((r) => setTimeout(r, 1, 'a', 2)).then(([a, b]) => a + b)",
        );
        // setTimeout's extra args go to the callback; the promise resolves with the callback args
        let r2 = run(&mut s, "await new Promise((r) => setTimeout((x, y) => r(x + y), 1, 'a', 2))");
        assert_eq!(r2.result.as_deref(), Some("a2"));
        let _ = r;
    }

    #[test]
    fn sync_timeout_resets_kernel_with_verbatim_suffix() {
        let mut s = session();
        let r = run(&mut s, "globalThis.keep = 7");
        assert!(r.error.is_none());
        let r = s.run("while (true) {}", 50, json!({}), None);
        let e = r.error.expect("error");
        assert!(
            e.message.starts_with("Script execution timed out after 50ms"),
            "{}",
            e.message
        );
        assert!(
            e.message.ends_with(
                "; kernel reset, all previous bindings were cleared; reinitialize browser/tab bindings before rerunning"
            ),
            "{}",
            e.message
        );
        // bindings were cleared by the kernel reset
        let r = run(&mut s, "typeof keep");
        assert_eq!(r.result.as_deref(), Some("undefined"));
    }

    #[test]
    fn thrown_errors_normalize_without_reset() {
        let mut s = session();
        run(&mut s, "globalThis.keep = 7");
        let r = run(&mut s, "throw new TypeError('boom')");
        let e = r.error.expect("error");
        assert_eq!(e.name, "TypeError");
        assert_eq!(e.message, "boom");
        assert!(!e.message.contains("kernel reset"));
        let r = run(&mut s, "keep");
        assert_eq!(r.result.as_deref(), Some("7"));
    }

    #[test]
    fn cancel_produces_abort_error_and_resets() {
        let mut s = session();
        let flag = Arc::new(AtomicBool::new(true));
        let r = s.run("1 + 1", 30_000, json!({}), Some(&flag));
        let e = r.error.expect("error");
        assert_eq!(e.name, "AbortError");
        assert!(e.message.starts_with("aborted"));
        assert!(e.message.ends_with("before rerunning"));
    }

    #[test]
    fn disposed_session_reports_verbatim_error() {
        let mut s = session();
        s.dispose();
        let r = run(&mut s, "1 + 1");
        let e = r.error.expect("error");
        assert_eq!(e.name, "DisposedError");
        assert_eq!(e.message, "REPL session 已释放");
    }

    #[test]
    fn require_and_import_module_throw_clear_errors() {
        let mut s = session();
        let r = run(&mut s, "require('fs')");
        let e = r.error.expect("error");
        // The opening is unchanged, so a line the model has already seen still matches.
        assert!(e.message.starts_with("require is not available in the embedded REPL"), "{}", e.message);
        // And it says what to do instead, naming both stubs in one text.
        assert!(e.message.contains("importModule"), "{}", e.message);
        assert!(e.message.contains("Read/Write/Edit") && e.message.contains("Bash"), "{}", e.message);
        assert!(!e.message.to_lowercase().contains("node"), "{}", e.message);
        let r = run(&mut s, "importModule('x')");
        let e = r.error.expect("error");
        assert!(e.message.starts_with("importModule is not available in the embedded REPL"), "{}", e.message);
        assert!(e.message.contains("require"), "{}", e.message);
    }

    #[test]
    fn dynamic_import_rewritten_or_clear() {
        let mut s = session();
        // instrument rewrites import() to importModule(); the stub then throws the clear error
        let r = run(&mut s, "await import('fs')");
        let e = r.error.expect("error");
        assert!(e.message.contains("is not available in the embedded REPL"), "{}", e.message);
    }

    #[test]
    fn request_meta_visible_and_cleared_between_runs() {
        let mut s = session();
        let r = s.run("nodeRepl.requestMeta.chatId", 30_000, json!({ "chatId": "شات-1" }), None);
        assert_eq!(r.result.as_deref(), Some("شات-1"));
        let r = run(&mut s, "typeof nodeRepl.requestMeta.chatId");
        assert_eq!(r.result.as_deref(), Some("undefined"));
    }

    #[test]
    fn stringify_typed_array_matches_node_shape() {
        let mut s = session();
        let r = run(&mut s, "new Uint8Array([1, 2, 255])");
        assert_eq!(r.result.as_deref(), Some("Uint8Array(3) [ 1, 2, 255 ]"));
    }
}


