//! MCP client-side sampling: a server asks the client to run an LLM completion (`sampling/createMessage`).
//! This lets a third-party server spend the user's model budget, so it is gated:
//! - only servers the host listed in `allowed` (user setting; a server's own config can never enable it);
//! - every request needs the user's approval through the `Approver` (default policy: always ask);
//! - text content only; size, token and rate caps; `includeContext` is ignored (no context is ever attached);
//! - the model call goes through the host's `SamplingModel` (no credentials ever reach the server).
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// JSON-RPC error code the MCP spec suggests for a user-rejected sampling request.
pub const USER_REJECTED: i64 = -1;
pub const INVALID_PARAMS: i64 = -32602;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const RATE_LIMITED: i64 = -32000;

#[derive(Debug, Clone, PartialEq)]
pub struct SamplingRequest { pub server: String, pub system_prompt: Option<String>, pub messages: Vec<(String, String)>, pub max_tokens: u32, pub temperature: Option<f64>, pub stop_sequences: Vec<String>, pub model_hints: Vec<String> }
#[derive(Debug, Clone, PartialEq)]
pub struct SamplingResponse { pub text: String, pub model: String, pub stop_reason: String }

/// Host-provided completion (uses the user's configured model; never exposes credentials).
pub trait SamplingModel: Send + Sync { fn sample(&self, req: &SamplingRequest) -> Result<SamplingResponse, String>; }
/// Asks the user. `summary` is a short preview of what the server wants to run.
pub trait Approver: Send + Sync { fn approve(&self, server: &str, summary: &str) -> bool; }

#[derive(Debug, Clone)]
pub struct Policy { pub max_tokens_cap: u32, pub max_messages: usize, pub max_chars: usize, pub max_per_minute: usize, pub require_approval: bool }
impl Default for Policy { fn default() -> Self { Policy { max_tokens_cap: 4096, max_messages: 50, max_chars: 200_000, max_per_minute: 6, require_approval: true } } }

pub struct SamplingGate {
    allowed: Mutex<HashSet<String>>,
    policy: Policy,
    model: Arc<dyn SamplingModel>,
    approver: Arc<dyn Approver>,
    recent: Mutex<HashMap<String, VecDeque<Instant>>>,
}

type Rpc<T> = Result<T, (i64, String)>;
fn bad<T>(m: &str) -> Rpc<T> { Err((INVALID_PARAMS, m.to_string())) }

impl SamplingGate {
    pub fn new(allowed: impl IntoIterator<Item = String>, policy: Policy, model: Arc<dyn SamplingModel>, approver: Arc<dyn Approver>) -> Self {
        SamplingGate { allowed: Mutex::new(allowed.into_iter().collect()), policy, model, approver, recent: Default::default() }
    }
    pub fn allows(&self, server: &str) -> bool { crate::lock_recover(&self.allowed).contains(server) }
    pub fn set_allowed(&self, servers: impl IntoIterator<Item = String>) { *crate::lock_recover(&self.allowed) = servers.into_iter().collect(); }

    fn rate_ok(&self, server: &str) -> bool {
        let mut m = crate::lock_recover(&self.recent);
        let q = m.entry(server.to_string()).or_default();
        let now = Instant::now();
        while q.front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60)) { q.pop_front(); }
        if q.len() >= self.policy.max_per_minute { return false }
        q.push_back(now);
        true
    }

    pub fn parse(&self, server: &str, p: &Value) -> Rpc<SamplingRequest> {
        let msgs = p.get("messages").and_then(|m| m.as_array()).ok_or((INVALID_PARAMS, "messages is required".to_string()))?;
        if msgs.is_empty() || msgs.len() > self.policy.max_messages { return bad("messages: wrong number of messages") }
        let mut total = 0usize;
        let mut messages = vec![];
        for m in msgs {
            let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("");
            if role != "user" && role != "assistant" { return bad("message role must be user or assistant") }
            let c = m.get("content").ok_or((INVALID_PARAMS, "message content is required".to_string()))?;
            if c.get("type").and_then(|t| t.as_str()) != Some("text") { return bad("only text content is supported") }
            let text = c.get("text").and_then(|t| t.as_str()).ok_or((INVALID_PARAMS, "text content is required".to_string()))?;
            total += text.chars().count();
            messages.push((role.to_string(), text.to_string()));
        }
        let system = p.get("systemPrompt").and_then(|s| s.as_str()).map(String::from);
        total += system.as_deref().map(|s| s.chars().count()).unwrap_or(0);
        if total > self.policy.max_chars { return bad("request is too large") }
        let mt = p.get("maxTokens").and_then(|n| n.as_u64()).filter(|n| *n > 0).ok_or((INVALID_PARAMS, "maxTokens is required".to_string()))?;
        let hints = p.pointer("/modelPreferences/hints").and_then(|h| h.as_array()).into_iter().flatten().filter_map(|h| h.get("name").and_then(|n| n.as_str()).map(String::from)).take(5).collect();
        Ok(SamplingRequest {
            server: server.to_string(), system_prompt: system, messages,
            max_tokens: mt.min(self.policy.max_tokens_cap as u64) as u32,
            temperature: p.get("temperature").and_then(|t| t.as_f64()).map(|t| t.clamp(0.0, 2.0)),
            stop_sequences: p.get("stopSequences").and_then(|s| s.as_array()).into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).take(8).collect(),
            model_hints: hints,
        })
    }

    /// Entry point for the transport's server-request handler.
    pub fn handle(&self, server: &str, method: &str, params: &Value) -> Rpc<Value> {
        if method != "sampling/createMessage" { return Err((METHOD_NOT_FOUND, format!("method not found: {method}"))) }
        if !self.allows(server) { return Err((USER_REJECTED, "sampling is not enabled for this server".into())) }
        let req = self.parse(server, params)?;
        if !self.rate_ok(server) { return Err((RATE_LIMITED, "sampling rate limit exceeded".into())) }
        if self.policy.require_approval {
            let preview: String = req.messages.last().map(|(_, t)| t.chars().take(300).collect()).unwrap_or_default();
            let summary = format!("{} message(s), up to {} tokens. Last message: {}", req.messages.len(), req.max_tokens, preview);
            if !self.approver.approve(server, &summary) { return Err((USER_REJECTED, "User rejected sampling request".into())) }
        }
        let r = self.model.sample(&req).map_err(|e| (-32603, format!("sampling failed: {e}")))?;
        Ok(json!({"role": "assistant", "content": {"type": "text", "text": r.text}, "model": r.model, "stopReason": r.stop_reason}))
    }
}
