//! TS bot elicitation helpers (botsService.ts 4145-4521 + constants 739-742,
//! 253): question normalization, pending-state pure transforms, answer
//! content building, request snapshots, selection prompt construction, and
//! the progress broadcast. Pending elicitations stay `serde_json::Value`
//! (the context object is Value throughout this lane).

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::bots_providers::{SelectionOption, SelectionPrompt};

use super::commands::msg;
use super::selections::{get_actor_context_key, normalize_text, resolve_option_by_value};
use super::{obj, BotsOrchestration};

/// TS BOT_ELICITATION_CUSTOM_OPTION_ID.
pub const BOT_ELICITATION_CUSTOM_OPTION_ID: &str = "__custom__";
/// TS BOT_ELICITATION_SUBMIT_OPTION_ID.
pub const BOT_ELICITATION_SUBMIT_OPTION_ID: &str = "__submit__";
/// TS BOT_ELICITATION_SKIP_OPTION_ID.
pub const BOT_ELICITATION_SKIP_OPTION_ID: &str = "__skip__";
/// TS BOT_ELICITATION_FORM_VALUE_PREFIX.
pub const BOT_ELICITATION_FORM_VALUE_PREFIX: &str = "__form__:";
/// TS BOT_ELICITATION_PROGRESS_BROADCAST_TIMEOUT_MS. The TS timeout guards an
/// awaitable broadcast RPC; our broadcast port is synchronous fire-and-forget,
/// so the race is dropped (deviation note in the delta report).
#[allow(dead_code)]
pub const BOT_ELICITATION_PROGRESS_BROADCAST_TIMEOUT_MS: u64 = 1_000;

fn sha256_hex(input: &str) -> String {
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn s<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

/// Insert only when the value is not null (TS undefined = key dropped).
fn insert_nn(m: &mut Map<String, Value>, key: &str, v: Option<&Value>) {
    if let Some(v) = v {
        if !v.is_null() {
            m.insert(key.into(), v.clone());
        }
    }
}

/// TS normalizeBotElicitationQuestions. msg() resolves en-US templates, the
/// same normalization the TS Bot applies (normalizeBotMessageLocale).
pub fn normalize_bot_elicitation_questions(event: &Value) -> Vec<Value> {
    let schema = event.get("schema").filter(|v| v.is_object());
    if schema.and_then(|sc| s(sc, "interaction")) == Some("plan_approval") {
        return vec![json!({
            "question": msg("planApprovalTitle", &[]),
            "header": msg("planApprovalHeader", &[]),
            "options": [{
                "value": "approve",
                "label": msg("planApprovalApprove", &[]),
                "description": msg("planApprovalApproveDescription", &[]),
            }],
        })];
    }
    let fallback = vec![{
        let mut q = Map::new();
        q.insert("question".into(), event.get("message").cloned().unwrap_or(Value::Null));
        q.insert(
            "header".into(),
            event
                .get("header")
                .filter(|h| !h.is_null())
                .cloned()
                .unwrap_or_else(|| event.get("message").cloned().unwrap_or(Value::Null)),
        );
        q.insert("options".into(), event.get("options").cloned().unwrap_or(json!([])));
        if event.get("multiSelect").and_then(Value::as_bool) == Some(true) {
            q.insert("multiSelect".into(), json!(true));
        }
        Value::Object(q)
    }];
    let source = event
        .get("questions")
        .and_then(Value::as_array)
        .filter(|qs| !qs.is_empty())
        .cloned()
        .unwrap_or(fallback);
    source
        .iter()
        .map(|question| {
            let text = question.get("question").cloned().unwrap_or(Value::Null);
            let mut out = Map::new();
            out.insert("question".into(), text.clone());
            // TS `question.header || question.question`: any falsy header
            // (missing, null, empty) falls back.
            out.insert(
                "header".into(),
                question
                    .get("header")
                    .filter(|h| !h.is_null() && h.as_str() != Some(""))
                    .cloned()
                    .unwrap_or(text),
            );
            let options = question
                .get("options")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            out.insert(
                "options".into(),
                Value::Array(
                    options
                        .iter()
                        .map(|option| {
                            let mut o = Map::new();
                            o.insert("value".into(), option.get("value").cloned().unwrap_or(Value::Null));
                            // TS `option.label || option.value`: falsy label falls back.
                            o.insert(
                                "label".into(),
                                option
                                    .get("label")
                                    .filter(|l| !l.is_null() && l.as_str() != Some(""))
                                    .cloned()
                                    .unwrap_or_else(|| option.get("value").cloned().unwrap_or(Value::Null)),
                            );
                            insert_nn(&mut o, "description", option.get("description"));
                            Value::Object(o)
                        })
                        .collect(),
                ),
            );
            if question.get("multiSelect").and_then(Value::as_bool) == Some(true) {
                out.insert("multiSelect".into(), json!(true));
            }
            Value::Object(out)
        })
        .collect()
}

/// TS readBotElicitationRenderContext: plan_approval schema carries the plan
/// text; everything else has no render context (key absent in the pending
/// object, mirroring the TS conditional spread).
pub fn read_bot_elicitation_render_context(event: &Value) -> Option<Value> {
    let schema = event.get("schema").filter(|v| v.is_object())?;
    if s(schema, "interaction") != Some("plan_approval") {
        return None;
    }
    let plan = s(schema, "plan")?.trim();
    if plan.is_empty() {
        return None;
    }
    Some(json!({"kind": "plan_approval", "plan": plan}))
}

/// TS createPendingElicitationSchema.
pub fn create_pending_elicitation_schema(pending: &Value) -> Option<Value> {
    let rc = pending.get("renderContext")?;
    if s(rc, "kind") != Some("plan_approval") {
        return None;
    }
    Some(json!({
        "interaction": "plan_approval",
        "plan": rc.get("plan").cloned().unwrap_or(Value::Null),
    }))
}

/// TS getElicitationAnswerKey.
pub fn get_elicitation_answer_key(question_index: u64) -> String {
    question_index.to_string()
}

/// TS readElicitationAnswerValues.
pub fn read_elicitation_answer_values(pending: &Value, question_index: u64) -> Vec<String> {
    pending
        .get("answers")
        .and_then(|a| a.get(get_elicitation_answer_key(question_index)))
        .and_then(Value::as_array)
        .map(|vs| {
            vs.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn pending_u64(pending: &Value, key: &str) -> u64 {
    pending.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// TS getPendingElicitationSelectionToken: sha256 hex (first 12) of
/// taskId::runId::requestId::currentQuestionIndex.
pub fn get_pending_elicitation_selection_token(pending: &Value) -> String {
    let parts = [
        s(pending, "taskId").unwrap_or(""),
        s(pending, "runId").unwrap_or(""),
        s(pending, "requestId").unwrap_or(""),
        &pending_u64(pending, "currentQuestionIndex").to_string(),
    ];
    sha256_hex(&parts.join("::"))[..12].to_string()
}

/// TS getPendingElicitationSkipOptionId.
pub fn get_pending_elicitation_skip_option_id(pending: &Value) -> String {
    format!(
        "{BOT_ELICITATION_SKIP_OPTION_ID}:{}",
        get_pending_elicitation_selection_token(pending)
    )
}

/// TS parseElicitationResponseValue: "<12-hex-token> <rest>" splits the
/// selection token from the free text.
pub fn parse_elicitation_response_value(value: &str) -> (Option<String>, String) {
    let trimmed = value.trim();
    let mut parts = trimmed.split_whitespace();
    let Some(maybe_token) = parts.next() else {
        return (None, String::new());
    };
    let rest: Vec<&str> = parts.collect();
    if !rest.is_empty()
        && maybe_token.len() == 12
        && maybe_token.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return (Some(maybe_token.to_lowercase()), rest.join(" "));
    }
    (None, trimmed.to_string())
}

/// TS parseElicitationFormValues: None = not a form value; parse failure of a
/// prefixed value yields an empty list (the TS catch returns []).
pub fn parse_elicitation_form_values(value: &str) -> Option<Vec<String>> {
    let encoded = value.strip_prefix(BOT_ELICITATION_FORM_VALUE_PREFIX)?;
    let parsed: Value = serde_json::from_str(&crate::oauth_providers::percent_decode(encoded))
        .unwrap_or(Value::Null);
    let values: Vec<Value> = match parsed {
        Value::Array(a) => a,
        other => vec![other],
    };
    Some(
        values
            .iter()
            .map(|v| v.as_str().map(str::trim).unwrap_or("").to_string())
            .filter(|v| !v.is_empty())
            .collect(),
    )
}

/// TS mergeElicitationFormValues.
pub fn merge_elicitation_form_values(
    question: &Value,
    selected_values: &[String],
    form_values: &[String],
) -> Vec<String> {
    let custom_values: Vec<&String> = form_values.iter().filter(|v| !v.is_empty()).collect();
    let multi = question.get("multiSelect").and_then(Value::as_bool) == Some(true);
    if !multi {
        return custom_values
            .first()
            .map(|v| vec![(*v).clone()])
            .unwrap_or_else(|| selected_values.iter().take(1).cloned().collect());
    }
    let mut merged: Vec<String> = vec![];
    for value in selected_values.iter().chain(custom_values.into_iter()) {
        if value.is_empty() || merged.contains(value) {
            continue;
        }
        merged.push(value.clone());
    }
    merged
}

/// TS toggleElicitationCustomAnswerExpanded (sorted numeric index list).
pub fn toggle_elicitation_custom_answer_expanded(pending: &Value) -> Value {
    let current_index = pending_u64(pending, "currentQuestionIndex");
    let mut set: Vec<u64> = pending
        .get("expandedCustomAnswerQuestionIndexes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_u64).collect())
        .unwrap_or_default();
    if let Some(pos) = set.iter().position(|i| *i == current_index) {
        set.remove(pos);
    } else {
        set.push(current_index);
    }
    set.sort_unstable();
    let mut out = obj(pending).clone();
    out.insert(
        "expandedCustomAnswerQuestionIndexes".into(),
        json!(set),
    );
    Value::Object(out)
}

/// TS resolveElicitationQuestionValue. `include_submit` mirrors the TS
/// options.includeSubmit (default true).
pub fn resolve_elicitation_question_value(
    question: &Value,
    value: &str,
    include_submit: Option<bool>,
) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let include_submit = include_submit != Some(false);
    let multi = question.get("multiSelect").and_then(Value::as_bool) == Some(true);
    let normalized = normalize_text(trimmed);
    if multi
        && include_submit
        && ["submit", "done", "完成", "提交", BOT_ELICITATION_SUBMIT_OPTION_ID]
            .contains(&normalized.as_str())
    {
        return BOT_ELICITATION_SUBMIT_OPTION_ID.to_string();
    }
    let items: Vec<Value> = question
        .get("options")
        .and_then(Value::as_array)
        .map(|opts| {
            opts.iter()
                .map(|o| {
                    json!({
                        "id": o.get("value").cloned().unwrap_or(Value::Null),
                        "label": o.get("label").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(option) = resolve_option_by_value(&items, trimmed) {
        return option
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
    }
    if multi
        && include_submit
        && super::selections::is_selection_index_value(trimmed)
        && trimmed.parse::<usize>().ok() == Some(items.len() + 1)
    {
        return BOT_ELICITATION_SUBMIT_OPTION_ID.to_string();
    }
    trimmed.to_string()
}

/// TS isPendingElicitationOwnedByActor.
pub fn is_pending_elicitation_owned_by_actor(pending: &Value, actor: &Value) -> bool {
    let key = s(pending, "actorKey").unwrap_or("");
    if key.is_empty() {
        return true;
    }
    if key == get_actor_context_key(actor) {
        return true;
    }
    if actor.get("chatType").and_then(Value::as_str) == Some("group") {
        let prefix = format!(
            "{}::{}::{}::",
            actor.get("botId").and_then(Value::as_str).unwrap_or(""),
            actor.get("provider").and_then(Value::as_str).unwrap_or(""),
            actor.get("chatId").and_then(Value::as_str).unwrap_or(""),
        );
        return key.starts_with(&prefix);
    }
    false
}

/// TS buildBotElicitationContent. Unanswered questions omit their keys (the
/// "missing key = skipped" contract shared with the desktop).
pub fn build_bot_elicitation_content(pending: &Value, answers: Option<&Value>) -> Value {
    let answers = answers.or_else(|| pending.get("answers"));
    let values_at = |index: u64| -> Vec<String> {
        answers
            .and_then(|a| a.get(get_elicitation_answer_key(index)))
            .and_then(Value::as_array)
            .map(|vs| {
                vs.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let questions = pending
        .get("questions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut content = Map::new();
    let mut answers_obj = Map::new();
    for (index, question) in questions.iter().enumerate() {
        let text = values_at(index as u64).join(", ");
        let text = text.trim();
        if !text.is_empty() {
            answers_obj.insert(
                question
                    .get("question")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                json!(text),
            );
        }
    }
    content.insert("answers".into(), Value::Object(answers_obj));
    for (index, question) in questions.iter().enumerate() {
        let values = values_at(index as u64);
        if !values.is_empty() {
            let multi = question.get("multiSelect").and_then(Value::as_bool) == Some(true);
            content.insert(
                format!("answer_{index}"),
                if multi { json!(values) } else { json!(values[0]) },
            );
        }
    }
    if questions.len() == 1 {
        let values = values_at(0);
        if !values.is_empty() {
            let multi = questions[0].get("multiSelect").and_then(Value::as_bool) == Some(true);
            content.insert("answer".into(), if multi { json!(values) } else { json!(values[0]) });
        }
    }
    Value::Object(content)
}

/// TS createBotElicitationRequestSnapshot.
pub fn create_bot_elicitation_request_snapshot(pending: &Value) -> Value {
    let questions = pending
        .get("questions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let index = pending_u64(pending, "currentQuestionIndex") as usize;
    let current = questions.get(index).or_else(|| questions.first());
    let mut drafts = Map::new();
    if let Some(answers) = pending.get("answers").and_then(Value::as_object) {
        for (idx, values) in answers {
            drafts.insert(format!("answer_{idx}"), values.clone());
        }
    }
    let mut out = Map::new();
    out.insert("type".into(), json!("elicitation_request"));
    out.insert("taskId".into(), pending.get("taskId").cloned().unwrap_or(Value::Null));
    out.insert("traceId".into(), pending.get("runId").cloned().unwrap_or(Value::Null));
    out.insert("requestId".into(), pending.get("requestId").cloned().unwrap_or(Value::Null));
    insert_nn(&mut out, "origin", pending.get("origin"));
    out.insert(
        "message".into(),
        current
            .and_then(|q| q.get("question"))
            .cloned()
            .unwrap_or_else(|| json!("")),
    );
    if let Some(header) = current.and_then(|q| q.get("header")).filter(|h| !h.is_null()) {
        out.insert("header".into(), header.clone());
    }
    out.insert(
        "options".into(),
        current
            .and_then(|q| q.get("options"))
            .cloned()
            .unwrap_or(json!([])),
    );
    if current
        .and_then(|q| q.get("multiSelect"))
        .and_then(Value::as_bool)
        == Some(true)
    {
        out.insert("multiSelect".into(), json!(true));
    }
    out.insert("questions".into(), json!(questions));
    out.insert(
        "currentQuestionIndex".into(),
        json!(pending_u64(pending, "currentQuestionIndex")),
    );
    out.insert("answerDrafts".into(), Value::Object(drafts));
    if let Some(schema) = create_pending_elicitation_schema(pending) {
        out.insert("schema".into(), schema);
    }
    Value::Object(out)
}

/// TS formatBotElicitationTitle.
pub fn format_bot_elicitation_title(pending: &Value) -> String {
    let questions = pending
        .get("questions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let index = pending_u64(pending, "currentQuestionIndex") as usize;
    let Some(question) = questions.get(index) else {
        return s(pending, "requestId").unwrap_or("").to_string();
    };
    let expanded = pending
        .get("expandedCustomAnswerQuestionIndexes")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
        .unwrap_or_default()
        .contains(&(index as u64));
    if pending.get("renderContext").and_then(|rc| s(rc, "kind")) == Some("plan_approval") {
        let plan = pending
            .get("renderContext")
            .and_then(|rc| s(rc, "plan"))
            .unwrap_or("");
        let mut parts: Vec<String> = vec![];
        if !plan.is_empty() {
            parts.push(plan.to_string());
        }
        parts.push("------".into());
        parts.push(msg("planApprovalTitle", &[]));
        if expanded {
            parts.push(msg("elicitationCustomPlaceholder", &[]));
        }
        return parts.join("\n\n");
    }
    let mut parts: Vec<String> = vec![];
    if questions.len() > 1 {
        parts.push(format!("{}/{}", index + 1, questions.len()));
    }
    let header = question.get("header").and_then(Value::as_str).unwrap_or("");
    let qtext = question.get("question").and_then(Value::as_str).unwrap_or("");
    if !header.is_empty() && header != qtext {
        parts.push(header.to_string());
    }
    parts.push(qtext.to_string());
    if question.get("multiSelect").and_then(Value::as_bool) == Some(true) {
        parts.push(msg("elicitationMultiSelectHint", &[]));
    }
    if expanded {
        parts.push(msg("elicitationCustomPlaceholder", &[]));
    }
    parts.push(msg("elicitationTextHint", &[]));
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

/// TS createBotElicitationSelection.
pub fn create_bot_elicitation_selection(pending: &Value) -> SelectionPrompt {
    let questions = pending
        .get("questions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let index = pending_u64(pending, "currentQuestionIndex") as usize;
    let question = questions.get(index);
    let multi = question
        .and_then(|q| q.get("multiSelect"))
        .and_then(Value::as_bool)
        == Some(true);
    let selected: Vec<String> = read_elicitation_answer_values(pending, index as u64);
    let plan_approval =
        pending.get("renderContext").and_then(|rc| s(rc, "kind")) == Some("plan_approval");
    let mut options: Vec<SelectionOption> = question
        .and_then(|q| q.get("options"))
        .and_then(Value::as_array)
        .map(|opts| {
            opts.iter()
                .map(|option| {
                    let value = option.get("value").and_then(Value::as_str).unwrap_or("");
                    let label = option.get("label").and_then(Value::as_str).unwrap_or("");
                    SelectionOption {
                        id: value.to_string(),
                        label: if multi {
                            let mark = if selected.iter().any(|v| v == value) { "[x]" } else { "[ ]" };
                            format!("{mark} {label}")
                        } else {
                            label.to_string()
                        },
                        description: if plan_approval {
                            None
                        } else {
                            option
                                .get("description")
                                .and_then(Value::as_str)
                                .filter(|d| !d.is_empty())
                                .map(str::to_string)
                        },
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    if plan_approval {
        options.push(SelectionOption {
            id: BOT_ELICITATION_CUSTOM_OPTION_ID.to_string(),
            label: msg("elicitationCustomOption", &[]),
            description: None,
        });
    }
    if multi {
        options.push(SelectionOption {
            id: BOT_ELICITATION_SUBMIT_OPTION_ID.to_string(),
            label: msg("elicitationSubmitOption", &[]),
            description: None,
        });
    } else if question.is_some() {
        options.push(SelectionOption {
            id: get_pending_elicitation_skip_option_id(pending),
            label: msg("elicitationSkipOption", &[]),
            description: None,
        });
    }
    SelectionPrompt {
        id: format!(
            "elicitation-{}-{index}",
            s(pending, "requestId").unwrap_or("")
        ),
        token: Some(get_pending_elicitation_selection_token(pending)),
        title: format_bot_elicitation_title(pending),
        current_id: None,
        cancel_label: None,
        show_cancel: None,
        action: "elicitation.respond".to_string(),
        options,
    }
}

impl BotsOrchestration {
    /// TS broadcastPendingElicitationProgress. The TS 1s race guards an
    /// awaitable broadcast RPC; BroadcastPort::send is synchronous
    /// fire-and-forget here, so no timeout is needed.
    pub fn broadcast_pending_elicitation_progress(&self, context: &Value, pending: &Value) {
        let task_id = s(pending, "taskId").unwrap_or("");
        self.broadcast_task_list_change(
            context,
            task_id,
            "elicitation_request",
            Some(json!({
                "elicitationRequest": create_bot_elicitation_request_snapshot(pending),
                "requestId": s(pending, "requestId").unwrap_or(""),
            })),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pending() -> Value {
        json!({
            "taskId": "t1", "requestId": "r1", "runId": "tr1",
            "actorKey": "", "currentQuestionIndex": 0,
            "questions": [{
                "question": "Pick one", "header": "Choice",
                "options": [{"value": "a", "label": "Alpha"}, {"value": "b", "label": "Beta", "description": "second"}],
            }],
            "answers": {},
        })
    }

    #[test]
    fn normalizes_plan_approval_and_plain_questions() {
        let plan = normalize_bot_elicitation_questions(&json!({
            "type": "elicitation_request", "schema": {"interaction": "plan_approval", "plan": "do x"},
        }));
        assert_eq!(plan.len(), 1);
        assert_eq!(plan[0]["options"][0]["value"], "approve");
        // fallback single question from event fields; multiSelect true only when set
        let qs = normalize_bot_elicitation_questions(&json!({
            "message": "m?", "options": [{"value": "v1"}], "multiSelect": true,
        }));
        assert_eq!(qs[0]["question"], "m?");
        assert_eq!(qs[0]["header"], "m?");
        assert_eq!(qs[0]["multiSelect"], true);
        assert_eq!(qs[0]["options"][0]["label"], "v1", "label falls back to value");
        assert!(qs[0]["options"][0].get("description").is_none(), "missing description dropped");
        let qs = normalize_bot_elicitation_questions(&json!({
            "questions": [{"question": "q", "header": "", "options": [{"value": "v", "label": "L", "description": "d"}]}],
        }));
        assert_eq!(qs[0]["header"], "q", "empty header falls back to question");
        assert!(qs[0].get("multiSelect").is_none());
        assert_eq!(qs[0]["options"][0]["description"], "d");
    }

    #[test]
    fn render_context_only_for_nonempty_plan() {
        assert!(read_bot_elicitation_render_context(&json!({"schema": {"interaction": "plan_approval", "plan": "  p  "}})).is_some());
        assert!(read_bot_elicitation_render_context(&json!({"schema": {"interaction": "plan_approval", "plan": "  "}})).is_none());
        assert!(read_bot_elicitation_render_context(&json!({"schema": {"interaction": "other"}})).is_none());
        assert!(read_bot_elicitation_render_context(&json!({})).is_none());
        let rc = read_bot_elicitation_render_context(&json!({"schema": {"interaction": "plan_approval", "plan": "  p  "}})).unwrap();
        assert_eq!(rc["plan"], "p", "plan trimmed");
        let p = json!({"renderContext": rc});
        assert_eq!(
            create_pending_elicitation_schema(&p),
            Some(json!({"interaction": "plan_approval", "plan": "p"}))
        );
        assert_eq!(create_pending_elicitation_schema(&json!({})), None);
    }

    #[test]
    fn token_skip_id_and_response_parsing() {
        let p = pending();
        let token = get_pending_elicitation_selection_token(&p);
        assert_eq!(token.len(), 12);
        assert!(token.bytes().all(|b| b.is_ascii_hexdigit()));
        // sha256("t1::tr1::r1::0") pinned
        assert_eq!(token, sha256_hex("t1::tr1::r1::0")[..12]);
        assert_eq!(
            get_pending_elicitation_skip_option_id(&p),
            format!("__skip__:{token}")
        );
        let (t, v) = parse_elicitation_response_value("abcdef123456 some answer text");
        assert_eq!(t.as_deref(), Some("abcdef123456"));
        assert_eq!(v, "some answer text");
        let (t, v) = parse_elicitation_response_value("ABCDEF123456 x");
        assert_eq!(t.as_deref(), Some("abcdef123456"), "token lowercased");
        assert_eq!(v, "x");
        let (t, v) = parse_elicitation_response_value("not-a-token-value");
        assert_eq!(t, None);
        assert_eq!(v, "not-a-token-value");
        let (t, _) = parse_elicitation_response_value("abcdef123456");
        assert_eq!(t, None, "token alone without a value is not a token");
        let (t, v) = parse_elicitation_response_value("   ");
        assert_eq!((t, v), (None, String::new()));
    }

    #[test]
    fn form_values_parse_and_merge() {
        assert_eq!(parse_elicitation_form_values("plain"), None);
        let encoded = "__form__:%5B%22a%22%2C%22b%22%5D".to_string();
        assert_eq!(
            parse_elicitation_form_values(&encoded),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        // single non-array value wraps; non-strings and empties drop
        let single = "__form__:%22 one %22".to_string();
        assert_eq!(parse_elicitation_form_values(&single), Some(vec!["one".to_string()]));
        let bad = "__form__:%%%not-json";
        assert_eq!(parse_elicitation_form_values(bad), Some(vec![]));
        let q = json!({"multiSelect": true});
        assert_eq!(
            merge_elicitation_form_values(&q, &["a".into(), "b".into()], &["b".into(), "c".into()]),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        let single_q = json!({});
        assert_eq!(
            merge_elicitation_form_values(&single_q, &["a".into(), "b".into()], &[]),
            vec!["a".to_string()]
        );
        assert_eq!(
            merge_elicitation_form_values(&single_q, &["a".into()], &["z".into()]),
            vec!["z".to_string()]
        );
    }

    #[test]
    fn toggle_custom_answer_expanded() {
        let p = pending();
        let p = toggle_elicitation_custom_answer_expanded(&p);
        assert_eq!(p["expandedCustomAnswerQuestionIndexes"], json!([0]));
        let p2 = json!({"currentQuestionIndex": 1, "expandedCustomAnswerQuestionIndexes": [1, 3]});
        let p2 = toggle_elicitation_custom_answer_expanded(&p2);
        assert_eq!(p2["expandedCustomAnswerQuestionIndexes"], json!([3]));
        let p3 = toggle_elicitation_custom_answer_expanded(&json!({"currentQuestionIndex": 2, "expandedCustomAnswerQuestionIndexes": [3, 1]}));
        assert_eq!(p3["expandedCustomAnswerQuestionIndexes"], json!([1, 2, 3]), "sorted numeric");
    }

    #[test]
    fn resolves_question_values() {
        let q = json!({"options": [{"value": "a", "label": "Alpha"}, {"value": "b", "label": "Beta"}]});
        assert_eq!(resolve_elicitation_question_value(&q, "1", None), "a");
        assert_eq!(resolve_elicitation_question_value(&q, "alpha", None), "a");
        assert_eq!(resolve_elicitation_question_value(&q, "B", None), "b");
        assert_eq!(resolve_elicitation_question_value(&q, "2", None), "b");
        // single-select: the extra menu number is NOT a submit
        assert_eq!(resolve_elicitation_question_value(&q, "3", None), "3");
        // free text preserved
        assert_eq!(resolve_elicitation_question_value(&q, "  custom answer ", None), "custom answer");
        assert_eq!(resolve_elicitation_question_value(&q, "   ", None), "");
        let mq = json!({"multiSelect": true, "options": [{"value": "a", "label": "Alpha"}, {"value": "b", "label": "Beta"}]});
        assert_eq!(resolve_elicitation_question_value(&mq, "3", None), "__submit__");
        assert_eq!(resolve_elicitation_question_value(&mq, "3", Some(false)), "3");
        assert_eq!(resolve_elicitation_question_value(&mq, "Done", None), "__submit__");
        assert_eq!(resolve_elicitation_question_value(&mq, "提交", None), "__submit__");
        assert_eq!(resolve_elicitation_question_value(&mq, "__submit__", None), "__submit__");
    }

    #[test]
    fn ownership_by_actor() {
        let actor = json!({"botId": "b1", "provider": "feishu", "providerUserId": "u1", "chatType": "private"});
        assert!(is_pending_elicitation_owned_by_actor(&pending(), &actor), "no actorKey = owned");
        let key = get_actor_context_key(&actor);
        let p = json!({"actorKey": key});
        assert!(is_pending_elicitation_owned_by_actor(&p, &actor));
        let other = json!({"actorKey": "b1::feishu::u2"});
        assert!(!is_pending_elicitation_owned_by_actor(&other, &actor));
        // group: same chat, different sender still owns
        let gactor = json!({"botId": "b1", "provider": "feishu", "providerUserId": "u1", "chatType": "group", "chatId": "gc"});
        let gpending = json!({"actorKey": "b1::feishu::gc::u2"});
        assert!(is_pending_elicitation_owned_by_actor(&gpending, &gactor));
        let xpending = json!({"actorKey": "b1::feishu::other-chat::u2"});
        assert!(!is_pending_elicitation_owned_by_actor(&xpending, &gactor));
    }

    #[test]
    fn content_uses_missing_key_for_skipped() {
        let p = json!({
            "questions": [
                {"question": "Q1", "options": [], "multiSelect": true},
                {"question": "Q2", "options": []},
            ],
            "answers": {"0": ["a", "b"]},
        });
        let c = build_bot_elicitation_content(&p, None);
        assert_eq!(c["answers"], json!({"Q1": "a, b"}));
        assert_eq!(c["answer_0"], json!(["a", "b"]));
        assert!(c.get("answer_1").is_none(), "unanswered question omitted");
        assert!(c.get("answer").is_none(), "single-question key only for one question");
        let one = json!({"questions": [{"question": "Q", "options": []}], "answers": {"0": ["x"]}});
        let c = build_bot_elicitation_content(&one, None);
        assert_eq!(c["answer"], "x");
        let none_answered = build_bot_elicitation_content(&pending(), None);
        assert_eq!(none_answered["answers"], json!({}));
        assert!(none_answered.get("answer_0").is_none());
    }

    #[test]
    fn snapshot_and_selection_shapes() {
        let mut p = pending();
        p["answers"] = json!({"0": ["a"]});
        let snap = create_bot_elicitation_request_snapshot(&p);
        assert_eq!(snap["type"], "elicitation_request");
        assert_eq!(snap["taskId"], "t1");
        assert_eq!(snap["traceId"], "tr1");
        assert_eq!(snap["message"], "Pick one");
        assert_eq!(snap["header"], "Choice");
        assert_eq!(snap["currentQuestionIndex"], 0);
        assert_eq!(snap["answerDrafts"], json!({"answer_0": ["a"]}));
        assert!(snap.get("schema").is_none());
        assert!(snap.get("origin").is_none());
        assert!(snap.get("multiSelect").is_none());
        // out-of-range index falls back to the first question
        p["currentQuestionIndex"] = json!(9);
        let snap = create_bot_elicitation_request_snapshot(&p);
        assert_eq!(snap["message"], "Pick one");

        let sel = create_bot_elicitation_selection(&pending());
        assert_eq!(sel.id, "elicitation-r1-0");
        assert_eq!(sel.action, "elicitation.respond");
        assert_eq!(sel.options.len(), 3, "two options + skip");
        assert_eq!(sel.options[2].id, get_pending_elicitation_skip_option_id(&pending()));
        assert!(sel.options[0].description.is_none(), "no description absent");
        assert_eq!(sel.options[1].description.as_deref(), Some("second"));

        let mp = json!({
            "taskId": "t", "requestId": "r", "runId": "x", "currentQuestionIndex": 0,
            "questions": [{"question": "q", "header": "q", "multiSelect": true, "options": [{"value": "a", "label": "A"}]}],
            "answers": {"0": ["a"]},
        });
        let sel = create_bot_elicitation_selection(&mp);
        assert_eq!(sel.options[0].label, "[x] A");
        assert_eq!(sel.options[1].id, "__submit__");

        let plan = json!({
            "taskId": "t", "requestId": "r", "runId": "x", "currentQuestionIndex": 0,
            "renderContext": {"kind": "plan_approval", "plan": "the plan"},
            "questions": normalize_bot_elicitation_questions(&json!({"schema": {"interaction": "plan_approval", "plan": "the plan"}})),
            "answers": {},
        });
        let sel = create_bot_elicitation_selection(&plan);
        assert!(sel.title.starts_with("the plan\n\n------\n\n"), "{}", sel.title);
        assert!(sel.options.iter().all(|o| o.description.is_none()));
        assert!(sel.options.iter().any(|o| o.id == "__custom__"), "plan approval adds custom option");
    }

    #[test]
    fn title_fallback_and_parts() {
        let empty = json!({"requestId": "r9", "questions": [], "currentQuestionIndex": 0});
        assert_eq!(format_bot_elicitation_title(&empty), "r9");
        let multi_q = json!({
            "requestId": "r", "currentQuestionIndex": 1,
            "questions": [
                {"question": "q1", "header": "q1", "options": []},
                {"question": "q2", "header": "H2", "options": []},
            ],
            "answers": {},
        });
        let title = format_bot_elicitation_title(&multi_q);
        assert!(title.starts_with("2/2\nH2\nq2\n"), "{title}");
    }
}

// ---- Reply construction + submission flow (TS 4522-4847) ----

use super::inbound::{create_outbound, create_outbound_full};
use super::selections::{create_selection_reply, PendingSelections};
use super::typing::TypingManager;

/// The elicitation extras object shared by the pending and completed cards
/// (TS BotOutboundMessage.elicitation). Undefined keys dropped.
fn elicitation_extras(pending: &Value, current_question_index: u64, status: &str, with_expanded: bool) -> Value {
    let mut el = Map::new();
    el.insert("requestId".into(), pending.get("requestId").cloned().unwrap_or(Value::Null));
    el.insert("taskId".into(), pending.get("taskId").cloned().unwrap_or(Value::Null));
    el.insert("runId".into(), pending.get("runId").cloned().unwrap_or(Value::Null));
    el.insert("currentQuestionIndex".into(), json!(current_question_index));
    el.insert(
        "questions".into(),
        pending.get("questions").cloned().unwrap_or(json!([])),
    );
    el.insert(
        "answers".into(),
        pending.get("answers").cloned().unwrap_or(json!({})),
    );
    el.insert("status".into(), json!(status));
    if with_expanded {
        if let Some(indexes) = pending
            .get("expandedCustomAnswerQuestionIndexes")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
        {
            el.insert("expandedCustomAnswerQuestionIndexes".into(), Value::Array(indexes.clone()));
        }
    }
    if let Some(schema) = create_pending_elicitation_schema(pending) {
        el.insert("schema".into(), schema);
    }
    Value::Object(el)
}

/// TS createElicitationReply. `status` defaults to "pending"; any other
/// status pins the card to the last question.
pub fn create_elicitation_reply(
    actor: &Value,
    pending: &Value,
    selections: &PendingSelections,
    status: Option<&str>,
) -> Vec<Value> {
    let status = status.unwrap_or("pending");
    let questions_len = pending
        .get("questions")
        .and_then(Value::as_array)
        .map(|q| q.len())
        .unwrap_or(0);
    let current_question_index = if status == "pending" {
        pending_u64(pending, "currentQuestionIndex")
    } else {
        questions_len.saturating_sub(1) as u64
    };
    let selection = create_bot_elicitation_selection(pending);
    let selection = serde_json::to_value(selection).unwrap_or(Value::Null);
    create_selection_reply(
        actor,
        &selection,
        None,
        selections,
        &json!({"elicitation": elicitation_extras(pending, current_question_index, status, true)}),
    )
}

/// TS createCompletedElicitationOutbound (accept => submitted text, else
/// cancelled text; status completed unless action is cancel).
pub fn create_completed_elicitation_outbound(actor: &Value, pending: &Value, action: &str) -> Value {
    let status = if action == "cancel" { "cancelled" } else { "completed" };
    let text = msg(
        if action == "accept" { "elicitationSubmitted" } else { "elicitationCancelled" },
        &[],
    );
    let questions_len = pending
        .get("questions")
        .and_then(Value::as_array)
        .map(|q| q.len())
        .unwrap_or(0);
    create_outbound_full(
        actor,
        &text,
        None,
        &json!({"elicitation": elicitation_extras(pending, questions_len.saturating_sub(1) as u64, status, false)}),
    )
}

impl BotsOrchestration {
    /// TS clearPendingElicitationForRequest: clears only when the stored
    /// pending request matches.
    pub fn clear_pending_elicitation_for_request(
        &self,
        context: &Value,
        request_id: &str,
    ) -> Result<(), String> {
        let pending = context.get("pendingElicitation").filter(|p| !p.is_null());
        let Some(pending) = pending else { return Ok(()) };
        if s(pending, "requestId") != Some(request_id) {
            return Ok(());
        }
        if let Some(hook) = &self.clear_elicitation_selection {
            hook(pending);
        }
        let mut ctx = obj(context).clone();
        ctx.remove("pendingElicitation");
        self.write_context(&Value::Object(ctx), false, None)?;
        Ok(())
    }

    /// TS submitPendingElicitation. handledAt is written only AFTER the
    /// runtime confirms (the ack is the business confirmation point).
    #[allow(clippy::too_many_arguments)]
    pub fn submit_pending_elicitation(
        &self,
        bot: &Value,
        context: &Value,
        actor: &Value,
        pending: &Value,
        action: &str,
        content: Option<&Value>,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
    ) -> Result<Vec<Value>, String> {
        if !is_pending_elicitation_owned_by_actor(pending, actor) {
            return Ok(vec![create_outbound(actor, &msg("elicitationExpired", &[]))]);
        }
        if pending.get("handledAt").is_some_and(|h| !h.is_null()) {
            return Ok(vec![create_outbound(actor, &msg("elicitationHandled", &[]))]);
        }
        let mut request = Map::new();
        request.insert("taskId".into(), pending.get("taskId").cloned().unwrap_or(Value::Null));
        request.insert(
            "workspacePath".into(),
            context.get("workspacePath").cloned().unwrap_or(Value::Null),
        );
        request.insert(
            "workspaceIdentity".into(),
            context.get("workspaceIdentity").cloned().unwrap_or(Value::Null),
        );
        request.insert("runId".into(), pending.get("runId").cloned().unwrap_or(Value::Null));
        request.insert(
            "requestId".into(),
            pending.get("requestId").cloned().unwrap_or(Value::Null),
        );
        request.insert("action".into(), json!(action));
        if let Some(c) = content.filter(|c| !c.is_null()) {
            request.insert("content".into(), c.clone());
        }
        let submitted = tasks.respond_elicitation(context, &Value::Object(request))?;
        let handled_at = (self.now)();
        let mut handled_pending = obj(pending).clone();
        handled_pending.insert("handledAt".into(), json!(handled_at));
        let mut ctx = obj(context).clone();
        ctx.insert("pendingElicitation".into(), Value::Object(handled_pending));
        self.write_context(&Value::Object(ctx), false, None)?;
        if let Some(hook) = &self.clear_elicitation_selection {
            hook(pending);
        }
        // pendingElicitation: undefined — the key is removed, not nulled.
        let mut ctx = obj(context).clone();
        ctx.remove("pendingElicitation");
        self.write_context(&Value::Object(ctx), false, None)?;
        self.broadcast_task_list_change(
            context,
            s(pending, "taskId").unwrap_or(""),
            "elicitation_resolved",
            Some(json!({"requestId": s(pending, "requestId").unwrap_or("")})),
        );
        if !submitted {
            return Ok(vec![create_outbound(actor, &msg("elicitationHandled", &[]))]);
        }
        if action == "accept" {
            if let Some(tm) = typing {
                tm.start_typing(bot, actor, s(pending, "taskId").unwrap_or(""));
            }
        }
        Ok(vec![create_completed_elicitation_outbound(actor, pending, action)])
    }

    /// TS advancePendingElicitation: last question submits; otherwise the
    /// next question is persisted, broadcast and rendered.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_pending_elicitation(
        &self,
        bot: &Value,
        context: &Value,
        actor: &Value,
        pending: &Value,
        answers: &Value,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
        selections: &PendingSelections,
    ) -> Result<Vec<Value>, String> {
        let index = pending_u64(pending, "currentQuestionIndex") as usize;
        let questions_len = pending
            .get("questions")
            .and_then(Value::as_array)
            .map(|q| q.len())
            .unwrap_or(0);
        if index >= questions_len.saturating_sub(1) {
            let mut p = obj(pending).clone();
            p.insert("answers".into(), answers.clone());
            let content = build_bot_elicitation_content(pending, Some(answers));
            return self.submit_pending_elicitation(
                bot,
                context,
                actor,
                &Value::Object(p),
                "accept",
                Some(&content),
                tasks,
                typing,
            );
        }
        let mut next = obj(pending).clone();
        next.insert("currentQuestionIndex".into(), json!(index + 1));
        next.insert("answers".into(), answers.clone());
        let next = Value::Object(next);
        let mut ctx = obj(context).clone();
        ctx.insert("pendingElicitation".into(), next.clone());
        self.write_context(&Value::Object(ctx), false, None)?;
        self.broadcast_pending_elicitation_progress(context, &next);
        Ok(create_elicitation_reply(actor, &next, selections, None))
    }

    /// TS handlePendingElicitationText: free-text answers to the pending
    /// question. None = no applicable pending elicitation (fall through to
    /// the normal prompt path).
    #[allow(clippy::too_many_arguments)]
    pub fn handle_pending_elicitation_text(
        &self,
        bot: &Value,
        context: &Value,
        actor: &Value,
        text: &str,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
        selections: &PendingSelections,
    ) -> Result<Option<Vec<Value>>, String> {
        let pending = context.get("pendingElicitation").filter(|p| !p.is_null());
        let Some(pending) = pending else { return Ok(None) };
        if s(pending, "taskId") != s(context, "activeTaskId") {
            return Ok(None);
        }
        if !is_pending_elicitation_owned_by_actor(pending, actor) {
            return Ok(None);
        }
        let value = text.trim();
        if value.is_empty() {
            return Ok(Some(create_elicitation_reply(actor, pending, selections, None)));
        }
        if value == get_pending_elicitation_skip_option_id(pending) {
            let answers = pending.get("answers").cloned().unwrap_or(json!({}));
            return self
                .advance_pending_elicitation(bot, context, actor, pending, &answers, tasks, typing, selections)
                .map(Some);
        }
        let index = pending_u64(pending, "currentQuestionIndex");
        let answer_key = get_elicitation_answer_key(index);
        let question = pending
            .get("questions")
            .and_then(Value::as_array)
            .and_then(|qs| qs.get(index as usize));
        let Some(question) = question else {
            return Ok(Some(vec![create_outbound(actor, &msg("elicitationExpired", &[]))]));
        };
        let multi = question.get("multiSelect").and_then(Value::as_bool) == Some(true);
        let options_len = question
            .get("options")
            .and_then(Value::as_array)
            .map(|o| o.len())
            .unwrap_or(0);
        // 只有菜单显示的额外序号才是跳过；自由文本里的数字永远保留。
        if !multi
            && super::selections::is_selection_index_value(value)
            && value.parse::<usize>().ok() == Some(options_len + 1)
        {
            let answers = pending.get("answers").cloned().unwrap_or(json!({}));
            return self
                .advance_pending_elicitation(bot, context, actor, pending, &answers, tasks, typing, selections)
                .map(Some);
        }
        let values: Vec<String> = if multi {
            value
                .split([',', '\n', '，', '、'])
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(|item| resolve_elicitation_question_value(question, item, Some(false)))
                .collect()
        } else {
            vec![resolve_elicitation_question_value(question, value, Some(false))]
        };
        let mut answers = pending
            .get("answers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        answers.insert(answer_key, json!(values));
        self.advance_pending_elicitation(
            bot,
            context,
            actor,
            pending,
            &Value::Object(answers),
            tasks,
            typing,
            selections,
        )
        .map(Some)
    }

    /// TS handlePendingElicitationValue: structured/button answers.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_pending_elicitation_value(
        &self,
        bot: &Value,
        context: &Value,
        actor: &Value,
        value: &str,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
        selections: &PendingSelections,
    ) -> Result<Vec<Value>, String> {
        let expired = || vec![create_outbound(actor, &msg("elicitationExpired", &[]))];
        let pending = context.get("pendingElicitation").filter(|p| !p.is_null());
        let Some(pending) = pending else { return Ok(expired()) };
        if s(pending, "taskId") != s(context, "activeTaskId") {
            return Ok(expired());
        }
        if !is_pending_elicitation_owned_by_actor(pending, actor) {
            return Ok(expired());
        }
        let index = pending_u64(pending, "currentQuestionIndex");
        let question = pending
            .get("questions")
            .and_then(Value::as_array)
            .and_then(|qs| qs.get(index as usize))
            .cloned();
        let Some(question) = question else { return Ok(expired()) };
        let (token, parsed_value) = parse_elicitation_response_value(value);
        if actor.get("provider").and_then(Value::as_str) != Some("weixin") {
            let expected = get_pending_elicitation_selection_token(pending);
            if token.as_deref() != Some(expected.as_str()) {
                // 旧按钮可能在新一轮后才送达；非微信通道必须带本轮短 token。
                return Ok(expired());
            }
        }
        let answers_of = |p: &Value| p.get("answers").cloned().unwrap_or(json!({}));
        if parsed_value == get_pending_elicitation_skip_option_id(pending) {
            return self.advance_pending_elicitation(
                bot, context, actor, pending, &answers_of(pending), tasks, typing, selections,
            );
        }
        if let Some(form_values) = parse_elicitation_form_values(&parsed_value) {
            let answer_key = get_elicitation_answer_key(index);
            let next_values = merge_elicitation_form_values(
                &question,
                &read_elicitation_answer_values(pending, index),
                &form_values,
            );
            if next_values.is_empty() {
                return Ok(create_elicitation_reply(actor, pending, selections, None));
            }
            let mut answers = answers_of(pending);
            super::obj_mut(&mut answers).insert(answer_key, json!(next_values));
            return self.advance_pending_elicitation(
                bot, context, actor, pending, &answers, tasks, typing, selections,
            );
        }
        let selection_option = selections.resolve_option(actor, "elicitation.respond", &parsed_value);
        let option_id = selection_option
            .as_ref()
            .and_then(|o| o.get("id"))
            .and_then(Value::as_str);
        if option_id == Some(get_pending_elicitation_skip_option_id(pending).as_str()) {
            return self.advance_pending_elicitation(
                bot, context, actor, pending, &answers_of(pending), tasks, typing, selections,
            );
        }
        let selected_value = resolve_elicitation_question_value(
            &question,
            option_id.unwrap_or(&parsed_value),
            None,
        );
        if selected_value.is_empty() {
            return Ok(create_elicitation_reply(actor, pending, selections, None));
        }
        if selected_value == BOT_ELICITATION_SUBMIT_OPTION_ID {
            return self.advance_pending_elicitation(
                bot, context, actor, pending, &answers_of(pending), tasks, typing, selections,
            );
        }
        if selected_value == BOT_ELICITATION_CUSTOM_OPTION_ID {
            let next = toggle_elicitation_custom_answer_expanded(pending);
            let mut ctx = obj(context).clone();
            ctx.insert("pendingElicitation".into(), next.clone());
            self.write_context(&Value::Object(ctx), false, None)?;
            self.broadcast_pending_elicitation_progress(context, &next);
            return Ok(create_elicitation_reply(actor, &next, selections, None));
        }
        let answer_key = get_elicitation_answer_key(index);
        if question.get("multiSelect").and_then(Value::as_bool) == Some(true) {
            let current = read_elicitation_answer_values(pending, index);
            let next_values: Vec<String> = if current.contains(&selected_value) {
                current.into_iter().filter(|v| v != &selected_value).collect()
            } else {
                current.into_iter().chain(std::iter::once(selected_value)).collect()
            };
            let mut next = obj(pending).clone();
            let mut answers = pending
                .get("answers")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            answers.insert(answer_key, json!(next_values));
            next.insert("answers".into(), Value::Object(answers));
            let next = Value::Object(next);
            let mut ctx = obj(context).clone();
            ctx.insert("pendingElicitation".into(), next.clone());
            self.write_context(&Value::Object(ctx), false, None)?;
            // 多选题 toggle 不触发 Agent response，必须主动同步草稿给 UI。
            self.broadcast_pending_elicitation_progress(context, &next);
            return Ok(create_elicitation_reply(actor, &next, selections, None));
        }
        let mut answers = pending
            .get("answers")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        answers.insert(answer_key, json!([selected_value]));
        self.advance_pending_elicitation(
            bot,
            context,
            actor,
            pending,
            &Value::Object(answers),
            tasks,
            typing,
            selections,
        )
    }
}

#[cfg(test)]
mod part3_tests {
    use super::*;
    use crate::bots_providers::{BotProviderAdapter, BotProviderTestResult, BotTypingTarget, ProviderError};
    use crate::bots_service::commands::TaskServicePort;
    use crate::bots_service::get_bot_state_key;
    use crate::bots_service::tests_support::*;
    use crate::bots_types::{BotConfig, BotInboundMessage, BotOutboundMessage};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    fn actor() -> Value {
        json!({
            "botId": "b1", "provider": "feishu", "chatType": "private",
            "providerUserId": "u1", "providerMessageId": "m1",
        })
    }

    fn bot() -> Value {
        json!({
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "providerUserId": "owner",
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        })
    }

    fn pending_one() -> Value {
        json!({
            "taskId": "t1", "requestId": "r1", "runId": "tr1", "actorKey": "",
            "currentQuestionIndex": 0,
            "questions": [{
                "question": "q0", "header": "q0",
                "options": [{"value": "a", "label": "Alpha"}, {"value": "b", "label": "Beta"}],
            }],
            "answers": {},
        })
    }

    fn pending_two() -> Value {
        json!({
            "taskId": "t1", "requestId": "r1", "runId": "tr1", "actorKey": "",
            "currentQuestionIndex": 0,
            "questions": [
                {"question": "q0", "header": "q0", "options": [{"value": "a"}, {"value": "b"}]},
                {"question": "q1", "header": "q1", "options": [{"value": "c"}]},
            ],
            "answers": {},
        })
    }

    fn pending_multi() -> Value {
        json!({
            "taskId": "t1", "requestId": "r1", "runId": "tr1", "actorKey": "",
            "currentQuestionIndex": 0,
            "questions": [{
                "question": "q0", "header": "q0", "multiSelect": true,
                "options": [{"value": "a"}, {"value": "b"}],
            }],
            "answers": {},
        })
    }

    fn context(pending: &Value) -> Value {
        json!({
            "botId": "b1", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
            "pendingElicitation": pending,
        })
    }

    fn rig(pending: &Value) -> (BotsOrchestration, Arc<FakeRepo>, Arc<FakeBroadcast>, Value, String) {
        let ctx = context(pending);
        let key = get_bot_state_key(&ctx).unwrap();
        let mut bots = Map::new();
        bots.insert(key.clone(), ctx.clone());
        let (o, repo, broadcast) = orchestration(json!({}), json!({"bots": Value::Object(bots)}));
        (o, repo, broadcast, ctx, key)
    }

    fn stored_pending(repo: &FakeRepo, key: &str) -> Option<Value> {
        repo.state()["bots"][key].get("pendingElicitation").cloned()
    }

    #[derive(Default)]
    struct Tasks {
        calls: Mutex<Vec<Value>>,
        result: Mutex<Option<Result<bool, String>>>,
        at_respond: Mutex<Vec<Value>>,
        repo: Mutex<Option<Arc<FakeRepo>>>,
    }
    impl Tasks {
        fn ok() -> Self {
            Self { result: Mutex::new(Some(Ok(true))), ..Self::default() }
        }
        fn with_repo(repo: Arc<FakeRepo>) -> Self {
            Self {
                result: Mutex::new(Some(Ok(true))),
                repo: Mutex::new(Some(repo)),
                ..Self::default()
            }
        }
        fn set_result(&self, result: Result<bool, String>) {
            *self.result.lock().unwrap() = Some(result);
        }
    }
    impl TaskServicePort for Tasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> { Ok(json!({})) }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> { unimplemented!() }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            None
        }
        fn respond_elicitation(&self, _: &Value, request: &Value) -> Result<bool, String> {
            self.calls.lock().unwrap().push(request.clone());
            if let Some(repo) = self.repo.lock().unwrap().as_ref() {
                self.at_respond.lock().unwrap().push(repo.state());
            }
            self.result.lock().unwrap().clone().unwrap_or(Ok(true))
        }
    }

    #[derive(Default)]
    struct Recording {
        calls: Mutex<Vec<String>>,
    }
    impl BotProviderAdapter for Recording {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> { vec![] }
        fn test(&self, _: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(&self, _: &BotConfig, _: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            unimplemented!()
        }
        fn start_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("start:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
    }

    fn typing(rec: Arc<Recording>) -> TypingManager {
        TypingManager::new(Arc::new(move |_: &str| Some(rec.clone())))
    }

    #[test]
    fn submit_writes_handled_at_after_ack_then_clears() {
        let pending = pending_one();
        let (o, repo, broadcast, ctx, key) = rig(&pending);
        let tasks = Tasks::with_repo(repo.clone());
        let rec = Arc::new(Recording::default());
        let tm = typing(rec.clone());
        let out = o
            .submit_pending_elicitation(
                &bot(), &ctx, &actor(), &pending, "accept", None, &tasks, Some(&tm),
            )
            .unwrap();
        let request = &tasks.calls.lock().unwrap()[0];
        assert_eq!(request["taskId"], "t1");
        assert_eq!(request["requestId"], "r1");
        assert_eq!(request["runId"], "tr1");
        assert_eq!(request["workspacePath"], "/w");
        assert_eq!(request["workspaceIdentity"], "ws1");
        assert_eq!(request["action"], "accept");
        assert!(request.get("content").is_none(), "null content dropped");
        // handledAt lands only after the runtime ack.
        let snapshot = &tasks.at_respond.lock().unwrap()[0];
        let seen = &snapshot["bots"][key.as_str()]["pendingElicitation"];
        assert!(seen.is_object(), "pending still stored at ack time");
        assert!(seen.get("handledAt").is_none(), "handledAt written after ack");
        assert!(stored_pending(&repo, &key).is_none(), "pending cleared after submit");
        let sent = broadcast.sent.lock().unwrap();
        assert!(
            sent.iter().any(|(_, p)| p["event"] == "elicitation_resolved"),
            "resolution broadcast sent"
        );
        assert_eq!(rec.calls.lock().unwrap().as_slice(), ["start:b1:u1"], "accept starts typing");
        assert_eq!(tm.active_target_count(), 1);
        assert_eq!(out[0]["text"], msg("elicitationSubmitted", &[]));
        assert_eq!(out[0]["elicitation"]["status"], "completed");
        assert!(out[0].get("selection").is_none(), "completed card has no selection");
    }

    #[test]
    fn submit_rejects_foreign_actor_and_handled_pending() {
        let mut pending = pending_one();
        pending["actorKey"] = json!("other::key");
        let (o, repo, _, ctx, key) = rig(&pending);
        let tasks = Tasks::ok();
        let before = repo.state();
        let out = o
            .submit_pending_elicitation(&bot(), &ctx, &actor(), &pending, "accept", None, &tasks, None)
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationExpired", &[]));
        assert!(tasks.calls.lock().unwrap().is_empty());
        assert_eq!(repo.state(), before, "foreign submit writes nothing");
        let _ = key;

        let mut handled = pending_one();
        handled["handledAt"] = json!(5);
        let (o, _, _, ctx, _) = rig(&handled);
        let out = o
            .submit_pending_elicitation(&bot(), &ctx, &actor(), &handled, "accept", None, &tasks, None)
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationHandled", &[]));
        assert!(tasks.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn submit_unsubmitted_runtime_answers_handled_but_still_clears() {
        let pending = pending_one();
        let (o, repo, broadcast, ctx, key) = rig(&pending);
        let tasks = Tasks::ok();
        tasks.set_result(Ok(false));
        let out = o
            .submit_pending_elicitation(&bot(), &ctx, &actor(), &pending, "accept", None, &tasks, None)
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationHandled", &[]));
        assert_eq!(tasks.calls.lock().unwrap().len(), 1);
        assert!(stored_pending(&repo, &key).is_none());
        assert!(broadcast
            .sent
            .lock()
            .unwrap()
            .iter()
            .any(|(_, p)| p["event"] == "elicitation_resolved"));
    }

    #[test]
    fn advance_mid_question_persists_broadcasts_and_replies() {
        let pending = pending_two();
        let (o, repo, broadcast, ctx, key) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        let out = o
            .handle_pending_elicitation_text(
                &bot(), &ctx, &actor(), "a", &tasks, None, &selections,
            )
            .unwrap()
            .expect("applies");
        assert!(tasks.calls.lock().unwrap().is_empty(), "mid-question never submits");
        let stored = stored_pending(&repo, &key).expect("next question persisted");
        assert_eq!(stored["currentQuestionIndex"], 1);
        assert_eq!(stored["answers"][get_elicitation_answer_key(0).as_str()], json!(["a"]));
        let sent = broadcast.sent.lock().unwrap();
        assert_eq!(
            sent.iter().filter(|(_, p)| p["event"] == "elicitation_request").count(),
            1,
            "progress broadcast"
        );
        assert_eq!(out.len(), 1);
        assert!(out[0].get("selection").is_some(), "structured card for feishu");
        assert_eq!(out[0]["elicitation"]["status"], "pending");
        assert_eq!(out[0]["elicitation"]["currentQuestionIndex"], 1);
    }

    #[test]
    fn advance_last_question_submits_with_answers() {
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        let out = o
            .handle_pending_elicitation_text(
                &bot(), &ctx, &actor(), "hello", &tasks, None, &selections,
            )
            .unwrap()
            .expect("applies");
        let calls = tasks.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["action"], "accept");
        let content = calls[0]["content"].to_string();
        assert!(content.contains("hello"), "answers ride the submit content: {content}");
        assert_eq!(out[0]["elicitation"]["status"], "completed");
    }

    #[test]
    fn text_skip_id_and_numeric_skip_only_on_extra_menu_number() {
        // Skip option id skips with the current answers.
        let pending = pending_one();
        let skip_id = get_pending_elicitation_skip_option_id(&pending);
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        o.handle_pending_elicitation_text(&bot(), &ctx, &actor(), &skip_id, &tasks, None, &selections)
            .unwrap();
        assert_eq!(tasks.calls.lock().unwrap().len(), 1, "skip id advances");

        // options_len + 1 is the extra menu number -> skip.
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        o.handle_pending_elicitation_text(&bot(), &ctx, &actor(), "3", &tasks, None, &selections)
            .unwrap();
        let calls = tasks.calls.lock().unwrap();
        assert_eq!(calls.len(), 1, "extra menu number skips");
        assert!(!calls[0]["content"].to_string().contains("\"3\""), "skip carries no answer");

        // A real option index answers instead of skipping.
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        o.handle_pending_elicitation_text(&bot(), &ctx, &actor(), "2", &tasks, None, &selections)
            .unwrap();
        let calls = tasks.calls.lock().unwrap();
        assert!(calls[0]["content"].to_string().contains("\"b\""), "index 2 resolves option b");
    }

    #[test]
    fn text_multi_splits_on_separators_and_fallthroughs_return_none() {
        let pending = pending_multi();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        o.handle_pending_elicitation_text(
            &bot(), &ctx, &actor(), "1、2", &tasks, None, &selections,
        )
        .unwrap();
        let content = tasks.calls.lock().unwrap()[0]["content"].to_string();
        assert!(content.contains("\"a\"") && content.contains("\"b\""), "indices split and resolve: {content}");

        // Fall-throughs: no pending, task mismatch, foreign actor.
        let (o, _, _, _, _) = rig(&pending_one());
        let mut bare = ctx.clone();
        bare.as_object_mut().unwrap().remove("pendingElicitation");
        assert!(o
            .handle_pending_elicitation_text(&bot(), &bare, &actor(), "x", &tasks, None, &selections)
            .unwrap()
            .is_none());
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let mut other = ctx.clone();
        other["activeTaskId"] = json!("t9");
        assert!(o
            .handle_pending_elicitation_text(&bot(), &other, &actor(), "x", &tasks, None, &selections)
            .unwrap()
            .is_none());
        let mut foreign = pending_one();
        foreign["actorKey"] = json!("other::key");
        let (o, _, _, ctx, _) = rig(&foreign);
        assert!(o
            .handle_pending_elicitation_text(&bot(), &ctx, &actor(), "x", &tasks, None, &selections)
            .unwrap()
            .is_none());

        // Empty text re-renders the current question without submitting.
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let out = o
            .handle_pending_elicitation_text(&bot(), &ctx, &actor(), "  ", &tasks, None, &selections)
            .unwrap()
            .expect("re-render");
        assert!(tasks.calls.lock().unwrap().is_empty());
        assert_eq!(out[0]["elicitation"]["status"], "pending");
    }

    #[test]
    fn value_token_gate_and_skip() {
        let pending = pending_one();
        let token = get_pending_elicitation_selection_token(&pending);
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        let out = o
            .handle_pending_elicitation_value(
                &bot(), &ctx, &actor(), "deadbeefdead a", &tasks, None, &selections,
            )
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationExpired", &[]), "stale token rejected");
        assert!(tasks.calls.lock().unwrap().is_empty());

        let skip = format!("{token} {}", get_pending_elicitation_skip_option_id(&pending));
        let out = o
            .handle_pending_elicitation_value(&bot(), &ctx, &actor(), &skip, &tasks, None, &selections)
            .unwrap();
        assert_eq!(tasks.calls.lock().unwrap().len(), 1, "token + skip advances");
        assert_eq!(out[0]["elicitation"]["status"], "completed");

        // Weixin has no buttons: the token gate is skipped entirely.
        let pending = pending_one();
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let wx = json!({"botId": "b1", "provider": "weixin", "chatType": "private", "providerUserId": "u1"});
        let out = o
            .handle_pending_elicitation_value(
                &bot(), &ctx, &wx,
                &get_pending_elicitation_skip_option_id(&pending),
                &tasks, None, &selections,
            )
            .unwrap();
        assert_eq!(tasks.calls.lock().unwrap().len(), 1);
        assert_eq!(out[0]["elicitation"]["status"], "completed");
    }

    #[test]
    fn value_form_merge_replaces_single_answer() {
        let pending = pending_one();
        let token = get_pending_elicitation_selection_token(&pending);
        let (o, _, _, ctx, _) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        let value = format!("{token} __form__:%5B%22x%22%5D");
        o.handle_pending_elicitation_value(&bot(), &ctx, &actor(), &value, &tasks, None, &selections)
            .unwrap();
        let calls = tasks.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        let content = calls[0]["content"].to_string();
        assert!(content.contains("\"x\""), "form value merged into the answer: {content}");
    }

    #[test]
    fn value_toggle_multi_updates_draft_without_submitting() {
        let pending = pending_multi();
        let token = get_pending_elicitation_selection_token(&pending);
        let (o, repo, broadcast, ctx, key) = rig(&pending);
        let tasks = Tasks::ok();
        let selections = PendingSelections::new();
        let value = format!("{token} a");
        let out = o
            .handle_pending_elicitation_value(&bot(), &ctx, &actor(), &value, &tasks, None, &selections)
            .unwrap();
        assert!(tasks.calls.lock().unwrap().is_empty(), "toggle never submits");
        let stored = stored_pending(&repo, &key).unwrap();
        assert_eq!(stored["answers"][get_elicitation_answer_key(0).as_str()], json!(["a"]));
        assert_eq!(stored["currentQuestionIndex"], 0, "toggle stays on the question");
        assert_eq!(out[0]["elicitation"]["status"], "pending");
        // Toggling the same value removes it (the caller re-reads context).
        let mut ctx2 = ctx.clone();
        ctx2["pendingElicitation"] = stored.clone();
        let out = o
            .handle_pending_elicitation_value(&bot(), &ctx2, &actor(), &value, &tasks, None, &selections)
            .unwrap();
        let stored = stored_pending(&repo, &key).unwrap();
        assert_eq!(stored["answers"][get_elicitation_answer_key(0).as_str()], json!([]));
        assert_eq!(
            broadcast
                .sent
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, p)| p["event"] == "elicitation_request")
                .count(),
            2,
            "each toggle syncs the draft"
        );
        assert_eq!(out[0]["elicitation"]["status"], "pending");
    }
}

use super::callback::TransientCardPort;
use super::commands::{Authorized, GroupAdminAttention, RemoteConnectivityPort, TypingPort};
use super::context::WorkspaceRuntimePort;
use super::outbound::{group_card_for, OutboundService};

impl BotsOrchestration {
    /// TS shouldUseTransientInteractionCard (2816-2824): feishu/lark +
    /// streaming_card granularity + adapter support (reported by the port).
    pub fn should_use_transient_interaction_card(
        bot: &Value,
        user: &Value,
        transient_cards: &dyn TransientCardPort,
    ) -> bool {
        let provider = s(bot, "provider").unwrap_or("");
        crate::bots_core::is_feishu_provider(provider)
            && crate::bots_core::normalize_reply_granularity(provider, s(user, "replyMode"))
                == "streaming_card"
            && transient_cards.supports_transient_cards(bot, user)
    }

    /// TS handleStructuredElicitationResponse (4825-4847). The response
    /// rides message.elicitationResponse { requestId, action, content }.
    pub fn handle_structured_elicitation_response(
        &self,
        message: &Value,
        ws: &dyn WorkspaceRuntimePort,
        remote: &dyn RemoteConnectivityPort,
        typing_port: Option<&dyn TypingPort>,
        tasks: &dyn super::commands::TaskServicePort,
        typing: Option<&TypingManager>,
    ) -> Result<Vec<Value>, String> {
        let actor = &message["actor"];
        let auth = match self.with_authorized_context(message, "message", ws, remote, typing_port)? {
            Authorized::Reply(reply) => return Ok(reply),
            Authorized::Ok(auth) => *auth,
        };
        let response = &message["elicitationResponse"];
        let expired = || vec![create_outbound(actor, &msg("elicitationExpired", &[]))];
        let pending = auth.context.get("pendingElicitation").filter(|p| !p.is_null());
        let Some(pending) = pending else { return Ok(expired()) };
        if s(pending, "requestId") != s(response, "requestId") {
            return Ok(expired());
        }
        if !is_pending_elicitation_owned_by_actor(pending, actor) {
            return Ok(expired());
        }
        self.submit_pending_elicitation(
            &auth.bot,
            &auth.context,
            actor,
            pending,
            s(response, "action").unwrap_or(""),
            response.get("content"),
            tasks,
            typing,
        )
    }

    /// TS handleElicitationRequest (4848-4909): a ZCode elicitation_request
    /// stream event becomes the pending elicitation plus its card.
    #[allow(clippy::too_many_arguments)]
    pub fn handle_elicitation_request(
        &self,
        bot: &Value,
        user: &Value,
        actor: &Value,
        context: &Value,
        event: &Value,
        mentioned_user_ids: Option<&[String]>,
        typing: &TypingManager,
        selections: &PendingSelections,
        transient_cards: &dyn TransientCardPort,
        outbound: &OutboundService,
        admin_attention: &GroupAdminAttention,
    ) -> Result<(), String> {
        let task_id = s(event, "taskId").unwrap_or("");
        let request_id = s(event, "requestId").unwrap_or("");
        typing.stop_typing(task_id);
        let mut pending = Map::new();
        pending.insert("taskId".into(), event.get("taskId").cloned().unwrap_or(Value::Null));
        pending.insert("requestId".into(), event.get("requestId").cloned().unwrap_or(Value::Null));
        pending.insert("runId".into(), event.get("traceId").cloned().unwrap_or(Value::Null));
        // A subagent elicitation keeps its origin so later broadcasts and
        // responses can attribute the request.
        if let Some(origin) = event.get("origin").filter(|o| !o.is_null()) {
            pending.insert("origin".into(), origin.clone());
        }
        pending.insert("actorKey".into(), json!(get_actor_context_key(actor)));
        pending.insert("currentQuestionIndex".into(), json!(0));
        pending.insert("questions".into(), json!(normalize_bot_elicitation_questions(event)));
        pending.insert("answers".into(), json!({}));
        // The schema rides every rebuild so card updates keep the plan.
        if let Some(render_context) = read_bot_elicitation_render_context(event) {
            pending.insert("renderContext".into(), render_context);
        }
        let pending = Value::Object(pending);
        if let Some(old) = context.get("pendingElicitation").filter(|p| !p.is_null()) {
            if let Some(hook) = &self.clear_elicitation_selection {
                hook(old);
            }
        }
        let mut ctx = obj(context).clone();
        ctx.insert("pendingElicitation".into(), pending.clone());
        let next_context = Value::Object(ctx);
        self.write_context(&next_context, false, Some(s(context, "activeTaskId")))?;
        self.broadcast_pending_elicitation_progress(&next_context, &pending);
        let plan_approval = pending
            .pointer("/renderContext/kind")
            .and_then(Value::as_str)
            == Some("plan_approval");
        let use_transient = Self::should_use_transient_interaction_card(bot, user, transient_cards);
        for reply in create_elicitation_reply(actor, &pending, selections, None) {
            // Transient cards bypass the normal outbound branch: attach the
            // group task and authorization version before choosing delivery.
            let scoped = if context.get("group").is_some_and(Value::is_object) {
                let mut r = obj(&reply).clone();
                let mentions: Option<Vec<String>> = if plan_approval {
                    admin_attention.mention(
                        actor,
                        s(bot, "providerUserId"),
                        &format!("plan:{task_id}:{request_id}"),
                    )
                } else {
                    mentioned_user_ids.map(|ids| ids.to_vec())
                };
                if let Some(m) = mentions {
                    r.insert("mentionedUserIds".into(), json!(m));
                }
                r.insert(
                    "groupTaskId".into(),
                    context.get("activeTaskId").cloned().unwrap_or(Value::Null),
                );
                r.insert("groupCard".into(), group_card_for(actor, context));
                Value::Object(r)
            } else {
                reply
            };
            if use_transient {
                transient_cards.upsert(bot, actor, task_id, &scoped)?;
            } else {
                outbound.send_outbound(bot, &scoped, None)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod part4_tests {
    use super::*;
    use crate::bots_providers::{BotProviderAdapter, BotProviderTestResult, BotTypingTarget, ProviderError};
    use crate::bots_service::callback::{TransientCard, TransientCardPort};
    use crate::bots_service::commands::{GroupAdminAttention, RemoteConnectivityPort, TaskServicePort, TypingPort};
    use crate::bots_service::context::WorkspaceRuntimePort;
    use crate::bots_service::delivery::{GroupDeliveryThrottle, GroupQueueCardStore, GroupQueueCardSync};
    use crate::bots_service::get_bot_state_key;
    use crate::bots_service::outbound::OutboundService;
    use crate::bots_service::selections::PendingSelections;
    use crate::bots_service::tests_support::*;
    use crate::bots_service::typing::TypingManager;
    use crate::bots_types::{BotConfig, BotInboundMessage, BotOutboundMessage};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    fn bot() -> Value {
        json!({
            "id": "b1", "name": "n", "provider": "feishu", "enabled": true,
            "providerUserId": "owner",
            "allowedWorkspaces": [],
            "allowedCommands": {
                "status": true, "new": true, "workspace": true, "model": true,
                "thoughtLevel": true, "reply": true,
            },
            "currentOptions": {},
            "replyMode": "assistant_changes",
        })
    }

    fn config() -> Value {
        json!({"bots": [bot()]})
    }

    fn actor() -> Value {
        json!({
            "botId": "b1", "provider": "feishu", "chatType": "private",
            "providerUserId": "owner", "providerMessageId": "m1",
        })
    }

    fn group_actor() -> Value {
        json!({
            "botId": "b1", "provider": "feishu", "chatType": "group",
            "providerUserId": "u2", "chatId": "gc", "providerMessageId": "m2",
        })
    }

    fn context(pending: Option<&Value>) -> Value {
        let mut ctx = json!({
            "botId": "b1", "hostId": "local", "activeTaskId": "t1",
            "workspacePath": "/w", "workspaceIdentity": "ws1",
        });
        if let Some(p) = pending {
            ctx["pendingElicitation"] = p.clone();
        }
        ctx
    }

    fn pending() -> Value {
        json!({
            "taskId": "t1", "requestId": "r1", "runId": "tr1", "actorKey": "",
            "currentQuestionIndex": 0,
            "questions": [{"question": "q0", "header": "q0", "options": [{"value": "a"}]}],
            "answers": {},
        })
    }

    fn event() -> Value {
        json!({
            "type": "elicitation_request", "taskId": "t1", "requestId": "r1",
            "traceId": "tr1", "message": "Pick one?", "options": [{"value": "a"}],
        })
    }

    struct FakeWs;
    impl WorkspaceRuntimePort for FakeWs {
        fn ensure_storage_migrated(&self) -> Result<(), String> { Ok(()) }
        fn normalize_workspace_ref(&self, r: &Value) -> Result<Value, String> { Ok(r.clone()) }
        fn upgrade_legacy_context(&self, c: &Value) -> Result<Value, String> { Ok(c.clone()) }
        fn list_workspace_refs(&self) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn bind_project(&self, w: &Value) -> Result<Value, String> { Ok(w.clone()) }
        fn build_initialized_draft_options(&self, _: &Value) -> Result<Value, String> {
            Ok(json!({"provider": "zcode", "modelSelection": {"providerId": "p", "modelId": "m"}}))
        }
        fn build_active_task_draft_options(&self, _: &Value) -> Result<Value, String> { Ok(json!({})) }
        fn resolve_topic(&self, _: &Value, _: &Value) -> Result<Map<String, Value>, String> { Ok(Map::new()) }
        fn normalize_bot_workspace_config(&self, c: &Value, b: &Value, _: &Value) -> Result<Value, String> {
            Ok(json!({"config": c, "bot": b, "user": b}))
        }
    }

    struct Local;
    impl RemoteConnectivityPort for Local {
        fn is_remote_workspace_connected(&self, _: &Value) -> bool { true }
    }

    #[derive(Default)]
    struct Tasks {
        calls: Mutex<Vec<Value>>,
    }
    impl TaskServicePort for Tasks {
        fn list_tasks(&self, _: &Value) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn task_snapshot(&self, _: &Value, _: &str) -> Result<Value, String> { Ok(json!({})) }
        fn task_config_options(&self, _: &Value, _: &str) -> Result<Vec<Value>, String> { Ok(vec![]) }
        fn cancel_bot_group_input(&self, _: &Value, _: &Value) -> Result<Value, String> { unimplemented!() }
        fn bot_group_task_block_reason(&self, _: &Value, _: &str) -> Option<Result<Option<String>, String>> {
            None
        }
        fn respond_elicitation(&self, _: &Value, request: &Value) -> Result<bool, String> {
            self.calls.lock().unwrap().push(request.clone());
            Ok(true)
        }
    }

    #[derive(Default)]
    struct Rec {
        sends: Mutex<Vec<Value>>,
        typing: Mutex<Vec<String>>,
    }
    impl BotProviderAdapter for Rec {
        fn parse_callback(&self, _: &Value) -> Vec<BotInboundMessage> { vec![] }
        fn test(&self, _: &BotConfig) -> Result<BotProviderTestResult, ProviderError> {
            unimplemented!()
        }
        fn send(&self, _: &BotConfig, message: &BotOutboundMessage) -> Result<Option<crate::bots_providers::BotCardHandle>, ProviderError> {
            self.sends.lock().unwrap().push(serde_json::to_value(message).unwrap());
            Ok(None)
        }
        fn start_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.typing.lock().unwrap().push(format!("start:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
        fn stop_typing(&self, bot: &BotConfig, target: &BotTypingTarget) -> Result<(), ProviderError> {
            self.typing.lock().unwrap().push(format!("stop:{}:{}", bot.id, target.provider_user_id));
            Ok(())
        }
    }

    #[derive(Default)]
    struct Cards {
        supported: bool,
        upserts: Mutex<Vec<Value>>,
    }
    impl TransientCardPort for Cards {
        fn get(&self, _: &str) -> Option<TransientCard> { None }
        fn delete(&self, _: &str) {}
        fn upsert(&self, _: &Value, _: &Value, _: &str, message: &Value) -> Result<(), String> {
            self.upserts.lock().unwrap().push(message.clone());
            Ok(())
        }
        fn finalize(&self, _: &Value, _: &Value) -> Result<(), String> { Ok(()) }
        fn supports_transient_cards(&self, _: &Value, _: &Value) -> bool { self.supported }
    }

    struct NoopQueueCards;
    impl GroupQueueCardStore for NoopQueueCards {
        fn read(&self, _: &str) -> Result<Option<Value>, String> { Ok(None) }
        fn mutate(&self, _: &str, _: &dyn Fn(&Value) -> Value) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn render(&self, _: &str, _: &str, _: &str) -> Result<(), String> { Ok(()) }
    }

    struct Env {
        o: BotsOrchestration,
        repo: Arc<FakeRepo>,
        broadcast: Arc<FakeBroadcast>,
        rec: Arc<Rec>,
        outbound: OutboundService,
        typing: TypingManager,
        cards: Cards,
        attention: GroupAdminAttention,
        selections: PendingSelections,
    }

    fn rig(ctx: &Value) -> Env {
        let key = get_bot_state_key(ctx).unwrap();
        let mut bots = Map::new();
        bots.insert(key, ctx.clone());
        let (o, repo, broadcast) = orchestration(config(), json!({"bots": Value::Object(bots)}));
        let rec = Arc::new(Rec::default());
        let resolve: Arc<dyn Fn(&str) -> Option<Arc<dyn BotProviderAdapter + Send + Sync>> + Send + Sync> = {
            let r = rec.clone();
            Arc::new(move |_: &str| Some(r.clone()))
        };
        let outbound = OutboundService::new(
            repo.clone(),
            resolve.clone(),
            Arc::new(GroupDeliveryThrottle::new(Arc::new(|| 1_000_000))),
            Arc::new(GroupQueueCardSync::new(Arc::new(NoopQueueCards))),
            Some(broadcast.clone()),
            Arc::new(Mutex::new(())),
            Arc::new(|| 1_000_000),
            Arc::new(|| None),
        );
        Env {
            o,
            repo,
            broadcast,
            rec,
            outbound,
            typing: TypingManager::new(resolve),
            cards: Cards::default(),
            attention: GroupAdminAttention::new(),
            selections: PendingSelections::new(),
        }
    }

    fn stored_pending(repo: &FakeRepo, ctx: &Value) -> Option<Value> {
        let key = get_bot_state_key(ctx).unwrap();
        repo.state()["bots"][key].get("pendingElicitation").cloned()
    }

    #[test]
    fn structured_response_submits_matching_pending() {
        let ctx = context(Some(&pending()));
        let env = rig(&ctx);
        let tasks = Tasks::default();
        let message = json!({
            "botId": "b1", "actor": actor(),
            "elicitationResponse": {"requestId": "r1", "action": "accept", "content": {"0": ["a"]}},
        });
        let out = env
            .o
            .handle_structured_elicitation_response(&message, &FakeWs, &Local, None, &tasks, None)
            .unwrap();
        let calls = tasks.calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0]["action"], "accept");
        assert_eq!(calls[0]["content"], json!({"0": ["a"]}));
        assert_eq!(out[0]["elicitation"]["status"], "completed");
        assert!(stored_pending(&env.repo, &ctx).is_none(), "pending cleared");
    }

    #[test]
    fn structured_response_rejects_mismatch_and_foreign_actor() {
        let ctx = context(Some(&pending()));
        let env = rig(&ctx);
        let tasks = Tasks::default();
        let message = json!({
            "botId": "b1", "actor": actor(),
            "elicitationResponse": {"requestId": "r9", "action": "accept"},
        });
        let out = env
            .o
            .handle_structured_elicitation_response(&message, &FakeWs, &Local, None, &tasks, None)
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationExpired", &[]), "requestId mismatch");
        assert!(tasks.calls.lock().unwrap().is_empty());

        let mut foreign = pending();
        foreign["actorKey"] = json!("other::key");
        let ctx = context(Some(&foreign));
        let env = rig(&ctx);
        let message = json!({
            "botId": "b1", "actor": actor(),
            "elicitationResponse": {"requestId": "r1", "action": "accept"},
        });
        let out = env
            .o
            .handle_structured_elicitation_response(&message, &FakeWs, &Local, None, &tasks, None)
            .unwrap();
        assert_eq!(out[0]["text"], msg("elicitationExpired", &[]), "foreign actor");
        assert!(tasks.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn request_builds_pending_broadcasts_and_sends_card() {
        let ctx = context(None);
        let env = rig(&ctx);
        // An active typing target for the task is stopped first.
        env.typing.start_typing(&bot(), &actor(), "t1");
        let user = json!({"replyMode": "assistant_changes"});
        env.o
            .handle_elicitation_request(
                &bot(), &user, &actor(), &ctx, &event(), None,
                &env.typing, &env.selections, &env.cards, &env.outbound, &env.attention,
            )
            .unwrap();
        assert_eq!(
            env.rec.typing.lock().unwrap().as_slice(),
            ["start:b1:owner", "stop:b1:owner"],
            "stream elicitation stops the task typing"
        );
        let stored = stored_pending(&env.repo, &ctx).expect("pending persisted");
        assert_eq!(stored["taskId"], "t1");
        assert_eq!(stored["requestId"], "r1");
        assert_eq!(stored["runId"], "tr1");
        assert_eq!(stored["actorKey"], get_actor_context_key(&actor()));
        assert_eq!(stored["currentQuestionIndex"], 0);
        assert_eq!(stored["answers"], json!({}));
        assert_eq!(stored["questions"][0]["options"][0]["label"], "a", "label falls back to value");
        assert!(stored.get("origin").is_none(), "missing origin dropped");
        assert!(stored.get("renderContext").is_none());
        let sent = env.broadcast.sent.lock().unwrap();
        assert_eq!(
            sent.iter().filter(|(_, p)| p["event"] == "elicitation_request").count(),
            1
        );
        let sends = env.rec.sends.lock().unwrap();
        assert_eq!(sends.len(), 1, "card delivered through outbound");
        assert!(sends[0].get("selection").is_some());
        assert_eq!(sends[0]["elicitation"]["status"], "pending");
        assert!(sends[0].get("groupCard").is_none(), "private card unscoped");
        assert!(env.cards.upserts.lock().unwrap().is_empty(), "no transient card without streaming granularity");
    }

    #[test]
    fn request_keeps_origin_render_context_and_clears_old_selection() {
        let old = json!({
            "taskId": "t1", "requestId": "old", "runId": "tr0", "actorKey": "",
            "currentQuestionIndex": 0, "questions": [], "answers": {},
        });
        let ctx = context(Some(&old));
        let mut env = rig(&ctx);
        let cleared: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let c2 = cleared.clone();
        env.o.clear_elicitation_selection = Some(Arc::new(move |p: &Value| {
            c2.lock().unwrap().push(p["requestId"].as_str().unwrap_or("").to_string());
        }));
        let event = json!({
            "type": "elicitation_request", "taskId": "t1", "requestId": "r1", "traceId": "tr1",
            "origin": {"subagent": "sa1"},
            "schema": {"interaction": "plan_approval", "plan": " do x "},
        });
        let user = json!({"replyMode": "assistant_changes"});
        env.o
            .handle_elicitation_request(
                &bot(), &user, &actor(), &ctx, &event, None,
                &env.typing, &env.selections, &env.cards, &env.outbound, &env.attention,
            )
            .unwrap();
        assert_eq!(cleared.lock().unwrap().as_slice(), ["old"], "old pending selection cleared");
        let stored = stored_pending(&env.repo, &ctx).unwrap();
        assert_eq!(stored["origin"], json!({"subagent": "sa1"}));
        assert_eq!(stored["renderContext"], json!({"kind": "plan_approval", "plan": "do x"}));
        assert_eq!(stored["questions"][0]["options"][0]["value"], "approve");
    }

    #[test]
    fn request_uses_transient_card_for_streaming_granularity() {
        let ctx = context(None);
        let mut env = rig(&ctx);
        env.cards.supported = true;
        let user = json!({"replyMode": "streaming_card"});
        env.o
            .handle_elicitation_request(
                &bot(), &user, &actor(), &ctx, &event(), None,
                &env.typing, &env.selections, &env.cards, &env.outbound, &env.attention,
            )
            .unwrap();
        assert_eq!(env.cards.upserts.lock().unwrap().len(), 1, "transient upsert");
        assert!(env.rec.sends.lock().unwrap().is_empty(), "no plain outbound");
    }

    #[test]
    fn request_scopes_group_card_and_plan_mentions() {
        let mut ctx = context(None);
        ctx["group"] = json!({"chatId": "gc", "authorizationId": "a1", "enabled": true});
        let mut env = rig(&ctx);
        env.cards.supported = true;
        let user = json!({"replyMode": "streaming_card"});
        let plan_event = json!({
            "type": "elicitation_request", "taskId": "t1", "requestId": "r1", "traceId": "tr1",
            "schema": {"interaction": "plan_approval", "plan": "p"},
        });
        env.o
            .handle_elicitation_request(
                &bot(), &user, &group_actor(), &ctx, &plan_event, None,
                &env.typing, &env.selections, &env.cards, &env.outbound, &env.attention,
            )
            .unwrap();
        let upserts = env.cards.upserts.lock().unwrap();
        assert_eq!(upserts.len(), 1);
        assert_eq!(upserts[0]["mentionedUserIds"], json!(["owner"]), "plan approval pings the owner");
        assert_eq!(upserts[0]["groupTaskId"], "t1");
        assert_eq!(upserts[0]["groupCard"]["chatId"], "gc");
        assert_eq!(upserts[0]["groupCard"]["authorizationId"], "a1");
        drop(upserts);

        // A plain question in a group reuses the stream's mention list.
        let mut env = rig(&ctx);
        env.cards.supported = true;
        env.o
            .handle_elicitation_request(
                &bot(), &user, &group_actor(), &ctx, &event(), Some(&["u9".to_string()]),
                &env.typing, &env.selections, &env.cards, &env.outbound, &env.attention,
            )
            .unwrap();
        let upserts = env.cards.upserts.lock().unwrap();
        assert_eq!(upserts[0]["mentionedUserIds"], json!(["u9"]));
        assert_eq!(upserts[0]["groupCard"]["chatId"], "gc");
    }
}
