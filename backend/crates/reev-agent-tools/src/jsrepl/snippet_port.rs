//! `DynamicWorkflowSnippetPort` over the jsrepl session (EvalWorkflowSnippet host face).
//!
//! A run is a scoped eval: a fresh `JsReplSession` (own QuickJS runtime, kernel generation 1,
//! then an explicit `reset()` so no state can leak) on a dedicated worker thread (QuickJS is
//! `!Send`). The snippet body is wrapped as `return JSON.stringify(await (async()=>{ CODE })())`
//! so the completion value is serialized exactly once; `undefined` -> `artifact: None`.
//!
//! DOCUMENTED LIMITS / DEVIATIONS
//!   * Diagnostics branch UNIMPLEMENTED. Blocker: `reev-workflow` exposes only the graph-program
//!     front end (`GraphProgram::parse` -> `Diagnostic`); there is no JS snippet front end
//!     (`createWorkflowProgram` / `collectDiagnostics` are not ported). QuickJS syntax errors
//!     therefore surface as `Failed { code: "SyntaxError" }`; `SnippetResult::Diagnostics` is
//!     never produced.
//!   * World facade: no world port/facade exists in the merged-75 tree. The host may supply a
//!     JS prelude (`with_world_prelude`) defining `globalThis.world`; it is evaluated inside the
//!     fresh kernel before the snippet. Without it `world` is simply undefined.
//!   * Logs: console output is one `\n`-joined buffer in the session sink, so multi-line single
//!     `console.log` calls split into several entries. Caps: 100 entries, 2048 chars each
//!     (`EVAL_WORKFLOW_SNIPPET_MAX_*`); excess sets `logs_truncated`.
//!   * Media: snippets are text only; any images the kernel captured are discarded (no media
//!     budget is consumed).
//!   * Timeout: `timeout_ms` is both the synchronous interrupt budget and a wall-clock deadline
//!     (watcher flips the internal cancel flag). Cancel (session flag) and timeout both reset
//!     the kernel via the session's own abort path; the session is discarded anyway.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::workflow_eval_snippet::{
    DynamicWorkflowSnippetPort, SnippetError, SnippetRequest, SnippetResult,
    EVAL_WORKFLOW_SNIPPET_MAX_ARTIFACT_BYTES, EVAL_WORKFLOW_SNIPPET_MAX_LOGS,
    EVAL_WORKFLOW_SNIPPET_MAX_LOG_CHARS,
};

/// Split the captured console buffer into bounded log entries.
pub fn bound_logs(buffer: &str) -> (Vec<String>, bool) {
    let mut truncated = false;
    let mut out = Vec::new();
    if buffer.is_empty() {
        return (out, false);
    }
    for line in buffer.split('\n') {
        if out.len() >= EVAL_WORKFLOW_SNIPPET_MAX_LOGS {
            truncated = true;
            break;
        }
        if line.chars().count() > EVAL_WORKFLOW_SNIPPET_MAX_LOG_CHARS {
            truncated = true;
            out.push(line.chars().take(EVAL_WORKFLOW_SNIPPET_MAX_LOG_CHARS).collect());
        } else {
            out.push(line.to_string());
        }
    }
    (out, truncated)
}

/// Wrap a snippet so the completion value leaves the kernel as a single JSON string.
pub fn wrap_snippet(code: &str, world_prelude: Option<&str>) -> String {
    let prelude = world_prelude.unwrap_or("");
    format!("{prelude}\nreturn JSON.stringify(await (async () => {{\n{code}\n}})());")
}

/// Map a finished run's outcome to a `SnippetResult` (pure; unit-tested without QuickJS).
pub fn map_outcome(
    result: Option<String>,
    error: Option<(String, String)>,
    log_buffer: &str,
    timed_out: bool,
    cancelled: bool,
) -> SnippetResult {
    let (logs, logs_truncated) = bound_logs(log_buffer);
    if let Some((name, message)) = error {
        let code = if timed_out || name == "TimeoutError" || message.contains("Script execution timed out") {
            "timeout".to_string()
        } else if cancelled || name == "AbortError" {
            "cancelled".to_string()
        } else if name.is_empty() {
            "Error".to_string()
        } else {
            name
        };
        return SnippetResult::Failed { error: SnippetError { code, message }, logs, logs_truncated };
    }
    let artifact = match result {
        None => None,
        Some(text) => {
            if text.len() > EVAL_WORKFLOW_SNIPPET_MAX_ARTIFACT_BYTES {
                return SnippetResult::Failed {
                    error: SnippetError {
                        code: "artifact_too_large".into(),
                        message: format!(
                            "snippet result is {} bytes, over the {} byte cap",
                            text.len(),
                            EVAL_WORKFLOW_SNIPPET_MAX_ARTIFACT_BYTES
                        ),
                    },
                    logs,
                    logs_truncated,
                };
            }
            match serde_json::from_str::<Value>(&text) {
                Ok(v) => Some(v),
                Err(e) => {
                    return SnippetResult::Failed {
                        error: SnippetError {
                            code: "artifact_not_json".into(),
                            message: format!("snippet result was not valid JSON: {e}"),
                        },
                        logs,
                        logs_truncated,
                    }
                }
            }
        }
    };
    SnippetResult::Completed { artifact, logs, logs_truncated }
}

#[derive(Default, Clone)]
pub struct JsReplSnippetPort {
    world_prelude: Option<String>,
}

impl JsReplSnippetPort {
    pub fn new() -> Self {
        Self::default()
    }
    /// JS source evaluated in the fresh kernel before the snippet (defines `globalThis.world`).
    pub fn with_world_prelude(mut self, js: impl Into<String>) -> Self {
        self.world_prelude = Some(js.into());
        self
    }
}

#[cfg(feature = "quickjs")]
impl DynamicWorkflowSnippetPort for JsReplSnippetPort {
    fn eval_snippet(&self, request: SnippetRequest) -> Result<SnippetResult, String> {
        use crate::jsrepl::session::JsReplSession;

        let SnippetRequest { code, cwd, timeout_ms, trace, cancel } = request;
        let wrapped = wrap_snippet(&code, self.world_prelude.as_deref());
        let inner_cancel = Arc::new(AtomicBool::new(false));
        let timed_out = Arc::new(AtomicBool::new(false));
        let done = Arc::new(AtomicBool::new(false));

        // watcher: external cancel / wall clock -> inner cancel flag
        let watcher = {
            let (inner, timed, done, outer) =
                (inner_cancel.clone(), timed_out.clone(), done.clone(), cancel.clone());
            std::thread::spawn(move || {
                let deadline = Instant::now() + Duration::from_millis(timeout_ms);
                while !done.load(Ordering::SeqCst) {
                    if outer.load(Ordering::SeqCst) {
                        inner.store(true, Ordering::SeqCst);
                        return;
                    }
                    if Instant::now() >= deadline {
                        timed.store(true, Ordering::SeqCst);
                        inner.store(true, Ordering::SeqCst);
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            })
        };

        let meta = json!({ "trace": trace, "cwd": cwd, "snippet": true });
        let ic = inner_cancel.clone();
        let worker = std::thread::Builder::new()
            .name("reev-snippet".into())
            .spawn(move || -> Result<(Option<String>, Option<(String, String)>, String), String> {
                let mut session = JsReplSession::with_broker_endpoint(None)?;
                session.reset()?; // fresh kernel generation
                let run = session.run(&wrapped, timeout_ms, meta, Some(&ic));
                session.dispose();
                Ok((run.result, run.error.map(|e| (e.name, e.message)), run.logs))
            })
            .map_err(|e| format!("spawn snippet worker: {e}"))?;
        let joined = worker.join();
        done.store(true, Ordering::SeqCst);
        let _ = watcher.join();
        let (result, error, logs) = match joined {
            Ok(r) => r?,
            Err(_) => return Err("snippet worker panicked".into()),
        };
        Ok(map_outcome(
            result,
            error,
            &logs,
            timed_out.load(Ordering::SeqCst),
            cancel.load(Ordering::SeqCst),
        ))
    }
}

/// Without the `quickjs` feature the port reports itself unavailable (a port failure, which the
/// tool renders as a failed call).
#[cfg(not(feature = "quickjs"))]
impl DynamicWorkflowSnippetPort for JsReplSnippetPort {
    fn eval_snippet(&self, _request: SnippetRequest) -> Result<SnippetResult, String> {
        Err("snippet evaluation needs the `quickjs` feature, which this build lacks".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakePort(SnippetResult);
    impl DynamicWorkflowSnippetPort for FakePort {
        fn eval_snippet(&self, _r: SnippetRequest) -> Result<SnippetResult, String> {
            Ok(self.0.clone())
        }
    }
    fn req(code: &str) -> SnippetRequest {
        SnippetRequest {
            code: code.into(),
            cwd: ".".into(),
            timeout_ms: 5_000,
            trace: json!({}),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn fake_port_round_trip() {
        let p = FakePort(SnippetResult::Completed { artifact: Some(json!(1)), logs: vec![], logs_truncated: false });
        let r = p.eval_snippet(req("return 1")).unwrap();
        assert_eq!(r, SnippetResult::Completed { artifact: Some(json!(1)), logs: vec![], logs_truncated: false });
    }

    #[test]
    fn logs_are_bounded() {
        let many = (0..150).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
        let (l, t) = bound_logs(&many);
        assert_eq!(l.len(), 100);
        assert!(t);
        let (l, t) = bound_logs(&"x".repeat(3000));
        assert_eq!(l[0].chars().count(), 2048);
        assert!(t);
        assert_eq!(bound_logs(""), (vec![], false));
    }

    #[test]
    fn outcome_mapping() {
        match map_outcome(None, Some(("TypeError".into(), "boom".into())), "a", false, false) {
            SnippetResult::Failed { error, logs, .. } => {
                assert_eq!(error.code, "TypeError");
                assert_eq!(logs, vec!["a".to_string()]);
            }
            o => panic!("{o:?}"),
        }
        match map_outcome(None, Some(("AbortError".into(), "aborted".into())), "", true, false) {
            SnippetResult::Failed { error, .. } => assert_eq!(error.code, "timeout"),
            o => panic!("{o:?}"),
        }
        match map_outcome(None, Some(("AbortError".into(), "aborted".into())), "", false, true) {
            SnippetResult::Failed { error, .. } => assert_eq!(error.code, "cancelled"),
            o => panic!("{o:?}"),
        }
        assert_eq!(
            map_outcome(Some("{\"a\":1}".into()), None, "", false, false),
            SnippetResult::Completed { artifact: Some(json!({"a":1})), logs: vec![], logs_truncated: false }
        );
        assert!(matches!(map_outcome(None, None, "", false, false), SnippetResult::Completed { artifact: None, .. }));
        let big = format!("\"{}\"", "x".repeat(EVAL_WORKFLOW_SNIPPET_MAX_ARTIFACT_BYTES));
        assert!(matches!(map_outcome(Some(big), None, "", false, false), SnippetResult::Failed { .. }));
    }

    #[test]
    fn wrap_shape() {
        let w = wrap_snippet("return 2", None);
        assert!(w.contains("JSON.stringify(await"));
    }

    #[cfg(feature = "quickjs")]
    mod real {
        use super::*;
        #[test]
        fn completes_with_logs() {
            let r = JsReplSnippetPort::new().eval_snippet(req("console.log('hi'); return {a:[1,2]};")).unwrap();
            assert_eq!(
                r,
                SnippetResult::Completed { artifact: Some(json!({"a":[1,2]})), logs: vec!["hi".into()], logs_truncated: false }
            );
        }
        #[test]
        fn undefined_is_none() {
            let r = JsReplSnippetPort::new().eval_snippet(req("1+1;")).unwrap();
            assert!(matches!(r, SnippetResult::Completed { artifact: None, .. }));
        }
        #[test]
        fn throw_maps_to_failed() {
            let r = JsReplSnippetPort::new().eval_snippet(req("console.log('x'); throw new TypeError('bad')")).unwrap();
            match r {
                SnippetResult::Failed { error, logs, .. } => {
                    assert_eq!(error.code, "TypeError");
                    assert!(error.message.contains("bad"));
                    assert_eq!(logs, vec!["x".to_string()]);
                }
                o => panic!("{o:?}"),
            }
        }
        #[test]
        fn infinite_loop_times_out() {
            let mut q = req("while(true){}");
            q.timeout_ms = 300;
            match JsReplSnippetPort::new().eval_snippet(q).unwrap() {
                SnippetResult::Failed { error, .. } => assert_eq!(error.code, "timeout"),
                o => panic!("{o:?}"),
            }
        }
        #[test]
        fn world_prelude_visible() {
            let p = JsReplSnippetPort::new().with_world_prelude("globalThis.world = { n: () => 7 };");
            let r = p.eval_snippet(req("return world.n();")).unwrap();
            assert!(matches!(r, SnippetResult::Completed { artifact: Some(v), .. } if v == json!(7)));
        }
    }
}
