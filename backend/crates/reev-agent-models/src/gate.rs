//! Provider "gate" responses: a provider refusing the CLIENT (not the request or the account). Examples: OpenCode's
//! `FreeTierError` (free models are only for the official OpenCode client), an edge challenge page from Cloudflare,
//! a "use the official app" refusal, a protocol the model does not serve, a free-usage cap.
//!
//! The client never answers a gate by changing its identity. It classifies the response, stops (no retry burst), returns
//! a clear message, and lets the health layer take the provider out of rotation so the next provider in the user's
//! order is used. For a moved endpoint (documented alternate base URL) it retries once on the documented URL.
use crate::types::ApiType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Free tier is restricted to the vendor's own client (OpenCode `FreeTierError`).
    FreeTier,
    /// The vendor asks for its official app / reports unusual activity.
    OfficialClientOnly,
    /// A bot-protection challenge page instead of an API answer.
    EdgeChallenge,
    /// The model is not served on this wire protocol (OpenCode `ModelProtocolUnsupported`).
    ProtocolUnsupported,
    /// Free usage cap reached (OpenCode `FreeUsageLimitError`).
    FreeUsageLimit,
}
impl Gate {
    pub fn code(self) -> &'static str {
        match self { Self::FreeTier => "free-tier", Self::OfficialClientOnly => "official-client-only", Self::EdgeChallenge => "edge-challenge",
                     Self::ProtocolUnsupported => "protocol-unsupported", Self::FreeUsageLimit => "free-usage-limit" }
    }
    pub fn from_code(c: &str) -> Option<Self> {
        [Self::FreeTier, Self::OfficialClientOnly, Self::EdgeChallenge, Self::ProtocolUnsupported, Self::FreeUsageLimit].into_iter().find(|g| g.code() == c)
    }
    /// How long the health layer should keep the provider out of rotation, in ms.
    pub fn cooldown_ms(self) -> i64 {
        match self { Self::FreeTier | Self::OfficialClientOnly => 3_600_000, Self::EdgeChallenge => 900_000, Self::FreeUsageLimit => 1_800_000, Self::ProtocolUnsupported => 600_000 }
    }
    /// User-facing text.
    pub fn explain(self) -> &'static str {
        match self {
            Self::FreeTier => "this provider only serves its free models to its own official app. Use a paid model with your own API key, or switch provider.",
            Self::OfficialClientOnly => "the provider refused this client and asked for its official app. Switching to another provider; try again later or use an API key.",
            Self::EdgeChallenge => "the provider's bot protection answered with a challenge page instead of the API. Switching to another provider; this clears on its own after a while.",
            Self::ProtocolUnsupported => "this model is not available over this API format. Pick the protocol the model supports or another model.",
            Self::FreeUsageLimit => "the free usage limit for this provider is used up. Switching to another provider; add credits or use your own key to continue.",
        }
    }
}

/// Classify a failed HTTP answer. `None` means "an ordinary error": existing retry / auth handling applies.
pub fn classify(status: u16, body: &str) -> Option<Gate> {
    let head: String = body.chars().take(2000).collect::<String>().to_lowercase();
    let compact: String = head.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if compact.contains("freetiererror") { return Some(Gate::FreeTier); }
    if compact.contains("modelprotocolunsupported") { return Some(Gate::ProtocolUnsupported); }
    if compact.contains("freeusagelimiterror") || compact.contains("freeusagelimit") { return Some(Gate::FreeUsageLimit); }
    let html = head.contains("<html") || head.contains("<!doctype html");
    if matches!(status, 403 | 429 | 503) && (head.contains("just a moment") || head.contains("cf-mitigated") || head.contains("attention required")
        || (html && (head.contains("cloudflare") || head.contains("captcha") || head.contains("challenge")))) { return Some(Gate::EdgeChallenge); }
    if matches!(status, 400 | 401 | 403 | 429)
        && (head.contains("official app") || head.contains("official client") || head.contains("use the official") || head.contains("unusual activity") || head.contains("unusual traffic"))
    { return Some(Gate::OfficialClientOnly); }
    None
}

/// Tagged error text: `[gate:<code>] <clear message> (<provider detail>)`. The tag is what the health layer keys on.
pub fn tag(g: Gate, detail: &str) -> String {
    let d: String = detail.chars().take(160).collect();
    format!("[gate:{}] {} ({})", g.code(), g.explain(), d.trim())
}
/// `Some(code)` when a message carries the tag.
pub fn tag_code(message: &str) -> Option<&str> {
    let i = message.find("[gate:")? + 6;
    let rest = &message[i..];
    rest.find(']').map(|j| &rest[..j])
}

/// Documented alternate base URL for a vendor whose old base moved. OpenCode Zen: `/zen/v1` -> `/inference/openai/v1`
/// (chat and responses) or `/inference/anthropic` (messages), per https://opencode.ai/docs/zen/ .
pub fn alternate_base(base: &str, api: ApiType) -> Option<String> {
    let b = base.trim_end_matches('/');
    let rest = b.strip_prefix("https://opencode.ai/zen/v1").or_else(|| b.strip_prefix("https://opencode.ai/zen"))?;
    if !rest.is_empty() && rest != "/v1" { return None; } // Go (`/zen/go/...`) and anything else: no documented mapping
    Some(match api {
        ApiType::AnthropicMessages => "https://opencode.ai/inference/anthropic".into(),
        _ => "https://opencode.ai/inference/openai/v1".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn classifies_gates_and_leaves_ordinary_errors() {
        assert_eq!(classify(403, r#"{"type":"error","error":{"type":"FreeTierError","message":"x"}}"#), Some(Gate::FreeTier));
        assert_eq!(classify(400, r#"{"error":{"type":"ModelProtocolUnsupported"}}"#), Some(Gate::ProtocolUnsupported));
        assert_eq!(classify(429, r#"{"error":{"type":"FreeUsageLimitError"}}"#), Some(Gate::FreeUsageLimit));
        assert_eq!(classify(403, "<!DOCTYPE html><html><title>Just a moment...</title>"), Some(Gate::EdgeChallenge));
        assert_eq!(classify(403, "Please use the official app, we noticed unusual activity"), Some(Gate::OfficialClientOnly));
        assert_eq!(classify(401, r#"{"error":{"message":"Invalid API key"}}"#), None);
        assert_eq!(classify(429, r#"{"error":{"message":"rate limit, slow down"}}"#), None);
        assert_eq!(classify(500, "internal error"), None);
        assert_eq!(classify(403, "<html>forbidden by nginx</html>"), None);
    }
    #[test]
    fn tag_roundtrip() {
        let t = tag(Gate::FreeTier, "403 FreeTierError");
        assert_eq!(tag_code(&t), Some("free-tier"));
        assert!(t.contains("own API key") && tag_code("plain error").is_none());
    }
    #[test]
    fn alternate_base_only_for_documented_zen() {
        assert_eq!(alternate_base("https://opencode.ai/zen/v1", ApiType::OpenAiChat).as_deref(), Some("https://opencode.ai/inference/openai/v1"));
        assert_eq!(alternate_base("https://opencode.ai/zen/v1/", ApiType::AnthropicMessages).as_deref(), Some("https://opencode.ai/inference/anthropic"));
        assert!(alternate_base("https://opencode.ai/zen/go/v1", ApiType::OpenAiChat).is_none());
        assert!(alternate_base("https://api.openai.com/v1", ApiType::OpenAiChat).is_none());
    }
}
