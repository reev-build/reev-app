//! Anthropic Messages wire format (also used by Z.AI / BigModel `.../api/anthropic` and other compatible gateways).
use crate::decode::*;
use crate::sse::SseEvent;
use crate::types::*;
use serde_json::{json, Value};

pub const ANTHROPIC_VERSION: &str = "2023-06-01";

/// `{base}/v1/messages` unless the base already carries a version segment or the full path.
pub fn messages_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/messages") { return b.to_string(); }
    let last = b.rsplit('/').next().unwrap_or("");
    let versioned = last.len() >= 2 && last.starts_with('v') && last[1..].chars().all(|c| c.is_ascii_digit());
    if versioned { format!("{b}/messages") } else { format!("{b}/v1/messages") }
}

/// Body before option maps: `reev_context::build_request` (slim tools, cache breakpoints, trailing state),
/// then Anthropic fix-ups: message-level `cache_control` moves into the last content block.
pub fn build_body(model: &str, req: &TurnRequest) -> Value {
    let mut body = crate::base_request(req, req.cache);
    if let Some(msgs) = body["messages"].as_array_mut() {
        for m in msgs.iter_mut() {
            // Always block form: a message that carried the cache breakpoint on one call (blocks) and not on the next
            // (plain string) would change bytes of an otherwise identical prefix. Empty strings stay (empty text blocks are rejected).
            if let Some(s) = m["content"].as_str().filter(|s| !s.is_empty()).map(String::from) {
                m["content"] = json!([{"type":"text","text":s}]);
            }
            let Some(cc) = m.as_object_mut().and_then(|o| o.remove("cache_control")) else { continue };
            if let Some(s) = m["content"].as_str().map(String::from) {
                m["content"] = json!([{"type":"text","text":s}]);
            }
            if let Some(last) = m["content"].as_array_mut().and_then(|a| a.last_mut()) {
                if let Some(o) = last.as_object_mut() { o.insert("cache_control".into(), cc); }
            }
        }
        // empty tool-less arrays are rejected by some gateways
    }
    if body["tools"].as_array().is_some_and(|a| a.is_empty()) {
        body.as_object_mut().unwrap().remove("tools");
    }
    if body.get("tools").is_some() {
        match &req.tool_choice {
            ToolChoice::Auto => {}
            ToolChoice::None => body["tool_choice"] = json!({"type":"none"}),
            ToolChoice::Required => body["tool_choice"] = json!({"type":"any"}),
            ToolChoice::Tool(n) => body["tool_choice"] = json!({"type":"tool","name":n}),
        }
    }
    let o = body.as_object_mut().unwrap();
    o.insert("model".into(), json!(model));
    o.insert("stream".into(), json!(true));
    body
}

/// Drop signed thinking blocks from a body that does not declare thinking.
///
/// The level decides whether a signed block may travel, and the level is written by the option maps - which run after
/// this module's body builder, so the check cannot live in `build_body` (it would always see no `thinking` and strip
/// every block). Called from the client once the maps have run.
///
/// History is not touched: the signature stays on the part and goes back out unchanged the moment thinking returns.
pub fn strip_thinking_unless_declared(body: &mut Value) {
    let declared = body.get("thinking").is_some_and(|t| t["type"].as_str() != Some("disabled"));
    if declared { return; }
    if let Some(msgs) = body["messages"].as_array_mut() {
        for m in msgs.iter_mut() {
            if let Some(blocks) = m["content"].as_array_mut() {
                blocks.retain(|b| !matches!(b["type"].as_str(), Some("thinking" | "redacted_thinking")));
            }
        }
        msgs.retain(|m| !m["content"].as_array().is_some_and(|a| a.is_empty()));
    }
}

pub struct AnthropicDecoder {
    a: Assembler,
    /// Anthropic block index -> assembler block index.
    map: Vec<(u64, usize)>,
    done: bool,
    /// Open tool call at a max_tokens stop, snapshotted in finish() before the assembler is taken.
    trunc: Option<(String, String, String)>,
}
impl AnthropicDecoder {
    pub fn new() -> Self { Self { a: Assembler::default(), map: vec![], done: false, trunc: None } }
    fn idx(&self, i: u64) -> Option<usize> { self.map.iter().find(|(k, _)| *k == i).map(|x| x.1) }
}
impl Default for AnthropicDecoder { fn default() -> Self { Self::new() } }

fn usage_of(u: &Value) -> Usage {
    let g = |k: &str| u[k].as_u64().unwrap_or(0);
    Usage { input_tokens: g("input_tokens"), output_tokens: g("output_tokens"), cache_read_tokens: g("cache_read_input_tokens"), cache_creation_tokens: g("cache_creation_input_tokens") }
}

impl Decoder for AnthropicDecoder {
    fn feed(&mut self, ev: &SseEvent, sink: &mut dyn FnMut(StreamEvent)) -> Result<bool, ModelError> {
        if ev.data.trim().is_empty() || ev.data.trim() == "[DONE]" { return Ok(self.done); }
        let v: Value = serde_json::from_str(&ev.data).map_err(|e| ModelError::Stream(format!("bad SSE json: {e}")))?;
        let ty = v["type"].as_str().or(ev.event.as_deref()).unwrap_or("");
        match ty {
            "message_start" => {
                let u = usage_of(&v["message"]["usage"]);
                self.a.usage.merge_max(u);
                sink(StreamEvent::Usage(self.a.usage));
            }
            "content_block_start" => {
                let i = v["index"].as_u64().unwrap_or(0);
                let cb = &v["content_block"];
                match cb["type"].as_str().unwrap_or("") {
                    "text" => {
                        self.a.blocks.push(Block::Text(String::new()));
                        self.map.push((i, self.a.blocks.len() - 1));
                        self.a.text(cb["text"].as_str().unwrap_or(""), sink);
                    }
                    "thinking" => {
                        self.a.blocks.push(Block::Thinking { text: String::new(), signature: String::new() });
                        self.map.push((i, self.a.blocks.len() - 1));
                        self.a.thinking(cb["thinking"].as_str().unwrap_or(""), sink);
                    }
                    "redacted_thinking" => {
                        self.a.blocks.push(Block::Redacted(cb["data"].as_str().unwrap_or("").into()));
                        self.map.push((i, self.a.blocks.len() - 1));
                    }
                    "tool_use" | "server_tool_use" => {
                        let k = self.a.tool_start(cb["id"].as_str().unwrap_or(""), cb["name"].as_str().unwrap_or(""), sink);
                        self.map.push((i, k));
                        // some gateways ship full input in the start block
                        if let Some(o) = cb["input"].as_object().filter(|o| !o.is_empty()) {
                            self.a.tool_args(k, &Value::Object(o.clone()).to_string(), sink);
                        }
                    }
                    _ => {}
                }
            }
            "content_block_delta" => {
                let i = v["index"].as_u64().unwrap_or(0);
                let d = &v["delta"];
                // A delta with no start block used to be dropped (return Ok(false)): the text vanished and the turn
                // looked empty. Gateways do ship the first delta without a start, so open the block lazily instead.
                let k = match self.idx(i) {
                    Some(k) => k,
                    None => {
                        match d["type"].as_str().unwrap_or("") {
                            "text_delta" => self.a.blocks.push(Block::Text(String::new())),
                            "thinking_delta" => self.a.blocks.push(Block::Thinking { text: String::new(), signature: String::new() }),
                            _ => return Ok(false),
                        }
                        self.map.push((i, self.a.blocks.len() - 1));
                        self.a.blocks.len() - 1
                    }
                };
                match d["type"].as_str().unwrap_or("") {
                    // Through the assembler, not straight into the block: a continuation of a cut
                    // stream has to match what was already shown before it delivers anything.
                    "text_delta" => self.a.text_into(k, d["text"].as_str().unwrap_or(""), sink),
                    "thinking_delta" => self.a.thinking_into(k, d["thinking"].as_str().unwrap_or(""), sink),
                    "signature_delta" => {
                        let sig = d["signature"].as_str().unwrap_or("");
                        if let Block::Thinking { signature, .. } = &mut self.a.blocks[k] { signature.push_str(sig); }
                        if !sig.is_empty() { sink(StreamEvent::ThinkingSignature(sig.into())); }
                    }
                    "input_json_delta" => self.a.tool_args(k, d["partial_json"].as_str().unwrap_or(""), sink),
                    _ => {}
                }
            }
            "content_block_stop" => {
                if let Some(k) = self.idx(v["index"].as_u64().unwrap_or(0)) { self.a.tool_done(k, sink); }
            }
            "message_delta" => {
                if let Some(r) = v["delta"]["stop_reason"].as_str() {
                    self.a.stop = Some(match r {
                        "end_turn" | "stop_sequence" => StopReason::EndTurn,
                        // pause_turn is not a finish: the server paused a long-running turn and expects the
                        // conversation back to continue it. There is no continue path in the engine yet, so
                        // it must not be reported as a clean end either.
                        "pause_turn" => StopReason::Other("pause_turn".into()),
                        "tool_use" => StopReason::ToolUse,
                        "max_tokens" | "model_context_window_exceeded" => StopReason::MaxTokens,
                        "refusal" => StopReason::Refusal,
                        o => StopReason::Other(o.into()),
                    });
                }
                self.a.usage.merge_max(usage_of(&v["usage"]));
                sink(StreamEvent::Usage(self.a.usage));
            }
            "message_stop" => { self.done = true; }
            "error" => {
                let msg = v["error"]["message"].as_str().unwrap_or("stream error").to_string();
                let ty = v["error"]["type"].as_str().unwrap_or("");
                return Err(match ty {
                    "overloaded_error" | "api_error" => ModelError::Unavailable { status: 529, message: msg, retry_after: None },
                    "rate_limit_error" => ModelError::RateLimited { message: msg, retry_after: None },
                    "authentication_error" | "permission_error" => ModelError::Auth { status: 401, message: msg },
                    "invalid_request_error" => crate::retry::classify_http(400, &msg, None),
                    _ => ModelError::Stream(msg),
                });
            }
            _ => {}
        }
        Ok(self.done)
    }
    fn finish(&mut self, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError> {
        if !self.done && self.a.stop.is_none() { return Err(ModelError::Stream("stream ended before message_stop".into())); }
        // stop = max_tokens with a call still open: the buffer is INCOMPLETE, not malformed (see
        // ChatDecoder::finish); the client reports the truncation, parse_args never sees it.
        if self.a.stop != Some(StopReason::MaxTokens) { self.a.finish_open_tools(sink); }
        self.trunc = if self.a.stop == Some(StopReason::MaxTokens) { self.a.open_tool() } else { None };
        Ok(std::mem::take(&mut self.a).into_result())
    }
    fn emitted(&self) -> bool { self.a.emitted }
    fn truncated_tool(&self) -> Option<(String, String, String)> { self.trunc.clone() }
    fn resume_prefix(&self) -> Option<(String, String)> { self.a.resume_prefix() }
    fn seed_resume(&mut self, thinking: &str, text: &str) { self.a.seed_resume(thinking, text); }
    fn resume_mismatch(&self) -> bool { self.a.resume_mismatch }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn url_forms() {
        assert_eq!(messages_url("https://api.z.ai/api/anthropic"), "https://api.z.ai/api/anthropic/v1/messages");
        assert_eq!(messages_url("https://x/v1/"), "https://x/v1/messages");
        assert_eq!(messages_url("https://x/v1/messages"), "https://x/v1/messages");
    }
    #[test]
    fn cache_control_moves_into_blocks() {
        let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"مرحبا"})]);
        r.dynamic_state = "s".into();
        let b = build_body("glm-5", &r);
        let m = &b["messages"][0];
        assert!(m.get("cache_control").is_none());
        assert_eq!(m["content"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(b["model"], "glm-5");
        assert!(b.get("tools").is_none());
        assert_eq!(b["messages"][1]["content"], json!([{"type":"text","text":"<state>s</state>"}]), "every message is block form so the bytes do not depend on where the breakpoint sits");
    }
}

#[cfg(test)]
mod tool_choice_tests {
    use super::*;
    fn req(tc: ToolChoice) -> TurnRequest {
        let mut r = TurnRequest::new("sys", vec![json!({"role":"user","content":"hi"})]);
        r.tools = vec![json!({"name":"read","description":"d","input_schema":{"type":"object"}})];
        r.tool_choice = tc;
        r
    }
    #[test]
    fn tool_choice_maps_per_protocol_and_keeps_the_tool_list() {
        let a = build_body("m", &req(ToolChoice::None));
        assert_eq!(a["tool_choice"], json!({"type":"none"}));
        assert_eq!(a["tools"].as_array().unwrap().len(), 1, "tools stay for a byte-stable prefix");
        assert!(build_body("m", &req(ToolChoice::Auto)).get("tool_choice").is_none());
        assert_eq!(build_body("m", &req(ToolChoice::Tool("read".into())))["tool_choice"], json!({"type":"tool","name":"read"}));
        let c = crate::openai::build_chat_body("m", &req(ToolChoice::None));
        assert_eq!(c["tool_choice"], "none");
        assert_eq!(c["tools"].as_array().unwrap().len(), 1);
        assert_eq!(crate::openai::build_chat_body("m", &req(ToolChoice::Auto))["tool_choice"], "auto");
        assert_eq!(crate::openai::build_chat_body("m", &req(ToolChoice::Required))["tool_choice"], "required");
        let r = crate::openai::build_responses_body("m", &req(ToolChoice::None));
        assert_eq!(r["tool_choice"], "none");
        assert_eq!(crate::openai::build_responses_body("m", &req(ToolChoice::Tool("read".into())))["tool_choice"], json!({"type":"function","name":"read"}));
        assert!(crate::openai::build_responses_body("m", &req(ToolChoice::Auto)).get("tool_choice").is_none());
        assert_eq!(ToolChoice::from_value(&json!("none")), Some(ToolChoice::None));
        assert_eq!(ToolChoice::from_value(&json!({"tool":"x"})), Some(ToolChoice::Tool("x".into())));
    }
}

#[cfg(test)]
mod signature_replay_tests {
    use super::*;

    fn body_with(thinking: Option<Value>) -> Value {
        let mut b = json!({"messages":[
            {"role":"user","content":[{"type":"text","text":"فكر"}]},
            {"role":"assistant","content":[
                {"type":"thinking","thinking":"أفكر","signature":"sig1"},
                {"type":"text","text":"مرحبا"}]},
            {"role":"user","content":[{"type":"text","text":"كمل"}]}]});
        if let Some(t) = thinking { b["thinking"] = t; }
        b
    }

    #[test]
    fn a_body_that_declares_thinking_keeps_the_block_byte_for_byte() {
        let mut b = body_with(Some(json!({"type":"enabled","budget_tokens":2048})));
        strip_thinking_unless_declared(&mut b);
        assert_eq!(b["messages"][1]["content"][0], json!({"type":"thinking","thinking":"أفكر","signature":"sig1"}), "{b}");
    }

    #[test]
    fn a_body_with_no_thinking_drops_the_block_and_its_signature() {
        let mut b = body_with(None);
        strip_thinking_unless_declared(&mut b);
        let text = b["messages"].to_string();
        assert!(!text.contains("thinking"), "{b}");
        assert!(!text.contains("sig1"), "{b}");
        assert!(text.contains("مرحبا"), "the visible text stayed: {b}");
    }

    #[test]
    fn an_explicitly_disabled_thinking_also_drops_the_block() {
        let mut b = body_with(Some(json!({"type":"disabled"})));
        strip_thinking_unless_declared(&mut b);
        assert!(!b["messages"].to_string().contains("sig1"), "{b}");
    }

    #[test]
    fn redacted_thinking_follows_the_same_rule() {
        let mut b = json!({"messages":[{"role":"assistant","content":[{"type":"redacted_thinking","data":"opaque"},{"type":"text","text":"x"}]}]});
        strip_thinking_unless_declared(&mut b);
        assert!(!b["messages"].to_string().contains("redacted_thinking"), "{b}");
    }
}
