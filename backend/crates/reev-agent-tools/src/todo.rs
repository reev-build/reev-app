//! TodoWrite / TodoRead (CLI contract: content, status, priority) and EnterPlanMode / ExitPlanMode.
use crate::perm::Mode;
use crate::perm::Answer;
use crate::{str_arg, TodoItem, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn tools() -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(TodoWrite), Arc::new(TodoRead), Arc::new(EnterPlanMode), Arc::new(ExitPlanMode)]
}

fn item_json(t: &TodoItem) -> Value {
    json!({"content":t.content,"status":t.status,"priority":t.priority})
}

fn summary(todos: &[TodoItem]) -> Value {
    let c = |s: &str| todos.iter().filter(|t| t.status == s).count();
    json!({"total":todos.len(),"pending":c("pending"),"inProgress":c("in_progress"),"completed":c("completed")})
}

pub struct TodoWrite;
impl Tool for TodoWrite {
    fn name(&self) -> &str {
        "TodoWrite"
    }
    fn description(&self) -> String {
        crate::contract::get("TodoWrite").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{"todos":{"type":"array","description":"The complete updated todo list.","items":{"type":"object","properties":{
            "content":{"type":"string","minLength":1},
            "status":{"type":"string","enum":["pending","in_progress","completed"]},
            "priority":{"type":"string","enum":["high","medium","low"]}
        },"required":["content","status","priority"],"additionalProperties":false}}},"required":["todos"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "TodoWrite");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let arr = input.get("todos").and_then(Value::as_array).ok_or_else(|| ToolError::InvalidInput("`todos` (array) is required".into()))?;
        let mut new = vec![];
        for (i, t) in arr.iter().enumerate() {
            let content = str_arg(t, "content")?.trim().to_string();
            if content.is_empty() {
                return Err(ToolError::InvalidInput(format!("todo #{}: content must not be empty", i + 1)));
            }
            let status = str_arg(t, "status")?.to_string();
            if !["pending", "in_progress", "completed"].contains(&status.as_str()) {
                return Err(ToolError::InvalidInput(format!("todo #{}: invalid status `{status}`", i + 1)));
            }
            // No default here: `simple::adapt_input` already fills a missing `priority` with
            // "medium" on every execute path (simple.rs:371, tested at :1193), so this fallback was
            // dead code that read like a second, competing policy. One place decides it, and that
            // place is the adapter - itself a deliberate divergence from the contract, recorded in
            // `contract::KNOWN_BEHAVIOUR_DIVERGENCES`.
            let priority = str_arg(t, "priority")?.to_string();
            if !["high", "medium", "low"].contains(&priority.as_str()) {
                return Err(ToolError::InvalidInput(format!("todo #{}: invalid priority `{priority}`", i + 1)));
            }
            new.push(TodoItem { content, status, priority });
        }
        let old = std::mem::replace(&mut *crate::lock_recover(&ctx.todos), new.clone());
        Ok(ToolOutput::ok("Todos have been modified successfully. Ensure that you continue to use the todo list to track your progress.")
            .with_meta(json!({"oldTodos":old.iter().map(item_json).collect::<Vec<_>>(),"todos":new.iter().map(item_json).collect::<Vec<_>>(),"summary":summary(&new)})))
    }
}

pub struct TodoRead;
impl Tool for TodoRead {
    fn name(&self) -> &str {
        "TodoRead"
    }
    fn description(&self) -> String {
        crate::contract::get("TodoRead").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{},"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, _input: Value) -> ToolResult {
        let todos = crate::lock_recover(&ctx.todos).clone();
        let text = if todos.is_empty() {
            "No todos.".to_string()
        } else {
            todos.iter().enumerate().map(|(i, t)| format!("{}. [{}] ({}) {}", i + 1, t.status, t.priority, t.content)).collect::<Vec<_>>().join("\n")
        };
        Ok(ToolOutput::ok(text).with_meta(json!({"todos":todos.iter().map(item_json).collect::<Vec<_>>()})))
    }
}

pub struct EnterPlanMode;
impl Tool for EnterPlanMode {
    fn name(&self) -> &str {
        "EnterPlanMode"
    }
    fn description(&self) -> String {
        crate::contract::get("EnterPlanMode").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        json!({"type":"object","properties":{},"additionalProperties":false})
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, _input: Value) -> ToolResult {
        let prev = ctx.perms.mode();
        if ctx.manage_mode {
            *crate::lock_recover(&ctx.prev_mode) = Some(prev);
            ctx.perms.set_mode(Mode::Plan);
        }
        Ok(ToolOutput::ok("Entered plan mode. Explore read-only, then call ExitPlanMode with your plan.")
            .with_meta(json!({"previousMode":prev.as_str(),"mode":"plan"})))
    }
}

pub struct ExitPlanMode;
impl Tool for ExitPlanMode {
    fn name(&self) -> &str {
        "ExitPlanMode"
    }
    fn description(&self) -> String {
        crate::contract::get("ExitPlanMode").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        let mut schema = json!({"type":"object","properties":{
            "plan":{"type":"string","minLength":1,"maxLength":20000,"description":"The implementation plan to present to the user for approval."},
            "allowedPrompts":{"type":"array","items":{"type":"object","properties":{"tool":{"type":"string","enum":["Bash"]},"prompt":{"type":"string"}},"required":["tool","prompt"],"additionalProperties":false}}
        },"required":["plan"],"additionalProperties":false});
        crate::contract::fill_property_descriptions(&mut schema, "ExitPlanMode");
        schema
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, _: &Value) -> Option<String> {
        None
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let plan = str_arg(&input, "plan")?;
        if plan.trim().is_empty() || plan.chars().count() > 20_000 {
            return Err(ToolError::InvalidInput("plan must be 1-20000 characters".into()));
        }
        if ctx.manage_mode {
            if ctx.asker.ask("ExitPlanMode", plan) == Answer::Deny {
                return Ok(ToolOutput::err("The user did not approve the plan. Stay in plan mode and revise it."));
            }
            let back = crate::lock_recover(&ctx.prev_mode).take().filter(|m| *m != Mode::Plan).unwrap_or(Mode::Edit);
            ctx.perms.set_mode(back);
        }
        *crate::lock_recover(&ctx.plan) = Some(plan.to_string());
        Ok(ToolOutput::ok("Plan approved. You can now start implementing it.").with_meta(json!({"plan":plan,"allowedPrompts":input.get("allowedPrompts").cloned().unwrap_or(Value::Null)})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perm::{FixedAsker, Permissions};
    use crate::Registry;

    /// ExitPlanMode declares the same strictness as the other 51 contract tools. The handler reads
    /// `plan` and `allowedPrompts` only, so the schema it advertises must say nothing else is
    /// accepted: a schema that omits the field tells the model anything goes.
    ///
    /// Declared AND enforced. The schema assertion alone was green while the tool accepted
    /// `{"plan":"p","zzz":1}` and quietly rewrote it to `{"plan":"p"}`, so the call is executed
    /// here and the refusal is read as the model reads it: the key it refused, the set it accepts,
    /// and the usage line that makes the next attempt a fix rather than a guess. A test that only
    /// checks `is_err()` would let the next person rewrite that message into "invalid input".
    #[test]
    fn exit_plan_mode_declares_that_it_accepts_only_what_it_reads() {
        let r = Registry::with_builtin();
        let s = r.get("ExitPlanMode").expect("registered").input_schema();
        assert_eq!(s["additionalProperties"], json!(false), "ExitPlanMode must declare strictness: {s}");
        assert_eq!(s["required"], json!(["plan"]), "{s}");
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let e = r
            .prepare_input(&ctx, "ExitPlanMode", &json!({"plan": "p", "zzz": 1}))
            .expect_err("an undeclared key must be refused, not dropped");
        let msg = e.text;
        assert!(msg.contains("unknown argument(s) `zzz`"), "the refusal names the key it refused: {msg}");
        assert!(msg.contains("ExitPlanMode accepts `allowed_prompts`, `plan`"), "and the set it does accept: {msg}");
        assert!(msg.contains("Usage:") && msg.contains("Example:"), "so a retry is a fix, not a guess: {msg}");
        assert!(r.prepare_input(&ctx, "ExitPlanMode", &json!({"plan": "p"})).is_ok(), "the declared call still runs");
    }

    #[test]
    fn todo_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let o = r.execute(&ctx, "TodoWrite", json!({"todos":[{"content":"اكتب الاختبارات","status":"in_progress","priority":"high"},{"content":"b","status":"pending"}]}));
        assert!(!o.is_error, "{}", o.text);
        assert_eq!(o.meta["summary"]["inProgress"], 1);
        let o = r.execute(&ctx, "TodoRead", json!({}));
        assert!(o.text.contains("[in_progress] (high) اكتب الاختبارات") && o.text.contains("(medium) b"), "{}", o.text);
        let o = r.execute(&ctx, "TodoWrite", json!({"todos":[{"content":"x","status":"bogus","priority":"low"}]}));
        assert!(o.is_error);
        assert_eq!(ctx.todos.lock().unwrap().len(), 2);
    }

    #[test]
    fn plan_mode_blocks_then_approves() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ToolCtx::new(d.path(), Permissions::new(Mode::Edit, vec![d.path().to_path_buf()]), Arc::new(FixedAsker(Answer::Allow)));
        let r = Registry::with_builtin();
        let w = json!({"file_path":d.path().join("f.txt").to_str().unwrap(),"content":"x"});
        r.execute(&ctx, "EnterPlanMode", json!({}));
        let o = r.execute(&ctx, "Write", w.clone());
        assert!(o.is_error && o.text.contains("plan mode"), "{}", o.text);
        let o = r.execute(&ctx, "ExitPlanMode", json!({"plan":"1. write f"}));
        assert!(!o.is_error, "{}", o.text);
        assert_eq!(ctx.perms.mode(), Mode::Edit);
        assert!(!r.execute(&ctx, "Write", w).is_error);
        assert_eq!(ctx.plan.lock().unwrap().as_deref(), Some("1. write f"));
    }

    #[test]
    fn plan_rejected_stays_in_plan() {
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ToolCtx::new(d.path(), Permissions::new(Mode::Build, vec![d.path().to_path_buf()]), Arc::new(FixedAsker(Answer::Deny)));
        let r = Registry::with_builtin();
        r.execute(&ctx, "EnterPlanMode", json!({}));
        let o = r.execute(&ctx, "ExitPlanMode", json!({"plan":"p"}));
        assert!(o.is_error);
        assert_eq!(ctx.perms.mode(), Mode::Plan);
    }

    /// The contract entry declares `additionalProperties: false` on each todo item and the
    /// registered schema did not, so the two descriptions of one tool disagreed - the drift the
    /// crate's guard recorded as a KNOWN_DRIFT line.
    ///
    /// Declared AND enforced: the call is executed, because the schema assertion was green while an
    /// item carrying `zzz` was accepted and the key silently dropped on the way to the handler.
    #[test]
    fn todo_item_schema_is_closed() {
        let t = TodoWrite;
        let s = t.input_schema();
        assert_eq!(
            s["properties"]["todos"]["items"]["additionalProperties"],
            serde_json::json!(false),
            "each todo item must be closed: {s}"
        );
        assert_eq!(
            s["properties"]["todos"]["items"]["required"],
            serde_json::json!(["content", "status", "priority"]),
            "{s}"
        );
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let e = r
            .prepare_input(&ctx, "TodoWrite", &json!({"todos": [{"content": "a", "status": "pending", "priority": "high", "zzz": 1}]}))
            .expect_err("an unknown item key must be refused, not dropped");
        assert!(e.text.contains("todo #1 has unknown argument(s) `zzz`"), "the refusal names the item and the key: {}", e.text);
        assert!(e.text.contains("each todo accepts `content`, `status`, `priority`"), "and what an item may carry: {}", e.text);
        assert!(r.prepare_input(&ctx, "TodoWrite", &json!({"todos": [{"content": "a", "status": "pending", "priority": "high"}]})).is_ok());
    }

    /// The contract entry closes each allowedPrompts item and the registered schema did not - the
    /// drift recorded as a KNOWN_DRIFT line. The plan mode's prompt list is a permission surface, so
    /// an unknown key inside an item is exactly what must not slip through - and neither is an item
    /// with no `prompt`, which is the text the user approves the plan against.
    ///
    /// Declared AND enforced: this array used to pass through untouched, so both defects below were
    /// accepted while the schema assertions were green. The refusals are read as the model reads
    /// them, index and accepted shape included.
    #[test]
    fn exit_plan_mode_prompt_items_are_closed() {
        let s = ExitPlanMode.input_schema();
        assert_eq!(s["properties"]["allowedPrompts"]["items"]["additionalProperties"], serde_json::json!(false), "{s}");
        assert_eq!(s["properties"]["allowedPrompts"]["items"]["required"], serde_json::json!(["tool", "prompt"]), "{s}");
        let d = tempfile::tempdir().unwrap();
        let ctx = crate::ctx_for_tests(d.path());
        let r = Registry::with_builtin();
        let e = r
            .prepare_input(&ctx, "ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash", "prompt": "run tests", "zzz": 1}]}))
            .expect_err("an unknown item key must be refused");
        assert!(e.text.contains("allowedPrompts[0] has unknown argument(s) `zzz`"), "{}", e.text);
        assert!(e.text.contains("each item is {`tool`, `prompt`}"), "{}", e.text);
        let e = r
            .prepare_input(&ctx, "ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash"}]}))
            .expect_err("an item with no prompt must be refused");
        assert!(e.text.contains("allowedPrompts[0] needs `prompt`"), "{}", e.text);
        assert!(r.prepare_input(&ctx, "ExitPlanMode", &json!({"plan": "p", "allowedPrompts": [{"tool": "Bash", "prompt": "run tests"}]})).is_ok());
    }
}
