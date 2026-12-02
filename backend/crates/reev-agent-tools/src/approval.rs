//! Port of `core/src/tool/executor/approval-gate.ts` (permission-request preview).
//!
//! After the permission service has already decided `ask`, the tool's own `prepareApproval`
//! hook gets the last word: it can only narrow the ask to a pass (`proceed`) or enrich the
//! prompt with a preview (`display`); it can never turn an allow into an ask. The hook is
//! synchronous and inspects only the input the executor already holds.
//!
//! Bug-prevention invariant, mirrored from the reference: a failing preview hook must never
//! decide whether the user is asked. A panicking hook degrades to "ask without a preview"
//! (fail-open on the preview only, never on the gate) and the failure is logged with the
//! reference's structured event.

use serde_json::{json, Map, Value};

use crate::Tool;

/// TS `ToolResultDisplayPayload` is a large discriminated union owned by each tool's result
/// metadata (`contracts/src/tools/tool-result-metadata.ts`). The approval gate never inspects
/// it — it only carries the payload from `prepareApproval` to the permission request — so it
/// stays an opaque JSON value here. Typed schemas ship with each tool's display-port.
pub type DisplayPayload = Value;

/// TS `ToolApprovalGate` (`core/src/tool/types.ts`):
/// `{ gate: "proceed" } | { gate: "ask"; display?: ToolResultDisplayPayload }`.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolApprovalGate {
    Proceed,
    Ask { display: Option<DisplayPayload> },
}

/// TS `permission.askOptions.allowAlways`: `false | "session" | undefined` →
/// `Some(Never) | Some(Session) | None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AskAllowAlways {
    /// TS `false`: the ask dialog offers no "always allow" choice.
    Never,
    /// TS `"session"`: "always allow" remembers for the session only.
    Session,
}

/// TS `PermissionOptionsPolicy` (`contracts/src/interfaces/permission.port.ts`):
/// `"no-always-allow" | "session-always-allow"`. Wire strings preserved letter-for-letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionOptionsPolicy {
    NoAlwaysAllow,
    SessionAlwaysAllow,
}

impl PermissionOptionsPolicy {
    /// The contract wire string (letter-for-letter).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NoAlwaysAllow => "no-always-allow",
            Self::SessionAlwaysAllow => "session-always-allow",
        }
    }
}

/// TS `ResolvedToolApproval`: `{ gate: "ask" | "proceed"; display?; optionsPolicy? }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedToolApproval {
    pub gate: ResolvedGate,
    /// Present only on the `ask` path when the hook supplied a preview.
    pub display: Option<DisplayPayload>,
    /// Present only on the `ask` path when the tool declared `askOptions.allowAlways`.
    /// The reference computes it up front but drops it on `proceed`.
    pub options_policy: Option<PermissionOptionsPolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedGate {
    Ask,
    Proceed,
}

impl ResolvedGate {
    /// The reference's `gate` field string.
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ask => "ask",
            Self::Proceed => "proceed",
        }
    }
}

/// TS `resolveOptionsPolicy(entry.permission?.askOptions?.allowAlways)`.
pub fn resolve_options_policy(allow_always: Option<AskAllowAlways>) -> Option<PermissionOptionsPolicy> {
    match allow_always {
        Some(AskAllowAlways::Never) => Some(PermissionOptionsPolicy::NoAlwaysAllow),
        Some(AskAllowAlways::Session) => Some(PermissionOptionsPolicy::SessionAlwaysAllow),
        None => None,
    }
}

/// Optional structured warn sink mirroring `deps.logger?.warn(...)`. The payload is the full
/// reference log context (message + fields merged, trace fields spread first).
pub type WarnSink<'a> = Option<&'a dyn Fn(&str, Value)>;

/// TS `traceContextToLogContext(context)`: the trace object's own fields, spread.
fn trace_log_context(trace_context: &Value) -> Map<String, Value> {
    match trace_context {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    }
}

/// TS `resolveToolApproval(deps, toolCall, entry, executionInput, traceContext)`.
///
/// Direction is one-way narrowing: the hook can release an ask into proceed or attach a
/// preview, never the reverse. A tool without a hook is asked exactly as before.
///
/// The reference wraps the hook in try/catch; the Rust port catches a hook panic with the
/// same outcome (ask without display, structured warn). Note: with `panic = "abort"` the
/// catch cannot run; the crate's profiles keep the default unwind strategy.
pub fn resolve_tool_approval(
    entry: &dyn Tool,
    execution_input: &Value,
    tool_call_id: &str,
    tool_name: &str,
    trace_context: &Value,
    warn: WarnSink,
) -> ResolvedToolApproval {
    let options_policy = resolve_options_policy(entry.ask_allow_always());

    // Single hook invocation inside the panic guard: the reference's `if (!entry.prepareApproval)`
    // presence check and the try/catch call map onto one `Option`-returning call here — `None`
    // (no hook / no opinion) asks unchanged, a panic degrades to ask-without-preview + warn.
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        entry.prepare_approval(execution_input)
    }));
    match outcome {
        Ok(None) => ResolvedToolApproval { gate: ResolvedGate::Ask, display: None, options_policy },
        Ok(Some(ToolApprovalGate::Proceed)) => {
            ResolvedToolApproval { gate: ResolvedGate::Proceed, display: None, options_policy: None }
        }
        Ok(Some(ToolApprovalGate::Ask { display })) => {
            ResolvedToolApproval { gate: ResolvedGate::Ask, display, options_policy }
        }
        Err(payload) => {
            let message = panic_message(payload);
            if let Some(log) = warn {
                let mut fields = trace_log_context(trace_context);
                fields.insert("error".into(), json!(message));
                fields.insert("event".into(), json!("tool.permission.approval_preview_failed"));
                fields.insert("module".into(), json!("core.tool.executor"));
                fields.insert("status".into(), json!("failed"));
                fields.insert("toolCallId".into(), json!(tool_call_id));
                fields.insert("toolName".into(), json!(tool_name));
                log("Tool approval preview failed; asking without a preview", Value::Object(fields));
            }
            ResolvedToolApproval { gate: ResolvedGate::Ask, display: None, options_policy }
        }
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallInfo, Tool, ToolCtx, ToolKind, ToolOutput, ToolResult};
    use serde_json::json;
    use std::sync::Mutex;

    struct HookTool {
        gate: Option<ToolApprovalGate>,
        allow_always: Option<AskAllowAlways>,
        panic: bool,
    }
    impl Tool for HookTool {
        fn name(&self) -> &str { "hook_tool" }
        fn description(&self) -> String { String::new() }
        fn input_schema(&self) -> Value { json!({}) }
        fn kind(&self) -> ToolKind { ToolKind::Read }
        fn call(&self, _ctx: &ToolCtx, _input: Value) -> ToolResult {
            Ok(ToolOutput::ok(""))
        }
        fn ask_allow_always(&self) -> Option<AskAllowAlways> { self.allow_always }
        fn prepare_approval(&self, _input: &Value) -> Option<ToolApprovalGate> {
            if self.panic {
                panic!("preview exploded");
            }
            self.gate.clone()
        }
    }

    fn trace() -> Value {
        CallInfo { session_id: "s1".into(), turn_id: "t1".into(), ..Default::default() }.trace()
    }

    #[test]
    fn no_hook_asks_unchanged() {
        let t = HookTool { gate: None, allow_always: None, panic: false };
        let r = resolve_tool_approval(&t, &json!({}), "c1", "hook_tool", &trace(), None);
        assert_eq!(r.gate, ResolvedGate::Ask);
        assert_eq!(r.display, None);
        assert_eq!(r.options_policy, None);
    }

    #[test]
    fn options_policy_mapping() {
        assert_eq!(resolve_options_policy(None), None);
        assert_eq!(
            resolve_options_policy(Some(AskAllowAlways::Never)),
            Some(PermissionOptionsPolicy::NoAlwaysAllow)
        );
        assert_eq!(
            resolve_options_policy(Some(AskAllowAlways::Session)),
            Some(PermissionOptionsPolicy::SessionAlwaysAllow)
        );
        // wire strings letter-for-letter
        assert_eq!(PermissionOptionsPolicy::NoAlwaysAllow.as_str(), "no-always-allow");
        assert_eq!(PermissionOptionsPolicy::SessionAlwaysAllow.as_str(), "session-always-allow");
        assert_eq!(ResolvedGate::Ask.as_str(), "ask");
        assert_eq!(ResolvedGate::Proceed.as_str(), "proceed");
    }

    #[test]
    fn proceed_drops_options_policy() {
        let t = HookTool { gate: Some(ToolApprovalGate::Proceed), allow_always: Some(AskAllowAlways::Session), panic: false };
        let r = resolve_tool_approval(&t, &json!({}), "c1", "hook_tool", &trace(), None);
        assert_eq!(r.gate, ResolvedGate::Proceed);
        assert_eq!(r.options_policy, None);
        assert_eq!(r.display, None);
    }

    #[test]
    fn ask_carries_display_byte_identical_and_policy() {
        let display = json!({"kind": "file_diff", "path": "مخطط/دليل.md", "hunks": []});
        let t = HookTool {
            gate: Some(ToolApprovalGate::Ask { display: Some(display.clone()) }),
            allow_always: Some(AskAllowAlways::Never),
            panic: false,
        };
        let r = resolve_tool_approval(&t, &json!({}), "c1", "hook_tool", &trace(), None);
        assert_eq!(r.gate, ResolvedGate::Ask);
        assert_eq!(r.display, Some(display));
        assert_eq!(r.options_policy, Some(PermissionOptionsPolicy::NoAlwaysAllow));
    }

    #[test]
    fn panicking_hook_degrades_to_ask_without_preview_and_logs() {
        let t = HookTool { gate: None, allow_always: Some(AskAllowAlways::Session), panic: true };
        let captured: Mutex<Vec<(String, Value)>> = Mutex::new(vec![]);
        let sink = |msg: &str, fields: Value| captured.lock().unwrap().push((msg.to_string(), fields));
        let r = resolve_tool_approval(&t, &json!({}), "call-9", "hook_tool", &trace(), Some(&sink));
        assert_eq!(r.gate, ResolvedGate::Ask);
        assert_eq!(r.display, None);
        // policy survives preview degradation (it is not part of the preview)
        assert_eq!(r.options_policy, Some(PermissionOptionsPolicy::SessionAlwaysAllow));
        let logs = captured.lock().unwrap();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].0, "Tool approval preview failed; asking without a preview");
        let f = &logs[0].1;
        assert_eq!(f["event"], "tool.permission.approval_preview_failed");
        assert_eq!(f["module"], "core.tool.executor");
        assert_eq!(f["status"], "failed");
        assert_eq!(f["toolCallId"], "call-9");
        assert_eq!(f["toolName"], "hook_tool");
        assert_eq!(f["sessionId"], "s1");
        assert_eq!(f["turnId"], "t1");
        assert!(f["error"].as_str().unwrap().contains("preview exploded"));
    }

    #[test]
    fn ask_without_display_has_none_display() {
        let t = HookTool { gate: Some(ToolApprovalGate::Ask { display: None }), allow_always: None, panic: false };
        let r = resolve_tool_approval(&t, &json!({}), "c1", "hook_tool", &trace(), None);
        assert_eq!(r.gate, ResolvedGate::Ask);
        assert_eq!(r.display, None);
    }
}
