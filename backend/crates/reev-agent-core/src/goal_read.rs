//! `GoalRead`: defined for parity, not advertised, and not installed by any host.
//!
//! The reference removed GoalRead from its provider-visible tool list (P-12 plan, completed; locked by
//! `target-tool.test.ts`, which asserts `builtInTools` contains no `GoalRead`), while keeping the handler
//! and the `goal` UI identity so a goal result still renders if one ever arrives. This port mirrors that
//! shape: `GoalReadTools` exists and is re-exported, and is constructed only in tests. Nothing wraps a
//! host's runtime with it, so the model is never offered the tool. Do not install it as a parity fix -
//! installing it re-adds a tool the reference deliberately dropped.
//!
//! If a host ever does install it, `GoalReadTools::new(inner, store)` wraps that host's tool runtime and
//! reads the goal from the persisted session meta, which the engine rewrites on every goal change. Read
//! only. GoalCreate / GoalUpdate are absent by design: set, pause, resume, clear and completion are
//! control operations, and completion is judged by the runtime, never by the model.
use crate::store::SessionStore;
use crate::traits::{PermissionNeed, ToolContext, ToolOutput, ToolRuntime};
use crate::types::{Cancel, Mode, ToolCall, ToolSpec};
use serde_json::{json, Value};
use std::sync::Arc;

pub const GOAL_READ: &str = "GoalRead";

pub struct GoalReadTools {
    inner: Arc<dyn ToolRuntime>,
    store: Arc<dyn SessionStore>,
}

impl GoalReadTools {
    pub fn new(inner: Arc<dyn ToolRuntime>, store: Arc<dyn SessionStore>) -> Self {
        Self { inner, store }
    }
    fn mine(call: &ToolCall) -> bool {
        call.name == GOAL_READ
    }
}

impl ToolRuntime for GoalReadTools {
    fn specs(&self, mode: Mode) -> Vec<ToolSpec> {
        let mut v = self.inner.specs(mode);
        if !v.iter().any(|t| t.name == GOAL_READ) {
            v.push(ToolSpec { name: GOAL_READ.into(), description: "Read the current session goal and status.".into(), input_schema: json!({"type": "object", "properties": {}, "additionalProperties": false}) });
        }
        v
    }
    fn always_ask(&self, t: &str) -> bool { t != GOAL_READ && self.inner.always_ask(t) }
    fn always_ask_for(&self, call: &ToolCall) -> bool {
        call.name != GOAL_READ && self.inner.always_ask_for(call)
    }
    fn critical_ask(&self, c: &ToolCall) -> Option<String> { if Self::mine(c) { None } else { self.inner.critical_ask(c) } }
    fn allow_for_session(&self, s: &str, t: &str, g: Option<&str>) { self.inner.allow_for_session(s, t, g) }
    fn permission(&self, c: &ToolCall, x: &ToolContext) -> PermissionNeed {
        if Self::mine(c) { PermissionNeed::Allow } else { self.inner.permission(c, x) }
    }
    fn is_mutating(&self, c: &ToolCall) -> bool { !Self::mine(c) && self.inner.is_mutating(c) }
    fn plan_safe(&self, c: &ToolCall) -> Option<bool> { if Self::mine(c) { Some(true) } else { self.inner.plan_safe(c) } }
    fn take_result_ui(&self, c: &ToolCall) -> Option<Value> { self.inner.take_result_ui(c) }
    fn is_parallel_safe(&self, c: &ToolCall) -> bool { Self::mine(c) || self.inner.is_parallel_safe(c) }
    fn prefetch_hints(&self, c: &ToolCall, o: &ToolOutput) -> Vec<String> { self.inner.prefetch_hints(c, o) }
    fn prefetch(&self, p: Vec<String>, x: &ToolContext) { self.inner.prefetch(p, x) }
    fn sched_stats(&self, s: &str) -> Value { self.inner.sched_stats(s) }
    fn execute(&self, call: &ToolCall, ctx: &ToolContext, cancel: &Cancel) -> ToolOutput {
        if !Self::mine(call) {
            return self.inner.execute(call, ctx, cancel);
        }
        let goal = self.store.load(&ctx.session_id).ok().flatten().and_then(|l| l.meta.goal);
        let content = match goal {
            None => json!({"goal": null}),
            Some(g) => json!({"goal": g}),
        };
        ToolOutput { content: content.to_string(), is_error: false }
    }
    fn stop_session(&self, s: &str) { self.inner.stop_session(s) }
    fn forget(&self, s: &str) { self.inner.forget(s) }
}
