//! feishuProvider.ts pure layer: card builders, post/attachment/card-action parsers,
//! streaming card construction and splitting. Network and adapter live separately (d23).

use serde_json::{json, Map, Value};

use crate::bots_feishu::{is_feishu_bot_sender, is_group_control_card, read_group_conversation_card_text, read_group_message};
use crate::bots_messages::format_bot_message;
use crate::bots_types::{BotConfig, BotInboundAttachment, BotInboundMessage, BotOutboundMessage, ChannelContentPart};

pub const FEISHU_STREAMING_CARD_TAGGED_ELEMENT_BUDGET: usize = 180;
const FEISHU_ELICITATION_FORM_FIELD_NAME: &str = "answer";
const FEISHU_ELICITATION_FORM_VALUE_PREFIX: &str = "__form__:";
const FEISHU_ELICITATION_CUSTOM_OPTION_ID: &str = "__custom__";

fn rs<'a>(record: Option<&'a Map<String, Value>>, key: &str) -> &'a str {
    record.and_then(|r| r.get(key)).and_then(Value::as_str).unwrap_or("")
}
fn robj<'a>(record: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a Map<String, Value>> {
    record.and_then(|r| r.get(key)).and_then(Value::as_object)
}
fn rarr<'a>(record: Option<&'a Map<String, Value>>, key: &str) -> Option<&'a Vec<Value>> {
    record.and_then(|r| r.get(key)).and_then(Value::as_array)
}

pub fn get_feishu_domain_provider(provider: &str) -> &'static str {
    if provider == "lark" { "lark" } else { "feishu" }
}

pub fn read_feishu_payload_provider(payload: &Map<String, Value>) -> &'static str {
    if rs(Some(payload), "zcodeProvider") == "lark" { "lark" } else { "feishu" }
}

pub fn get_feishu_base_url(bot: &BotConfig) -> &'static str {
    if get_feishu_domain_provider(&bot.provider) == "lark" { "https://open.larksuite.com" } else { "https://open.feishu.cn" }
}

pub fn read_feishu_callback_event(payload: &Map<String, Value>) -> &Map<String, Value> {
    payload.get("event").and_then(Value::as_object).unwrap_or(payload)
}

pub fn read_feishu_chat_type(value: &str) -> &'static str {
    if value == "group" || value == "group_chat" { "group" } else { "private" }
}

pub fn parse_json_record(value: &Value) -> Option<Map<String, Value>> {
    if let Some(record) = value.as_object() {
        return Some(record.clone());
    }
    let text = value.as_str()?;
    serde_json::from_str::<Value>(text).ok()?.as_object().cloned()
}

pub fn strip_feishu_mentions(text: &str) -> String {
    let at = regex::Regex::new(r"(?si)<at\b[^>]*>.*?</at>").expect("static regex");
    let mention = regex::Regex::new(r"@\S+").expect("static regex");
    mention.replace_all(&at.replace_all(text, ""), "").trim().to_string()
}

// ---------- elicitation helpers ----------

fn msg_str<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

pub fn read_plan_approval_content(message: &BotOutboundMessage) -> Option<String> {
    let schema = message.elicitation.as_ref()?.get("schema")?;
    if schema.get("interaction").and_then(Value::as_str) != Some("plan_approval") {
        return None;
    }
    schema.get("plan").and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// formatSelectionCommand over a raw selection Value (camelCase keys as serialized).
pub fn format_selection_command_value(selection: &Value, option_id: &str) -> String {
    let action = msg_str(selection, "action");
    if action == "permission.respond" || action == "queue.cancel" {
        return option_id.to_string();
    }
    if action == "elicitation.respond" {
        let token = msg_str(selection, "token");
        return if token.is_empty() { format!("/elicitation {option_id}") } else { format!("/elicitation {token} {option_id}") };
    }
    if action == "model.provider.set" {
        return format!("/model provider {option_id}");
    }
    if action == "model.set" {
        return format!("/model model {option_id}");
    }
    format!("/{} {}", action.replace(".set", ""), option_id)
}

fn read_elicitation_answer_values(message: &BotOutboundMessage, question_index: usize) -> Vec<String> {
    message
        .elicitation
        .as_ref()
        .and_then(|e| e.get("answers"))
        .and_then(|a| a.get(question_index.to_string()))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default()
}

fn elicitation_question(message: &BotOutboundMessage, question_index: usize) -> Option<&Value> {
    message.elicitation.as_ref()?.get("questions")?.as_array()?.get(question_index)
}

fn format_elicitation_answer_label(message: &BotOutboundMessage, question_index: usize) -> String {
    let Some(question) = elicitation_question(message, question_index) else { return String::new() };
    let values = read_elicitation_answer_values(message, question_index);
    if values.is_empty() {
        return String::new();
    }
    let options = question.get("options").and_then(Value::as_array);
    values
        .iter()
        .map(|value| {
            options
                .and_then(|opts| opts.iter().find(|o| o.get("value").and_then(Value::as_str) == Some(value)))
                .and_then(|o| o.get("label").and_then(Value::as_str))
                .unwrap_or(value)
                .to_string()
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_feishu_plain_text(content: &str) -> Value {
    json!({ "tag": "plain_text", "content": content })
}

pub fn build_feishu_elicitation_form_command(token: &str, value: Option<&Value>) -> String {
    let suffix = match value {
        None => FEISHU_ELICITATION_FORM_VALUE_PREFIX.to_string(),
        Some(v) => format!("{}{}", FEISHU_ELICITATION_FORM_VALUE_PREFIX, crate::bots_weixin::encode_uri_component(&v.to_string())),
    };
    format!("/elicitation {token} {suffix}")
}

fn read_feishu_elicitation_custom_values(message: &BotOutboundMessage, question: &Value, question_index: usize) -> Vec<String> {
    let option_values: Vec<&str> = question
        .get("options")
        .and_then(Value::as_array)
        .map(|opts| opts.iter().filter_map(|o| o.get("value").and_then(Value::as_str)).collect())
        .unwrap_or_default();
    read_elicitation_answer_values(message, question_index)
        .into_iter()
        .filter(|v| !option_values.contains(&v.as_str()))
        .collect()
}

fn is_multi_select(question: &Value) -> bool {
    question.get("multiSelect").and_then(Value::as_bool) == Some(true)
}

pub fn build_feishu_elicitation_option_command(message: &BotOutboundMessage, option_id: &str) -> String {
    let selection = message.selection.as_ref();
    let token = selection.map(|s| msg_str(s, "token")).unwrap_or("");
    if token.is_empty() {
        option_id.to_string()
    } else {
        let selection_value = json!({
            "id": selection.map(|s| msg_str(s, "id")).unwrap_or(""),
            "token": token,
            "title": selection.map(|s| msg_str(s, "title")).filter(|t| !t.is_empty()).unwrap_or(&message.text),
            "action": "elicitation.respond",
            "options": [],
        });
        format_selection_command_value(&selection_value, option_id)
    }
}

pub fn build_feishu_button_element(text: &str, button_type: &str, command: &str, original_text: &str) -> Value {
    json!({
        "tag": "button",
        "text": { "tag": "plain_text", "content": text },
        "type": button_type,
        // Card JSON 2.0: buttons are body elements with behaviors.callback, not legacy actions.
        "behaviors": [ { "type": "callback", "value": { "command": command, "zcodeCardText": original_text } } ],
    })
}

fn build_feishu_elicitation_choice_button(message: &BotOutboundMessage, question: &Value, option: &Value, selected_values: &[String]) -> Value {
    let value = msg_str(option, "value");
    let selected = selected_values.iter().any(|v| v == value);
    let marker = if is_multi_select(question) { if selected { "☑" } else { "☐" } } else if selected { "●" } else { "○" };
    build_feishu_button_element(
        &format!("{marker} {}", msg_str(option, "label")),
        if selected { "primary" } else { "default" },
        &build_feishu_elicitation_option_command(message, value),
        &message.text,
    )
}

fn is_feishu_elicitation_custom_expanded(message: &BotOutboundMessage, question_index: usize) -> bool {
    message
        .elicitation
        .as_ref()
        .and_then(|e| e.get("expandedCustomAnswerQuestionIndexes"))
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().any(|v| v.as_u64() == Some(question_index as u64)))
}

fn build_feishu_elicitation_custom_button(message: &BotOutboundMessage, question: &Value, question_index: usize) -> Value {
    let custom_values = read_feishu_elicitation_custom_values(message, question, question_index);
    let expanded = is_feishu_elicitation_custom_expanded(message, question_index);
    let selected = expanded || !custom_values.is_empty();
    let marker = if is_multi_select(question) { if selected { "☑" } else { "☐" } } else if selected { "●" } else { "○" };
    build_feishu_button_element(
        &format!("{marker} {}", format_bot_message("elicitationCustomOption", &[])),
        if selected { "primary" } else { "default" },
        &build_feishu_elicitation_option_command(message, FEISHU_ELICITATION_CUSTOM_OPTION_ID),
        &message.text,
    )
}

fn build_feishu_elicitation_form(message: &BotOutboundMessage, question: &Value, question_index: usize) -> Option<Value> {
    let selection = message.selection.as_ref()?;
    let token = msg_str(selection, "token");
    if token.is_empty() {
        return None;
    }
    let option_count = question.get("options").and_then(Value::as_array).map(|a| a.len()).unwrap_or(0);
    let custom_expanded = is_feishu_elicitation_custom_expanded(message, question_index);
    let should_show_input = option_count == 0 || custom_expanded;
    let should_show_submit = is_multi_select(question) || should_show_input;
    if !should_show_submit {
        return None;
    }
    let custom_values = read_feishu_elicitation_custom_values(message, question, question_index);
    let mut form_elements = Vec::new();
    if should_show_input {
        form_elements.push(json!({
            "tag": "input",
            "name": FEISHU_ELICITATION_FORM_FIELD_NAME,
            "required": option_count == 0,
            "width": "fill",
            "input_type": "multiline_text",
            "rows": 2,
            "auto_resize": true,
            "max_rows": 5,
            "placeholder": format_feishu_plain_text(&format_bot_message("elicitationCustomPlaceholder", &[])),
            "default_value": custom_values.join(", "),
        }));
    }
    form_elements.push(json!({
        "tag": "button",
        "text": format_feishu_plain_text(&format_bot_message("elicitationSubmitOption", &[])),
        "type": "primary",
        "form_action_type": "submit",
        "name": "submit",
        "behaviors": [ {
            "type": "callback",
            "value": { "command": build_feishu_elicitation_form_command(token, None), "zcodeCardText": message.text },
        } ],
    }));
    Some(json!({
        "tag": "form",
        "name": format!("elicitation_form_{question_index}"),
        "direction": "vertical",
        "vertical_spacing": "8px",
        "elements": form_elements,
    }))
}

fn build_feishu_elicitation_answer_elements(message: &BotOutboundMessage) -> Vec<Value> {
    let Some(elicitation) = message.elicitation.as_ref() else { return vec![] };
    let questions = elicitation.get("questions").and_then(Value::as_array).cloned().unwrap_or_default();
    let total = questions.len();
    let status = msg_str(elicitation, "status");
    let is_completed = status == "completed" || status == "cancelled";
    let current_index = elicitation.get("currentQuestionIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
    let mut elements = Vec::new();
    for (index, question) in questions.iter().enumerate() {
        // 进行中的当前题只是草稿，不进历史区。
        if !is_completed && index >= current_index {
            break;
        }
        let answer = format_elicitation_answer_label(message, index);
        if answer.is_empty() {
            continue;
        }
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&format!("#### {}/{total} {}", index + 1, msg_str(question, "question"))) }));
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&answer) }));
    }
    elements
}

// ---------- group card context ----------

fn is_feishu_open_id(id: &str) -> bool {
    id.strip_prefix("ou_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub fn add_group_card_context(mut card: Value, message: &BotOutboundMessage) -> Value {
    let body_mentions: Vec<String> = message
        .content_parts
        .as_ref()
        .map(|parts| {
            parts
                .iter()
                .filter_map(|p| match p {
                    ChannelContentPart::Mention(m) => Some(m.target_id.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    if let Some(parts) = message.content_parts.as_ref() {
        if let Some(body) = card.get_mut("body").and_then(Value::as_object_mut) {
            let content = parts
                .iter()
                .map(|part| match part {
                    ChannelContentPart::Mention(m) => format!("<at id={}></at>", m.target_id),
                    ChannelContentPart::Text(t) => xml_escape(&t.text),
                })
                .collect::<Vec<_>>()
                .join("");
            body.insert("elements".into(), json!([{ "tag": "markdown", "content": content }]));
        }
    }
    // 只接受服务注入的个人 ID，不解析正文，也不允许 all 扩大通知范围。
    let mut seen = std::collections::HashSet::new();
    let ids: Vec<String> = message
        .mentioned_user_ids
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|id| seen.insert((*id).clone()) && is_feishu_open_id(id) && !body_mentions.contains(id))
        .cloned()
        .collect();
    if message.provider_user_id.starts_with("oc_") && !ids.is_empty() {
        if let Some(elements) = card.get_mut("body").and_then(|b| b.get_mut("elements")).and_then(Value::as_array_mut) {
            let at = ids.iter().map(|id| format!("<at id={id}></at>")).collect::<Vec<_>>().join(" ");
            elements.insert(0, json!({ "tag": "markdown", "content": at }));
        }
    }
    if let Some(group_card) = message.group_card.as_ref() {
        let group_card_value = serde_json::to_value(group_card).unwrap_or(Value::Null);
        fn visit(node: &mut Value, group_card: &Value) {
            match node {
                Value::Array(items) => items.iter_mut().for_each(|c| visit(c, group_card)),
                Value::Object(record) => {
                    let inject = record.get("value").and_then(Value::as_object).is_some_and(|v| v.get("command").and_then(Value::as_str).is_some());
                    if inject {
                        if let Some(value) = record.get_mut("value").and_then(Value::as_object_mut) {
                            value.insert("groupCard".into(), group_card.clone());
                        }
                    }
                    for (_, v) in record.iter_mut() {
                        visit(v, group_card);
                    }
                }
                _ => {}
            }
        }
        visit(&mut card, &group_card_value);
    }
    card
}

// ---------- markdown ----------

pub fn format_feishu_card_markdown_content(text: &str) -> String {
    struct Line {
        text: String,
        hard_break: bool,
    }
    let mut lines: Vec<Line> = Vec::new();
    let mut in_code_fence = false;
    for line in text.split('\n') {
        if line.trim_start().starts_with("```") {
            in_code_fence = !in_code_fence;
        }
        let trimmed = line.trim();
        if !in_code_fence && trimmed.len() >= 3 && trimmed.bytes().all(|b| b == b'-') {
            if lines.last().is_some_and(|l| !l.text.is_empty()) {
                lines.push(Line { text: String::new(), hard_break: false });
            }
            lines.push(Line { text: "---".into(), hard_break: false });
            lines.push(Line { text: String::new(), hard_break: false });
            continue;
        }
        lines.push(Line { text: line.to_string(), hard_break: !in_code_fence });
    }
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            if line.text.is_empty() || !line.hard_break || index + 1 >= lines.len() || lines[index + 1].text.is_empty() {
                line.text.clone()
            } else {
                // Card JSON 2.0 folds single newlines; hard-break keeps multi-line replies readable.
                format!("{}  ", line.text)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

// ---------- interactive + elicitation card payload bodies ----------

pub fn build_feishu_interactive_card_payload_body(message: &BotOutboundMessage) -> Value {
    let selection = message.selection.as_ref();
    if selection.is_some_and(|s| msg_str(s, "action") == "queue.cancel") {
        let selection = selection.expect("checked");
        let options = selection.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
        let buttons: Vec<Value> = options
            .iter()
            .map(|option| {
                build_feishu_button_element(msg_str(option, "label"), "default", &format_selection_command_value(selection, msg_str(option, "id")), &message.text)
            })
            .collect();
        return json!({
            "schema": "2.0",
            "config": { "wide_screen_mode": true },
            "body": {
                "padding": "8px 12px 8px 12px",
                "elements": [ {
                    "tag": "column_set",
                    "flex_mode": "none",
                    "horizontal_spacing": "8px",
                    "columns": [
                        { "tag": "column", "width": "weighted", "weight": 1, "vertical_align": "center",
                          "elements": [ { "tag": "markdown", "content": format_feishu_card_markdown_content(&message.text) } ] },
                        { "tag": "column", "width": "auto", "vertical_align": "center", "elements": buttons },
                    ],
                } ],
            },
        });
    }
    let mut elements = vec![json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&message.text) })];
    if let Some(selection) = selection {
        let options = selection.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
        for (index, option) in options.iter().enumerate() {
            let label = {
                let l = msg_str(option, "label");
                if l.is_empty() { (index + 1).to_string() } else { l.to_string() }
            };
            elements.push(build_feishu_button_element(&label, "primary", &format_selection_command_value(selection, msg_str(option, "id")), &message.text));
        }
        if selection.get("showCancel").and_then(Value::as_bool) != Some(false) {
            let cancel = msg_str(selection, "cancelLabel");
            let label = if cancel.is_empty() { format_bot_message("selectionCancelOption", &[]) } else { cancel.to_string() };
            // 飞书走结构化选项卡，不复用微信纯文本菜单的 0 取消语义。
            elements.push(build_feishu_button_element(&label, "default", "/cancel", &message.text));
        }
    }
    json!({ "schema": "2.0", "config": { "wide_screen_mode": true }, "body": { "elements": elements } })
}

pub fn build_feishu_elicitation_card_payload_body(message: &BotOutboundMessage) -> Value {
    let Some(elicitation) = message.elicitation.as_ref() else { return build_feishu_interactive_card_payload_body(message) };
    let questions = elicitation.get("questions").and_then(Value::as_array).cloned().unwrap_or_default();
    let current_index = elicitation.get("currentQuestionIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
    let current_question = questions.get(current_index).or(questions.first());
    let status = msg_str(elicitation, "status");
    let is_completed = status == "completed" || status == "cancelled";
    let answer_elements = build_feishu_elicitation_answer_elements(message);
    let plan_approval_content = read_plan_approval_content(message);
    let mut elements: Vec<Value> = Vec::new();
    if is_completed && plan_approval_content.is_some() {
        // 只读终态保留完整计划正文。
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(plan_approval_content.as_deref().unwrap_or_default()) }));
        if !answer_elements.is_empty() {
            elements.push(json!({ "tag": "hr" }));
        }
    }
    elements.extend(answer_elements.iter().cloned());
    #[allow(clippy::unnecessary_unwrap)] // guard above; let-chains need edition 2024
    if !is_completed && current_question.is_some() {
        let question = current_question.expect("checked");
        if !answer_elements.is_empty() {
            elements.push(json!({ "tag": "hr" }));
        }
        if plan_approval_content.is_none() {
            elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&format!("#### {}", format_bot_message("elicitationQuestionTitle", &[]))) }));
        }
        let mut content_parts: Vec<String> = Vec::new();
        if let Some(plan) = plan_approval_content.as_ref() {
            content_parts.push(plan.clone());
        } else {
            let header = msg_str(question, "header");
            let q = msg_str(question, "question");
            if !header.is_empty() && header != q {
                content_parts.push(format!("**{header}**"));
            }
            content_parts.push(q.to_string());
        }
        let content = content_parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n\n");
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&content) }));
        if plan_approval_content.is_some() {
            elements.push(json!({ "tag": "hr" }));
            elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&format!("**{}**", format_bot_message("planApprovalTitle", &[]))) }));
        }
        let selected_values = read_elicitation_answer_values(message, current_index);
        let options = question.get("options").and_then(Value::as_array).cloned().unwrap_or_default();
        for option in &options {
            let display_option = if plan_approval_content.is_some() {
                let mut o = option.clone();
                let record = o.as_object_mut().expect("option object");
                record.insert("label".into(), json!(format_bot_message("planApprovalApprove", &[])));
                record.insert("description".into(), json!(format_bot_message("planApprovalApproveDescription", &[])));
                o
            } else {
                option.clone()
            };
            elements.push(build_feishu_elicitation_choice_button(message, question, &display_option, &selected_values));
        }
        elements.push(build_feishu_elicitation_custom_button(message, question, current_index));
        if let Some(form) = build_feishu_elicitation_form(message, question, current_index) {
            elements.push(form);
        }
        let option_count = options.len();
        let custom_expanded = is_feishu_elicitation_custom_expanded(message, current_index);
        let should_show_cancel = is_multi_select(question) || option_count == 0 || custom_expanded;
        if let Some(selection) = message.selection.as_ref() {
            if should_show_cancel && selection.get("showCancel").and_then(Value::as_bool) != Some(false) {
                let cancel_label = msg_str(selection, "cancelLabel");
                let label = if cancel_label.is_empty() { format_bot_message("selectionCancelOption", &[]) } else { cancel_label.to_string() };
                let command = if custom_expanded && option_count > 0 {
                    build_feishu_elicitation_option_command(message, FEISHU_ELICITATION_CUSTOM_OPTION_ID)
                } else {
                    "/cancel".to_string()
                };
                elements.push(build_feishu_button_element(&label, "default", &command, &message.text));
            }
        }
    } else if status == "cancelled" {
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&format_bot_message("elicitationCancelledCard", &[])) }));
    }
    json!({ "schema": "2.0", "config": { "wide_screen_mode": true }, "body": { "elements": elements } })
}

pub fn build_feishu_elicitation_card_payload(message: &BotOutboundMessage) -> Value {
    add_group_card_context(build_feishu_elicitation_card_payload_body(message), message)
}

pub fn build_feishu_interactive_card_payload(message: &BotOutboundMessage) -> Value {
    add_group_card_context(build_feishu_interactive_card_payload_body(message), message)
}

// ---------- post content + attachments ----------

pub(crate) fn read_feishu_post_locale_content(content: &Map<String, Value>) -> Option<Value> {
    let post = content.get("post").and_then(Value::as_object);
    let zh = content.get("zh_cn").and_then(Value::as_object).or_else(|| post.and_then(|p| p.get("zh_cn")).and_then(Value::as_object));
    let en = content.get("en_us").and_then(Value::as_object).or_else(|| post.and_then(|p| p.get("en_us")).and_then(Value::as_object));
    content.get("content").cloned().or_else(|| zh.and_then(|z| z.get("content")).cloned()).or_else(|| en.and_then(|e| e.get("content")).cloned())
}

fn read_feishu_post_locale_title(content: &Map<String, Value>) -> String {
    let post = content.get("post").and_then(Value::as_object);
    let zh = content.get("zh_cn").and_then(Value::as_object).or_else(|| post.and_then(|p| p.get("zh_cn")).and_then(Value::as_object));
    let en = content.get("en_us").and_then(Value::as_object).or_else(|| post.and_then(|p| p.get("en_us")).and_then(Value::as_object));
    let title = rs(Some(content), "title");
    if !title.is_empty() {
        return title.to_string();
    }
    let t = rs(zh, "title");
    if !t.is_empty() {
        return t.to_string();
    }
    rs(en, "title").to_string()
}

pub fn format_feishu_post_token(token: &Value, bot_open_id: Option<&str>, mentions: Option<&Vec<Value>>) -> String {
    if let Some(s) = token.as_str() {
        return s.to_string();
    }
    if let Some(items) = token.as_array() {
        return items.iter().map(|item| format_feishu_post_token(item, bot_open_id, mentions)).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("");
    }
    let Some(record) = token.as_object() else { return String::new() };
    let tag = rs(Some(record), "tag");
    if tag == "at" {
        let Some(_) = bot_open_id else { return String::new() };
        // 群富文本中的自身 @ 也须进入有序 mention。
        let id = rs(Some(record), "user_id");
        let mention = mentions.and_then(|items| {
            items.iter().find(|item| {
                item.as_object().and_then(|m| m.get("id")).and_then(Value::as_object).and_then(|i| i.get("open_id")).and_then(Value::as_str) == Some(id)
            })
        });
        if let Some(key) = mention.and_then(|m| m.get("key")).and_then(Value::as_str) {
            return key.to_string();
        }
        return if id.starts_with("@_") {
            id.to_string()
        } else {
            let name = rs(Some(record), "user_name");
            format!("@{}", if name.is_empty() { id } else { name })
        };
    }
    let nested = record.get("content").or_else(|| record.get("children")).or_else(|| record.get("elements"));
    let nested_text = nested.and_then(Value::as_array).map(|a| format_feishu_post_token(&Value::Array(a.clone()), bot_open_id, mentions)).unwrap_or_default();
    let text = {
        let t = rs(Some(record), "text");
        if !t.is_empty() {
            t.to_string()
        } else {
            let u = rs(Some(record), "un_escape_text");
            if !u.is_empty() {
                u.to_string()
            } else {
                let n = rs(Some(record), "name");
                if !n.is_empty() {
                    n.to_string()
                } else {
                    nested_text
                }
            }
        }
    };
    if tag == "a" {
        let href = rs(Some(record), "href");
        if !href.is_empty() && href != text {
            return if text.is_empty() { href.to_string() } else { format!("{text} {href}") };
        }
    }
    text
}

pub fn read_feishu_post_text(content: &Map<String, Value>, bot_open_id: Option<&str>, mentions: Option<&Vec<Value>>) -> String {
    let post_content = read_feishu_post_locale_content(content);
    let lines: Vec<String> = post_content
        .as_ref()
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|line| format_feishu_post_token(line, bot_open_id, mentions).trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let title = read_feishu_post_locale_title(content).trim().to_string();
    let body = lines.join("\n").trim().to_string();
    if !title.is_empty() && !body.is_empty() {
        return format!("{title}\n{body}");
    }
    if body.is_empty() {
        title
    } else {
        body
    }
}

fn infer_feishu_attachment_kind(msg_type: &str) -> &'static str {
    match msg_type {
        "image" => "image",
        "audio" => "audio",
        "media" | "video" => "video",
        _ => "file",
    }
}

fn default_feishu_mime_type(kind: &str) -> &'static str {
    match kind {
        "image" => "image/jpeg",
        "audio" => "audio/mpeg",
        "video" => "video/mp4",
        _ => "application/octet-stream",
    }
}

pub fn read_feishu_attachment(msg_type: &str, content: Option<&Map<String, Value>>) -> Option<BotInboundAttachment> {
    let content = content?;
    let provider_file_id = ["image_key", "file_key", "media_key", "audio_key", "key"]
        .iter()
        .map(|k| rs(Some(content), k))
        .find(|s| !s.is_empty())?
        .to_string();
    let kind = infer_feishu_attachment_kind(msg_type);
    let explicit = ["file_name", "filename"].iter().map(|k| rs(Some(content), k)).find(|s| !s.is_empty());
    let filename = explicit.map(str::to_string).unwrap_or_else(|| {
        let short: String = provider_file_id.chars().take(8).collect();
        format!("{msg_type}-{short}")
    });
    let mime = ["mime_type", "mimeType"].iter().map(|k| rs(Some(content), k)).find(|s| !s.is_empty());
    let mime_type = mime.map(str::to_string).unwrap_or_else(|| default_feishu_mime_type(kind).to_string());
    let size_bytes = content.get("size").and_then(Value::as_f64);
    Some(BotInboundAttachment {
        id: provider_file_id.clone(),
        kind: kind.into(),
        filename,
        mime_type,
        size_bytes,
        provider_file_id: Some(provider_file_id),
        download_url: None,
        data_base64: None,
        local_path: None,
        provider_metadata: None,
    })
}

// ---------- inbound text message ----------

pub fn read_feishu_text_message(bot_id: &str, payload: &Map<String, Value>) -> Option<BotInboundMessage> {
    let provider = read_feishu_payload_provider(payload);
    // node-sdk WebSocket dispatcher may flatten event fields to the top level.
    let event = payload.get("event").and_then(Value::as_object).unwrap_or(payload);
    let message = robj(Some(event), "message");
    let sender = robj(Some(event), "sender");
    let sender_id = robj(sender, "sender_id");
    let content = if let Some(native) = robj(Some(payload), "zcodeNativeCardContent") {
        Some(native.clone())
    } else {
        message.and_then(|m| m.get("content")).and_then(parse_json_record)
    };
    let msg_type = {
        let t = rs(message, "message_type");
        if t.is_empty() { rs(message, "msg_type").to_string() } else { t.to_string() }
    };
    let sender_type = rs(sender, "sender_type");
    // 交互卡及其机器人确认回复属于控制流程，不触发另一机器人。
    if payload.get("zcodeIgnoreInteractionMessage").and_then(Value::as_bool) == Some(true)
        || (is_feishu_bot_sender(sender_type) && msg_type == "interactive" && content.as_ref().is_some_and(|c| is_group_control_card(&Value::Object(c.clone()))))
    {
        return None;
    }
    let mut attachments: Vec<BotInboundAttachment> = Vec::new();
    if let Some(a) = read_feishu_attachment(&msg_type, content.as_ref()) {
        attachments.push(a);
    }
    if let Some(reference) = robj(Some(payload), "zcodeReferencedAttachment") {
        let kind = rs(Some(reference), "kind");
        let file_id = rs(Some(reference), "providerFileId");
        let filename = rs(Some(reference), "filename");
        let mime = rs(Some(reference), "mimeType");
        if (kind == "image" || kind == "file") && !file_id.is_empty() && !filename.is_empty() && !mime.is_empty() {
            let resource_message_id = rs(robj(Some(reference), "providerMetadata"), "resourceMessageId");
            if !resource_message_id.is_empty() {
                attachments.push(BotInboundAttachment {
                    id: file_id.to_string(),
                    kind: kind.into(),
                    filename: filename.into(),
                    mime_type: mime.into(),
                    size_bytes: None,
                    provider_file_id: Some(file_id.to_string()),
                    download_url: None,
                    data_base64: None,
                    local_path: None,
                    provider_metadata: Some([("resourceMessageId".to_string(), resource_message_id.to_string())].into_iter().collect()),
                });
            }
        }
    }
    if let Some(images) = rarr(Some(payload), "zcodeReferencedInlineImages") {
        for image in images {
            if let Some(record) = image.as_object() {
                let image_key = rs(Some(record), "imageKey");
                let message_id = rs(Some(record), "messageId");
                if !image_key.is_empty() && !message_id.is_empty() {
                    if let Some(mut item) = read_feishu_attachment("image", Some(&Map::from_iter([(String::from("image_key"), Value::String(image_key.to_string()))]))) {
                        item.provider_metadata = Some([("resourceMessageId".to_string(), message_id.to_string())].into_iter().collect());
                        attachments.push(item);
                    }
                }
            }
        }
    }
    let mut malformed_inline_image = false;
    #[allow(clippy::unnecessary_unwrap)] // guard above; let-chains need edition 2024
    if msg_type == "post" && content.is_some() {
        if let Some(locale_content) = read_feishu_post_locale_content(content.as_ref().expect("checked")) {
            fn visit(node: &Value, attachments: &mut Vec<BotInboundAttachment>, malformed: &mut bool) {
                match node {
                    Value::Array(items) => items.iter().for_each(|c| visit(c, attachments, malformed)),
                    Value::Object(record) => {
                        if record.get("tag").and_then(Value::as_str) == Some("img") {
                            match read_feishu_attachment("image", Some(record)) {
                                Some(image) => attachments.push(image),
                                None => *malformed = true,
                            }
                        }
                        for key in ["content", "children", "elements"] {
                            if let Some(child) = record.get(key) {
                                visit(child, attachments, malformed);
                            }
                        }
                    }
                    _ => {}
                }
            }
            visit(&locale_content, &mut attachments, &mut malformed_inline_image);
        }
    }
    // 缺少图片引用不能静默降级成只执行正文。
    if malformed_inline_image {
        return None;
    }
    let mentions = message.and_then(|m| m.get("mentions")).and_then(Value::as_array);
    let bot_open_id = rs(Some(payload), "zcodeBotOpenId");
    let conversation_card_text = if msg_type == "interactive" {
        content.as_ref().map(|c| read_group_conversation_card_text(&Value::Object(c.clone()), &Value::Array(mentions.cloned().unwrap_or_default()))).unwrap_or_default()
    } else {
        String::new()
    };
    let raw_text = if !conversation_card_text.is_empty() {
        conversation_card_text
    } else {
        let direct = content.as_ref().map(|c| rs(Some(c), "text")).unwrap_or("");
        if !direct.is_empty() {
            direct.to_string()
        } else {
            let post = content
                .as_ref()
                .map(|c| read_feishu_post_text(c, if bot_open_id.is_empty() { None } else { Some(bot_open_id) }, mentions))
                .unwrap_or_default();
            if !post.is_empty() {
                post
            } else {
                let without = rs(Some(event), "text_without_at_bot");
                if !without.is_empty() {
                    without.to_string()
                } else {
                    rs(Some(event), "text").to_string()
                }
            }
        }
    };
    let incoming_chat_type = {
        let t = rs(message, "chat_type");
        if t.is_empty() { rs(Some(event), "chat_type").to_string() } else { t.to_string() }
    };
    if incoming_chat_type == "topic_group" {
        return None;
    }
    let group_message = if incoming_chat_type == "group" {
        read_group_message(
            &raw_text,
            &Value::Array(mentions.cloned().unwrap_or_default()),
            bot_open_id,
            sender_type,
            Some(rs(sender_id, "open_id")),
        )
    } else {
        None
    };
    // Provider 验证发送者与 mention 身份；机器人群主聊天必须原生 @。
    if is_feishu_bot_sender(sender_type)
        && (incoming_chat_type != "group" || (rs(message, "thread_id").is_empty() && group_message.as_ref().is_none_or(|g| !g.mentioned_bot)))
    {
        return None;
    }
    if incoming_chat_type == "group"
        && (group_message.is_none() || (group_message.as_ref().is_some_and(|g| !g.mentioned_bot) && rs(message, "thread_id").is_empty()))
    {
        return None;
    }
    let text = group_message.as_ref().map(|g| g.text.clone()).unwrap_or_else(|| strip_feishu_mentions(&raw_text));
    // 群权限只使用应用内 open_id。
    if incoming_chat_type == "group" && rs(sender_id, "open_id").is_empty() {
        return None;
    }
    let user_id = ["open_id", "user_id", "union_id"]
        .iter()
        .map(|k| rs(sender_id, k))
        .chain([rs(Some(event), "open_id"), rs(Some(event), "user_id"), rs(Some(event), "union_id")])
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();
    let chat_id = {
        let c = rs(message, "chat_id");
        if c.is_empty() { rs(Some(event), "open_chat_id").to_string() } else { c.to_string() }
    };
    let message_id = rs(message, "message_id").to_string();
    // 群内仅 @ 仍是有效唤起。
    if (text.is_empty() && attachments.is_empty() && incoming_chat_type != "group") || user_id.is_empty() {
        return None;
    }
    let chat_type = read_feishu_chat_type(&incoming_chat_type);
    let sender_name = rs(sender, "sender_name");
    let thread_id = rs(message, "thread_id").to_string();
    let root_id = rs(message, "root_id");
    let group = group_message.as_ref();
    Some(BotInboundMessage {
        command_text: group.map(|g| g.command_text.clone()).filter(|s| !s.is_empty()),
        bot_open_id: group.and_then(|_| if bot_open_id.is_empty() { None } else { Some(bot_open_id.to_string()) }),
        sender_type: group.and_then(|_| if is_feishu_bot_sender(sender_type) { Some("app".to_string()) } else { None }),
        content_parts: group.and_then(|g| {
            g.content_parts.as_ref().map(|parts| {
                parts
                    .iter()
                    .map(|part| match part {
                        ChannelContentPart::Text(_) => part.clone(),
                        ChannelContentPart::Mention(m) => {
                            let mut m = m.clone();
                            m.channel = provider.to_string();
                            m.ref_id = format!("{message_id}:{}", m.ref_id);
                            ChannelContentPart::Mention(m)
                        }
                    })
                    .collect()
            })
        }),
        mentioned_bot: group.map(|g| g.mentioned_bot),
        topic_root_is_current_bot: group.and_then(|_| {
            if payload.get("zcodeTopicRootIsCurrentBot").and_then(Value::as_bool) == Some(true) { Some(true) } else { None }
        }),
        referenced_message: robj(Some(payload), "zcodeReferencedMessage").and_then(|r| {
            let id = rs(Some(r), "messageId");
            let text = rs(Some(r), "text");
            if id.is_empty() || text.is_empty() {
                None
            } else {
                let mut v = Value::Object(r.clone());
                v.as_object_mut().expect("object").insert("messageId".into(), json!(id));
                v.as_object_mut().expect("object").insert("text".into(), json!(text));
                Some(v)
            }
        }),
        group_card: None,
        group_card_action: None,
        bot_id: bot_id.into(),
        actor: crate::bots_types::BotActor {
            mentioned_bot: None,
            provider: provider.into(),
            bot_id: bot_id.into(),
            provider_user_id: user_id,
            display_name: if sender_name.is_empty() { None } else { Some(sender_name.to_string()) },
            chat_type: chat_type.into(),
            chat_id: if chat_type == "group" && !chat_id.is_empty() { Some(chat_id) } else { None },
            thread_id: if chat_type == "group" && !thread_id.is_empty() { Some(thread_id.clone()) } else { None },
            conversation_thread_id: None,
            root_message_id: if chat_type == "group" && !thread_id.is_empty() {
                Some(if root_id.is_empty() { message_id.clone() } else { root_id.to_string() })
            } else {
                None
            },
            topic_title: None,
            topic_url: None,
            provider_message_id: if message_id.is_empty() { None } else { Some(message_id) },
            provider_context_token: None,
        },
        text,
        attachments: if attachments.is_empty() { None } else { Some(attachments) },
        elicitation_response: None,
        received_at: None,
    })
}

// ---------- card action callback ----------

pub fn read_feishu_card_action(bot_id: &str, payload: &Map<String, Value>) -> Option<BotInboundMessage> {
    let provider = read_feishu_payload_provider(payload);
    let event = read_feishu_callback_event(payload);
    let action = robj(Some(event), "action");
    let value = robj(action, "value");
    let form_value = robj(action, "form_value");
    let behavior = rarr(action, "behaviors").and_then(|b| b.iter().find_map(Value::as_object));
    let behavior_value = robj(behavior, "value");
    let raw_command = {
        let c = rs(value, "command");
        if !c.is_empty() {
            c.to_string()
        } else {
            let t = rs(value, "text");
            if !t.is_empty() {
                t.to_string()
            } else {
                let bc = rs(behavior_value, "command");
                if !bc.is_empty() { bc.to_string() } else { rs(behavior_value, "text").to_string() }
            }
        }
    };
    let submitted_answer = form_value.and_then(|f| f.get(FEISHU_ELICITATION_FORM_FIELD_NAME)).cloned();
    let command = if raw_command.contains(FEISHU_ELICITATION_FORM_VALUE_PREFIX) {
        let token = raw_command.split_whitespace().nth(1).unwrap_or("");
        build_feishu_elicitation_form_command(token, submitted_answer.as_ref())
    } else {
        raw_command
    };
    let operator = robj(Some(event), "operator");
    let operator_id = robj(operator, "operator_id");
    let open_id = [rs(operator_id, "open_id"), rs(operator, "open_id"), rs(Some(event), "open_id"), rs(Some(event), "user_id"), rs(Some(payload), "open_id"), rs(Some(payload), "user_id")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .to_string();
    let context = robj(Some(event), "context");
    let context_chat_type = {
        let c = rs(context, "chat_type");
        if !c.is_empty() {
            c.to_string()
        } else {
            let e = rs(Some(event), "chat_type");
            if !e.is_empty() { e.to_string() } else { rs(Some(payload), "chat_type").to_string() }
        }
    };
    let chat_id = {
        let c = rs(context, "open_chat_id");
        if c.is_empty() { rs(context, "chat_id").to_string() } else { c.to_string() }
    };
    let message = robj(Some(event), "message");
    let header = robj(Some(payload), "header");
    let provider_message_id = [
        rs(Some(event), "event_id"),
        rs(header, "event_id"),
        rs(Some(payload), "uuid"),
        rs(Some(payload), "event_id"),
        rs(context, "open_message_id"),
        rs(context, "message_id"),
        rs(message, "message_id"),
        rs(action, "value_id"),
    ]
    .into_iter()
    .find(|s| !s.is_empty())
    .unwrap_or("")
    .to_string();
    if command.is_empty() || open_id.is_empty() {
        return None;
    }
    // zcodeChatType wins: context.open_chat_id can exist in private chats too.
    let chat_type = read_feishu_chat_type({
        let z = rs(Some(payload), "zcodeChatType");
        if z.is_empty() { &context_chat_type } else { z }
    });
    let group_card_value = value.and_then(|v| v.get("groupCard")).or_else(|| behavior_value.and_then(|b| b.get("groupCard"))).cloned();
    let group_card = group_card_value.and_then(|v| serde_json::from_value::<crate::bots_types::BotGroupCard>(v).ok());
    Some(BotInboundMessage {
        command_text: None,
        bot_open_id: None,
        sender_type: None,
        content_parts: None,
        mentioned_bot: None,
        topic_root_is_current_bot: None,
        referenced_message: None,
        group_card: if chat_type == "group" { group_card.clone() } else { None },
        group_card_action: if chat_type == "group" { Some(true) } else { None },
        bot_id: bot_id.into(),
        actor: crate::bots_types::BotActor {
            mentioned_bot: None,
            provider: provider.into(),
            bot_id: bot_id.into(),
            provider_user_id: open_id,
            display_name: None,
            chat_type: chat_type.into(),
            chat_id: if chat_type == "group" && !chat_id.is_empty() { Some(chat_id) } else { None },
            thread_id: if chat_type == "group" { group_card.and_then(|g| g.thread_id) } else { None },
            conversation_thread_id: None,
            root_message_id: None,
            topic_title: None,
            topic_url: None,
            provider_message_id: if provider_message_id.is_empty() { None } else { Some(provider_message_id) },
            provider_context_token: None,
        },
        text: command,
        attachments: None,
        elicitation_response: None,
        received_at: None,
    })
}

pub fn read_feishu_card_update_token(payload: &Map<String, Value>) -> String {
    let event = read_feishu_callback_event(payload);
    let action = robj(Some(event), "action");
    let context = robj(Some(event), "context");
    // Card JSON 2.0 回调的 token 可能在 event/context/action 任一层。
    [
        rs(Some(event), "token"), rs(Some(event), "card_update_token"), rs(Some(event), "update_token"),
        rs(Some(payload), "token"), rs(Some(payload), "card_update_token"), rs(Some(payload), "update_token"),
        rs(action, "token"), rs(action, "card_update_token"), rs(action, "update_token"),
        rs(context, "token"), rs(context, "card_update_token"), rs(context, "update_token"),
    ]
    .into_iter()
    .find(|s| !s.is_empty())
    .unwrap_or("")
    .to_string()
}

pub fn read_feishu_card_update_open_ids(payload: &Map<String, Value>) -> Vec<String> {
    let event = read_feishu_callback_event(payload);
    let operator = robj(Some(event), "operator");
    let operator_id = robj(operator, "operator_id");
    let open_id = [rs(operator_id, "open_id"), rs(operator, "open_id"), rs(Some(event), "open_id"), rs(Some(payload), "open_id")]
        .into_iter()
        .find(|s| !s.is_empty())
        .unwrap_or("");
    if open_id.is_empty() { vec![] } else { vec![open_id.to_string()] }
}

pub fn read_feishu_card_original_text(payload: &Map<String, Value>) -> Option<String> {
    let event = read_feishu_callback_event(payload);
    let action = robj(Some(event), "action");
    let value = robj(action, "value");
    let behavior = rarr(action, "behaviors").and_then(|b| b.iter().find_map(Value::as_object));
    let behavior_value = robj(behavior, "value");
    [rs(value, "zcodeCardText"), rs(value, "cardText"), rs(behavior_value, "zcodeCardText"), rs(behavior_value, "cardText")]
        .into_iter()
        .find(|s| !s.is_empty())
        .map(str::to_string)
}

// ---------- streaming reply cards ----------

use crate::bots_providers::{BotStreamingReplyCardBlock, BotStreamingReplyCardState};

pub fn format_feishu_streaming_status(state: &BotStreamingReplyCardState) -> String {
    // 状态行必须读 BotService 传入的 locale（目录目前只有 en-US 文案）。
    match state.status.as_str() {
        "completed" => format_bot_message("streamingStatusCompleted", &[]),
        "error" => format_bot_message("streamingStatusFailed", &[]),
        _ => format_bot_message("streamingStatusRunning", &[]),
    }
}

fn build_feishu_streaming_tool_panel(tool_summaries: &[String], expanded: bool, title: &str) -> Option<Value> {
    let summaries: Vec<String> = tool_summaries.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if summaries.is_empty() {
        return None;
    }
    Some(json!({
        "tag": "collapsible_panel",
        // 运行中展开，终态自动收起。
        "expanded": expanded,
        "background_color": "grey-50",
        "border": { "color": "grey", "corner_radius": "8px" },
        "padding": "8px 8px 8px 8px",
        "header": {
            "title": { "tag": "plain_text", "content": format!("🛠️ {} ({})", title, summaries.len()) },
            "vertical_align": "center",
            "padding": "8px 8px 8px 8px",
            "icon": { "tag": "standard_icon", "token": "down-small-ccm_outlined", "color": "grey", "size": "16px 16px" },
            "icon_position": "right",
            "icon_expanded_angle": -180,
        },
        "elements": [ { "tag": "markdown", "content": format_feishu_card_markdown_content(&summaries.join("\n")) } ],
    }))
}

pub fn build_feishu_streaming_card_payload(state: &BotStreamingReplyCardState) -> Value {
    let mut elements: Vec<Value> = Vec::new();
    for block in &state.blocks {
        match block {
            BotStreamingReplyCardBlock::Message { text } => {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(trimmed) }));
                }
            }
            BotStreamingReplyCardBlock::Tools { summaries, title, expanded } => {
                let default_title = format_bot_message("streamingToolSummaries", &[]);
                let title = title.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&default_title);
                if let Some(panel) = build_feishu_streaming_tool_panel(summaries, expanded.unwrap_or(state.status == "running"), title) {
                    elements.push(panel);
                }
            }
        }
    }
    if elements.is_empty() {
        elements.push(json!({ "tag": "markdown", "content": " " }));
    }
    if state.status != "sealed" {
        elements.push(json!({ "tag": "markdown", "content": format_feishu_card_markdown_content(&format_feishu_streaming_status(state)) }));
    }
    json!({ "schema": "2.0", "config": { "wide_screen_mode": true }, "body": { "elements": elements } })
}

fn count_tagged_elements(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(count_tagged_elements).sum(),
        Value::Object(record) => {
            (if record.get("tag").and_then(Value::as_str).is_some() { 1 } else { 0 })
                + record.values().map(count_tagged_elements).sum::<usize>()
        }
        _ => 0,
    }
}

pub fn count_feishu_card_tagged_elements(state: &BotStreamingReplyCardState) -> usize {
    count_tagged_elements(&build_feishu_streaming_card_payload(state))
}

pub fn split_feishu_streaming_card_states(state: &BotStreamingReplyCardState) -> Vec<BotStreamingReplyCardState> {
    let mut block_groups: Vec<Vec<BotStreamingReplyCardBlock>> = Vec::new();
    let mut current: Vec<BotStreamingReplyCardBlock> = Vec::new();
    for block in &state.blocks {
        let mut candidate = current.clone();
        candidate.push(block.clone());
        // 始终为状态行预留预算，running/completed 切换不改变分段边界。
        let candidate_state = BotStreamingReplyCardState { blocks: candidate.clone(), status: "running".into(), ..state.clone() };
        if !current.is_empty() && count_feishu_card_tagged_elements(&candidate_state) > FEISHU_STREAMING_CARD_TAGGED_ELEMENT_BUDGET {
            block_groups.push(std::mem::take(&mut current));
            current = vec![block.clone()];
        } else {
            current = candidate;
        }
    }
    block_groups.push(current);
    let last = block_groups.len() - 1;
    block_groups
        .into_iter()
        .enumerate()
        .map(|(index, blocks)| BotStreamingReplyCardState { status: if index == last { state.status.clone() } else { "sealed".into() }, blocks, ..state.clone() })
        .collect()
}

/// JS slices by UTF-16 code units; limit 1900.
pub fn split_feishu_text(text: &str) -> Vec<String> {
    let limit = 1900;
    let u: Vec<u16> = text.encode_utf16().collect();
    let mut chunks = Vec::new();
    let mut index = 0;
    while index < u.len() {
        let end = (index + limit).min(u.len());
        chunks.push(String::from_utf16_lossy(&u[index..end]));
        index = end;
    }
    if chunks.is_empty() {
        chunks.push(text.to_string());
    }
    chunks
}
