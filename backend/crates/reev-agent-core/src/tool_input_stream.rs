//! SYNC: copy of reev-agent-tools `streaming.rs` (delta 18); the tools-crate copy is the reference source. Core carries its own so it has no tools dependency. Change both together.
//! Streaming tool-input preview helpers, from `core/src/runtime/methods/model.ts`
//! (`appendToolInputDelta` / `flushToolInputDelta`).
//!
//! While the model streams a tool call's input JSON, deltas are buffered per tool call and
//! flushed to the UI early when the buffer crosses a real or JSON-escaped line break (Write /
//! Edit line experience depends on newlines reaching the UI quickly), with a long-single-line
//! fallback so a break-less argument does not sit in the buffer until `tool_input_end`.
//!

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
    fn parity() {
        assert!(tool_input_delta_should_flush("a\\nb"));
        assert!(!tool_input_delta_should_flush(&"م".repeat(4095)));
        assert!(tool_input_delta_should_flush(&"م".repeat(4096)));
        assert!(tool_input_delta_should_flush(&"\u{1F600}".repeat(2048)));
    }
}
