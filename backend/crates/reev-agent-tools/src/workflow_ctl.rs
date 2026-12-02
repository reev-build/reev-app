//! submit_result, escalate, ResolveWorkflowQuestion — the workflow actor/main-agent control
//! channel, ported from `submit-result.ts`, `escalate.ts`, `resolve-workflow-question.ts`.
//! The run orchestration itself (CreateWorkflow & family) is Phase C; these three are the
//! question/result plumbing the engine wires to its workflow driver.

use crate::contract::{self, format_violations};
use crate::messaging::{budget_tokens, call_info, parse_input};
use crate::ports::{DynamicWorkflowRunPort, EscalateOutcome, SubmitVerdict, WorkflowEscalatePort, WorkflowSubmitPort};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use serde_json::{json, Value};
use std::sync::Arc;

// ---------------------------------------------------------------------------
// submit_result
// ---------------------------------------------------------------------------

pub struct SubmitResult {
    pub port: Arc<dyn WorkflowSubmitPort>,
}

impl Tool for SubmitResult {
    fn name(&self) -> &str {
        "submit_result"
    }
    fn description(&self) -> String {
        contract::get("submit_result").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("submit_result").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("submit_result").unwrap())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("submit_result").unwrap();
        parse_input(c, &input)?;
        let info = call_info(ctx);
        // `result` is not a required key in the contract; a missing one travels as null, matching
        // zod's optional field becoming `undefined` in the port request.
        // Actor-session gate (engine design: re-gate on session_kind). Empty/unstamped
        // session kinds fail closed.
        if info.session_kind != "workflow_actor" {
            return Err(ToolError::Failed(
                "submit_result is only available on typed workflow actor sessions".into(),
            ));
        }
        let request = json!({
            "toolCallId": info.tool_call_id,
            "sessionId": info.session_id,
            "result": input.get("result").cloned().unwrap_or(Value::Null),
            "trace": info.trace(),
        });
        match self.port.respond(request).map_err(ToolError::Failed)? {
            SubmitVerdict::Accept => {
                Ok(ToolOutput::ok("The result was accepted.").with_meta(json!({"status": "accepted"})))
            }
            SubmitVerdict::Reject(violations) => {
                // Repair channel: error tool_result carrying the violations, no turn stop.
                Ok(ToolOutput::err(format_submit_violations(&violations)))
            }
        }
    }
}

/// TS `formatSubmitViolations`, identical wording to the dynamic-workflow synthesizer side:
/// one line per violation, `<path>: expected <expected>, got <got>`.
fn format_submit_violations(violations: &[contract::Violation]) -> String {
    format_violations("The submitted result does not match the required schema:", violations)
}

// ---------------------------------------------------------------------------
// escalate
// ---------------------------------------------------------------------------

pub struct Escalate {
    pub port: Arc<dyn WorkflowEscalatePort>,
}

impl Tool for Escalate {
    fn name(&self) -> &str {
        "escalate"
    }
    fn description(&self) -> String {
        contract::get("escalate").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("escalate").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("escalate").unwrap())
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("escalate").unwrap();
        parse_input(c, &input)?;
        let info = call_info(ctx);
        // Same actor-session gate as submit_result (fail closed without the kind).
        if info.session_kind != "workflow_actor" {
            return Err(ToolError::Failed(
                "escalate is only available on typed workflow actor sessions".into(),
            ));
        }
        let mut request = json!({
            "toolCallId": info.tool_call_id,
            "sessionId": info.session_id,
            "question": input["question"],
            "trace": info.trace(),
        });
        // TS: `...(parsed.context === undefined ? {} : { context: parsed.context })`
        if let Some(context) = input.get("context") {
            request["context"] = context.clone();
        }
        let outcome = self.port.escalate(request).map_err(ToolError::Failed)?;
        let output = match outcome {
            EscalateOutcome::Answered { answer, qid } => {
                json!({"status": "answered", "message": answer, "qid": qid})
            }
            EscalateOutcome::Refused { message, reason } => {
                json!({"status": "refused", "message": message, "reason": reason})
            }
        };
        // Model face: the answer or the refusal wording, verbatim; the discriminator stays out.
        let text = output["message"].as_str().unwrap_or("escalate returned an invalid result.").to_string();
        Ok(ToolOutput::ok(text).with_meta(output))
    }
}

// ---------------------------------------------------------------------------
// ResolveWorkflowQuestion
// ---------------------------------------------------------------------------

pub struct ResolveWorkflowQuestion {
    pub port: Arc<dyn DynamicWorkflowRunPort>,
}

impl Tool for ResolveWorkflowQuestion {
    fn name(&self) -> &str {
        "ResolveWorkflowQuestion"
    }
    fn description(&self) -> String {
        contract::get("ResolveWorkflowQuestion").unwrap().provider_description()
    }
    fn input_schema(&self) -> Value {
        contract::get("ResolveWorkflowQuestion").unwrap().input_schema.clone()
    }
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }
    fn permission_target(&self, input: &Value) -> Option<String> {
        input.get("question_id").and_then(Value::as_str).map(str::to_string)
    }
    fn max_output_tokens(&self) -> Option<usize> {
        budget_tokens(contract::get("ResolveWorkflowQuestion").unwrap())
    }

    fn call(&self, _ctx: &ToolCtx, input: Value) -> ToolResult {
        let c = contract::get("ResolveWorkflowQuestion").unwrap();
        parse_input(c, &input)?;
        let question_id = input["question_id"].as_str().unwrap_or_default();
        let answer = input["answer"].as_str().unwrap_or_default();
        let result = self.port.resolve_question(question_id, answer).map_err(ToolError::Failed)?;
        if !result.ok {
            // The refusal wording is written server-side and passed through verbatim; the code
            // table only picks a stable log slot (reference codes 22/23/24, 21 for unavailable).
            let _code = match result.reason.as_str() {
                "unknown_question" => 22,
                "already_resolved" => 23,
                "run_not_in_flight" => 24,
                _ => 22, // off-contract reason: UNKNOWN_QUESTION slot, wording keeps the raw reason
            };
            let message = if matches!(result.reason.as_str(), "unknown_question" | "already_resolved" | "run_not_in_flight") {
                result.message
            } else {
                format!("{} (reason: {})", result.message, result.reason)
            };
            return Ok(ToolOutput::err(message));
        }
        let response = format!(
            "Answer delivered for question {}. The subagent that asked has resumed its turn with your answer; the run keeps going as before.",
            result.qid
        );
        Ok(ToolOutput::ok(response.clone()).with_meta(json!({"ok": true, "qid": result.qid, "response": response})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::Violation;
    use crate::perm::{DenyAsker, Permissions};
    use crate::ports::fakes::*;
    use serde_json::json;
    use std::sync::Mutex;

    fn tctx() -> ToolCtx {
        let c = ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker));
        // typed workflow actor session kind (the engine stamps it when spawning an actor)
        c.call.lock().unwrap().session_kind = "workflow_actor".into();
        c.call.lock().unwrap().session_id = "actor-s1".into();
        c
    }

    #[test]
    fn submit_and_escalate_fail_closed_without_actor_marker() {
        let plain = ToolCtx::new("/tmp", Permissions::new(crate::perm::Mode::Yolo, vec![]), Arc::new(DenyAsker));
        let sub = SubmitResult { port: Arc::new(FakeSubmit(Mutex::new(SubmitVerdict::Accept))) };
        let err = sub.call(&plain, json!({"result": {"a": 1}})).unwrap_err().to_string();
        assert_eq!(err, "submit_result is only available on typed workflow actor sessions");
        let esc = Escalate { port: Arc::new(FakeEscalate(Mutex::new(EscalateOutcome::Answered { answer: "a".into(), qid: "q".into() }))) };
        let err = esc.call(&plain, json!({"question": "q?"})).unwrap_err().to_string();
        assert_eq!(err, "escalate is only available on typed workflow actor sessions");
    }

    #[test]
    fn submit_request_carries_session_id_for_channel_routing() {
        struct Rec(Mutex<Vec<Value>>);
        impl WorkflowSubmitPort for Rec {
            fn respond(&self, r: Value) -> Result<SubmitVerdict, String> {
                self.0.lock().unwrap().push(r);
                Ok(SubmitVerdict::Accept)
            }
        }
        let port = Arc::new(Rec(Mutex::new(vec![])));
        let t = SubmitResult { port: port.clone() };
        let ctx = tctx();
        t.call(&ctx, json!({"result": 1})).unwrap();
        let req = port.0.lock().unwrap().last().cloned().unwrap();
        assert_eq!(req["sessionId"], "actor-s1");
        assert!(req["toolCallId"].is_string());
    }

    #[test]
    fn submit_accept_and_reject() {
        let port = Arc::new(FakeSubmit(Mutex::new(SubmitVerdict::Accept)));
        let t = SubmitResult { port: port.clone() };
        let ctx = tctx();
        let out = t.call(&ctx, json!({"result": {"a": 1}})).unwrap();
        assert!(!out.is_error);
        assert_eq!(out.text, "The result was accepted.");
        assert_eq!(out.meta, json!({"status": "accepted"}));

        *port.0.lock().unwrap() = SubmitVerdict::Reject(vec![
            Violation { path: "a".into(), expected: "string".into(), got: "integer".into() },
            Violation { path: "b.c".into(), expected: "required".into(), got: "missing".into() },
        ]);
        let out = t.call(&ctx, json!({"result": {"a": 1}})).unwrap();
        assert!(out.is_error);
        assert_eq!(
            out.text,
            "The submitted result does not match the required schema:\na: expected string, got integer\nb.c: expected required, got missing"
        );

        // empty rejection list renders the no-details line
        *port.0.lock().unwrap() = SubmitVerdict::Reject(vec![]);
        let out = t.call(&ctx, json!({"result": null})).unwrap();
        assert_eq!(out.text, "The submitted result does not match the required schema:\n(no details provided)");
    }

    #[test]
    fn escalate_answered_and_refused() {
        let port = Arc::new(FakeEscalate(Mutex::new(EscalateOutcome::Answered { answer: "use the cache".into(), qid: "dwfq-1".into() })));
        let t = Escalate { port: port.clone() };
        let ctx = tctx();
        let out = t.call(&ctx, json!({"question": "which store?", "context": "tried both"})).unwrap();
        assert_eq!(out.text, "use the cache");
        assert_eq!(out.meta, json!({"status": "answered", "message": "use the cache", "qid": "dwfq-1"}));

        *port.0.lock().unwrap() = EscalateOutcome::Refused { message: "Escalation budget spent; proceed on your best judgement.".into(), reason: "budget".into() };
        let out = t.call(&ctx, json!({"question": "another?"})).unwrap();
        assert!(!out.is_error); // refusals are ordinary results, not failures
        assert_eq!(out.text, "Escalation budget spent; proceed on your best judgement.");
        assert_eq!(out.meta["reason"], "budget");
    }

    #[test]
    fn resolve_question_paths() {
        let port = Arc::new(FakeRunPort(Mutex::new(Ok(crate::ports::ResolveQuestionResult {
            ok: true,
            qid: String::new(),
            reason: String::new(),
            message: String::new(),
        }))));
        let t = ResolveWorkflowQuestion { port: port.clone() };
        let ctx = tctx();
        let out = t.call(&ctx, json!({"question_id": "dwfq-7", "answer": "do B"})).unwrap();
        assert_eq!(
            out.text,
            "Answer delivered for question dwfq-7. The subagent that asked has resumed its turn with your answer; the run keeps going as before."
        );
        assert_eq!(out.meta["qid"], "dwfq-7");

        // server refusal wording passes through verbatim as an error result
        *port.0.lock().unwrap() = Ok(crate::ports::ResolveQuestionResult {
            ok: false,
            qid: String::new(),
            reason: "already_resolved".into(),
            message: "Question dwfq-7 was already answered.".into(),
        });
        let out = t.call(&ctx, json!({"question_id": "dwfq-7", "answer": "do B"})).unwrap();
        assert!(out.is_error);
        assert_eq!(out.text, "Question dwfq-7 was already answered.");

        // off-contract reason keeps the raw reason appended
        *port.0.lock().unwrap() = Ok(crate::ports::ResolveQuestionResult {
            ok: false,
            qid: String::new(),
            reason: "weird".into(),
            message: "nope".into(),
        });
        let out = t.call(&ctx, json!({"question_id": "dwfq-7", "answer": "do B"})).unwrap();
        assert_eq!(out.text, "nope (reason: weird)");
    }
}
