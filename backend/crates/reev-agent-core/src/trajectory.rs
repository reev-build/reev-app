//! Per-call model trajectory: what each model call in a turn actually sent and received.
//!
//! One JSON line per call in the session's `trajectory.jsonl`, keyed by turn and ordered by `seq`, so
//! `session/trajectory` can hand a turn its calls in order. This is the data behind the app's model
//! trajectory sheet; the field names are the ones that sheet draws (see
//! `packages/reev_session_pane/lib/src/logic/trajectory_model.dart`), plus `turnId` and `seq` which the
//! sheet does not draw but a reader needs to order and filter.
//!
//! Bounded from the first write, because an unbounded capture path on this app is how a 6 GB cache
//! happened: every part is capped, every record is capped, a turn keeps at most `records_per_turn`, and
//! the file is rolled to `file_bytes`. Truncation is always marked in the record, never silent.
use crate::traits::StopReason;
use crate::types::{Message, Part, Role, Usage};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The pseudo-turn a side call is filed under: a title request belongs to no turn, and filing it
/// under the turn that happened to be running would put it in that turn's ordered list.
pub const SIDE_TURN: &str = "side";

/// Name of the per-session file inside the session directory, next to `recorder.jsonl`.
pub const FILE: &str = "trajectory.jsonl";

/// Bounds on what reaches the disk. Every one of them is a ceiling, not a target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// Text and reasoning of one part.
    pub text_chars: usize,
    /// One tool result's output. Results are what makes a trajectory file grow.
    pub output_chars: usize,
    /// One tool call's serialized input. Arguments are the point of the sheet, so they get the same
    /// room as text; a call past it keeps its head and is marked.
    pub input_json_chars: usize,
    /// One whole record. Past it, the oldest request messages go first (the sheet shows per-call
    /// deltas, so the head of a long request is the least informative part of it).
    pub record_bytes: usize,
    /// Calls recorded for one turn. `max_steps` already bounds a turn, so this is the second belt.
    pub records_per_turn: u32,
    /// The whole file. Enforced by rolling the oldest lines out, the same way the wire spill is.
    pub file_bytes: u64,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            text_chars: 4_000,
            output_chars: 2_000,
            input_json_chars: 4_000,
            record_bytes: 64 * 1024,
            records_per_turn: 200,
            file_bytes: 8 * 1024 * 1024,
        }
    }
}

/// Per-session capture state: the turn being recorded, how many calls it has written, and whether
/// anything was dropped for the per-turn ceiling (which the read command reports as `truncated`).
#[derive(Debug, Default)]
pub struct State {
    pub turn_id: Option<String>,
    pub seq: u32,
    pub dropped: bool,
    /// Turns whose capture hit the per-turn ceiling. Bounded: the newest `DROPPED_TURNS_KEPT` are
    /// enough to answer for any turn a sheet can still be open on, and an unbounded list here would
    /// be the same leak in miniature.
    pub dropped_turns: Vec<String>,
}

/// How many turn ids a session remembers as having lost records.
pub const DROPPED_TURNS_KEPT: usize = 64;

impl State {
    /// Note that `turn_id` lost calls to the ceiling. Idempotent per turn.
    pub fn mark_dropped(&mut self, turn_id: &str) {
        self.dropped = true;
        if self.dropped_turns.last().map(String::as_str) != Some(turn_id) {
            self.dropped_turns.push(turn_id.to_string());
            let over = self.dropped_turns.len().saturating_sub(DROPPED_TURNS_KEPT);
            if over > 0 {
                self.dropped_turns.drain(0..over);
            }
        }
    }
    /// Whether this turn lost calls to the ceiling, or, with no turn named, whether the newest one did.
    pub fn truncated_for(&self, turn_id: Option<&str>) -> bool {
        match turn_id {
            Some(t) => self.dropped_turns.iter().any(|d| d == t),
            None => self.dropped,
        }
    }
}

/// Token counts as the sheet shows them. `total` is input + output; the provider's cache tokens are
/// not in it, because the sheet draws two badges and a number that silently meant something else
/// would be worse than a number that is defined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tokens {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
}

impl Tokens {
    pub fn of(u: &Usage) -> Self {
        Self { input_tokens: u.input_tokens, output_tokens: u.output_tokens, total_tokens: u.input_tokens + u.output_tokens }
    }
}

/// One content part, tagged with `type` the way the sheet's sealed part classes are.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum TrajPart {
    #[serde(rename = "text")]
    Text { text: String },
    #[serde(rename = "reasoning")]
    Reasoning { text: String },
    #[serde(rename = "toolCall", rename_all = "camelCase")]
    ToolCall { tool_call_id: String, tool_name: String, input: Value },
    #[serde(rename = "toolResult", rename_all = "camelCase")]
    ToolResult { tool_call_id: String, tool_name: String, output: Value },
    #[serde(rename = "image", rename_all = "camelCase")]
    Image { media_type: String },
    #[serde(rename = "raw")]
    Raw { raw: Value },
}

/// One message in a request or a response. `role` is the sheet's vocabulary: system | user |
/// assistant | tool. The engine's `Role` has no System, so a request's system prompt is synthesized
/// into a `system` message ahead of the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrajMessage {
    pub role: String,
    pub parts: Vec<TrajPart>,
}

/// One recorded model call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub request_id: String,
    pub turn_id: String,
    /// Position of this call within its turn, from 0. The ordering key a reader uses.
    pub seq: u32,
    /// main | subagent | sessionTitle | unknown. Only the sources this crate can see are named; the
    /// sheet's other badges (compact, sidecar, promptEnhance, targetCompletion) have no call site here
    /// and are not invented. Serialized as `callSourceKind`, the name the sheet reads.
    #[serde(rename = "callSourceKind")]
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// ISO-8601 UTC, the format the sheet's clock helpers parse.
    pub started_at: String,
    pub duration_ms: u64,
    /// stop | length | toolCalls | contentFilter | cancelled. The sheet draws a badge for the first
    /// four; `cancelled` is recorded and drawn as nothing, on purpose.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finish_reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Tokens>,
    pub request_messages: Vec<TrajMessage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_message: Option<TrajMessage>,
    /// Set when a part, a message or the record itself was cut to stay under a cap.
    #[serde(default, skip_serializing_if = "is_false")]
    pub truncated: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The sheet's finish-reason vocabulary. Not `engine::stop_reason_token`: that one is the wire's token
/// for the same fact (`toolUse`, `maxTokens`, `refusal`) and the sheet keys on its own words. Two
/// consumers, two vocabularies, one place each.
pub fn finish_reason(r: &StopReason) -> &'static str {
    match r {
        StopReason::EndTurn => "stop",
        StopReason::ToolUse => "toolCalls",
        StopReason::MaxTokens => "length",
        StopReason::Refusal => "contentFilter",
        StopReason::Cancelled => "cancelled",
    }
}

/// The source label for a session kind. Workflow actors are neither a root conversation nor a child
/// run in the sheet's sense, so they stay unknown rather than wearing a badge that means something
/// else.
pub fn source_of(kind: crate::types::SessionKind) -> &'static str {
    match kind {
        crate::types::SessionKind::Main => "main",
        crate::types::SessionKind::Subagent => "subagent",
        crate::types::SessionKind::WorkflowActor => "unknown",
    }
}

fn role_name(r: Role) -> &'static str {
    match r {
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}

/// Keep the head of `s` when it is over `max`, and say so. The marker carries the number dropped, so
/// a reader can tell "the tool printed this much" from "we kept this much".
fn cut(s: &str, max: usize) -> (String, bool) {
    if s.chars().count() <= max {
        return (s.to_string(), false);
    }
    let head: String = s.chars().take(max).collect();
    let dropped = s.chars().count() - max;
    (format!("{head}\n… [truncated {dropped} chars]"), true)
}

fn cut_json(v: &Value, max: usize) -> (Value, bool) {
    let text = v.to_string();
    if text.chars().count() <= max {
        return (v.clone(), false);
    }
    let (head, _) = cut(&text, max);
    (Value::String(head), true)
}

/// One engine message as the sheet's message, every part capped.
pub fn message(m: &Message, caps: &Caps) -> (TrajMessage, bool) {
    let mut cut_any = false;
    let mut parts = Vec::new();
    for p in &m.parts {
        match p {
            Part::Text { text } => {
                let (t, c) = cut(text, caps.text_chars);
                cut_any |= c;
                parts.push(TrajPart::Text { text: t });
            }
            Part::Reasoning { text, .. } => {
                let (t, c) = cut(text, caps.text_chars);
                cut_any |= c;
                parts.push(TrajPart::Reasoning { text: t });
            }
            Part::ToolCall { id, name, input } => {
                let (v, c) = cut_json(input, caps.input_json_chars);
                cut_any |= c;
                parts.push(TrajPart::ToolCall { tool_call_id: id.clone(), tool_name: name.clone(), input: v });
            }
            Part::ToolResult { id, name, output, .. } => {
                let (o, c) = cut(output, caps.output_chars);
                cut_any |= c;
                parts.push(TrajPart::ToolResult { tool_call_id: id.clone(), tool_name: name.clone(), output: Value::String(o) });
            }
            // The media type, never the bytes: a trajectory line carrying base64 images is the
            // 6 GB file this ceiling exists to prevent.
            Part::ToolMedia { images, .. } => {
                for img in images {
                    parts.push(TrajPart::Image { media_type: img.media_type.clone() });
                }
            }
        }
    }
    (TrajMessage { role: role_name(m.role).to_string(), parts }, cut_any)
}

/// The request as the sheet shows it: the system prompt first when there is one, then the messages
/// that went to the provider.
pub fn request(system: Option<&str>, msgs: &[Message], caps: &Caps) -> (Vec<TrajMessage>, bool) {
    let mut cut_any = false;
    let mut out = Vec::with_capacity(msgs.len() + 1);
    if let Some(sys) = system {
        let (t, c) = cut(sys, caps.text_chars);
        cut_any |= c;
        out.push(TrajMessage { role: "system".to_string(), parts: vec![TrajPart::Text { text: t }] });
    }
    for m in msgs {
        let (mm, c) = message(m, caps);
        cut_any |= c;
        out.push(mm);
    }
    (out, cut_any)
}

/// One response message from the parts a step produced (reasoning, text, tool calls).
pub fn response(parts: &[Part], caps: &Caps) -> Option<(TrajMessage, bool)> {
    if parts.is_empty() {
        return None;
    }
    let m = Message { id: String::new(), role: Role::Assistant, parts: parts.to_vec(), ts: 0, turn_id: None, kind: None, keep_from: None };
    let (msg, cut_any) = message(&m, caps);
    if msg.parts.is_empty() {
        return None;
    }
    Some((msg, cut_any))
}

/// Encode one record as the single line that goes in the file, enforcing `record_bytes` by dropping
/// the oldest request messages and, as a last resort, the response.
pub fn encode(mut rec: Record, caps: &Caps) -> String {
    let line = serde_json::to_string(&rec).unwrap_or_else(|_| "{}".to_string());
    if line.len() <= caps.record_bytes {
        return line;
    }
    rec.truncated = true;
    // Measure each message once, then drop a run of the oldest with one drain. The first version of
    // this re-serialized the whole record after every single drop, which is O(n^2) in the request
    // length: on a 200-step turn it took the hot-loop bench from 1.4 s to over 100 s. The sizes are
    // measured with their separating comma, so the running total is an upper bound.
    let sizes: Vec<usize> = rec.request_messages.iter().map(|m| serde_json::to_string(m).map(|s| s.len() + 1).unwrap_or(0)).collect();
    let keep_from = usize::from(rec.request_messages.first().map(|m| m.role == "system").unwrap_or(false));
    let mut total = line.len();
    let mut drop_n = 0usize;
    // Never the system prompt, never the last message: the sheet's delta is computed from the tail.
    while total > caps.record_bytes && rec.request_messages.len() - drop_n > keep_from + 1 {
        total -= sizes[keep_from + drop_n];
        drop_n += 1;
    }
    if drop_n > 0 {
        rec.request_messages.drain(keep_from..keep_from + drop_n);
    }
    let mut out = serde_json::to_string(&rec).unwrap_or_else(|_| "{}".to_string());
    if out.len() > caps.record_bytes && rec.response_message.take().is_some() {
        out = serde_json::to_string(&rec).unwrap_or_else(|_| "{}".to_string());
    }
    out
}

/// One line parsed back, for a reader that must not fail on a torn line.
pub fn parse(line: &str) -> Option<Value> {
    serde_json::from_str::<Value>(line).ok()
}

/// Epoch milliseconds as ISO-8601 UTC with milliseconds, the format the sheet's clock helpers parse
/// (`DateTime.tryParse` then `toLocal()`). Self-contained on purpose: this crate cannot depend on the
/// services crate that holds the other copy, and a date library for one string is not worth a
/// dependency.
pub fn iso8601(ms: u64) -> String {
    let secs = (ms / 1000) as i64;
    let millis = ms % 1000;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Howard Hinnant's civil_from_days, the same algorithm the services crate uses.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{millis:03}Z", rem / 3_600, (rem % 3_600) / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn msg(role: Role, parts: Vec<Part>) -> Message {
        Message { id: "m".into(), role, parts, ts: 0, turn_id: None, kind: None, keep_from: None }
    }

    #[test]
    fn a_long_output_is_cut_and_says_how_much_went() {
        let caps = Caps::default();
        let (m, cut_any) = message(&msg(Role::Tool, vec![Part::ToolResult { id: "c1".into(), name: "Bash".into(), output: "x".repeat(5_000), is_error: false }]), &caps);
        assert!(cut_any);
        let TrajPart::ToolResult { output, .. } = &m.parts[0] else { panic!("wrong part") };
        let s = output.as_str().unwrap();
        assert!(s.contains("truncated 3000 chars"), "{s}");
        assert!(s.len() < 5_000);
    }

    #[test]
    fn media_keeps_the_type_and_never_the_bytes() {
        let caps = Caps::default();
        let img = crate::types::ToolImage { media_type: "image/png".into(), base64: "A".repeat(4_000) };
        let (m, _) = message(&msg(Role::Tool, vec![Part::ToolMedia { id: "c1".into(), images: vec![img] }]), &caps);
        let line = serde_json::to_string(&m).unwrap();
        assert!(line.contains("image/png"));
        assert!(!line.contains("AAAA"), "the bytes must not reach the trajectory: {line}");
    }

    #[test]
    fn the_system_prompt_rides_ahead_of_the_history_as_its_own_message() {
        let caps = Caps::default();
        let (msgs, _) = request(Some("be brief"), &[msg(Role::User, vec![Part::Text { text: "hi".into() }])], &caps);
        assert_eq!(msgs[0].role, "system");
        assert_eq!(msgs[1].role, "user");
    }

    #[test]
    fn a_record_over_its_bound_drops_the_oldest_request_messages_and_marks_itself() {
        let caps = Caps { record_bytes: 1_200, ..Caps::default() };
        let history: Vec<Message> = (0..40).map(|i| msg(Role::User, vec![Part::Text { text: format!("message {i} {}", "y".repeat(200)) }])).collect();
        let (msgs, _) = request(Some("sys"), &history, &caps);
        let rec = Record { request_id: "req_1".into(), turn_id: "turn_1".into(), seq: 0, source: "main".into(), model_id: Some("m".into()), started_at: "2026-12-07T00:00:00.000Z".into(), duration_ms: 5, finish_reason: Some("stop".into()), usage: None, request_messages: msgs, response_message: None, truncated: false };
        let line = encode(rec, &caps);
        assert!(line.len() <= caps.record_bytes, "{} > {}", line.len(), caps.record_bytes);
        let back: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(back["truncated"], json!(true));
        assert_eq!(back["requestMessages"][0]["role"], json!("system"), "the system prompt stays");
        assert!(back["requestMessages"].as_array().unwrap().len() < 41);
    }

    #[test]
    fn the_timestamp_is_iso_utc_to_the_millisecond() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00.000Z");
        // 2026-12-07T19:20:00.123Z
        assert_eq!(iso8601(1_796_671_200_123), "2026-12-07T19:20:00.123Z");
    }

    #[test]
    fn the_finish_reason_speaks_the_sheets_vocabulary() {        assert_eq!(finish_reason(&StopReason::ToolUse), "toolCalls");
        assert_eq!(finish_reason(&StopReason::MaxTokens), "length");
        assert_eq!(finish_reason(&StopReason::Refusal), "contentFilter");
        assert_eq!(finish_reason(&StopReason::EndTurn), "stop");
        assert_eq!(finish_reason(&StopReason::Cancelled), "cancelled");
    }
}
