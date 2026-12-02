//! Streaming tool-input preview helpers, from `core/src/runtime/methods/model.ts`
//! (`appendToolInputDelta` / `flushToolInputDelta`).
//!
//! While the model streams a tool call's input JSON, deltas are buffered per tool call and
//! flushed to the UI early when the buffer crosses a real or JSON-escaped line break (Write /
//! Edit line experience depends on newlines reaching the UI quickly), with a long-single-line
//! fallback so a break-less argument does not sit in the buffer until `tool_input_end`.
//!
//! The buffering loop itself is engine-lane (reev-agent-core); these are the pure helpers it
//! consumes, ported letter-for-letter.

/// TS `TOOL_INPUT_STREAM_DELTA_FALLBACK_FLUSH_CHARS = 4096`. Compared against the JS string
/// length — UTF-16 code units, not bytes (see [`tool_input_delta_should_flush`]).
pub const TOOL_INPUT_STREAM_DELTA_FALLBACK_FLUSH_CHARS: usize = 4096;

/// TS `hasToolInputLineBreak(value)`: a real (`\n`, `\r`) or JSON-escaped (`\\n`, `\\r`)
/// line break anywhere in the buffered delta.
pub fn has_tool_input_line_break(value: &str) -> bool {
    value.contains('\n') || value.contains('\r') || value.contains("\\n") || value.contains("\\r")
}

/// TS flush condition in `appendToolInputDelta`:
/// `hasToolInputLineBreak(next) || next.length >= TOOL_INPUT_STREAM_DELTA_FALLBACK_FLUSH_CHARS`.
///
/// `next.length` is the JS string length, i.e. UTF-16 code units — mirrored with
/// `encode_utf16().count()` so Arabic content (2 units per supplementary char, 1 per BMP
/// char, vs 2-4 UTF-8 bytes) flushes at exactly the same point as the reference.
pub fn tool_input_delta_should_flush(buffered: &str) -> bool {
    has_tool_input_line_break(buffered)
        || buffered.encode_utf16().count() >= TOOL_INPUT_STREAM_DELTA_FALLBACK_FLUSH_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_chars_is_4096() {
        assert_eq!(TOOL_INPUT_STREAM_DELTA_FALLBACK_FLUSH_CHARS, 4096);
    }

    #[test]
    fn detects_real_and_escaped_breaks() {
        assert!(has_tool_input_line_break("line1\nline2"));
        assert!(has_tool_input_line_break("line1\rline2"));
        assert!(has_tool_input_line_break("{\"content\":\"a\\nb\"}"));
        assert!(has_tool_input_line_break("{\"content\":\"a\\rb\"}"));
        assert!(!has_tool_input_line_break("{\"path\":\"src/main.rs\"}"));
        assert!(!has_tool_input_line_break(""));
        // backslash alone, or n alone, is not a break
        assert!(!has_tool_input_line_break("a\\xb"));
        assert!(!has_tool_input_line_break("plain text"));
    }

    #[test]
    fn flush_on_break_regardless_of_length() {
        assert!(tool_input_delta_should_flush("\n"));
        assert!(tool_input_delta_should_flush("x\\ny"));
    }

    #[test]
    fn flush_threshold_counts_utf16_units() {
        // 4095 ASCII chars: no flush; 4096: flush (JS length == char count here).
        assert!(!tool_input_delta_should_flush(&"a".repeat(4095)));
        assert!(tool_input_delta_should_flush(&"a".repeat(4096)));
        // Arabic BMP chars: 1 UTF-16 unit each but 2 UTF-8 bytes — 4096 of them must flush
        // (byte counting would flush at 2048).
        let arabic = "م".repeat(4095);
        assert_eq!(arabic.len(), 4095 * 2);
        assert!(!tool_input_delta_should_flush(&arabic));
        assert!(tool_input_delta_should_flush(&"م".repeat(4096)));
        // Supplementary-plane emoji: 2 UTF-16 units each, 4 UTF-8 bytes — 2048 of them hit
        // the 4096-unit threshold exactly like the reference.
        let emoji = "\u{1F600}".repeat(2047);
        assert!(!tool_input_delta_should_flush(&emoji));
        assert!(tool_input_delta_should_flush(&"\u{1F600}".repeat(2048)));
    }
}
