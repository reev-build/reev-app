//! Responses-API helpers for subscription ("plan usage") requests: request sanitising, SSE reading,
//! and structured error classification.
use crate::error::AuthError;
use crate::http::Http;
use crate::util::truncate;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader};

/// Fields the plan-usage route rejects (docs: "Preview behavior and limitations").
pub const UNSUPPORTED_FIELDS: &[&str] = &[
    "background", "conversation", "max_output_tokens", "max_tool_calls", "metadata", "moderation", "multi_agent", "prompt",
    "prompt_cache_retention", "safety_identifier", "temperature", "top_logprobs", "top_p", "truncation", "user", "previous_response_id",
];

/// Build/normalise a request body: `store=false`, `stream=true`, drop unsupported fields, and turn
/// `system` messages into `instructions` (explicit system items are rejected).
pub fn sanitize_request(mut body: Value) -> Value {
    let Some(o) = body.as_object_mut() else { return body };
    for f in UNSUPPORTED_FIELDS {
        o.remove(*f);
    }
    o.insert("store".into(), json!(false));
    o.insert("stream".into(), json!(true));
    if let Some(Value::Array(items)) = o.get_mut("input") {
        let mut sys = vec![];
        items.retain(|i| {
            let is_sys = i.get("type").and_then(|t| t.as_str()).unwrap_or("message") == "message" && i.get("role").and_then(|r| r.as_str()) == Some("system");
            if is_sys {
                if let Some(t) = i.get("content").and_then(|c| c.as_str()) {
                    sys.push(t.to_string());
                }
            }
            !is_sys
        });
        if !sys.is_empty() {
            let prev = o.get("instructions").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let joined = if prev.is_empty() { sys.join("\n\n") } else { format!("{prev}\n\n{}", sys.join("\n\n")) };
            o.insert("instructions".into(), json!(joined));
        }
    }
    body
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharingError {
    UsageLimitExceeded,
    UserNotEligible,
    UnsupportedCapability(Option<String>),
    RouteNotSupported,
    InvalidUser,
    /// Temporary: retry with bounded backoff, keep credentials.
    Unavailable,
    ScopeNotAuthorized,
    Other { status: u16, code: Option<String> },
}

impl SharingError {
    /// Never auto-retry these.
    pub fn retryable(&self) -> bool {
        matches!(self, SharingError::Unavailable)
    }
    /// Needs the user to sign in again.
    pub fn needs_reauth(&self) -> bool {
        matches!(self, SharingError::InvalidUser)
    }
    pub fn user_message(&self) -> &'static str {
        match self {
            SharingError::UsageLimitExceeded => "ChatGPT plan limit reached. Check ChatGPT Settings > Usage.",
            SharingError::UserNotEligible => "Your ChatGPT plan/workspace can't be used by this app.",
            SharingError::UnsupportedCapability(_) => "This request used a feature the ChatGPT plan route doesn't support.",
            SharingError::RouteNotSupported => "This endpoint isn't available with ChatGPT sign-in.",
            SharingError::InvalidUser => "ChatGPT sign-in expired. Please sign in again.",
            SharingError::Unavailable => "ChatGPT is temporarily unavailable. Try again shortly.",
            SharingError::ScopeNotAuthorized => "ChatGPT plan usage isn't enabled for this app.",
            SharingError::Other { .. } => "The model request failed.",
        }
    }
}

pub fn classify_error(status: u16, body: &str) -> SharingError {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let code = v.pointer("/error/code").and_then(|c| c.as_str()).map(String::from);
    let param = v.pointer("/error/param").and_then(|c| c.as_str()).map(String::from);
    match code.as_deref() {
        Some("subscription_sharing_usage_limit_exceeded") | Some("subscription_sharing_workplace_individual_usage_limit_exceeded") => SharingError::UsageLimitExceeded,
        Some("subscription_sharing_user_not_eligible") => SharingError::UserNotEligible,
        Some("subscription_sharing_unsupported_capability") => SharingError::UnsupportedCapability(param),
        Some("subscription_sharing_route_not_supported") => SharingError::RouteNotSupported,
        Some("subscription_sharing_invalid_user") => SharingError::InvalidUser,
        Some("subscription_sharing_usage_unavailable") | Some("subscription_sharing_user_unavailable") => SharingError::Unavailable,
        Some("chatpass_v2_scope_not_authorized") | Some("chatpass_v2_invalid_authorization_context") => SharingError::ScopeNotAuthorized,
        _ if status == 503 => SharingError::Unavailable,
        _ if status == 401 => SharingError::InvalidUser,
        _ => SharingError::Other { status, code },
    }
}

#[derive(Debug, Clone, Default)]
pub struct StreamResult {
    pub text: String,
    pub completed: bool,
    pub tool_calls: Vec<Value>,
}

#[derive(Debug)]
pub enum StreamError {
    Auth(AuthError),
    Sharing(SharingError),
    Failed(String),
    /// Stream ended without `response.completed`.
    Incomplete,
}

/// POST to `{base}/responses` and read the SSE stream through the terminal event.
/// `on_delta` receives text deltas as they arrive. Success only if `response.completed` is seen.
pub fn stream_response(
    http: &Http,
    base_url: &str,
    headers: &[(&str, &str)],
    body: Value,
    on_delta: &mut dyn FnMut(&str),
) -> std::result::Result<StreamResult, StreamError> {
    let body = sanitize_request(body);
    let url = format!("{}/responses", base_url.trim_end_matches('/'));
    let rd = match http.open_stream(&url, headers, &body).map_err(StreamError::Auth)? {
        Ok(r) => r,
        Err(resp) => return Err(StreamError::Sharing(classify_error(resp.status, &truncate(&resp.body, 2000)))),
    };
    let mut out = StreamResult::default();
    for line in BufReader::new(rd).lines() {
        let line = line.map_err(|e| StreamError::Auth(AuthError::Network(e.to_string())))?;
        let Some(data) = line.strip_prefix("data:") else { continue };
        let data = data.trim();
        if data == "[DONE]" || data.is_empty() {
            continue;
        }
        let Ok(ev) = serde_json::from_str::<Value>(data) else { continue };
        match ev.get("type").and_then(|t| t.as_str()) {
            Some("response.output_text.delta") => {
                if let Some(d) = ev.get("delta").and_then(|d| d.as_str()) {
                    out.text.push_str(d);
                    on_delta(d);
                }
            }
            Some("response.output_item.done") => {
                if let Some(it) = ev.get("item") {
                    if it.get("type").and_then(|t| t.as_str()) == Some("function_call") {
                        out.tool_calls.push(it.clone());
                    }
                }
            }
            Some("response.completed") => {
                out.completed = true;
                break;
            }
            Some("response.failed") | Some("error") => {
                let b = ev.pointer("/response/error").map(|e| json!({ "error": e })).unwrap_or(ev.clone());
                let c = classify_error(0, &b.to_string());
                return Err(match c {
                    SharingError::Other { .. } => StreamError::Failed(truncate(&b.to_string(), 300)),
                    c => StreamError::Sharing(c),
                });
            }
            Some("response.incomplete") => return Err(StreamError::Failed("response incomplete".into())),
            _ => {}
        }
    }
    if out.completed { Ok(out) } else { Err(StreamError::Incomplete) }
}

