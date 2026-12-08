//! AskUserQuestion: the agent asks the person a question mid-run and blocks on the answer.
//!
//! The provider-visible input is the reference's questions-only array, and it is the contract row's
//! own `inputSchema` (`contract/tools.json`, entry `AskUserQuestion`): 1-4 questions, each with 2-4
//! options. `answers`, `annotations` and `metadata` are the permission export's fields and are never
//! provider input - the schema does not declare them and `additionalProperties: false` refuses them.
//!
//! The answer arrives through the engine's input broker (the host round trip the engine owns). Two
//! facts stay apart, the way `perm::Asker` keeps an absence apart from a refusal:
//!
//! * no broker attached is a **configuration refusal** - nothing was sent and no answer assumed;
//! * an accept carrying no answers is an **unanswered question**, not consent. The auto-resolution
//!   deadline produces exactly that (`auto_resolution.rs:13-16`: `{action: "accept", content:
//!   {answers: {}}}`, "no option is chosen, no answer is invented"), so treating it as consent would
//!   let a clock decide for the person.
use crate::contract::{self, Contract};
use crate::messaging::{call_info, parse_input};
use crate::{Tool, ToolCtx, ToolError, ToolKind, ToolOutput, ToolResult};
use reev_agent_core::traits::{InputBroker, UserInputRequest};
use serde_json::{json, Value};

/// The result text when a question came back with no answers.
///
/// Verbatim from the copy we ported from: `ask-user-question.ts:138`, inside
/// `formatAskUserQuestionModelContent`, the branch taken when `Object.keys(result.answers).length === 0`.
/// The auto-resolution deadline and the resume path both resolve as `action: "accept"` with
/// `content: { answers: {} }` (interaction-registry.ts:296-300, :337-340), so a timeout produces this
/// same sentence - there is no separate timeout text. Do not re-word it.
pub const NO_ANSWER: &str = "The user did not provide answers to these questions. Continue using your best judgment; do not treat this as a rejection or invent a user preference.";

/// Every question answered: `ask-user-question.ts:161`.
///
/// `{answers}` is the reference's `answersText`, built inline in the same function at `:140-152`:
/// `"question"="answer"` pairs, joined with `", "`, in the insertion order of the answer record.
pub const ANSWERED: &str = "User has answered your questions: {answers}. You can now continue with the user's answers in mind.";

/// Some questions answered: `ask-user-question.ts:158`.
///
/// `{answers}` is the same `answersText` as `ANSWERED`.
pub const PARTIAL: &str = "The user answered some questions and skipped {skipped}. Provided answers: {answers}. Continue with the provided answers and use your best judgment for the unanswered questions; do not invent user preferences.";

/// The tool's own name, in one place: the request, the error text and the registration agree.
pub const NAME: &str = "AskUserQuestion";

pub struct AskUserQuestion;

impl AskUserQuestion {
    fn contract() -> &'static Contract {
        contract::get(NAME).expect("contract/tools.json carries the AskUserQuestion row")
    }
}

/// The request the engine's broker sees: the call it belongs to and the questions verbatim.
fn request(ctx: &ToolCtx, input: &Value) -> UserInputRequest {
    let info = call_info(ctx);
    let prompt = input
        .get("questions")
        .and_then(Value::as_array)
        .and_then(|q| q.first())
        .and_then(|q| q.get("question"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    UserInputRequest {
        tool_call_id: if info.tool_call_id.is_empty() { None } else { Some(info.tool_call_id) },
        tool_name: Some(NAME.to_string()),
        prompt,
        questions: input.get("questions").cloned(),
    }
}

impl Tool for AskUserQuestion {
    fn name(&self) -> &str {
        NAME
    }

    fn description(&self) -> String {
        Self::contract().provider_description()
    }

    fn input_schema(&self) -> Value {
        Self::contract().input_schema.clone()
    }

    /// Session-local interaction, like the todo list and plan mode: it changes what the session does
    /// next, not the workspace.
    fn kind(&self) -> ToolKind {
        ToolKind::Session
    }

    /// Asking is safe in plan mode - the reference's own description tells the model to use this tool
    /// there to settle requirements before `ExitPlanMode`.
    fn plan_safe(&self) -> Option<bool> {
        Some(true)
    }

    fn permission_target(&self, _input: &Value) -> Option<String> {
        None
    }

    fn call(&self, ctx: &ToolCtx, input: Value) -> ToolResult {
        // The canonical questions-only array, or nothing: a flat `{question, header, options:
        // string[]}` shape fails here on `questions` being required and on the extra properties.
        parse_input(Self::contract(), &input)?;
        let broker: Option<InputBroker> = crate::lock_recover(&ctx.input).clone();
        let Some(broker) = broker else {
            return Err(ToolError::Failed(format!(
                "{NAME} is not configured in this build: no host input broker is attached, so there is nobody to ask. Nothing was sent and no answer was assumed."
            )));
        };
        let resp = (broker.0)(request(ctx, &input));
        let questions = input.get("questions").cloned().unwrap_or_else(|| json!([]));
        let asked = questions.as_array().map(|a| a.len()).unwrap_or(0);
        let answers = resp.content.as_ref().and_then(|c| c.get("answers")).cloned().unwrap_or_else(|| json!({}));
        let annotations = resp.content.as_ref().and_then(|c| c.get("annotations"));
        let given = answers.as_object().map(|m| m.len()).unwrap_or(0);
        let meta = json!({"questions": questions, "answers": answers, "action": resp.action, "reason": resp.reason});
        // A decline or a cancel never carries answers; an accept with an empty map is the deadline's
        // answer. All three are the same fact to the model - nobody answered - and the text says so
        // instead of reporting a decision the person did not make.
        if resp.action != "accept" || given == 0 {
            return Ok(ToolOutput::ok(NO_ANSWER).with_meta(meta));
        }
        let text = if given < asked {
            PARTIAL.replace("{skipped}", &(asked - given).to_string()).replace("{answers}", &answers_text(&answers, annotations))
        } else {
            ANSWERED.replace("{answers}", &answers_text(&answers, annotations))
        };
        Ok(ToolOutput::ok(text).with_meta(meta))
    }
}

/// The reference's `answersText` (`ask-user-question.ts:140-152`), built inline there and here.
///
/// One answered question is the question text in double quotes, `=`, the answer in double quotes -
/// no spaces either side of the `=`. Answered questions join with `", "`, in the insertion order of
/// the answer record (not the order of the questions array). Per-question extras follow the quoted
/// pair, space-joined: `selected preview:` and a newline then the preview, then `user notes: ` and
/// the notes, each only when the answer carries that annotation.
///
/// The answer is always a plain string: the contract declares the record as string to string, and
/// the UI joins a multi-select with ", " and trims free text before the handler sees it, so a typed
/// answer needs no marker and carries none.
fn answers_text(answers: &Value, annotations: Option<&Value>) -> String {
    let Some(map) = answers.as_object() else { return answers.to_string() };
    let mut parts: Vec<String> = Vec::with_capacity(map.len());
    for (question, answer) in map {
        let answer = match answer {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        let mut one = format!("\"{question}\"=\"{answer}\"");
        let ann = annotations.and_then(|a| a.get(question));
        if let Some(preview) = ann.and_then(|a| a.get("preview")).and_then(Value::as_str) {
            one.push_str(&format!(" selected preview:\n{preview}"));
        }
        if let Some(notes) = ann.and_then(|a| a.get("notes")).and_then(Value::as_str) {
            one.push_str(&format!(" user notes: {notes}"));
        }
        parts.push(one);
    }
    parts.join(", ")
}
