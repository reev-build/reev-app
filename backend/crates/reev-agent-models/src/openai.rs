//! OpenAI-compatible wire formats: Chat Completions (Z.AI/BigModel paas/v4, OpenRouter, DeepSeek, Qwen, ...) and Responses.
use crate::decode::*;
use crate::sse::SseEvent;
use crate::types::*;
use serde_json::{json, Map, Value};

pub fn chat_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/chat/completions") { b.into() } else { format!("{b}/chat/completions") }
}
pub fn responses_url(base: &str) -> String {
    let b = base.trim_end_matches('/');
    if b.ends_with("/responses") { b.into() } else { format!("{b}/responses") }
}

/// Gemini 3 thought signatures. The OpenAI-compatible endpoint returns one per tool-call step in
/// `tool_calls[].extra_content.google.thought_signature` and answers 400 ("missing a thought_signature")
/// if the next request does not echo it on the same assistant `tool_call`. The core history has no slot
/// for it, so it is kept here by tool-call id (bounded; ids are unique per call).
const SIG_CAP: usize = 512;
/// Documented last-resort value for a call whose real signature is unavailable (history from another
/// model, or after an app restart). Lowers quality but keeps the turn from failing.
const SKIP_SIG: &str = "skip_thought_signature_validator";
type SigStore = (std::collections::HashMap<String, String>, std::collections::VecDeque<String>);
static SIGS_CELL: std::sync::OnceLock<std::sync::Mutex<SigStore>> = std::sync::OnceLock::new();
#[allow(non_snake_case)]
fn SIGS() -> &'static std::sync::Mutex<SigStore> { SIGS_CELL.get_or_init(Default::default) }
fn sig_put(id: &str, sig: &str) {
    let mut g = SIGS().lock().unwrap_or_else(|e| e.into_inner());
    if g.0.insert(id.to_string(), sig.to_string()).is_none() {
        g.1.push_back(id.to_string());
        while g.1.len() > SIG_CAP { if let Some(o) = g.1.pop_front() { g.0.remove(&o); } }
    }
}
fn sig_get(id: &str) -> Option<String> { SIGS().lock().unwrap_or_else(|e| e.into_inner()).0.get(id).cloned() }

fn strip_cc(v: &mut Value) {
    match v {
        Value::Object(o) => { o.remove("cache_control"); o.values_mut().for_each(strip_cc); }
        Value::Array(a) => a.iter_mut().for_each(strip_cc),
        _ => {}
    }
}
fn blocks(c: &Value) -> Vec<Value> {
    match c {
        Value::String(s) => vec![json!({"type":"text","text":s})],
        Value::Array(a) => a.clone(),
        _ => vec![],
    }
}
fn image_url(b: &Value) -> Option<String> {
    let s = &b["source"];
    match s["type"].as_str() {
        Some("base64") => Some(format!("data:{};base64,{}", s["media_type"].as_str().unwrap_or("image/png"), s["data"].as_str().unwrap_or(""))),
        Some("url") => s["url"].as_str().map(String::from),
        _ => None,
    }
}
fn tool_result_text(b: &Value) -> String {
    match &b["content"] {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}
/// Responses `function_call_output.output`: a string, or (native tool-result media, see media_parts) an array of
/// input_text / input_image / input_file items. Wire shape of the array form not verified live.
fn tool_result_output(b: &Value) -> Value {
    let Some(a) = b["content"].as_array().filter(|a| a.iter().any(|x| matches!(x["type"].as_str(), Some("image") | Some("document")))) else { return json!(tool_result_text(b)) };
    json!(a.iter().filter_map(|x| match x["type"].as_str() {
        Some("text") => Some(json!({"type":"input_text","text":x["text"]})),
        Some("image") => image_url(x).map(|u| json!({"type":"input_image","image_url":u})),
        Some("document") => image_url(x).map(|u| json!({"type":"input_file","filename":x["title"].as_str().unwrap_or("document.pdf"),"file_data":u})),
        _ => None,
    }).collect::<Vec<_>>())
}
fn system_text(sys: &Value) -> String {
    match sys {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n\n"),
        _ => String::new(),
    }
}
fn tool_args_string(input: &Value) -> String { if input.is_null() { "{}".into() } else { input.to_string() } }

/// Params this crate injects into an OpenAI-chat-completions body that some servers refuse, and the one rename the
/// reference does instead of a delete (apps/zcode-cli/packages/adapters/src/model/adaptive-invalid-param-fetch.ts:20-26).
pub const REMOVABLE_PARAMS: [&str; 5] = ["enable_thinking", "thinking", "reasoning_effort", "reasoning", "max_completion_tokens"];

/// How many times one turn may drop a named param and re-send. A server that complains about one field at a time needs
/// one attempt per field; three covers the common case without turning a broken endpoint into a request loop.
pub const MAX_STRIP_RETRIES: u32 = 3;

/// The body to send once more after a server rejects one of [`REMOVABLE_PARAMS`] by name, or `None` when this is not
/// that case. Only a 4xx whose message names the param, and only a param the body actually carries: a rejection that
/// names nothing we sent is not ours to fix. `max_completion_tokens` is renamed to `max_tokens` (the reference keeps the
/// value rather than dropping it); every other param is removed.
pub fn strip_rejected_param(body: &[u8], status: u16, message: &str) -> Option<Vec<u8>> {
    if !(400..500).contains(&status) { return None; }
    let mut v: Value = serde_json::from_slice(body).ok()?;
    let named = REMOVABLE_PARAMS.iter().filter(|p| message.contains(**p)).max_by_key(|p| p.len())?;
    let removed = v.as_object_mut()?.remove(*named)?;
    if *named == "max_completion_tokens" { v["max_tokens"] = removed; }
    serde_json::to_vec(&v).ok()
}

/// Anthropic-shaped internal request -> Chat Completions body (before option maps).
pub fn build_chat_body(model: &str, req: &TurnRequest) -> Value {
    let mut base = crate::base_request(req, false);
    strip_cc(&mut base);
    let mut out: Vec<Value> = vec![json!({"role":"system","content":system_text(&base["system"])})];
    for m in base["messages"].as_array().cloned().unwrap_or_default() {
        let role = m["role"].as_str().unwrap_or("user");
        let bl = blocks(&m["content"]);
        if role == "assistant" {
            let text: String = bl.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("");
            let mut calls: Vec<Value> = bl.iter().filter(|b| b["type"] == "tool_use").map(|b| {
                let mut c = json!({"id": b["id"], "type": "function", "function": {"name": b["name"], "arguments": tool_args_string(&b["input"])}});
                if let Some(sig) = b["id"].as_str().and_then(sig_get) { c["extra_content"] = json!({"google": {"thought_signature": sig}}); }
                c
            }).collect();
            // Gemini 3 rejects a step whose first function call has no signature: use the documented skip value.
            if model.contains("gemini-3") && !calls.is_empty() && calls.iter().all(|c| c.get("extra_content").is_none()) {
                calls[0]["extra_content"] = json!({"google": {"thought_signature": SKIP_SIG}});
            }
            let mut msg = json!({"role":"assistant","content": if text.is_empty() && !calls.is_empty() { Value::Null } else { json!(text) }});
            if !calls.is_empty() { msg["tool_calls"] = json!(calls); }
            out.push(msg);
        } else {
            // tool results become role:"tool" messages (must directly follow the assistant tool_calls), rest is a user message
            let mut parts: Vec<Value> = vec![];
            for b in &bl {
                match b["type"].as_str().unwrap_or("") {
                    "tool_result" => out.push(json!({"role":"tool","tool_call_id": b["tool_use_id"], "content": tool_result_text(b)})),
                    "text" => parts.push(json!({"type":"text","text": b["text"]})),
                    "image" => if let Some(u) = image_url(b) { parts.push(json!({"type":"image_url","image_url":{"url":u}})) },
                    "document" => if let Some(u) = image_url(b) { parts.push(json!({"type":"file","file":{"filename":b["title"].as_str().unwrap_or("document.pdf"),"file_data":u}})) },
                    _ => {}
                }
            }
            if !parts.is_empty() {
                if parts.iter().all(|p| p["type"] == "text") {
                    let t: Vec<&str> = parts.iter().filter_map(|p| p["text"].as_str()).collect();
                    out.push(json!({"role":"user","content": t.join("\n")}));
                } else {
                    out.push(json!({"role":"user","content": parts}));
                }
            }
        }
    }
    let mut body = Map::new();
    body.insert("model".into(), json!(model));
    body.insert("messages".into(), json!(out));
    body.insert("stream".into(), json!(true));
    body.insert("stream_options".into(), json!({"include_usage": true}));
    let tools: Vec<Value> = base["tools"].as_array().cloned().unwrap_or_default().into_iter().map(|t| json!({
        "type":"function","function":{"name":t["name"],"description":t["description"],"parameters": t.get("input_schema").cloned().unwrap_or(json!({"type":"object","properties":{}}))}})).collect();
    if !tools.is_empty() { body.insert("tools".into(), json!(tools)); body.insert("tool_choice".into(), match &req.tool_choice {
        ToolChoice::Auto => json!("auto"), ToolChoice::None => json!("none"), ToolChoice::Required => json!("required"),
        ToolChoice::Tool(n) => json!({"type":"function","function":{"name":n}}) }); }
    Value::Object(body)
}

/// Anthropic-shaped internal request -> Responses API body (before option maps).
pub fn build_responses_body(model: &str, req: &TurnRequest) -> Value {
    let mut base = crate::base_request(req, false);
    strip_cc(&mut base);
    let mut input: Vec<Value> = vec![];
    for m in base["messages"].as_array().cloned().unwrap_or_default() {
        let role = m["role"].as_str().unwrap_or("user");
        for b in blocks(&m["content"]) {
            match (role, b["type"].as_str().unwrap_or("")) {
                ("assistant", "text") => input.push(json!({"role":"assistant","content":[{"type":"output_text","text":b["text"]}]})),
                ("assistant", "tool_use") => input.push(json!({"type":"function_call","call_id":b["id"],"name":b["name"],"arguments":tool_args_string(&b["input"])})),
                (_, "tool_result") => input.push(json!({"type":"function_call_output","call_id":b["tool_use_id"],"output":tool_result_output(&b)})),
                (_, "text") => input.push(json!({"role":"user","content":[{"type":"input_text","text":b["text"]}]})),
                (_, "document") => if let Some(u) = image_url(&b) { input.push(json!({"role":"user","content":[{"type":"input_file","filename":b["title"].as_str().unwrap_or("document.pdf"),"file_data":u}]})) },
                (_, "image") => if let Some(u) = image_url(&b) { input.push(json!({"role":"user","content":[{"type":"input_image","image_url":u}]})) },
                _ => {}
            }
        }
    }
    let tools: Vec<Value> = base["tools"].as_array().cloned().unwrap_or_default().into_iter().map(|t| json!({
        "type":"function","name":t["name"],"description":t["description"],"parameters":t.get("input_schema").cloned().unwrap_or(json!({"type":"object","properties":{}}))})).collect();
    let mut body = json!({"model":model,"instructions":system_text(&base["system"]),"input":input,"stream":true,"store":false});
    if !tools.is_empty() {
        body["tools"] = json!(tools);
        match &req.tool_choice {
            ToolChoice::Auto => {}
            ToolChoice::None => body["tool_choice"] = json!("none"),
            ToolChoice::Required => body["tool_choice"] = json!("required"),
            ToolChoice::Tool(n) => body["tool_choice"] = json!({"type":"function","name":n}),
        }
    }
    body
}

fn chat_usage(u: &Value) -> Usage {
    let g = |v: &Value| v.as_u64().unwrap_or(0);
    let prompt = g(&u["prompt_tokens"]);
    let cached = g(&u["prompt_tokens_details"]["cached_tokens"]).max(g(&u["prompt_cache_hit_tokens"])).max(g(&u["cached_tokens"]));
    // Kimi reports cache writes separately; they are part of prompt_tokens, so keep prompt_total() unchanged.
    let written = g(&u["prompt_tokens_details"]["cache_write_tokens"]);
    Usage { input_tokens: prompt.saturating_sub(cached).saturating_sub(written), output_tokens: g(&u["completion_tokens"]), cache_read_tokens: cached, cache_creation_tokens: written }
}

#[cfg(test)]
mod usage_norm_tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn chat_usage_normalizes_openai_deepseek_kimi() {
        let o = chat_usage(&json!({"prompt_tokens":1000,"completion_tokens":5,"prompt_tokens_details":{"cached_tokens":600}}));
        assert_eq!((o.input_tokens, o.cache_read_tokens, o.cache_creation_tokens), (400, 600, 0));
        let d = chat_usage(&json!({"prompt_tokens":1000,"completion_tokens":5,"prompt_cache_hit_tokens":900,"prompt_cache_miss_tokens":100}));
        assert_eq!((d.input_tokens, d.cache_read_tokens), (100, 900));
        let k = chat_usage(&json!({"prompt_tokens":1000,"completion_tokens":5,"prompt_tokens_details":{"cached_tokens":300,"cache_write_tokens":200}}));
        assert_eq!((k.input_tokens, k.cache_read_tokens, k.cache_creation_tokens, k.prompt_total()), (500, 300, 200, 1000));
    }
}

pub struct ChatDecoder {
    a: Assembler,
    /// OpenAI tool_call index -> assembler block index.
    tools: Vec<(u64, usize)>,
    text_open: bool,
    finished: bool,
    done_marker: bool,
    /// Continuation seed: (id, name, byte length of the partial arguments) of the call this stream
    /// resumes. The seeded block sits at blocks[0]; the one tool_call the stream may emit appends
    /// to it under the seeded id instead of starting a new call.
    seed: Option<(String, String, usize)>,
    /// The continued stream answered with a different or additional tool call instead of the rest
    /// of the seeded one: the provider did not continue, and the partial call must fail honestly.
    mismatch: bool,
    /// Open tool call at a max_tokens stop, snapshotted in finish() before the assembler is taken
    /// (truncated_tool() is queried by the client AFTER finish returns).
    trunc: Option<(String, String, String)>,
    /// Names the calls a provider sent without an id. One counter per decoder: `call_0` on every turn put the same
    /// tool_use id in history twice, which collides in the signature store and overwrites the UI's row map.
    call_seq: usize,
}
impl ChatDecoder {
    pub fn new() -> Self { Self { a: Assembler::default(), tools: vec![], text_open: false, finished: false, done_marker: false, seed: None, mismatch: false, trunc: None, call_seq: 0 } }
    /// A decoder that resumes a length-truncated call: the partial arguments are preloaded (not
    /// re-emitted), and `emitted` stays false so the client's retry and renewal paths still see a
    /// fresh attempt until this stream actually delivers something.
    pub fn with_seed(id: &str, name: &str, partial_args: &str) -> Self {
        let mut d = Self::new();
        d.a.blocks.push(Block::Tool { id: id.into(), name: name.into(), args: partial_args.into(), done: false });
        d.seed = Some((id.into(), name.into(), partial_args.len()));
        d.trunc = None;
        d
    }
}
impl Default for ChatDecoder { fn default() -> Self { Self::new() } }

impl Decoder for ChatDecoder {
    fn feed(&mut self, ev: &SseEvent, sink: &mut dyn FnMut(StreamEvent)) -> Result<bool, ModelError> {
        let d = ev.data.trim();
        if d.is_empty() { return Ok(false); }
        if d == "[DONE]" { self.done_marker = true; return Ok(true); }
        let v: Value = serde_json::from_str(d).map_err(|e| ModelError::Stream(format!("bad SSE json: {e}")))?;
        if v.get("error").is_some_and(|e| !e.is_null()) {
            let msg = v["error"]["message"].as_str().or(v["error"].as_str()).unwrap_or("stream error");
            let code = v["error"]["code"].as_u64().unwrap_or(0) as u16;
            return Err(if code >= 400 { crate::retry::classify_http(code, msg, None) } else { ModelError::Stream(msg.into()) });
        }
        if v["usage"].is_object() {
            self.a.usage.merge_max(chat_usage(&v["usage"]));
            sink(StreamEvent::Usage(self.a.usage));
        }
        for ch in v["choices"].as_array().into_iter().flatten() {
            let delta = &ch["delta"];
            // reasoning first: some gateways interleave it before content
            for k in ["reasoning_content", "reasoning"] {
                if let Some(t) = delta[k].as_str() { if !t.is_empty() { self.text_open = false; self.a.thinking(t, sink); break; } }
            }
            // content may be a string or an array of parts; only the string form was read, so the array form left the
            // turn blank.
            match &delta["content"] {
                Value::String(t) => if !t.is_empty() { self.a.text(t, sink); self.text_open = true; },
                Value::Array(parts) => for p in parts {
                    if let Some(t) = p["text"].as_str().filter(|t| !t.is_empty()) { self.a.text(t, sink); self.text_open = true; }
                },
                _ => {}
            }
            // Finding 4: a gateway that ignores `stream: true` answers each chunk with a whole `choices[].message`
            // instead of a `delta`. Nothing above reads that, so the turn came out with no blocks and no thinking - a
            // blank assistant reply. Read it only while nothing has been streamed yet, so a stream that carries both
            // cannot duplicate its own text.
            let msg = &ch["message"];
            if !self.a.emitted && msg.is_object() {
                match &msg["content"] {
                    Value::String(t) => self.a.text(t, sink),
                    Value::Array(parts) => for p in parts {
                        if let Some(t) = p["text"].as_str() { self.a.text(t, sink); }
                    },
                    _ => {}
                }
                for tc in msg["tool_calls"].as_array().into_iter().flatten() {
                    let k = self.a.tool_start(tc["id"].as_str().unwrap_or(""), tc["function"]["name"].as_str().unwrap_or(""), sink);
                    self.a.tool_args(k, tc["function"]["arguments"].as_str().unwrap_or("{}"), sink);
                    self.a.tool_done(k, sink);
                }
            }
            for tc in delta["tool_calls"].as_array().into_iter().flatten() {
                let i = tc["index"].as_u64().unwrap_or(0);
                // The wire does not guarantee an index per call: Gemini's OpenAI endpoint sends none at all (the chunk
                // shape recorded in this file's tests), and a gateway may send the same index - usually 0 - for every
                // parallel call. An empty id is no id. So a chunk that names a call other than the one already mapped
                // to this index starts a new call; otherwise it continues that one.
                let chunk_id = tc["id"].as_str().filter(|x| !x.is_empty());
                // A chunk that names a call continues THAT call wherever it sits; a chunk with no id continues the
                // most recent call at its index. Anything else starts a new call.
                let by_id = chunk_id.and_then(|cid| {
                    self.tools.iter().find(|(_, k)| matches!(self.a.blocks.get(*k), Some(Block::Tool { id, .. }) if id == cid)).map(|(_, k)| *k)
                });
                let open_at_index = by_id.or_else(|| {
                    self.tools
                        .iter()
                        .rev()
                        .find(|(x, _)| *x == i)
                        .map(|(_, k)| *k)
                        .filter(|k| match (self.a.blocks.get(*k), chunk_id) {
                            (Some(Block::Tool { id, .. }), Some(cid)) => id == cid,
                            (Some(_), None) => true,
                            _ => false,
                        })
                });
                let k = match open_at_index {
                    Some(k) => k,
                    None => {
                        if let Some((_, sname, _)) = self.seed.clone() {
                            // Seeded continuation: exactly one tool_call, the rest of the seeded
                            // one. Anything else (a different name, a second call) is the provider
                            // not continuing - stop reading and let the client fail the call
                            // honestly rather than execute something unintended.
                            let n = tc["function"]["name"].as_str().unwrap_or("");
                            if !self.tools.is_empty() || (!n.is_empty() && n != sname) {
                                self.mismatch = true;
                                return Ok(true);
                            }
                            self.tools.push((i, 0));
                            0
                        } else {
                            self.call_seq += 1;
                            let mut id = match chunk_id {
                                Some(cid) => cid.to_string(),
                                None => format!("call_{}", self.call_seq),
                            };
                            if self.a.blocks.iter().any(|b| matches!(b, Block::Tool { id: x, .. } if *x == id)) {
                                self.call_seq += 1;
                                id = format!("{id}_{}", self.call_seq);
                            }
                            let k = self.a.tool_start(&id, tc["function"]["name"].as_str().unwrap_or(""), sink);
                            self.tools.push((i, k));
                            k
                        }
                    }
                };
                if let (Some(sig), Some(Block::Tool { id, .. })) = (tc["extra_content"]["google"]["thought_signature"].as_str(), self.a.blocks.get(k)) {
                    if !sig.is_empty() { sig_put(id, sig); }
                }
                // late-arriving name (some gateways send it in a later chunk)
                if let (Some(n), Some(Block::Tool { name, .. })) = (tc["function"]["name"].as_str(), self.a.blocks.get_mut(k)) {
                    if name.is_empty() { *name = n.into(); }
                }
                if let Some(a) = tc["function"]["arguments"].as_str() { self.a.tool_args(k, a, sink); }
            }
            if let Some(fr) = ch["finish_reason"].as_str() {
                self.finished = true;
                self.a.stop = Some(match fr {
                    "stop" | "end_turn" => StopReason::EndTurn,
                    "tool_calls" | "function_call" => StopReason::ToolUse,
                    "length" => StopReason::MaxTokens,
                    "content_filter" | "sensitive" => StopReason::Refusal,
                    o => StopReason::Other(o.into()),
                });
            }
        }
        Ok(false)
    }
    fn finish(&mut self, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError> {
        if self.mismatch {
            // Nothing usable was produced for the seeded call; leave the partial buffer unflushed -
            // the client reports the provider's refusal to continue, parse_args never sees it.
            return Ok(std::mem::take(&mut self.a).into_result());
        }
        if !self.finished && !self.done_marker { return Err(ModelError::Stream("stream ended without finish_reason".into())); }
        // A seeded buffer that does not parse as a whole may hold a RESTARTED call: the model
        // re-sent the full arguments instead of continuing. The continuation-only tail is the call
        // then; adopt it when it parses on its own. The byte split is safe: the partial streamed in
        // as whole string fragments.
        if let Some((_, _, split)) = self.seed {
            if let Some(Block::Tool { args, .. }) = self.a.blocks.get_mut(0) {
                if crate::decode::args_error(&crate::decode::parse_args(args)).is_some() && split <= args.len() {
                    let tail = &args[split..];
                    if crate::decode::args_error(&crate::decode::parse_args(tail)).is_none() { *args = tail.to_string(); }
                }
            }
        }
        // stop = max_tokens with a call still open: the buffer is INCOMPLETE, not malformed - do not
        // condemn it through parse_args. The client either continues it (seeded) or reports the
        // truncation itself; malformed JSON at any other stop still fails safe below.
        if self.a.stop != Some(StopReason::MaxTokens) { self.a.finish_open_tools(sink); }
        self.trunc = if self.a.stop == Some(StopReason::MaxTokens) { self.a.open_tool() } else { None };
        Ok(std::mem::take(&mut self.a).into_result())
    }
    fn emitted(&self) -> bool { self.a.emitted }
    fn truncated_tool(&self) -> Option<(String, String, String)> { self.trunc.clone() }
    fn resume_prefix(&self) -> Option<(String, String)> { self.a.resume_prefix() }
    fn seed_resume(&mut self, thinking: &str, text: &str) { self.a.seed_resume(thinking, text); }
    fn resume_mismatch(&self) -> bool { self.a.resume_mismatch }
    fn continuation_mismatch(&self) -> bool { self.mismatch }
}

pub struct ResponsesDecoder {
    a: Assembler,
    items: Vec<(String, usize)>,
    done: bool,
    saw_tool: bool,
    /// Open tool call at a max_tokens stop, snapshotted in finish() before the assembler is taken.
    trunc: Option<(String, String, String)>,
}
impl ResponsesDecoder {
    pub fn new() -> Self { Self { a: Assembler::default(), items: vec![], done: false, saw_tool: false, trunc: None } }
}
impl Default for ResponsesDecoder { fn default() -> Self { Self::new() } }

impl Decoder for ResponsesDecoder {
    fn feed(&mut self, ev: &SseEvent, sink: &mut dyn FnMut(StreamEvent)) -> Result<bool, ModelError> {
        let d = ev.data.trim();
        if d.is_empty() || d == "[DONE]" { return Ok(self.done); }
        let v: Value = serde_json::from_str(d).map_err(|e| ModelError::Stream(format!("bad SSE json: {e}")))?;
        let ty = v["type"].as_str().or(ev.event.as_deref()).unwrap_or("");
        match ty {
            "response.output_text.delta" => self.a.text(v["delta"].as_str().unwrap_or(""), sink),
            "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => self.a.thinking(v["delta"].as_str().unwrap_or(""), sink),
            "response.output_item.added" if v["item"]["type"] == "function_call" => {
                let it = &v["item"];
                let id = it["call_id"].as_str().or(it["id"].as_str()).unwrap_or("");
                let k = self.a.tool_start(id, it["name"].as_str().unwrap_or(""), sink);
                self.items.push((it["id"].as_str().unwrap_or(id).to_string(), k));
                self.saw_tool = true;
            }
            "response.function_call_arguments.delta" => {
                let iid = v["item_id"].as_str().unwrap_or("");
                if let Some((_, k)) = self.items.iter().find(|(x, _)| x == iid).cloned() { self.a.tool_args(k, v["delta"].as_str().unwrap_or(""), sink); }
            }
            "response.output_item.done" if v["item"]["type"] == "function_call" => {
                let iid = v["item"]["id"].as_str().unwrap_or("");
                if let Some((_, k)) = self.items.iter().find(|(x, _)| x == iid).cloned() {
                    // authoritative final arguments
                    if let Some(Block::Tool { args, .. }) = self.a.blocks.get_mut(k) {
                        if let Some(f) = v["item"]["arguments"].as_str() { *args = f.to_string(); }
                    }
                    self.a.tool_done(k, sink);
                }
            }
            "response.completed" | "response.incomplete" => {
                let u = &v["response"]["usage"];
                let g = |x: &Value| x.as_u64().unwrap_or(0);
                let cached = g(&u["input_tokens_details"]["cached_tokens"]);
                self.a.usage.merge_max(Usage { input_tokens: g(&u["input_tokens"]).saturating_sub(cached), output_tokens: g(&u["output_tokens"]), cache_read_tokens: cached, cache_creation_tokens: 0 });
                sink(StreamEvent::Usage(self.a.usage));
                self.a.stop = Some(if ty == "response.incomplete" { StopReason::MaxTokens } else if self.saw_tool { StopReason::ToolUse } else { StopReason::EndTurn });
                self.done = true;
            }
            "response.failed" | "error" => {
                let msg = v["response"]["error"]["message"].as_str().or(v["message"].as_str()).unwrap_or("response failed");
                return Err(ModelError::Stream(msg.into()));
            }
            _ => {}
        }
        Ok(self.done)
    }
    fn finish(&mut self, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError> {
        if !self.done { return Err(ModelError::Stream("stream ended before response.completed".into())); }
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
mod strip_tests {
    use super::*;
    fn b(v: Value) -> Vec<u8> { serde_json::to_vec(&v).unwrap() }

    #[test]
    fn only_the_param_the_server_names_is_removed() {
        let body = b(json!({"model":"m","messages":[],"enable_thinking":true,"thinking":{"type":"enabled"},"reasoning_effort":"high"}));
        let out = strip_rejected_param(&body, 400, "Unrecognized request argument supplied: enable_thinking").unwrap();
        let v: Value = serde_json::from_slice(&out).unwrap();
        assert!(v.get("enable_thinking").is_none(), "the named param goes");
        assert!(v.get("thinking").is_some(), "its neighbours stay");
        assert_eq!(v["reasoning_effort"], "high");
        assert_eq!(v["model"], "m");
    }

    #[test]
    fn a_rejection_that_names_nothing_we_sent_is_not_retried() {
        let body = b(json!({"model":"m","messages":[]}));
        assert!(strip_rejected_param(&body, 400, "bad request").is_none(), "no name, no retry");
        assert!(strip_rejected_param(&body, 400, "unknown field reasoning_effort").is_none(), "named but not carried");
        assert!(strip_rejected_param(&body, 500, "enable_thinking").is_none(), "not a 4xx");
        assert!(strip_rejected_param(&body, 422, "enable_thinking").is_none(), "named but not carried (422)");
    }

    #[test]
    fn max_completion_tokens_is_renamed_not_dropped() {
        let body = b(json!({"model":"m","max_completion_tokens":512}));
        let v: Value = serde_json::from_slice(&strip_rejected_param(&body, 400, "max_completion_tokens is not supported").unwrap()).unwrap();
        assert_eq!(v["max_tokens"], 512, "the value survives under the name some servers accept");
        assert!(v.get("max_completion_tokens").is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_conversion_tool_roundtrip() {
        let mut r = TurnRequest::new("sys", vec![
            json!({"role":"user","content":"افتح الملف"}),
            json!({"role":"assistant","content":[{"type":"text","text":"ok"},{"type":"tool_use","id":"t1","name":"read","input":{"path":"a.rs"}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":"fn main(){}"}]}),
        ]);
        r.tools = vec![json!({"name":"read","description":"Read","input_schema":{"type":"object"}})];
        let b = build_chat_body("glm-5", &r);
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m[0]["role"], "system");
        assert_eq!(m[2]["tool_calls"][0]["function"]["arguments"], "{\"path\":\"a.rs\"}");
        assert_eq!(m[3]["role"], "tool");
        assert_eq!(m[3]["tool_call_id"], "t1");
        assert_eq!(b["tools"][0]["function"]["parameters"]["type"], "object");
        assert!(!b.to_string().contains("cache_control"));
        assert_eq!(b["stream_options"]["include_usage"], true);
    }
}

#[cfg(test)]
mod parallel_tool_call_tests {
    use super::*;
    fn feed(d: &mut ChatDecoder, data: &str) {
        d.feed(&SseEvent { event: None, data: data.into(), id: None }, &mut |_| {}).unwrap();
    }
    fn calls(mut d: ChatDecoder) -> Vec<(String, String, String)> {
        let r = d.finish(&mut |_| {}).unwrap();
        r.tool_calls().into_iter().map(|c| (
            c["id"].as_str().unwrap_or("").to_string(),
            c["name"].as_str().unwrap_or("").to_string(),
            c["input"].as_str().map(String::from).unwrap_or_else(|| c["input"].to_string()),
        )).collect()
    }

    /// Recorded Gemini shape (the same chunk the signature test uses): the tool_calls entry carries no `index` at all,
    /// so every parallel call used to land in block 0 - the first name won and the second call's arguments were
    /// appended to the first's buffer, which then failed to parse and surfaced as a call cut off by max_tokens.
    #[test]
    fn parallel_calls_without_an_index_stay_separate() {
        let mut d = ChatDecoder::new();
        feed(&mut d, "{\"choices\":[{\"delta\":{\"role\":\"assistant\",\"tool_calls\":[{\"function\":{\"arguments\":\"\",\"name\":\"Bash\"},\"id\":\"function-call-777\",\"type\":\"function\"}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"function\":{\"arguments\":\"{\\\"command\\\":\\\"ls\\\"}\"},\"id\":\"function-call-777\"}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"function\":{\"arguments\":\"\",\"name\":\"Read\"},\"id\":\"function-call-778\",\"type\":\"function\"}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"function\":{\"arguments\":\"{\\\"path\\\":\\\"a.rs\\\"}\"},\"id\":\"function-call-778\"}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\",\"index\":0}]}");
        let c = calls(d);
        assert_eq!(c.len(), 2, "two parallel calls, not one merged block: {c:?}");
        assert_eq!(c[0].0, "function-call-777");
        assert_eq!(c[0].1, "Bash");
        assert_eq!(c[0].2, "{\"command\":\"ls\"}");
        assert_eq!(c[1].0, "function-call-778");
        assert_eq!(c[1].1, "Read");
        assert_eq!(c[1].2, "{\"path\":\"a.rs\"}");
    }

    /// The same bug with the other trigger: a provider that does send an index, and sends 0 for every parallel call.
    #[test]
    fn parallel_calls_sharing_index_zero_stay_separate() {
        let mut d = ChatDecoder::new();
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_a\",\"function\":{\"name\":\"Bash\",\"arguments\":\"{\\\"command\\\":\\\"ls\\\"}\"}}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_b\",\"function\":{\"name\":\"Read\",\"arguments\":\"{\\\"path\\\":\\\"b.rs\\\"}\"}}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\",\"index\":0}]}");
        let c = calls(d);
        assert_eq!(c.len(), 2, "a differing id starts a new call even at the same index: {c:?}");
        assert_eq!(c[0].1, "Bash");
        assert_eq!(c[1].1, "Read");
        assert_eq!(c[1].2, "{\"path\":\"b.rs\"}");
    }

    /// An empty id is no id: it used to be accepted as a real one and replayed as `tool_call_id: ""`, which the server
    /// rejects. Two calls in one stream never share a generated name either.
    #[test]
    fn empty_ids_are_missing_and_fallbacks_are_unique() {
        let mut d = ChatDecoder::new();
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"\",\"function\":{\"name\":\"Bash\",\"arguments\":\"{}\"}}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{\"tool_calls\":[{\"id\":\"call_b\",\"function\":{\"name\":\"Read\",\"arguments\":\"{}\"}}]},\"index\":0}]}");
        feed(&mut d, "{\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\",\"index\":0}]}");
        let c = calls(d);
        assert_eq!(c.len(), 2, "the empty id did not swallow the named call: {c:?}");
        assert!(c.iter().all(|(id, _, _)| !id.is_empty()), "no empty id reaches history: {c:?}");
        assert_ne!(c[0].0, c[1].0, "the generated id is unique: {c:?}");
    }
}

mod gemini_signature_tests {
    use super::*;
    fn feed(d: &mut ChatDecoder, data: &str) {
        d.feed(&SseEvent { event: None, data: data.into(), id: None }, &mut |_| {}).unwrap();
    }
    fn req(id: &str) -> TurnRequest {
        TurnRequest::new("s", vec![
            json!({"role":"user","content":"run it"}),
            json!({"role":"assistant","content":[{"type":"tool_use","id":id,"name":"Bash","input":{"command":"ls"}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"ok"}]}),
        ])
    }
    /// Chunk shape recorded from Gemini's OpenAI endpoint: no `index`, signature inside the tool call.
    #[test]
    fn signature_from_stream_is_echoed_on_the_tool_call() {
        let mut d = ChatDecoder::new();
        feed(&mut d, r#"{"choices":[{"delta":{"role":"assistant","tool_calls":[{"extra_content":{"google":{"thought_signature":"CvcQ+real=="}},"function":{"arguments":"{\"command\":\"ls\"}","name":"Bash"},"id":"function-call-777","type":"function"}]},"index":0}]}"#);
        let b = build_chat_body("models/gemini-3.5-flash", &req("function-call-777"));
        let tc = &b["messages"][2]["tool_calls"][0];
        assert_eq!(tc["extra_content"]["google"]["thought_signature"], "CvcQ+real==");
        assert_eq!(tc["id"], "function-call-777");
    }
    #[test]
    fn unknown_history_gets_the_skip_value_on_gemini_3_only() {
        let g = build_chat_body("gemini-3.5-flash", &req("never-seen"));
        assert_eq!(g["messages"][2]["tool_calls"][0]["extra_content"]["google"]["thought_signature"], "skip_thought_signature_validator");
        let o = build_chat_body("glm-5", &req("never-seen"));
        assert!(o["messages"][2]["tool_calls"][0].get("extra_content").is_none());
        let g2 = build_chat_body("gemini-2.5-flash", &req("never-seen"));
        assert!(g2["messages"][2]["tool_calls"][0].get("extra_content").is_none());
    }
}

#[cfg(test)]
mod media_tool_result_tests {
    use super::*;
    #[test]
    fn responses_tool_output_is_an_array_only_when_it_carries_media() {
        let b = json!({"content":[{"type":"text","text":"ok"},{"type":"image","source":{"type":"base64","media_type":"image/png","data":"QQ=="}},{"type":"document","title":"a.pdf","source":{"type":"base64","media_type":"application/pdf","data":"QQ=="}}]});
        assert_eq!(tool_result_output(&b), json!([{"type":"input_text","text":"ok"},{"type":"input_image","image_url":"data:image/png;base64,QQ=="},{"type":"input_file","filename":"a.pdf","file_data":"data:application/pdf;base64,QQ=="}]));
        assert_eq!(tool_result_output(&json!({"content":"plain"})), json!("plain"));
        assert_eq!(tool_result_output(&json!({"content":[{"type":"text","text":"a"}]})), json!("a"));
    }
}
