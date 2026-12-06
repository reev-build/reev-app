//! Public types the agent-core track programs against.
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiType {
    AnthropicMessages,
    OpenAiChat,
    OpenAiResponses,
    /// Gemini Live (WebSocket BidiGenerateContent), used as a text chat model. See `live.rs`.
    GoogleLive,
}
impl ApiType {
    /// Every variant, so a test can pin the string set rather than trusting that the two matches
    /// (`parse`, `as_str`) were edited together.
    pub const ALL: [ApiType; 4] = [ApiType::AnthropicMessages, ApiType::OpenAiChat, ApiType::OpenAiResponses, ApiType::GoogleLive];
    /// Provider-config strings (`api.type`).
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "anthropic-messages" => Some(Self::AnthropicMessages),
            "openai-chat-completions" => Some(Self::OpenAiChat),
            "openai-responses" => Some(Self::OpenAiResponses),
            "google-liveapi" => Some(Self::GoogleLive),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AnthropicMessages => "anthropic-messages",
            Self::OpenAiChat => "openai-chat-completions",
            Self::OpenAiResponses => "openai-responses",
            Self::GoogleLive => "google-liveapi",
        }
    }
}

/// Everything needed to talk to one model on one provider.
#[derive(Debug, Clone)]
pub struct ModelEndpoint {
    pub api_type: ApiType,
    pub base_url: String,
    pub model_id: String,
    /// Extra static headers from provider config (`api.headers`).
    pub headers: Vec<(String, String)>,
}

/// One model turn. Messages use the Anthropic content-block shape that `reev_context` produces:
/// How the model may use the tools in the request. `None` keeps the tool list in the prompt (byte-identical prefix,
/// so a compaction / summary call still hits the cache) while forbidding tool calls.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ToolChoice { #[default] Auto, None, Required, Tool(String) }
impl ToolChoice {
    /// Parse `"auto" | "none" | "required" | "any" | {"tool":"name"}` (as carried in `modelSelection.options.toolChoice`).
    pub fn from_value(v: &Value) -> Option<Self> {
        match v {
            Value::String(s) => match s.as_str() { "auto" => Some(Self::Auto), "none" => Some(Self::None), "required" | "any" => Some(Self::Required), _ => None },
            Value::Object(o) => o.get("tool").and_then(|t| t.as_str()).map(|n| Self::Tool(n.into())),
            _ => None,
        }
    }
}

/// One model turn. Messages use the Anthropic content-block shape that `reev_context` produces:
/// `{role, content: string | [{type:text|image|tool_use|tool_result|thinking, ..}]}`.
#[derive(Debug, Clone)]
pub struct TurnRequest {
    pub system: String,
    pub tools: Vec<Value>,
    pub messages: Vec<Value>,
    /// Volatile trailing state (kept out of the cacheable prefix).
    pub dynamic_state: String,
    /// The level to send. Empty means the model has no level, and no adapter writes an effort field
    /// for it (`resolve_reasoning_level` returns None for a model that declares no levels).
    pub reasoning_level: String,
    pub max_output_tokens: u64,
    pub cache: bool,
    pub tool_choice: ToolChoice,
}
impl TurnRequest {
    pub fn new(system: &str, messages: Vec<Value>) -> Self {
        Self { system: system.into(), tools: vec![], messages, dynamic_state: String::new(), reasoning_level: "enabled".into(), max_output_tokens: 32000, cache: true, tool_choice: ToolChoice::Auto }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Uncached input tokens.
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_creation_tokens: u64,
}
impl Usage {
    /// Prompt size as the provider saw it (feeds `reev_context::context_usage`).
    pub fn prompt_total(&self) -> u64 {
        self.input_tokens + self.cache_read_tokens + self.cache_creation_tokens
    }
    pub fn to_json(&self) -> Value {
        json!({"inputTokens": self.input_tokens, "outputTokens": self.output_tokens,
               "cacheReadTokens": self.cache_read_tokens, "cacheCreationTokens": self.cache_creation_tokens})
    }
    pub(crate) fn merge_max(&mut self, o: Usage) {
        self.input_tokens = self.input_tokens.max(o.input_tokens);
        self.output_tokens = self.output_tokens.max(o.output_tokens);
        self.cache_read_tokens = self.cache_read_tokens.max(o.cache_read_tokens);
        self.cache_creation_tokens = self.cache_creation_tokens.max(o.cache_creation_tokens);
    }
    /// Sum of two requests that together produced one logical turn (a truncated call plus its
    /// continuation). merge_max is for one request's cumulative reports; this is across requests.
    pub(crate) fn add_assign(&mut self, o: &Usage) {
        self.input_tokens = self.input_tokens.saturating_add(o.input_tokens);
        self.output_tokens = self.output_tokens.saturating_add(o.output_tokens);
        self.cache_read_tokens = self.cache_read_tokens.saturating_add(o.cache_read_tokens);
        self.cache_creation_tokens = self.cache_creation_tokens.saturating_add(o.cache_creation_tokens);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    EndTurn,
    ToolUse,
    MaxTokens,
    /// Content filter / refusal.
    Refusal,
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    TextDelta(String),
    ThinkingDelta(String),
    /// The provider's signature for the thinking block that just streamed (Anthropic `signature_delta`). Echoed back
    /// verbatim in history: a signature we regenerate is not the one the provider gave us, and the next turn fails.
    ThinkingSignature(String),
    ToolCallStart { id: String, name: String },
    ToolCallArgsDelta { id: String, json_fragment: String },
    ToolCallDone { id: String, name: String, input: Value },
    Usage(Usage),
    /// A retry is about to be slept; no content from the failed attempt was delivered. `status` and
    /// `retry_after` are what the failure kept: absent means the error did not retain them (a 429 keeps the
    /// hint but not the code), never zero. `max_attempts` is the policy's total budget (attempts, not
    /// retries): it rides here because this is the only place that knows it, and the line the client draws
    /// says "attempt of max" - a denominator the renderer cannot invent.
    Retrying { attempt: u32, delay: Duration, reason: String, status: Option<u16>, retry_after: Option<Duration>, max_attempts: u32 },
    /// A read outlived the transport's read timeout for this request. Emitted before the failure is
    /// returned, so the wait has an explanation on its way out; `idle_ms` is measured on this client's
    /// clock from the last byte it received, `timeout_ms` is the value the transport stated for this URL.
    Stalled { idle_ms: u64, timeout_ms: u64 },
}

/// Completed assistant turn. `content` is Anthropic-shaped blocks, ready to append to history.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnResult {
    pub content: Vec<Value>,
    pub stop_reason: StopReason,
    pub usage: Usage,
}
impl TurnResult {
    pub fn text(&self) -> String {
        self.content.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("")
    }
    pub fn tool_calls(&self) -> Vec<&Value> {
        self.content.iter().filter(|b| b["type"] == "tool_use").collect()
    }
    pub fn as_message(&self) -> Value {
        json!({"role": "assistant", "content": self.content})
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ModelError {
    #[error("authentication failed ({status}): {message}")]
    Auth { status: u16, message: String },
    #[error("rate limited: {message}")]
    RateLimited { message: String, retry_after: Option<Duration> },
    #[error("context window exceeded: {0}")]
    ContextOverflow(String),
    #[error("provider overloaded/unavailable ({status}): {message}")]
    Unavailable { status: u16, message: String, retry_after: Option<Duration> },
    #[error("bad request ({status}): {message}")]
    BadRequest { status: u16, message: String },
    /// The provider refused the client itself (see `gate`). Not retryable; the health layer rotates the provider out.
    #[error("{message}")]
    Gate { code: String, message: String },
    #[error("network error: {0}")]
    Network(String),
    #[error("stream error: {0}")]
    Stream(String),
    #[error("request cancelled")]
    Cancelled,
    #[error("configuration error: {0}")]
    Config(String),
    /// A model option failed validation before anything was sent (reference codes `reasoning-level-missing` /
    /// `reasoning-level-not-supported`). Not retryable, and not a provider failure: the health layer must not rotate.
    #[error("{message}")]
    InvalidOption { code: &'static str, message: String },
    /// A 401/403 could not be renewed because the refresh endpoint was never reached. Not an entitlement failure:
    /// the account is still signed in, so this must not take the unauthorized path, and the message says which of
    /// the two happened.
    #[error("could not renew the sign-in ({message}); the account is still signed in")]
    RenewalUnreachable { message: String },
}
impl ModelError {
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::RateLimited { .. } | Self::Unavailable { .. } | Self::Network(_) | Self::Stream(_))
    }
    /// The HTTP status the provider answered with, when the error kept it. A 429 does not: `classify_http`
    /// maps it to `RateLimited`, which carries the hint but not the code, so `None` here means "the code was
    /// not retained", never "there was no code".
    pub fn http_status(&self) -> Option<u16> {
        match self {
            Self::Auth { status, .. } | Self::Unavailable { status, .. } | Self::BadRequest { status, .. } => Some(*status),
            _ => None,
        }
    }
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::RateLimited { retry_after, .. } | Self::Unavailable { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
    /// Stable code for RPC error mapping.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Auth { .. } => "auth",
            Self::RateLimited { .. } => "rate_limited",
            Self::ContextOverflow(_) => "context_overflow",
            Self::Unavailable { .. } => "unavailable",
            Self::BadRequest { status: 402, .. } => "billing",
            Self::BadRequest { status: 404, .. } => "model_not_found",
            Self::BadRequest { .. } => "bad_request",
            Self::Gate { .. } => "gate",
            Self::Network(_) => "network",
            Self::Stream(_) => "stream",
            Self::Cancelled => "cancelled",
            Self::Config(_) => "config",
            Self::InvalidOption { code, .. } => code,
            Self::RenewalUnreachable { .. } => "auth_renewal",
        }
    }
}

/// Cheap cloneable cancellation flag (session/cancel, app backgrounded).
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);
impl CancelToken {
    pub fn from_flag(f: Arc<AtomicBool>) -> Self { Self(f) }
    pub fn new() -> Self { Self::default() }
    pub fn cancel(&self) { self.0.store(true, Ordering::SeqCst) }
    pub fn is_cancelled(&self) -> bool { self.0.load(Ordering::SeqCst) }
}

/// The trait the agent-core track calls. Blocking; run it on a worker thread. `sink` receives events
/// in order as they stream.
pub trait ModelProvider: Send + Sync {
    fn stream_turn(&self, req: &TurnRequest, cancel: &CancelToken, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError>;
    /// Provider-effective facts (context window etc.) for the composer / compaction.
    fn model_info(&self) -> ModelInfo;
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelInfo {
    pub model_id: String,
    pub api_type: ApiType,
    pub context_window: u64,
    pub max_output_tokens: Option<u64>,
    pub supports_tool_call: bool,
    pub supports_image: bool,
    /// `inputFormat.supportsPdf` / `supportsVideo` as declared by the rule; `None` = not declared = unsupported.
    pub supports_pdf: Option<bool>,
    pub supports_video: Option<bool>,
    pub reasoning_levels: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_request_codes_map_402_to_billing_and_404_to_model_not_found() {
        let e = |status| ModelError::BadRequest { status, message: "m".into() };
        assert_eq!(e(402).code(), "billing");
        assert_eq!(e(404).code(), "model_not_found");
        assert_eq!(e(400).code(), "bad_request");
        assert_eq!(e(422).code(), "bad_request");
        // both permanent kinds are non-retryable, matching PERMANENT_ERROR_KINDS on the core side
        assert!(!e(402).is_retryable() && !e(404).is_retryable());
    }
}

#[cfg(test)]
mod api_type_strings {
    use super::ApiType;
    use std::collections::BTreeSet;

    /// `parse(as_str(x)) == x` for every variant, and no two variants share a string: the enum is
    /// compiler-checked but the strings are not, so a variant could otherwise lose its wire name with
    /// every test still green.
    #[test]
    fn every_variant_round_trips_through_its_config_string() {
        for v in ApiType::ALL {
            assert_eq!(ApiType::parse(v.as_str()), Some(v), "{} does not parse back to itself", v.as_str());
        }
        let unique: BTreeSet<&str> = ApiType::ALL.iter().map(|v| v.as_str()).collect();
        assert_eq!(unique.len(), ApiType::ALL.len(), "two variants share a config string: {:?}", ApiType::ALL.iter().map(|v| v.as_str()).collect::<Vec<_>>());
    }
}
