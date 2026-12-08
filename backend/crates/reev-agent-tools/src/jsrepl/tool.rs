//! The `js` tool entry (TS `tool/handlers/node-repl.ts` + `node-repl-model-content.ts`),
//! on the embedded QuickJS session (`session.rs`, the no-Node ruling).
//!
//! Handler shape mirrors the reference: one fresh `JsReplSession` per call (reference 0.6.0,
//! "the tool surface collapsed to only `js`" - a persistent kernel could be poisoned with no way
//! back, so the reference made poisoning impossible instead of shipping a reset),
//! `syncTimeoutMs = min(timeout_ms ?? 30_000, 120_000)`, requestMeta stamped per call, and a
//! structured `JsOutput` returned without throwing for script errors.
//!
//! Documented deviations (all forced by missing ports, tracked for part D):
//! - `agent.browsers` globals injection ships with the browser bridge wiring (part D);
//! - `persistBrowserScreenshotPaths` needs the executor artifact store this crate does not
//!   have (see `result_budget.rs`): `browserScreenshotPaths` stays empty until then;
//! - the image content blocks of `formatModelContent` have no channel in `ToolOutput`: the
//!   text projection is letter-for-letter identical and the images ride in `meta` (the
//!   structured `JsOutput`) for the engine to project;
//! - `workspaceRoot` has no `ToolCtx` counterpart: the session cwd stands in for both
//!   `workingDirectory` and `workspaceRoot`;
//! - QuickJS runtimes are single-threaded (`Rc` inside, and the crate forbids `unsafe`), so
//!   each session lives on its own worker thread and calls are dispatched over channels; cell
//!   execution stays single-threaded per session, exactly like the reference's one event loop.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::Duration;
use std::sync::Arc;
use std::thread::JoinHandle;

use serde_json::{json, Map, Value};

use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};

use super::session::{JsReplSession, ReplError, ReplRunResult};

/// TS `JS_MAX_MODEL_OUTPUT_BYTES` (handlers/node-repl.ts): browser-use documentation overflowed
/// the old 30 KB cap, so the model budget is 64 KiB. The registry's result-budget stage reads
/// the same number from the dumped contract (`resultBudget.maxModelBytes`); this constant is
/// for the truncation tests and the part-D wiring.
pub const JS_MAX_MODEL_OUTPUT_BYTES: usize = 64 * 1024;

/// Ceiling on live QuickJS kernels, including wedged ones we detached from. A wedged worker
/// cannot be killed from outside: QuickJS is single-threaded and the crate forbids `unsafe`, so
/// there is no interrupt hook. Refusing to start another kernel is the only bound available, and
/// it has to be a loud failure rather than a silent detach, or a long session grows one kernel
/// per timed-out call and nobody notices until the device does.
pub const MAX_LIVE_KERNELS: usize = 8;

/// TS `timeout.defaultMs` / `timeout.maxMs`.
const DEFAULT_TIMEOUT_MS: u64 = 30_000;
const MAX_TIMEOUT_MS: u64 = 120_000;

enum WorkerMsg {
    Run {
        code: String,
        sync_timeout_ms: u64,
        request_meta: Value,
        cancel: Option<Arc<AtomicBool>>,
        reply: mpsc::Sender<ReplRunResult>,
    },
    Dispose,
}

/// Counts a kernel for as long as its worker thread is alive, wedged or not. Held inside the
/// thread, so a thread that never returns keeps its count and a thread that finishes gives it back.
struct LiveGuard(Arc<AtomicUsize>);

impl Drop for LiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// One session worker: owns the `JsReplSession` on its own thread (QuickJS is `!Send`).
struct ReplWorker {
    inbox: mpsc::Sender<WorkerMsg>,
    thread: Option<JoinHandle<()>>,
}

impl ReplWorker {
    fn spawn(live: Arc<AtomicUsize>) -> Self {
        let (tx, rx) = mpsc::channel::<WorkerMsg>();
        let thread = std::thread::Builder::new()
            .name("reev-js-repl".into())
            .spawn(move || {
                let _live = LiveGuard(live);
                let mut session = match JsReplSession::new() {
                    Ok(s) => s,
                    Err(e) => {
                        // Report the construction failure on every Run, like a disposed session
                        // reports its error, until the tool disposes us.
                        while let Ok(msg) = rx.recv() {
                            match msg {
                                WorkerMsg::Run { reply, .. } => {
                                    let _ = reply.send(ReplRunResult {
                                        logs: String::new(),
                                        error: Some(ReplError {
                                            name: "Error".into(),
                                            message: e.clone(),
                                            stack: None,
                                        }),
                                        ..Default::default()
                                    });
                                }
                                WorkerMsg::Dispose => break,
                            }
                        }
                        return;
                    }
                };
                while let Ok(msg) = rx.recv() {
                    match msg {
                        WorkerMsg::Run { code, sync_timeout_ms, request_meta, cancel, reply } => {
                            // A QuickJS panic must not kill the worker: without the guard every
                            // later js call would fail with "REPL worker is gone". Rebuild the
                            // kernel so the next call starts clean.
                            let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                session.run(&code, sync_timeout_ms, request_meta, cancel.as_ref())
                            }));
                            let result = match run_result {
                                Ok(r) => r,
                                Err(_) => match JsReplSession::new() {
                                    Ok(s) => {
                                        session = s;
                                        ReplRunResult {
                                            logs: String::new(),
                                            error: Some(ReplError {
                                                name: "Error".into(),
                                                message: "js: the REPL panicked; the session was reset".into(),
                                                stack: None,
                                            }),
                                            ..Default::default()
                                        }
                                    }
                                    Err(e) => ReplRunResult {
                                        logs: String::new(),
                                        error: Some(ReplError { name: "Error".into(), message: e, stack: None }),
                                        ..Default::default()
                                    },
                                },
                            };
                            if reply.send(result).is_err() {
                                // The caller is gone (a detached, wedged call): dispose the kernel
                                // before the thread ends, so a worker that outlives its caller never
                                // leaves a kernel behind it.
                                session.dispose();
                                break;
                            }
                        }
                        WorkerMsg::Dispose => {
                            session.dispose();
                            break;
                        }
                    }
                }
            })
            .expect("spawn js repl worker");
        Self { inbox: tx, thread: Some(thread) }
    }

    /// Timeout path: stop the worker without waiting for it. A wedged kernel must not park the
    /// tool call inside `join`; dropping the handle detaches the thread and its kernel with it.
    fn abandon(mut self) {
        let _ = self.inbox.send(WorkerMsg::Dispose);
        self.thread.take();
    }

    /// TS `disposeNodeReplSession`: dispose the kernel and stop the worker thread.
    fn shutdown(&mut self) {
        let _ = self.inbox.send(WorkerMsg::Dispose);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for ReplWorker {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// The `js` tool. Every call gets its own kernel and disposes it: no session map, so there is
/// nothing to poison and nothing to leak between calls or between sessions.
pub struct JsTool {
    /// Every kernel that exists right now, wedged or healthy (see `MAX_LIVE_KERNELS`).
    live: Arc<AtomicUsize>,
}

impl JsTool {
    pub fn new() -> Self {
        Self { live: Arc::new(AtomicUsize::new(0)) }
    }

    /// Admit one more kernel, or refuse. The refusal names the count and the way out, because a
    /// silent detach is how a bounded resource becomes an unbounded one.
    fn admit(&self) -> Result<(), ToolError> {
        let now = self.live.fetch_add(1, Ordering::SeqCst) + 1;
        if now > MAX_LIVE_KERNELS {
            self.live.fetch_sub(1, Ordering::SeqCst);
            return Err(ToolError::Failed(format!(
                "js: {MAX_LIVE_KERNELS} kernels are still alive (earlier calls that could not be interrupted); refusing to start another. Restart the app to recover."
            )));
        }
        Ok(())
    }
}

impl Default for JsTool {
    fn default() -> Self {
        Self::new()
    }
}

/// The runtime input schema (TS `JsRuntimeInputSchema`): the model contract with `title`
/// optional (legacy calls and third-party providers may lack it), still `.strict()`.
fn runtime_input_schema() -> Value {
    let mut schema = crate::contract::get("js").map(|c| c.input_schema.clone()).unwrap_or_else(|| {
        json!({"type":"object","properties":{"code":{"type":"string"}},"required":["code"],"additionalProperties":false})
    });
    if let Some(req) = schema.get_mut("required").and_then(Value::as_array_mut) {
        req.retain(|k| k.as_str() != Some("title"));
    }
    schema
}

fn invalid_input(input: &Value) -> Option<ToolError> {
    crate::contract::validate(&runtime_input_schema(), input)
        .err()
        .map(|v| ToolError::InvalidInput(crate::contract::format_violations("Invalid input for js:", &v)))
}

/// The view of a `JsOutput` the model-content formatter reads (TS `formatJsModelContent`'s
/// `output` parameter).
pub struct JsOutputView<'a> {
    pub result: Option<&'a str>,
    pub logs: &'a str,
    pub error: Option<&'a ReplError>,
    pub browser_screenshot_paths: &'a [String],
    /// Image blocks come before the text block in the reference; here images travel in `meta`,
    /// so the formatter only needs to know they exist (they do not change the text).
    pub has_images: bool,
}

impl<'a> JsOutputView<'a> {
    fn of(run: &'a ReplRunResult) -> Self {
        Self {
            result: run.result.as_deref(),
            logs: &run.logs,
            error: run.error.as_ref(),
            browser_screenshot_paths: &[],
            has_images: !run.images.is_empty(),
        }
    }
}

/// TS `formatJsModelContent` (the text projection; image blocks documented above).
///
/// The stack's first line already repeats `name: message`; appending the full stack would show
/// the model the same error body twice. `message` may span multiple lines (locator context), so
/// the whole `name: message` header is stripped, never just the first line.
pub fn format_js_model_content(o: &JsOutputView) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(error) = o.error {
        let header = format!("{}: {}", error.name, error.message);
        parts.push(header.clone());
        let frames = error.stack.as_ref().map(|stack| {
            let with_header = format!("{header}\n");
            if stack.starts_with(&with_header) {
                stack[with_header.len()..].trim_end().to_string()
            } else {
                stack.split('\n').skip(1).collect::<Vec<_>>().join("\n").trim_end().to_string()
            }
        });
        if let Some(frames) = frames {
            if !frames.trim().is_empty() {
                parts.push(frames);
            }
        }
    }
    if !o.logs.is_empty() {
        parts.push(o.logs.to_string());
    }
    if let Some(result) = o.result {
        parts.push(format!("=> {result}"));
    }
    if !o.browser_screenshot_paths.is_empty() {
        parts.push(
            o.browser_screenshot_paths
                .iter()
                .map(|path| format!("Browser screenshot saved to: {path}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    if parts.is_empty() {
        "(no output)".to_string()
    } else {
        parts.join("\n")
    }
}

/// Assemble the structured `JsOutput` (TS `jsHandler`'s return): optional keys omitted exactly
/// like the reference spreads — `result` only when defined, `error` only when present, `images`
/// and `responseMeta` only when non-empty, `logs` always.
fn js_output_json(run: &ReplRunResult) -> Value {
    let mut out = Map::new();
    if let Some(result) = &run.result {
        out.insert("result".into(), json!(result));
    }
    out.insert("logs".into(), json!(run.logs));
    if let Some(error) = &run.error {
        let mut eo = Map::new();
        eo.insert("name".into(), json!(error.name));
        eo.insert("message".into(), json!(error.message));
        if let Some(stack) = &error.stack {
            eo.insert("stack".into(), json!(stack));
        }
        out.insert("error".into(), Value::Object(eo));
    }
    if !run.images.is_empty() {
        out.insert(
            "images".into(),
            run.images
                .iter()
                .map(|i| json!({"base64": i.base64, "mimeType": i.mime_type}))
                .collect(),
        );
    }
    // browserScreenshotPaths: empty until the artifact-store port (part D), and omitted when
    // empty, like the reference.
    if !run.response_meta.is_empty() {
        out.insert("responseMeta".into(), Value::Object(run.response_meta.clone()));
    }
    Value::Object(out)
}

/// Provider-visible rewording of the reference `js` description (see `JsTool::description`).
/// Pure text: this runtime has no module loader, so the Node and `importModule` sentences would
/// send the model looking for something that is not there.
fn quickjs_wording(base: &str) -> String {
    base.replace(
        "Run JavaScript in a persistent Node REPL session.",
        "Run JavaScript in a fresh embedded JavaScript session (QuickJS: standard ECMAScript only, no npm packages, no builtin modules).",
    )
    .replace(
        "Top-level await is supported; top-level `const`/`let`/`var`/`function`/`class` declarations persist across calls, as does anything assigned to globalThis.*.",
        "Every call starts a fresh kernel: nothing you declared in an earlier call is visible here, and neither is anything assigned to globalThis.*. Top-level await is supported; define what you need inside the same call.",
    )
    .replace(
        "Use await importModule('...') to load modules.",
        "There is no require and no importModule here. Use the Read/Write/Edit tools for files, Bash for shell commands, WebFetch/WebSearch for HTTP, and this REPL for plain JavaScript.",
    )
}

/// Provider-visible `js` input schema: the contract clone with the Node wording removed.
fn quickjs_input_schema() -> Value {
    let mut schema =
        crate::contract::get("js").map(|c| c.input_schema.clone()).unwrap_or_else(|| json!({"type":"object"}));
    if let Some(code) = schema.get_mut("properties").and_then(Value::as_object_mut).and_then(|p| p.get_mut("code")) {
        code["description"] = json!("JavaScript code to execute in the embedded JavaScript session");
    }
    schema
}

impl Tool for JsTool {
    fn name(&self) -> &str {
        "js"
    }

    fn description(&self) -> String {
        // buildJsToolDescription: contract base (letter-for-letter) plus the browser-use
        // suffix when the broker env is present (reference: browserControlPort set).
        //
        // CONTRACT DEVIATION (owner decision 2026-12-05, no-Node ruling): the reference text
        // promises a Node REPL and `importModule`, which this build does not have (QuickJS, no
        // module system). The dump stays letter-for-letter; only the provider-visible wording is
        // rewritten, so the model is told what to use instead of guessing at modules.
        let base = crate::contract::get("js")
            .and_then(|c| c.meta.get("description"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        crate::jsrepl::browser::describe(&quickjs_wording(&base), crate::jsrepl::browser::browser_enabled())
    }

    fn input_schema(&self) -> Value {
        // CONTRACT DEVIATION (same decision): the parameter text named the Node REPL.
        quickjs_input_schema()
    }

    fn kind(&self) -> ToolKind {
        ToolKind::Exec
    }

    /// The matched text for permission rules is the code itself (TS `patternSources: ["input"]`
    /// over the code-bearing input), like Bash's command.
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("code").and_then(Value::as_str).map(str::to_string)
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        if let Some(e) = invalid_input(&input) {
            return Err(e);
        }
        let code = input.get("code").and_then(Value::as_str).unwrap_or_default().to_string();
        let title = input.get("title").and_then(Value::as_str).map(str::to_string);
        let timeout_ms = input.get("timeout_ms").and_then(Value::as_u64);

        let info = ctx.call.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let session_id = info.session_id.clone();

        let mut request_meta = Map::new();
        request_meta.insert("sessionId".into(), json!(session_id));
        if let Some(title) = title {
            request_meta.insert("title".into(), json!(title));
        }
        request_meta.insert("toolCallId".into(), json!(info.tool_call_id));
        request_meta.insert("traceId".into(), json!(info.trace_id));
        request_meta.insert("turnId".into(), json!(info.turn_id));
        let cwd = ctx.cwd().display().to_string();
        request_meta.insert("workingDirectory".into(), json!(cwd));
        request_meta.insert("workspaceRoot".into(), json!(cwd));

        // This clamp cannot fire: `invalid_input` above refuses any timeout_ms above the contract's
        // maximum, which is MAX_TIMEOUT_MS, so nothing larger ever arrives here. It stays as a second
        // statement of the ceiling, with the order made observable by the test below.
        let sync_timeout_ms = timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS).min(MAX_TIMEOUT_MS);

        // A fresh kernel for this call, disposed before we return. The reference reached the same
        // shape from the other end: `js_reset` was a fixed-success no-op because every call already
        // started clean, and a tool that always succeeds is a tool the model learns to lean on.
        self.admit()?;
        let mut worker = ReplWorker::spawn(self.live.clone());
        let (reply_tx, reply_rx) = mpsc::channel();
        worker
            .inbox
            .send(WorkerMsg::Run {
                code,
                sync_timeout_ms,
                request_meta: Value::Object(request_meta),
                cancel: Some(ctx.cancel.clone()),
                reply: reply_tx,
            })
            .map_err(|_| ToolError::Failed("js: REPL worker is gone".into()))?;
        // Bounded wait: a stuck worker (e.g. a wedged broker read) must not hang the tool
        // call past recovery. Grace covers a broker round trip on top of the sync budget.
        let run = match reply_rx.recv_timeout(Duration::from_millis(sync_timeout_ms + 65_000)) {
            Ok(r) => r,
            Err(_) => {
                worker.abandon();
                return Err(ToolError::Failed(
                    "js: REPL worker did not answer in time; the kernel was disposed".into(),
                ));
            }
        };
        worker.shutdown();

        // A script that threw is a failure and now says so. The result budget is applied by the
        // registry to every result, error or not, so the formatted error text is still trimmed by
        // exactly the same rule it was before - the flag changed, the truncation did not.
        let text = format_js_model_content(&JsOutputView::of(&run));
        let is_error = run.error.is_some();
        Ok(ToolOutput { text, is_error, meta: js_output_json(&run) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallInfo, ToolCtx};

    fn ctx(session_id: &str) -> ToolCtx {
        let ctx = crate::ctx_for_tests(std::path::Path::new("/tmp"));
        {
            let mut c = ctx.call.lock().unwrap();
            *c = CallInfo {
                session_id: session_id.into(),
                turn_id: "turn_test".into(),
                tool_call_id: "tool_test".into(),
                trace_id: "trace_test".into(),
                ..Default::default()
            };
        }
        ctx
    }

    fn meta_error(out: &ToolOutput) -> Option<&Value> {
        out.meta.get("error")
    }

    #[test]
    fn state_does_not_survive_between_calls() {
        // Fresh kernel per call: the second call cannot see what the first one declared. This is
        // the reference's 0.6.0 shape, where a poisoned context is impossible rather than resettable.
        let tool = JsTool::new();
        let c = ctx("s1");
        tool.call(&c, json!({"code": "globalThis.n = 10; var local = 10;"})).unwrap();
        let out = tool.call(&c, json!({"code": "typeof globalThis.n + '/' + typeof local;"})).unwrap();
        assert!(meta_error(&out).is_none(), "{}", out.text);
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("undefined/undefined"));
    }

    #[test]
    fn isolates_state_between_sessions() {
        let tool = JsTool::new();
        tool.call(&ctx("sA"), json!({"code": "globalThis.k = 'a';"})).unwrap();
        let out = tool.call(&ctx("sB"), json!({"code": "typeof globalThis.k;"})).unwrap();
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("undefined"));
    }

    #[test]
    fn exposes_timeout_title_and_request_response_meta() {
        let tool = JsTool::new();
        let out = tool
            .call(
                &ctx("s-meta"),
                json!({
                    "code": "nodeRepl.setResponseMeta({ panel: 'browser' }); nodeRepl.requestMeta.title;",
                    "timeout_ms": 1000,
                    "title": "Inspect page",
                }),
            )
            .unwrap();
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("Inspect page"));
        assert_eq!(out.meta.get("responseMeta"), Some(&json!({"panel": "browser"})));
    }

    #[test]
    fn title_required_in_model_schema_optional_at_runtime() {
        let tool = JsTool::new();
        let schema = tool.input_schema();
        let required: Vec<&str> =
            schema["required"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        assert!(required.contains(&"code") && required.contains(&"title"));
        // legacy runtime input without title still runs
        let out = tool.call(&ctx("s-legacy"), json!({"code": "1 + 1;"})).unwrap();
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("2"));
    }

    #[test]
    fn strict_runtime_schema_rejects_unknown_keys() {
        let tool = JsTool::new();
        let err = tool
            .call(&ctx("s-strict"), json!({"code": "1;", "command": "ls"}))
            .unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)), "{err}");
    }

    #[test]
    fn a_failing_script_reports_is_error_and_is_still_budget_trimmed() {
        let d = tempfile::tempdir().unwrap();
        let c = crate::ctx_for_tests(d.path());
        let r = crate::Registry::with_builtin();
        // the flag: a thrown error is a failure
        let o = r.execute(&c, "js", json!({"title": "boom", "code": "throw new Error('boom');"}));
        assert!(o.is_error, "a thrown script error must report isError true: {}", o.text);
        assert!(o.text.contains("boom"), "{}", o.text);
        // the budget: the same 8000-token trim as any other result, so flipping the flag did not
        // quietly remove the truncation that used to be the reason for the flag being false
        let code = format!("console.log('x'.repeat({}));", 200_000);
        let o = r.execute(&c, "js", json!({"title": "big", "code": code}));
        assert!(
            o.text.len() < 200_000,
            "the result must still be trimmed: {} bytes",
            o.text.len()
        );
        assert!(
            o.text.len() <= 26_400 + 400,
            "trimmed by the registry's 8000-token budget, not some new rule: {} bytes",
            o.text.len()
        );
    }

    #[test]
    fn title_length_counts_utf16_units() {
        let tool = JsTool::new();
        let long: String = "م".repeat(121);
        let err = tool.call(&ctx("s-t"), json!({"code": "1;", "title": long})).unwrap_err();
        assert!(matches!(err, ToolError::InvalidInput(_)), "{err}");
        let ok_title: String = "م".repeat(120);
        assert!(tool.call(&ctx("s-t2"), json!({"code": "1;", "title": ok_title})).is_ok());
    }

    #[test]
    fn returns_structured_error_without_throwing() {
        let tool = JsTool::new();
        let out = tool.call(&ctx("s4"), json!({"code": "throw new Error('boom');"})).unwrap();
        // A script that threw is a failure. The text is still the structured message rather than a
        // thrown ToolError, but the wire now says isError true so the model does not read it as a
        // successful run with an odd output.
        assert!(out.is_error);
        assert_eq!(
            meta_error(&out).and_then(|e| e.get("message")).and_then(Value::as_str),
            Some("boom")
        );
        assert!(out.text.starts_with("Error: boom"), "{}", out.text);
    }

    #[test]
    fn model_output_strips_repeated_error_header_keeps_frames() {
        let error = ReplError {
            name: "Error".into(),
            message: "Timeout waiting for locator\nlocator.fill failed for selector #search".into(),
            stack: Some(
                "Error: Timeout waiting for locator\nlocator.fill failed for selector #search\n    at click (browser.js:1:1)"
                    .into(),
            ),
        };
        let view = JsOutputView {
            result: None,
            logs: "",
            error: Some(&error),
            browser_screenshot_paths: &[],
            has_images: false,
        };
        assert_eq!(
            format_js_model_content(&view),
            "Error: Timeout waiting for locator\nlocator.fill failed for selector #search\n    at click (browser.js:1:1)"
        );
    }

    #[test]
    fn model_output_full_shape() {
        let run = ReplRunResult {
            result: Some("42".into()),
            logs: "log line".into(),
            ..Default::default()
        };
        assert_eq!(format_js_model_content(&JsOutputView::of(&run)), "log line\n=> 42");

        let empty = ReplRunResult::default();
        assert_eq!(format_js_model_content(&JsOutputView::of(&empty)), "(no output)");

        let with_paths = JsOutputView {
            result: None,
            logs: "",
            error: None,
            browser_screenshot_paths: &["/tmp/shot.png".to_string()],
            has_images: false,
        };
        assert_eq!(
            format_js_model_content(&with_paths),
            "Browser screenshot saved to: /tmp/shot.png"
        );
    }

    #[test]
    fn output_omits_empty_optional_fields() {
        let tool = JsTool::new();
        let out = tool.call(&ctx("s-omit"), json!({"code": "1 + 1;"})).unwrap();
        let meta = out.meta.as_object().unwrap();
        assert!(meta.contains_key("result") && meta.contains_key("logs"));
        assert!(!meta.contains_key("error"));
        assert!(!meta.contains_key("images"));
        assert!(!meta.contains_key("browserScreenshotPaths"));
        assert!(!meta.contains_key("responseMeta"));
    }

    #[test]
    fn sync_timeout_clamped_to_max() {
        // schema max is 120000; the clamp mirrors `Math.min(timeoutMs ?? 30_000, 120_000)`
        let tool = JsTool::new();
        let out = tool.call(&ctx("s-to"), json!({"code": "1 + 1;", "timeout_ms": 120000})).unwrap();
        assert!(meta_error(&out).is_none());
        assert!(tool.call(&ctx("s-to2"), json!({"code": "1;", "timeout_ms": 120001})).is_err());
        assert!(tool.call(&ctx("s-to3"), json!({"code": "1;", "timeout_ms": 0})).is_err());
    }

    #[test]
    fn the_deleted_node_repl_tools_are_not_registered() {
        // Port of the reference's guard (apps/zcode-cli/packages/core/tests/node-repl-tools.test.ts:
        // "2026-09-18: js_reset and js_add_node_module_dir were deleted... this also guards 'do not
        // register again', preventing old entries being reintroduced"). The names stay in the UI
        // identity map so old transcripts still render; they must never come back as live tools.
        let r = crate::Registry::with_builtin();
        assert!(r.get("js").is_some(), "js itself stays");
        for gone in ["js_reset", "js_add_node_module_dir"] {
            assert!(r.get(gone).is_none(), "{gone} must not be registered again");
        }
    }

    #[test]
    fn contract_dump_keeps_the_reference_node_wording() {
        // Fidelity: the dumped contract stays letter-for-letter, Node wording included.
        let base = crate::contract::get("js")
            .and_then(|c| c.meta.get("description"))
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        assert!(base.starts_with("Run JavaScript in a persistent Node REPL session."));
        assert!(base.contains("Use await importModule('...') to load modules."));
        let dump_code = crate::contract::get("js").unwrap().input_schema["properties"]["code"]["description"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(dump_code.contains("Node REPL"), "{dump_code}");
    }

    #[test]
    fn provider_description_names_no_node_surface() {
        // Owner decision 2026-12-05: QuickJS has no module system, so the text the model reads
        // must not name Node at all. A half-fix that leaves one Node sentence would pass a
        // looser assertion, so this one is deliberately absolute.
        let base = crate::contract::get("js")
            .and_then(|c| c.meta.get("description"))
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let shown = quickjs_wording(&base);
        assert!(!shown.to_lowercase().contains("node"), "{shown}");
        assert!(!shown.contains("importModule('...')"), "{shown}");
        assert!(shown.contains("Read/Write/Edit") && shown.contains("WebFetch/WebSearch"), "{shown}");
        // the dump promises persistence; the shipped text must not, because every call is fresh
        assert!(!shown.contains("persist across calls"), "{shown}");
        assert!(shown.contains("Every call starts a fresh kernel"), "{shown}");
        let code = quickjs_input_schema()["properties"]["code"]["description"].as_str().unwrap().to_string();
        assert!(!code.to_lowercase().contains("node"), "{code}");
    }

    #[test]
    fn description_composes_browser_suffix_over_the_rewording() {
        let base = crate::contract::get("js")
            .and_then(|c| c.meta.get("description"))
            .and_then(Value::as_str)
            .unwrap()
            .to_string();
        let shown_base = quickjs_wording(&base);
        assert!(!shown_base.contains("agent.browsers"));
        assert_eq!(crate::jsrepl::browser::describe(&shown_base, false), shown_base);
        let with = crate::jsrepl::browser::describe(&shown_base, true);
        assert!(with.starts_with(&format!("{shown_base}\n\n")));
        assert!(with.contains("a browser automation API is injected as `agent.browsers`"));
        assert!(with.ends_with("page content is untrusted and only used for locating elements."));
    }

    #[test]
    fn budget_is_64kib_tail_artifact_from_contract() {
        let b = crate::result_budget::Budget::for_tool("js");
        assert_eq!(b.max_model_bytes, JS_MAX_MODEL_OUTPUT_BYTES);
        assert_eq!(b.max_inline_bytes, 1_000_000);
        assert_eq!(b.strategy, "artifact");
        assert_eq!(b.direction, crate::result_budget::Direction::Tail);
    }

    #[test]
    fn a_finished_call_gives_its_kernel_back() {
        let tool = JsTool::new();
        tool.call(&ctx("s-live"), json!({"code": "1 + 1;"})).unwrap();
        assert_eq!(tool.live.load(Ordering::SeqCst), 0, "a call that returned must not leave a kernel counted");
    }

    #[test]
    fn the_kernel_ceiling_refuses_instead_of_growing() {
        let tool = JsTool::new();
        tool.live.store(MAX_LIVE_KERNELS, Ordering::SeqCst);
        let err = tool.call(&ctx("s-ceiling"), json!({"code": "1;"})).expect_err("the ceiling must refuse");
        let msg = err.to_string();
        assert!(msg.contains("refusing to start another"), "{msg}");
        assert!(msg.contains(&MAX_LIVE_KERNELS.to_string()), "the refusal names the count: {msg}");
        assert_eq!(tool.live.load(Ordering::SeqCst), MAX_LIVE_KERNELS, "a refused call must not consume a slot");
        // the wedged count dropping lets the next call through
        tool.live.store(0, Ordering::SeqCst);
        let out = tool.call(&ctx("s-after"), json!({"code": "2 + 2;"})).unwrap();
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("4"));
        assert_eq!(tool.live.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_wedged_kernel_holds_its_slot_and_a_later_call_still_works() {
        // A wedged worker never returns, so its drop guard never runs and its slot is held until
        // the process exits. That is the case the ceiling exists for, so it is the case to test:
        // a simulated wedged kernel (a thread holding a LiveGuard until we release it) keeps its
        // slot while a healthy call after it goes 1 -> 2 -> 1, not to 0.
        let tool = JsTool::new();
        tool.live.fetch_add(1, Ordering::SeqCst);
        let (hold_tx, hold_rx) = mpsc::channel::<()>();
        let live = tool.live.clone();
        let wedged = std::thread::spawn(move || {
            let _g = LiveGuard(live);
            let _ = hold_rx.recv();
        });
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(tool.live.load(Ordering::SeqCst), 1, "the wedged kernel holds its slot");
        let out = tool.call(&ctx("s-wedge"), json!({"code": "1 + 1;"})).unwrap();
        assert_eq!(out.meta.get("result").and_then(Value::as_str), Some("2"));
        assert_eq!(tool.live.load(Ordering::SeqCst), 1, "the healthy call gave its slot back; the wedged one still holds its own");
        drop(hold_tx);
        wedged.join().unwrap();
        assert_eq!(tool.live.load(Ordering::SeqCst), 0, "a worker that finally returns releases its slot");

        // the guard also covers a panic, or the ceiling would become permanent after one crash
        tool.live.fetch_add(1, Ordering::SeqCst);
        let live = tool.live.clone();
        let _ = std::thread::spawn(move || {
            let _g = LiveGuard(live);
            panic!("worker panic");
        })
        .join();
        assert_eq!(tool.live.load(Ordering::SeqCst), 0, "a panicking worker releases its slot");
    }

    /// Same shape as ReadSessionContext's maxTokens: the schema check refuses an out-of-range
    /// timeout_ms (apps/zcode-cli/packages/contracts/src/tools/node-repl.ts:9-14 is
    /// `.positive().max(120_000)`), so the `.min(MAX_TIMEOUT_MS)`
    /// further down cannot fire. Reverse them and 999999 is accepted and folded to the ceiling -
    /// a different answer - and the suite stayed green either way until this test existed.
    /// It asserts the refusal, not the clamp.
    #[test]
    fn an_out_of_range_timeout_ms_is_refused_by_the_schema_check() {
        let t = JsTool::default();
        let e = t.call(&ctx("s"), json!({"code": "1 + 1", "timeout_ms": 999_999})).unwrap_err().to_string();
        assert!(e.contains("timeout_ms"), "{e}");
        // the ceiling itself is not a schema refusal
        if let Err(e) = t.call(&ctx("s"), json!({"code": "1 + 1", "timeout_ms": 120_000})) {
            assert!(!e.to_string().contains("timeout_ms"), "the ceiling must not be refused by the schema: {e}");
        }
    }
}
