//! Agent + Task (Claude Code-compatible alias), ported from `agent.ts`. The handler validates,
//! builds the launch request (including `callerCanReadOutputFile` from the caller's visible tool
//! names) and returns the subagent port's raw output; `formatAgentOutputForModel` is ported
//! branch-for-branch.

use crate::contract;
use crate::messaging::{budget_tokens, call_info, parse_input};
use crate::ports::SubagentPort;
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

const GENERAL_PURPOSE: &str = "general-purpose";

/// The conditional bullet of `buildAgentProviderDescription`: omitted only when the dynamic
/// workflow grey-launch gate is off (the dump in contract/tools.json carries the enabled form).
const WORKFLOW_BULLET: &str = "- If the user explicitly asks for a workflow (\"use a workflow\", \"使用 workflow\", \"用工作流\", or any phrasing naming workflow/工作流 as the means), the CreateWorkflow tool is mandatory: do not use this tool instead, however small the task.";

pub struct AgentTool {
    pub port: Arc<dyn SubagentPort>,
    /// false drops the CreateWorkflow bullet from the description (grey-launch off).
    pub dynamic_workflow_enabled: bool,
}

impl AgentTool {
    pub fn new(port: Arc<dyn SubagentPort>) -> Self {
        Self { port, dynamic_workflow_enabled: true }
    }

    fn agent_description(&self) -> String {
        let c = contract::get("Agent").unwrap();
        let d = c.provider_description();
        if self.dynamic_workflow_enabled {
            d
        } else {
            d.lines()
                .filter(|line| *line != WORKFLOW_BULLET)
                .collect::<Vec<_>>()
                .join("\n")
        }
    }
}

impl Tool for AgentTool {
    fn name(&self) -> &str {
        "Agent"
    }
    fn description(&self) -> String {
        self.agent_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("Agent").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("Agent").unwrap())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("Agent").unwrap();
        // `color` is stamped by the engine onto the call's own input (engine.rs `stamp_subagent_color`)
        // so the timeline card can paint the name with the colour the profile was given in settings. It
        // is not part of the model-facing schema - contract/tools.json is a verbatim dump of the
        // reference's table - so it comes off before validation and rides the launch request instead.
        let mut input = input;
        let color = input.as_object_mut().and_then(|o| o.remove("color"));
        parse_input(c, &input)?;
        let info = call_info(ctx);
        let agent_type = input
            .get("subagent_type")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(GENERAL_PURPOSE);
        let cwd = ctx.cwd().to_string_lossy().to_string();
        let request = {
            let mut r = json!({
                "sessionId": info.session_id,
                "turnId": info.turn_id,
                "parentToolCallId": info.tool_call_id,
                "agentType": agent_type,
                "description": input["description"],
                "prompt": input["prompt"],
                "callerCanReadOutputFile": can_read_background_output_file(&info.visible_tools),
                "workingDirectory": cwd,
                "workspaceRoot": cwd,
                "trace": info.trace(),
                "runInBackground": input.get("run_in_background").and_then(Value::as_bool).unwrap_or(false),
            });
            // Absent for every call whose profile has no colour: the key is added, never set to null, so a
            // host that reads it cannot mistake "no colour" for "the colour named null".
            if let Some(color) = color {
                r["color"] = color;
            }
            r
        };
        let output = self.port.launch(request, &info.options()).map_err(ToolError::Failed)?;
        Ok(ToolOutput::ok(format_agent_output_for_model(&output)).with_meta(output))
    }
}

/// TS `canReadBackgroundOutputFile`: Read or Bash among the provider-visible tool names.
fn can_read_background_output_file(tool_names: &[String]) -> bool {
    tool_names.iter().any(|n| n == "Read" || n == "Bash")
}

/// TS `formatAgentOutputForModel`.
fn format_agent_output_for_model(output: &Value) -> String {
    let Some(status) = output.get("status").and_then(Value::as_str) else {
        return serde_json::to_string(output).unwrap_or_else(|_| "null".into());
    };
    let agent_id = output.get("agentId").and_then(Value::as_str).unwrap_or_default();
    if status != "async_launched" {
        let child_text: String = output
            .get("content")
            .and_then(Value::as_array)
            .map(|blocks| blocks.iter().filter_map(|b| b.get("text").and_then(Value::as_str)).collect::<Vec<_>>().join("\n"))
            .unwrap_or_default();
        let child_content = if child_text.trim().is_empty() {
            "(Subagent completed but returned no output.)".to_string()
        } else {
            child_text
        };
        let mut usage_lines = Vec::new();
        if let Some(t) = output.get("totalTokens").and_then(Value::as_i64) {
            usage_lines.push(format!("subagent_tokens: {t}"));
        }
        usage_lines.push(format!("tool_uses: {}", output.get("totalToolUseCount").and_then(Value::as_i64).unwrap_or(0)));
        usage_lines.push(format!("duration_ms: {}", output.get("totalDurationMs").and_then(Value::as_i64).unwrap_or(0)));
        return format!(
            "{child_content}\nagentId: {agent_id} (use SendMessage with to: '{agent_id}' to continue this agent)\n<usage>{}</usage>",
            usage_lines.join("\n")
        );
    }
    let launch_lines = format!(
        "Async agent launched successfully.\nagentId: {agent_id} (internal ID - do not mention to user. Use SendMessage with to: '{agent_id}' to continue this agent.)\nThe agent is working in the background. You will be notified automatically when it completes."
    );
    if output.get("canReadOutputFile").and_then(Value::as_bool).unwrap_or(false) {
        let output_file = output.get("outputFile").and_then(Value::as_str).unwrap_or_default();
        format!(
            "{launch_lines}\nDo not duplicate this agent's work - avoid working with the same files or topics it is using. Work on non-overlapping tasks, or briefly tell the user what you launched and end your response.\noutput_file: {output_file}\nDo NOT Read or tail this file via the shell tool. If the user asks for progress, say the agent is still running; you'll get a completion notification."
        )
    } else {
        format!(
            "{launch_lines}\nBriefly tell the user what you launched and end your response. Do not generate any other text - agent results will arrive in a subsequent message."
        )
    }
}

/// `Task`: Claude Code-compatible alias of Agent. Same handler; not advertised to the provider
/// (`providerVisible: false`), description prefixed with the alias note.
pub struct TaskTool {
    pub inner: AgentTool,
}

impl Tool for TaskTool {
    fn name(&self) -> &str {
        "Task"
    }
    fn description(&self) -> String {
        format!(
            "Claude Code-compatible alias for the Agent tool. Use this when plugin instructions ask for the Task tool.\n\n{}",
            self.inner.agent_description()
        )
    }
    fn input_schema(&self) -> Value {
        // Task shares Agent's input contract.
        contract::get("Agent").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn provider_visible(&self) -> bool {
        false
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("Agent").unwrap())
    }
    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        self.inner.call(ctx, input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perm::{DenyAsker, Permissions};
    use crate::ports::fakes::*;
    use serde_json::json;

    fn tctx() -> ToolCtx {
        ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker))
    }

    #[test]
    fn agent_launches_with_defaults_and_formats_completed() {
        let port = Arc::new(FakeSubagent::default());
        let t = AgentTool::new(port.clone());
        let ctx = tctx();
        {
            let mut info = ctx.call.lock().unwrap();
            info.session_id = "s1".into();
            info.visible_tools = vec!["Read".into(), "Bash".into()];
        }
        let out = t.call(&ctx, json!({"description": "search repo", "prompt": "find the parser"})).unwrap();
        assert!(!out.is_error);
        assert_eq!(
            out.text,
            "done\nagentId: agent_abc (use SendMessage with to: 'agent_abc' to continue this agent)\n<usage>tool_uses: 1\nduration_ms: 5</usage>"
        );
        let req = &port.launched.lock().unwrap()[0];
        assert_eq!(req["agentType"], "general-purpose");
        assert_eq!(req["runInBackground"], false);
        assert_eq!(req["callerCanReadOutputFile"], true);
        assert_eq!(req["sessionId"], "s1");
    }

    #[test]
    fn agent_async_launch_variants() {
        let port = Arc::new(FakeSubagent::default());
        let t = AgentTool::new(port.clone());
        let ctx = tctx();

        *port.launch_result.lock().unwrap() = Some(Ok(json!({
            "status": "async_launched", "agentId": "agent_bg", "description": "d", "prompt": "p",
            "outputFile": "/tmp/out.md", "canReadOutputFile": true
        })));
        let out = t.call(&ctx, json!({"description": "d", "prompt": "p", "run_in_background": true})).unwrap();
        assert!(out.text.starts_with("Async agent launched successfully.\nagentId: agent_bg (internal ID - do not mention to user."));
        assert!(out.text.contains("output_file: /tmp/out.md"));
        assert!(out.text.contains("Do NOT Read or tail this file via the shell tool."));
        assert_eq!(port.launched.lock().unwrap()[0]["runInBackground"], true);

        *port.launch_result.lock().unwrap() = Some(Ok(json!({
            "status": "async_launched", "agentId": "agent_bg", "description": "d", "prompt": "p",
            "outputFile": "/tmp/out.md", "canReadOutputFile": false
        })));
        let out = t.call(&ctx, json!({"description": "d", "prompt": "p"})).unwrap();
        assert!(out.text.contains("Briefly tell the user what you launched and end your response. Do not generate any other text - agent results will arrive in a subsequent message."));
        assert!(!out.text.contains("output_file:"));
    }

    #[test]
    fn agent_completed_empty_output_and_usage_with_tokens() {
        let port = Arc::new(FakeSubagent::default());
        *port.launch_result.lock().unwrap() = Some(Ok(json!({
            "status": "completed", "agentId": "agent_e", "prompt": "p", "content": [],
            "totalToolUseCount": 0, "totalDurationMs": 3, "totalTokens": 42
        })));
        let t = AgentTool::new(port);
        let ctx = tctx();
        let out = t.call(&ctx, json!({"description": "d", "prompt": "p"})).unwrap();
        assert!(out.text.starts_with("(Subagent completed but returned no output.)"));
        assert!(out.text.contains("subagent_tokens: 42"));
    }

    #[test]
    fn task_alias_behavior() {
        let port = Arc::new(FakeSubagent::default());
        let t = TaskTool { inner: AgentTool::new(port) };
        assert_eq!(t.name(), "Task");
        assert!(!t.provider_visible());
        assert!(t.description().starts_with(
            "Claude Code-compatible alias for the Agent tool. Use this when plugin instructions ask for the Task tool.\n\n"
        ));
        let ctx = tctx();
        assert!(t.call(&ctx, json!({"description": "d", "prompt": "p"})).is_ok());
    }

    #[test]
    fn description_workflow_bullet_toggle() {
        let port = Arc::new(FakeSubagent::default());
        let on = AgentTool::new(port.clone());
        assert!(on.description().contains("the CreateWorkflow tool is mandatory"));
        let mut off = AgentTool::new(port);
        off.dynamic_workflow_enabled = false;
        assert!(!off.description().contains("the CreateWorkflow tool is mandatory"));
    }
}
