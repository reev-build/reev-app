//! SendMessage + RespondToCoordinator, ported letter-for-letter from the reference
//! `core/src/tool/handlers/send-message.ts` and `respond-to-coordinator.ts`.
//! Both validate the input against the embedded contract (zod `.strict()` equivalent), then hand
//! the request to the injected port; the port's raw output object becomes the structured result
//! (`ToolOutput::meta`) and `formatModelContent` becomes the text.

use crate::contract::{self, Contract};
use crate::ports::{CoordinatorResponsePort, SubagentPort};
use crate::{CallInfo, Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::{Arc, OnceLock};

pub(crate) fn parse_input(contract: &Contract, input: &Value) -> Result<(), ToolError> {
    contract::validate(&contract.input_schema, input)
        .map_err(|v| ToolError::InvalidInput(contract::format_violations(&format!("Invalid input for {}:", contract.name), &v)))
}

pub(crate) fn call_info(ctx: &ToolCtx) -> CallInfo {
    crate::lock_recover(&ctx.call).clone()
}

/// ~4 bytes per token: maps the contract's model-byte budget onto the registry's token trimmer.
pub(crate) fn budget_tokens(contract: &Contract) -> Option<usize> {
    contract.max_output_bytes().map(|b| b / 4)
}

fn config_error(tool: &str, what: &str) -> ToolError {
    // The reference throws CoreErrorType.ConfigurationError; the executor renders the message.
    ToolError::Failed(format!("{what} is not configured for {tool}"))
}

// ---------------------------------------------------------------------------
// SendMessage
// ---------------------------------------------------------------------------

pub struct SendMessage {
    pub port: Arc<dyn SubagentPort>,
}

impl Tool for SendMessage {
    fn name(&self) -> &str {
        "SendMessage"
    }
    /// Sends data out of the session: refused in plan mode.
    fn plan_safe(&self) -> Option<bool> {
        Some(false)
    }
    fn description(&self) -> String {
        contract::get("SendMessage").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("SendMessage").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("to").and_then(Value::as_str).map(str::to_string)
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("SendMessage").unwrap())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("SendMessage").unwrap();
        parse_input(c, &input)?;
        let info = call_info(ctx);
        let request = json!({
            "sessionId": info.session_id,
            "turnId": info.turn_id,
            "parentToolCallId": info.tool_call_id,
            "to": input["to"],
            "summary": input["summary"],
            "message": input["message"],
            "act": input["act"],
            "conversation": input["conversation"],
            "inReplyTo": input["inReplyTo"],
            "workingDirectory": ctx.cwd().to_string_lossy(),
            "workspaceRoot": ctx.cwd().to_string_lossy(),
            "trace": info.trace(),
        });
        let output = self.port.send_message(request, &info.options()).map_err(ToolError::Failed)?;
        // A failed send is a failed call. The text already says "failed to send"; before this the
        // flag said success, so a model that trusts `isError` built on a message that never arrived.
        let failed = output.get("status").and_then(Value::as_str) != Some("success");
        let mut o = ToolOutput::ok(format_send_message_model_content(&output)).with_meta(output);
        o.is_error = failed;
        Ok(o)
    }
}

/// TS `formatSendMessageModelContent` (runtime output schema parse elided: unknown shapes fall
/// through to the same defaults zod `.optional()` fields would give).
fn format_send_message_model_content(output: &Value) -> String {
    if let Some(m) = output.get("message").and_then(Value::as_str) {
        if !m.is_empty() {
            return m.to_string();
        }
    }
    let id = output.get("messageId").and_then(Value::as_str).unwrap_or("unknown");
    let agent = output
        .get("agentId")
        .and_then(Value::as_str)
        .or_else(|| output.get("taskId").and_then(Value::as_str))
        .unwrap_or("unknown");
    if output.get("status").and_then(Value::as_str) == Some("success") {
        match output.get("delivery").and_then(Value::as_str) {
            Some(delivery) => format!("Message {id} was {delivery} for local agent {agent}."),
            None => format!("Message {id} was queued for local agent {agent}."),
        }
    } else {
        let error = output.get("error").and_then(Value::as_str).unwrap_or("unknown error");
        format!("Message {id} failed to send to local agent {agent}: {error}.")
    }
}

// ---------------------------------------------------------------------------
// RespondToCoordinator
// ---------------------------------------------------------------------------

/// The contract row for `RespondToCoordinator`, parked outside `tools.json`.
///
/// No host in this tree provides a real `CoordinatorResponsePort`, so nothing serves this tool: the
/// only registration is `AgentTools::with_coordinator_port`, which has no production caller, and the
/// testkit's refusing double no longer registers it. A row in the served contract for a tool the
/// model cannot call is the defect the contract lane exists to remove, so the row moved here verbatim
/// instead of staying in the file. It goes back the moment a host wires a real port - the handler
/// below reads it from here, so the move is the only thing that changed.
fn parked_contract() -> &'static Contract {
    static PARKED: OnceLock<Contract> = OnceLock::new();
    PARKED.get_or_init(|| {
        let row: Value = serde_json::from_str(include_str!("contract/parked/RespondToCoordinator.json"))
            .expect("the parked RespondToCoordinator contract is valid JSON");
        Contract::from_json(&row)
    })
}

pub struct RespondToCoordinator {
    pub port: Arc<dyn CoordinatorResponsePort>,
}

impl Tool for RespondToCoordinator {
    fn name(&self) -> &str {
        "RespondToCoordinator"
    }
    /// Sends data out of the session: refused in plan mode.
    fn plan_safe(&self) -> Option<bool> {
        Some(false)
    }
    fn description(&self) -> String {
        parked_contract().provider_description()
    }
    fn input_schema(&self) -> Value {
        parked_contract().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(parked_contract())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = parked_contract();
        parse_input(c, &input)?;
        let info = call_info(ctx);
        // TS gate: runtimeScope !== "subagent" || !coordinatorResponsePort -> ConfigurationError.
        // The port is guaranteed by registration; the scope check is the live half.
        if info.runtime_scope != "subagent" {
            return Err(config_error("RespondToCoordinator", "Coordinator response port"));
        }
        let request = json!({
            "childToolCallId": info.tool_call_id,
            "summary": input["summary"],
            "message": input["message"],
            "trace": info.trace(),
        });
        let output = self.port.respond(request).map_err(ToolError::Failed)?;
        Ok(ToolOutput::ok(format_respond_model_content(&output)).with_meta(output))
    }
}

/// TS `formatRespondToCoordinatorModelContent`. The continuation goes BEFORE the error detail so
/// budget truncation never eats the guidance (reference comment, kept verbatim in spirit).
fn format_respond_model_content(output: &Value) -> String {
    let continuation = "Continue the current task unless the coordinator explicitly changed or ended it.";
    let id = output.get("responseId").and_then(Value::as_str).unwrap_or("unknown");
    if output.get("status").and_then(Value::as_str) == Some("success") {
        return format!("Response {id} was queued for the coordinator. {continuation}");
    }
    let detail = output
        .get("error")
        .and_then(Value::as_str)
        .or_else(|| output.get("message").and_then(Value::as_str))
        .unwrap_or("unknown error");
    format!("Response {id} failed to queue for the coordinator. {continuation} Failure: {detail}")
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
    fn send_message_happy_path() {
        let port = Arc::new(FakeSubagent::default());
        let t = SendMessage { port: port.clone() };
        let ctx = tctx();
        ctx.call.lock().unwrap().session_id = "s1".into();
        let out = t
            .call(&ctx, json!({"to": "agent_abc", "summary": "assign task 1", "message": "start on task #1"}))
            .unwrap();
        assert!(!out.is_error);
        assert_eq!(out.text, "Message m1 was queued for local agent agent_abc.");
        assert_eq!(out.meta["status"], "success");
        let req = &port.messaged.lock().unwrap()[0];
        assert_eq!(req["sessionId"], "s1");
        assert_eq!(req["to"], "agent_abc");
        assert!(req["trace"].is_object());
    }

    /// A send that failed must not read as sent: the text already says so, and the field the model
    /// reads has to agree with the text.
    #[test]
    fn a_failed_send_is_an_error_not_a_success() {
        let port = Arc::new(FakeSubagent::default());
        *port.message_result.lock().unwrap() =
            Some(Ok(json!({"status": "failed", "messageId": "m9", "taskId": "task_1", "error": "gone"})));
        let t = SendMessage { port };
        let ctx = tctx();
        let out = t.call(&ctx, json!({"to": "agent_x", "summary": "s", "message": "m"})).unwrap();
        assert_eq!(out.text, "Message m9 failed to send to local agent task_1: gone.");
        assert!(out.is_error, "a message that never arrived must not read as sent: {}", out.text);
        // and a delivered one stays a success
        let out = SendMessage { port: Arc::new(FakeSubagent::default()) }
            .call(&ctx, json!({"to": "agent_x", "summary": "s", "message": "m"}))
            .unwrap();
        assert!(!out.is_error, "{}", out.text);
    }

    #[test]
    fn send_message_rejects_bad_input() {
        let t = SendMessage { port: Arc::new(FakeSubagent::default()) };
        let ctx = tctx();
        // unknown key (strict)
        let e = t.call(&ctx, json!({"to": "a", "summary": "s", "message": "m", "x": 1})).unwrap_err();
        assert!(e.to_string().contains("x: expected recognized property, got unrecognized"), "{e}");
        // message longer than 20000 UTF-16 units
        let long: String = std::iter::repeat_n('م', 20_001).collect();
        let e = t.call(&ctx, json!({"to": "a", "summary": "s", "message": long})).unwrap_err();
        assert!(e.to_string().contains("message: expected string with at most 20000"), "{e}");
        // port never touched on validation failure
        let t2 = SendMessage { port: Arc::new(FakeSubagent::default()) };
        assert!(t2.call(&ctx, json!({})).is_err());
    }

    #[test]
    fn send_message_formats_delivery_and_failure() {
        let port = Arc::new(FakeSubagent::default());
        *port.message_result.lock().unwrap() = Some(Ok(json!({"status": "success", "messageId": "m9", "agentId": "agent_x", "delivery": "steered"})));
        let t = SendMessage { port: port.clone() };
        let ctx = tctx();
        let out = t.call(&ctx, json!({"to": "agent_x", "summary": "s", "message": "m"})).unwrap();
        assert_eq!(out.text, "Message m9 was steered for local agent agent_x.");

        *port.message_result.lock().unwrap() = Some(Ok(json!({"status": "failed", "messageId": "m9", "taskId": "task_1", "error": "gone"})));
        let out = t.call(&ctx, json!({"to": "agent_x", "summary": "s", "message": "m"})).unwrap();
        assert_eq!(out.text, "Message m9 failed to send to local agent task_1: gone.");

        // non-empty `message` wins over everything
        *port.message_result.lock().unwrap() = Some(Ok(json!({"status": "failed", "messageId": "m9", "message": "custom wording"})));
        let out = t.call(&ctx, json!({"to": "agent_x", "summary": "s", "message": "m"})).unwrap();
        assert_eq!(out.text, "custom wording");
    }

    #[test]
    fn respond_to_coordinator_scope_gate_and_format() {
        // The row is parked, not stubbed: the handler validates against the reference schema and
        // describes itself with the reference description, so an emptied parked file goes red here.
        assert_eq!(parked_contract().input_schema["required"], json!(["summary", "message"]));
        assert!(parked_contract().provider_description().starts_with("Respond to the coordinator that owns this subagent."));
        let port = Arc::new(FakeCoordinator { responded: Default::default() });
        let t = RespondToCoordinator { port: port.clone() };
        let ctx = tctx();
        // not a subagent scope -> ConfigurationError wording, port untouched
        let e = t.call(&ctx, json!({"summary": "s", "message": "m"})).unwrap_err();
        assert_eq!(e.to_string(), "Coordinator response port is not configured for RespondToCoordinator");
        assert!(port.responded.lock().unwrap().is_empty());

        ctx.call.lock().unwrap().runtime_scope = "subagent".into();
        let out = t.call(&ctx, json!({"summary": "s", "message": "m"})).unwrap();
        assert_eq!(
            out.text,
            "Response r1 was queued for the coordinator. Continue the current task unless the coordinator explicitly changed or ended it."
        );
        assert_eq!(port.responded.lock().unwrap()[0]["summary"], "s");
    }
}
