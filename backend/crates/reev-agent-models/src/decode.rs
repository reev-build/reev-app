//! Shared stream-decoder plumbing: block assembler + the `Decoder` trait each wire format implements.
use crate::sse::SseEvent;
use crate::types::*;
use serde_json::{json, Value};

pub trait Decoder: Send {
    /// Feed one SSE event. Returns Ok(true) when the stream is logically complete.
    fn feed(&mut self, ev: &SseEvent, sink: &mut dyn FnMut(StreamEvent)) -> Result<bool, ModelError>;
    /// Called at end of HTTP body. Error if the stream ended without a terminal event.
    fn finish(&mut self, sink: &mut dyn FnMut(StreamEvent)) -> Result<TurnResult, ModelError>;
    /// True once any content event was delivered to the sink (retry would duplicate output).
    fn emitted(&self) -> bool;
    /// The first tool call still open at end of stream: (id, name, arguments so far). Some only
    /// when the stream stopped mid-call (stop = max_tokens): the buffer is INCOMPLETE, not
    /// malformed, so it never reaches parse_args - the client continuation path resumes it or
    /// reports the truncation itself.
    fn truncated_tool(&self) -> Option<(String, String, String)> { None }
    /// A seeded continuation stream answered with a different or additional tool call instead of
    /// the rest of the seeded one: the provider did not continue.
    fn continuation_mismatch(&self) -> bool { false }
}

#[derive(Debug, Clone)]
pub(crate) enum Block {
    Text(String),
    Thinking { text: String, signature: String },
    Redacted(String),
    Tool { id: String, name: String, args: String, done: bool },
}

#[derive(Default)]
pub(crate) struct Assembler {
    pub blocks: Vec<Block>,
    pub usage: Usage,
    pub stop: Option<StopReason>,
    pub emitted: bool,
}
impl Assembler {
    pub fn text(&mut self, t: &str, sink: &mut dyn FnMut(StreamEvent)) {
        if t.is_empty() { return; }
        match self.blocks.last_mut() {
            Some(Block::Text(s)) => s.push_str(t),
            _ => self.blocks.push(Block::Text(t.into())),
        }
        self.emitted = true;
        sink(StreamEvent::TextDelta(t.into()));
    }
    pub fn thinking(&mut self, t: &str, sink: &mut dyn FnMut(StreamEvent)) {
        if t.is_empty() { return; }
        match self.blocks.last_mut() {
            Some(Block::Thinking { text, .. }) => text.push_str(t),
            _ => self.blocks.push(Block::Thinking { text: t.into(), signature: String::new() }),
        }
        self.emitted = true;
        sink(StreamEvent::ThinkingDelta(t.into()));
    }
    pub fn tool_start(&mut self, id: &str, name: &str, sink: &mut dyn FnMut(StreamEvent)) -> usize {
        self.blocks.push(Block::Tool { id: id.into(), name: name.into(), args: String::new(), done: false });
        self.emitted = true;
        sink(StreamEvent::ToolCallStart { id: id.into(), name: name.into() });
        self.blocks.len() - 1
    }
    pub fn tool_args(&mut self, idx: usize, frag: &str, sink: &mut dyn FnMut(StreamEvent)) {
        if let Some(Block::Tool { id, args, .. }) = self.blocks.get_mut(idx) {
            args.push_str(frag);
            if !frag.is_empty() { sink(StreamEvent::ToolCallArgsDelta { id: id.clone(), json_fragment: frag.into() }); }
        }
    }
    pub fn tool_done(&mut self, idx: usize, sink: &mut dyn FnMut(StreamEvent)) {
        if let Some(Block::Tool { id, name, args, done }) = self.blocks.get_mut(idx) {
            if *done { return; }
            *done = true;
            sink(StreamEvent::ToolCallDone { id: id.clone(), name: name.clone(), input: parse_args(args) });
        }
    }
    pub fn finish_open_tools(&mut self, sink: &mut dyn FnMut(StreamEvent)) {
        for i in 0..self.blocks.len() { self.tool_done(i, sink); }
    }
    /// The first tool call still open: (id, name, arguments so far).
    pub fn open_tool(&self) -> Option<(String, String, String)> {
        self.blocks.iter().find_map(|b| match b {
            Block::Tool { id, name, args, done } if !done => Some((id.clone(), name.clone(), args.clone())),
            _ => None,
        })
    }
    pub fn into_result(self) -> TurnResult {
        let mut has_tool = false;
        let content: Vec<Value> = self.blocks.into_iter().filter_map(|b| match b {
            Block::Text(t) => (!t.is_empty()).then(|| json!({"type":"text","text":t})),
            Block::Thinking { text, signature } => {
                let mut v = json!({"type":"thinking","thinking":text});
                if !signature.is_empty() { v["signature"] = json!(signature); }
                Some(v)
            }
            Block::Redacted(d) => Some(json!({"type":"redacted_thinking","data":d})),
            Block::Tool { id, name, args, .. } => { has_tool = true; Some(json!({"type":"tool_use","id":id,"name":name,"input":parse_args(&args)})) }
        }).collect();
        let stop = match self.stop {
            Some(StopReason::EndTurn) | None if has_tool => StopReason::ToolUse,
            Some(s) => s,
            None => StopReason::EndTurn,
        };
        TurnResult { content, stop_reason: stop, usage: self.usage }
    }
}

/// Key marking tool arguments that are not complete, valid JSON.
pub const ARGS_ERROR_KEY: &str = "_arguments_error";
/// Tool args: empty -> `{}`; valid JSON object -> itself. Anything else (cut off by max_tokens, malformed, not an
/// object) is NEVER repaired or guessed: it becomes `{"_arguments_error": msg, "_raw_arguments": raw}` so the runtime can
/// return an error to the model instead of executing a half-written call (a truncated Write would corrupt a file).
pub fn parse_args(s: &str) -> Value {
    let t = s.trim();
    if t.is_empty() { return json!({}); }
    match serde_json::from_str::<Value>(t) {
        Ok(v) if v.is_object() => v,
        Ok(_) => json!({ARGS_ERROR_KEY: "tool arguments must be a JSON object", "_raw_arguments": s}),
        Err(e) => json!({ARGS_ERROR_KEY: format!("tool arguments are incomplete or not valid JSON ({e}); the output was probably cut off. Re-send the whole call with shorter content"), "_raw_arguments": s}),
    }
}
/// The error message when `input` came from invalid/truncated arguments.
pub fn args_error(input: &Value) -> Option<&str> { input.get(ARGS_ERROR_KEY).and_then(Value::as_str) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn truncated_args_are_errors_not_repaired() {
        assert_eq!(parse_args(r#"{"path":"a","content":"hello"}"#)["content"], "hello");
        assert_eq!(parse_args(""), json!({}));
        for bad in [r#"{"path":"a","content":"hel"#, r#"{"path":"a","#, r#"{"a":"#, "[1,2", r#"{"a":1}}"#, "[1]"] {
            let v = parse_args(bad);
            assert!(args_error(&v).is_some(), "{bad} -> {v}");
            assert!(v.get("path").is_none() && v.get("content").is_none());
        }
    }
}
