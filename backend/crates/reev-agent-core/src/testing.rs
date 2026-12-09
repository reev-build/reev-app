//! Deterministic fakes for tests of this and other tracks.
use crate::traits::*;
use crate::types::*;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

/// Replays scripted steps; each `stream` call pops the next step. Records requests.
pub struct ScriptedModel {
    steps: Mutex<std::collections::VecDeque<Vec<ModelEvent>>>,
    /// One entry per step: the error that step fails with after streaming its events, if any. Kept
    /// beside `steps` so a script can say "content, then a stall", which is the shape stream recovery
    /// exists for and which a plain step list cannot express.
    failures: Mutex<std::collections::VecDeque<Option<ModelError>>>,
    pub requests: Mutex<Vec<ModelRequest>>,
    pub delay_ms: u64,
}
impl ScriptedModel {
    pub fn new(steps: Vec<Vec<ModelEvent>>) -> Self {
        Self { steps: Mutex::new(steps.into()), failures: Mutex::default(), requests: Mutex::default(), delay_ms: 0 }
    }
    /// Steps that stream their events and then fail with the paired error.
    pub fn new_failing_after(steps: Vec<(Vec<ModelEvent>, Option<ModelError>)>) -> Self {
        let (s, f): (Vec<_>, Vec<_>) = steps.into_iter().unzip();
        Self { steps: Mutex::new(s.into()), failures: Mutex::new(f.into()), requests: Mutex::default(), delay_ms: 0 }
    }
}
impl ModelClient for ScriptedModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.requests.lock().unwrap().push(req.clone());
        let step = self.steps.lock().unwrap().pop_front().ok_or(ModelError { kind: "script".into(), message: "script exhausted".into(), retryable: false })?;
        let mut tool = false;
        for ev in step {
            if self.delay_ms > 0 {
                for _ in 0..(self.delay_ms / 5).max(1) {
                    if cancel.load(Ordering::SeqCst) {
                        return Ok(StopReason::Cancelled);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            if cancel.load(Ordering::SeqCst) {
                return Ok(StopReason::Cancelled);
            }
            if matches!(ev, ModelEvent::ToolCall(_)) {
                tool = true;
            }
            emit(ev);
        }
        if let Some(Some(e)) = self.failures.lock().unwrap().pop_front() {
            return Err(e);
        }
        Ok(if tool { StopReason::ToolUse } else { StopReason::EndTurn })
    }
}

/// Tools: `echo` (allowed), `write` (asks, edit=true, mutating), `slow` (sleeps until cancelled).
pub struct FakeTools;
impl ToolRuntime for FakeTools {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["echo", "write", "slow", "pwait", "todo", "ask", "agent", "Bash", "TaskStop", "TaskOutput", "Browser"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: serde_json::json!({"type":"object"}) }).collect()
    }
    fn permission(&self, c: &ToolCall, _: &ToolContext) -> PermissionNeed {
        match c.name.as_str() {
            "write" => PermissionNeed::Ask { title: "Write file".into(), detail: c.input.to_string(), edit: true, dangerous: c.input["danger"] == true },
            "Browser" => {
                let m = c.input.pointer("/command/method").and_then(serde_json::Value::as_str).unwrap_or("run");
                PermissionNeed::Ask { title: format!("Browser: {m}"), detail: m.to_string(), edit: false, dangerous: false }
            }
            "echo" | "slow" | "pwait" | "todo" | "ask" | "agent" | "Bash" | "TaskStop" | "TaskOutput" => PermissionNeed::Allow,
            _ => PermissionNeed::Deny("unknown tool".into()),
        }
    }
    fn is_mutating(&self, c: &ToolCall) -> bool {
        c.name == "write"
    }
    fn is_parallel_safe(&self, c: &ToolCall) -> bool {
        c.name == "pwait"
    }
    fn execute(&self, c: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput {
        match c.name.as_str() {
            "Bash" => return ToolOutput { content: "Command running in background with id bg1. Use TaskOutput to read its output.".into(), is_error: false },
            "TaskStop" => return ToolOutput { content: "bg1 stopped".into(), is_error: false },
            "TaskOutput" => return ToolOutput { content: "[completed] sleep\nدلوقتي خلص".into(), is_error: false },
            _ => {}
        }
        if c.name == "pwait" {
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        if c.name == "agent" {
            return match &ctx.subagents {
                Some(b) => match (b.0)(SubagentRequest { description: "d".into(), prompt: c.input["p"].as_str().unwrap_or("").into(), agent_type: "general".into(), parent_tool_call_id: String::new() }) {
                    Ok(t) => ToolOutput { content: t, is_error: false },
                    Err(e) => ToolOutput { content: e, is_error: true },
                },
                None => ToolOutput { content: "no subagents".into(), is_error: true },
            };
        }
        if c.name == "ask" {
            let r = match &ctx.input {
                Some(b) => (b.0)(UserInputRequest { tool_call_id: Some(c.id.clone()), tool_name: Some(c.name.clone()), prompt: c.input["q"].as_str().unwrap_or("").into(), questions: None }),
                None => return ToolOutput { content: "no host".into(), is_error: true },
            };
            return ToolOutput { content: format!("{}:{}", r.action, r.content.map(|v| v.to_string()).unwrap_or_default()), is_error: r.action != "accept" };
        }
        if c.name == "todo" {
            *ctx.todos.lock().unwrap() = c.input["todos"].as_array().cloned().unwrap_or_default();
        }
        if c.name == "slow" {
            for _ in 0..400 {
                if cancel.load(Ordering::SeqCst) {
                    return ToolOutput { content: "cancelled".into(), is_error: true };
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        ToolOutput { content: format!("{}:{}:{:?}", c.name, c.input, ctx.mode), is_error: false }
    }
}

/// Hook runner that records events and blocks tool `block_tool` / adds context.
pub struct FakeHooks {
    pub seen: Mutex<Vec<(String, bool)>>,
    pub block_tool: Option<String>,
}
impl HookRunner for FakeHooks {
    fn run(&self, ev: &HookEvent, _mode: Mode, read_only: bool, _sid: &str, _cwd: &str) -> HookOutcome {
        let name = match ev {
            HookEvent::UserPromptSubmit { .. } => "prompt",
            HookEvent::PreToolUse { .. } => "pre",
            HookEvent::PostToolUse { .. } => "post",
            HookEvent::PostToolUseFailure { .. } => "postfail",
            HookEvent::PermissionRequest { .. } => "permreq",
            HookEvent::Stop => "stop",
            HookEvent::SessionStart { .. } => "session_start",
            HookEvent::SessionEnd { .. } => "session_end",
            HookEvent::PreCompact { .. } => "pre_compact",
            HookEvent::Notification { .. } => "notification",
            HookEvent::SubagentStop { .. } => "subagent_stop",
        };
        self.seen.lock().unwrap().push((name.into(), read_only));
        match ev {
            HookEvent::PreToolUse { call } if Some(&call.name) == self.block_tool.as_ref() => HookOutcome { block: Some("no".into()), ..Default::default() },
            HookEvent::PostToolUse { .. } => HookOutcome { context: Some("checked".into()), ..Default::default() },
            HookEvent::PostToolUseFailure { .. } => HookOutcome { context: Some("recover".into()), ..Default::default() },
            _ => HookOutcome::default(),
        }
    }
}
