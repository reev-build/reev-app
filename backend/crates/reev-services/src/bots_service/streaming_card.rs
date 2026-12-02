//! Streaming reply card timeline (botsService.ts startTaskStream 5137-5230):
//! the streamingCardBlocks model, its append helpers and the card-block
//! projection fed to createStreamingReplyCard/updateStreamingReplyCard.
//! Tool-call state lives in bots_reply (shared with the text reply modes);
//! this module only tracks block order and expand/collapse.

use serde_json::Value;

use crate::bots_providers::{BotCardHandle, BotStreamingReplyCardBlock, BotStreamingReplyCardState};
use crate::bots_reply::{format_tool_call_summary_line, FormatOptions, ToolCalls};

use super::commands::msg;

/// TS streamingCardStatus ("running" | "sealed" | "completed" | "error").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamingCardStatus {
    Running,
    Sealed,
    Completed,
    Error,
}

impl StreamingCardStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Sealed => "sealed",
            Self::Completed => "completed",
            Self::Error => "error",
        }
    }
}

/// TS StreamingCardTimelineBlock.
#[derive(Debug, Clone, PartialEq)]
enum TimelineBlock {
    Message(String),
    Tools(Vec<String>),
}

/// TS streamingCardBlocks + streamingCardStatus.
#[derive(Debug)]
pub struct StreamingCardTimeline {
    blocks: Vec<TimelineBlock>,
    status: StreamingCardStatus,
}

impl Default for StreamingCardTimeline {
    fn default() -> Self {
        Self { blocks: vec![], status: StreamingCardStatus::Running }
    }
}

impl StreamingCardTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> StreamingCardStatus {
        self.status
    }

    pub fn set_status(&mut self, status: StreamingCardStatus) {
        self.status = status;
    }

    /// TS appendStreamingCardMessageChunk: chunks merge into the tail
    /// message block verbatim (no trimming); a tools tail starts a new one.
    pub fn append_message_chunk(&mut self, content: &str) {
        if content.is_empty() {
            return;
        }
        if let Some(TimelineBlock::Message(text)) = self.blocks.last_mut() {
            text.push_str(content);
            return;
        }
        self.blocks.push(TimelineBlock::Message(content.to_string()));
    }

    /// TS appendStreamingCardMessages: trimmed non-empty messages; a
    /// non-empty message tail joins with a blank line.
    pub fn append_messages<'a>(&mut self, messages: impl IntoIterator<Item = &'a str>) {
        for message in messages {
            let message = message.trim();
            if message.is_empty() {
                continue;
            }
            let merged = match self.blocks.last_mut() {
                Some(TimelineBlock::Message(text)) if !text.trim().is_empty() => {
                    *text = format!("{}\n\n{}", text.trim(), message);
                    true
                }
                _ => false,
            };
            if !merged {
                self.blocks.push(TimelineBlock::Message(message.to_string()));
            }
        }
    }

    /// TS hasStreamingCardMessageText.
    pub fn has_message_text(&self) -> bool {
        self.blocks
            .iter()
            .any(|block| matches!(block, TimelineBlock::Message(text) if !text.trim().is_empty()))
    }

    /// TS appendStreamingCardTool: a tool id already tracked anywhere is
    /// never duplicated; consecutive tools share one block.
    pub fn append_tool(&mut self, tool_id: &str) {
        let known = self
            .blocks
            .iter()
            .any(|block| matches!(block, TimelineBlock::Tools(ids) if ids.iter().any(|id| id == tool_id)));
        if known {
            return;
        }
        if let Some(TimelineBlock::Tools(ids)) = self.blocks.last_mut() {
            ids.push(tool_id.to_string());
            return;
        }
        self.blocks.push(TimelineBlock::Tools(vec![tool_id.to_string()]));
    }

    /// Latest tools-block index (TS reduce over streamingCardBlocks).
    fn latest_tool_block_index(&self) -> Option<usize> {
        self.blocks
            .iter()
            .enumerate()
            .filter(|(_, block)| matches!(block, TimelineBlock::Tools(_)))
            .map(|(index, _)| index)
            .last()
    }

    /// TS buildStreamingCardBlocks. Unknown tool ids drop their block;
    /// only the latest tools block is expanded, and only while running;
    /// an empty card shows the working placeholder.
    pub fn build_blocks(
        &self,
        workspace_path: Option<&str>,
        tool_calls: &ToolCalls,
    ) -> Vec<BotStreamingReplyCardBlock> {
        let options = FormatOptions {
            workspace_path: workspace_path.map(str::to_string),
            locale: None,
        };
        let latest_tool = self.latest_tool_block_index();
        let mut out: Vec<BotStreamingReplyCardBlock> = vec![];
        for (index, block) in self.blocks.iter().enumerate() {
            match block {
                TimelineBlock::Message(text) => {
                    let text = text.trim();
                    if !text.is_empty() {
                        out.push(BotStreamingReplyCardBlock::Message { text: text.to_string() });
                    }
                }
                TimelineBlock::Tools(ids) => {
                    let summaries: Vec<String> = ids
                        .iter()
                        .filter_map(|id| tool_calls.get(id))
                        .map(|tc| format_tool_call_summary_line(tc, &options))
                        .collect();
                    if summaries.is_empty() {
                        continue;
                    }
                    out.push(BotStreamingReplyCardBlock::Tools {
                        summaries,
                        title: Some(msg("streamingToolSummaries", &[])),
                        expanded: Some(
                            self.status == StreamingCardStatus::Running
                                && Some(index) == latest_tool,
                        ),
                    });
                }
            }
        }
        if out.is_empty() {
            out.push(BotStreamingReplyCardBlock::Message {
                text: msg("streamingWorking", &[]),
            });
        }
        out
    }
}

/// TS supportsStreamingCardReply: group/automation streams pin
/// summary_changes; private streams follow the user's granularity.
pub fn supports_streaming_card_reply(
    bot: &Value,
    user: &Value,
    group_or_automation: bool,
    adapter_supported: bool,
) -> bool {
    let provider = bot.get("provider").and_then(Value::as_str).unwrap_or("");
    let mode = if group_or_automation {
        "summary_changes"
    } else {
        crate::bots_core::normalize_reply_granularity(
            provider,
            user.get("replyMode").and_then(Value::as_str),
        )
    };
    mode == "streaming_card" && crate::bots_core::is_feishu_provider(provider) && adapter_supported
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bots_reply::ToolCallState;
    use serde_json::json;
    use std::collections::HashMap;

    fn tool(id: &str, title: &str, status: &str) -> (String, ToolCallState) {
        (
            id.to_string(),
            ToolCallState {
                tool_id: id.to_string(),
                parent_tool_use_id: None,
                title: Some(title.to_string()),
                kind: Some("tool".to_string()),
                input: Value::Null,
                output: Value::Null,
                status: Some(status.to_string()),
                error: None,
                raw: Value::Null,
            },
        )
    }

    #[test]
    fn message_chunks_merge_only_into_a_message_tail() {
        let mut tl = StreamingCardTimeline::new();
        tl.append_message_chunk("");
        tl.append_message_chunk("hello");
        tl.append_message_chunk(" world");
        tl.append_tool("t1");
        tl.append_message_chunk("after");
        let blocks = tl.build_blocks(None, &ToolCalls(vec![]));
        assert_eq!(blocks.len(), 2, "empty chunk dropped, tools without calls dropped");
        assert_eq!(
            blocks[0],
            BotStreamingReplyCardBlock::Message { text: "hello world".into() }
        );
        assert_eq!(
            blocks[1],
            BotStreamingReplyCardBlock::Message { text: "after".into() }
        );
    }

    #[test]
    fn append_messages_trims_and_joins_with_blank_line() {
        let mut tl = StreamingCardTimeline::new();
        tl.append_messages(["  ", "one"]);
        tl.append_messages(["two  ", " "]);
        tl.append_tool("t1");
        // A whitespace-only message tail does not absorb the next message.
        let mut tl2 = StreamingCardTimeline::new();
        tl2.append_message_chunk("   ");
        tl2.append_messages(["x"]);
        let blocks = tl.build_blocks(None, &ToolCalls(vec![]));
        assert_eq!(
            blocks[0],
            BotStreamingReplyCardBlock::Message { text: "one\n\ntwo".into() }
        );
        let blocks2 = tl2.build_blocks(None, &ToolCalls(vec![]));
        assert_eq!(
            blocks2[0],
            BotStreamingReplyCardBlock::Message { text: "x".into() },
            "whitespace tail trimmed away, message pushed fresh"
        );
        assert!(tl.has_message_text());
        let mut empty = StreamingCardTimeline::new();
        empty.append_message_chunk("  ");
        assert!(!empty.has_message_text());
    }

    #[test]
    fn tools_dedup_and_share_consecutive_blocks() {
        let mut tl = StreamingCardTimeline::new();
        tl.append_tool("t1");
        tl.append_tool("t2");
        tl.append_tool("t1");
        tl.append_message_chunk("m");
        tl.append_tool("t3");
        tl.append_tool("t2");
        let calls: HashMap<String, ToolCallState> = [
            tool("t1", "Read", "completed"),
            tool("t2", "Bash", "in_progress"),
            tool("t3", "Edit", "failed"),
        ]
        .into_iter()
        .collect();
        let blocks = tl.build_blocks(Some("/w"), &ToolCalls(calls.values().cloned().collect()));
        assert_eq!(blocks.len(), 3);
        let BotStreamingReplyCardBlock::Tools { summaries, title, expanded } = &blocks[0] else {
            panic!("tools block")
        };
        assert_eq!(summaries.len(), 2, "t1+t2 share the first block");
        assert!(summaries[0].contains("Completed"));
        assert!(summaries[1].contains("Running"));
        assert_eq!(title.as_deref(), Some(msg("streamingToolSummaries", &[]).as_str()));
        assert_eq!(*expanded, Some(false), "earlier tools block stays collapsed");
        let BotStreamingReplyCardBlock::Tools { expanded, summaries, .. } = &blocks[2] else {
            panic!("tools block")
        };
        assert_eq!(summaries.len(), 1, "t3 alone after the message");
        assert_eq!(*expanded, Some(true), "latest tools block expanded while running");
        tl.set_status(StreamingCardStatus::Completed);
        let blocks = tl.build_blocks(Some("/w"), &ToolCalls(calls.values().cloned().collect()));
        let BotStreamingReplyCardBlock::Tools { expanded, .. } = &blocks[2] else {
            panic!("tools block")
        };
        assert_eq!(*expanded, Some(false), "nothing expanded once sealed");
        assert_eq!(StreamingCardStatus::Sealed.as_str(), "sealed");
        assert_eq!(StreamingCardStatus::Error.as_str(), "error");
    }

    #[test]
    fn unknown_tools_drop_their_block_and_empty_card_works() {
        let mut tl = StreamingCardTimeline::new();
        tl.append_tool("ghost");
        let blocks = tl.build_blocks(None, &ToolCalls(vec![]));
        assert_eq!(
            blocks,
            vec![BotStreamingReplyCardBlock::Message { text: msg("streamingWorking", &[]) }],
            "empty card shows the working placeholder"
        );
    }

    #[test]
    fn supports_predicate_mirrors_mode_and_provider_rules() {
        let bot = json!({"provider": "feishu"});
        let streaming = json!({"replyMode": "streaming_card"});
        assert!(supports_streaming_card_reply(&bot, &streaming, false, true));
        assert!(!supports_streaming_card_reply(&bot, &streaming, false, false), "adapter methods required");
        assert!(!supports_streaming_card_reply(&bot, &streaming, true, true), "group pins summary_changes");
        assert!(!supports_streaming_card_reply(&json!({"provider": "telegram"}), &streaming, false, true));
        // feishu supports only streaming_card: any user mode normalizes up.
        assert!(supports_streaming_card_reply(&bot, &json!({"replyMode": "assistant_changes"}), false, true));
    }
}

/// TS FEISHU_STREAMING_CARD_MIN_UPDATE_INTERVAL_MS.
pub const STREAMING_CARD_MIN_UPDATE_INTERVAL_MS: i64 = 1_000;
/// TS FEISHU_STREAMING_CARD_REQUEST_TIMEOUT_MS.
pub const STREAMING_CARD_REQUEST_TIMEOUT_MS: i64 = 15_000;
/// TS FEISHU_STREAMING_CARD_FAILURE_BACKOFF_BASE_MS.
pub const STREAMING_CARD_FAILURE_BACKOFF_BASE_MS: i64 = 1_000;
/// TS FEISHU_STREAMING_CARD_FAILURE_CIRCUIT_THRESHOLD.
pub const STREAMING_CARD_FAILURE_CIRCUIT_THRESHOLD: u32 = 3;

/// TS syncStreamingCardReply's throttle/circuit state (5235-5320). The
/// adapter calls stay with the caller; this only decides whether an attempt
/// may start and records its outcome. Failure backoff and the circuit are
/// evaluated before the force flag, so a single 400 can never storm.
#[derive(Debug, Default)]
pub struct StreamingCardSyncGate {
    last_update_at: i64,
    consecutive_failures: u32,
    next_attempt_at: i64,
    circuit_open: bool,
}

impl StreamingCardSyncGate {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn circuit_open(&self) -> bool {
        self.circuit_open
    }

    pub fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    /// TS: circuit open or still backing off -> skip; with a live handle and
    /// no force, updates are throttled to the min interval. A first create
    /// (no handle) is never throttled.
    pub fn may_attempt(&self, now: i64, has_handle: bool, force: bool) -> bool {
        if self.circuit_open || now < self.next_attempt_at {
            return false;
        }
        if has_handle && !force && now - self.last_update_at < STREAMING_CARD_MIN_UPDATE_INTERVAL_MS
        {
            return false;
        }
        true
    }

    /// TS success path: the time base moves to the success moment and the
    /// failure state resets.
    pub fn record_success(&mut self, now: i64) {
        self.last_update_at = now;
        self.consecutive_failures = 0;
        self.next_attempt_at = 0;
    }

    /// TS failure path: exponential backoff; at the threshold the circuit
    /// opens (true) and no further attempt is made.
    pub fn record_failure(&mut self, now: i64) -> bool {
        self.consecutive_failures += 1;
        if self.consecutive_failures >= STREAMING_CARD_FAILURE_CIRCUIT_THRESHOLD {
            self.circuit_open = true;
            return true;
        }
        self.next_attempt_at =
            now + STREAMING_CARD_FAILURE_BACKOFF_BASE_MS * 2_i64.pow(self.consecutive_failures - 1);
        false
    }
}

impl StreamingCardTimeline {
    /// TS sealStreamingCardReply: the card is sealed for its final sync, and
    /// once synced the blocks reset so the continuation writes a fresh card.
    pub fn begin_seal(&mut self) {
        self.status = StreamingCardStatus::Sealed;
    }

    /// TS sealStreamingCardReply reset: status back to running with empty
    /// blocks after the sealed card synced.
    pub fn reset_after_seal(&mut self) {
        self.blocks.clear();
        self.status = StreamingCardStatus::Running;
    }
}

#[cfg(test)]
mod gate_tests {
    use super::*;

    #[test]
    fn throttle_applies_only_to_updates_without_force() {
        let mut gate = StreamingCardSyncGate::new();
        assert!(gate.may_attempt(10_000, false, false), "first create never throttled");
        gate.record_success(10_000);
        assert!(!gate.may_attempt(10_500, true, false), "update inside the min interval skipped");
        assert!(gate.may_attempt(10_500, true, true), "force bypasses the min interval");
        assert!(gate.may_attempt(11_001, true, false), "interval elapsed");
        assert!(gate.may_attempt(10_500, false, false), "lost handle creates immediately");
    }

    #[test]
    fn backoff_precedes_force_and_circuit_opens_at_threshold() {
        let mut gate = StreamingCardSyncGate::new();
        assert!(!gate.record_failure(10_000));
        assert_eq!(gate.consecutive_failures(), 1);
        assert!(!gate.may_attempt(10_999, false, true), "backoff wins over force");
        assert!(gate.may_attempt(11_000, false, false), "1s base backoff elapsed");
        assert!(!gate.record_failure(11_000));
        assert!(!gate.may_attempt(12_999, false, true));
        assert!(gate.may_attempt(13_000, false, false), "2s backoff elapsed");
        assert!(gate.record_failure(13_000), "third failure opens the circuit");
        assert!(gate.circuit_open());
        assert!(!gate.may_attempt(99_999, false, true), "circuit never retries");
    }

    #[test]
    fn success_resets_backoff() {
        let mut gate = StreamingCardSyncGate::new();
        gate.record_failure(1_000);
        gate.record_success(2_000);
        assert_eq!(gate.consecutive_failures(), 0);
        assert!(gate.may_attempt(2_001, false, false));
        assert!(!gate.may_attempt(2_500, true, false), "time base moved to the success");
    }

    #[test]
    fn seal_marks_then_resets_the_timeline() {
        let mut tl = StreamingCardTimeline::new();
        tl.append_message_chunk("done");
        tl.begin_seal();
        assert_eq!(tl.status(), StreamingCardStatus::Sealed);
        tl.reset_after_seal();
        assert_eq!(tl.status(), StreamingCardStatus::Running);
        assert!(!tl.has_message_text(), "blocks cleared for the continuation");
    }
}

// ===== streaming card delivery port + sync (delta 48; TS 5231-5355) =====

/// Error prefix marking a provider-side delivery rejection (TS
/// error.deliveryRejected === true): a rejected card is a KNOWN delivery
/// failure; anything else leaves delivery unknown.
pub const STREAMING_CARD_DELIVERY_REJECTED_PREFIX: &str = "DELIVERY_REJECTED:";

/// TS optional adapter methods createStreamingReplyCard /
/// updateStreamingReplyCard / splitStreamingReplyCardStates. The adapter
/// (RPC surface, slice g) owns request timeouts and abort semantics; the
/// sync loop here is sequential like the TS streamingCardQueue.
pub trait StreamingReplyCardPort: Send + Sync {
    /// Both adapter methods exist for this bot (TS supportsStreamingCardReply
    /// adapter checks).
    fn supports_streaming_cards(&self, bot: &Value) -> bool {
        let _ = bot;
        false
    }
    /// TS splitStreamingReplyCardStates; absent adapter method = one segment.
    fn split_states(&self, state: &BotStreamingReplyCardState) -> Vec<BotStreamingReplyCardState> {
        vec![state.clone()]
    }
    /// TS createStreamingReplyCard. Ok(None) is the silent "code=0 without
    /// message_id" case and is treated as a failure by the caller.
    fn create_card(
        &self,
        bot: &Value,
        state: &BotStreamingReplyCardState,
    ) -> Result<Option<BotCardHandle>, String>;
    /// TS updateStreamingReplyCard.
    fn update_card(
        &self,
        bot: &Value,
        handle: &BotCardHandle,
        state: &BotStreamingReplyCardState,
    ) -> Result<(), String>;
}
