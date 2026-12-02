//! Tool result budgets, ported from TS `tool/executor/result-serialization.ts` and
//! `tool/executor/result-content-projection.ts` (the string-content path).
//!
//! Every tool result passes `apply` after scrubbing/trimming, exactly where the reference executor
//! runs `serializeOutput`: empty output becomes `(<name> completed with no output)`, oversized
//! output is fitted to `min(maxModelBytes, maxInlineBytes)` with the reference's truncation suffix.
//!
//! Not ported (documented deviations):
//! - the `artifact` persistence branch (`tryWriteToolArtifact` /
//!   `formatGenericPersistedOutputContent`): this crate has no artifact-store wiring at the
//!   executor layer yet, so `strategy: "artifact"` falls back to the reference's no-store path,
//!   which is the same truncate-with-suffix behaviour;
//! - `maxModelChars` (no tool in the contract dump declares it);
//! - the `tool_reference` / official-CUA structured-content projections (CUA is desktop-only; the
//!   reference build we port from stubs its frame contract out);
//! - `findArtifactPath` hints from structured handler output (no ported tool emits those keys).
//!
//! All byte counting is UTF-8 (`Buffer.byteLength(..., "utf8")`); fitting walks Unicode scalar
//! values like the reference's `Array.from`, so Arabic and astral text is never split mid-character.

use serde_json::Value;

/// TS `preview.direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Head,
    Tail,
}

/// TS `ToolResultBudget` (the fields the string path reads).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Budget {
    pub max_inline_bytes: usize,
    pub max_model_bytes: usize,
    /// Kept as the raw contract string: it is interpolated into the truncation suffix verbatim.
    pub strategy: String,
    pub direction: Direction,
}

impl Budget {
    /// Parse a contract `resultBudget` object.
    pub fn from_contract(v: &Value) -> Option<Budget> {
        let obj = v.as_object()?;
        let max_inline_bytes = obj.get("maxInlineBytes").and_then(Value::as_u64)? as usize;
        let max_model_bytes = obj.get("maxModelBytes").and_then(Value::as_u64)? as usize;
        let strategy = obj.get("strategy").and_then(Value::as_str).unwrap_or("truncate").to_string();
        let direction = match obj.get("preview").and_then(|p| p.get("direction")).and_then(Value::as_str) {
            Some("tail") => Direction::Tail,
            _ => Direction::Head,
        };
        Some(Budget { max_inline_bytes, max_model_bytes, strategy, direction })
    }

    /// TS `DEFAULT_RESULT_BUDGET`.
    pub fn default_budget() -> Budget {
        Budget { max_inline_bytes: 100_000, max_model_bytes: 100_000, strategy: "truncate".into(), direction: Direction::Head }
    }

    /// The generic MCP budget from TS `mcp/index.ts` `createMcpToolEntry` (and `mcp/app-tools.ts`).
    /// The official-CUA (256 KiB) and host-node_repl (artifact) branches are desktop-only.
    pub fn mcp() -> Budget {
        Budget { max_inline_bytes: 100_000, max_model_bytes: 50_000, strategy: "truncate".into(), direction: Direction::Head }
    }

    /// Budget for a registered tool name: the dumped contract for built-ins, the MCP budget for
    /// `mcp__*` tools, the default for anything else.
    pub fn for_tool(name: &str) -> Budget {
        if let Some(c) = crate::contract::get(name) {
            if let Some(b) = Budget::from_contract(&c.result_budget) {
                return b;
            }
        }
        if name.starts_with("mcp__") {
            return Budget::mcp();
        }
        Budget::default_budget()
    }

    /// TS `Math.max(0, Math.min(maxModelBytes, maxInlineBytes))`.
    pub fn max_model_bytes(&self) -> usize {
        self.max_model_bytes.min(self.max_inline_bytes)
    }
}

/// TS `fitStringToBytes`: binary-search the longest char prefix (head) or suffix (tail) whose
/// UTF-8 encoding fits `max_bytes`. Never splits a scalar value.
pub fn fit_string_to_bytes(value: &str, max_bytes: usize, direction: Direction) -> String {
    if max_bytes == 0 {
        return String::new();
    }
    if value.len() <= max_bytes {
        return value.to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    let (mut low, mut high) = (0usize, chars.len());
    while low < high {
        let mid = (low + high + 1) / 2; // Math.ceil((low + high) / 2)
        let candidate: String = match direction {
            Direction::Head => chars[..mid].iter().collect(),
            Direction::Tail => chars[chars.len() - mid..].iter().collect(),
        };
        if candidate.len() <= max_bytes {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    match direction {
        Direction::Head => chars[..low].iter().collect(),
        Direction::Tail => chars[chars.len() - low..].iter().collect(),
    }
}

/// TS `fitContentWithSuffix`: the suffix is always preserved (head-fitted); the remaining budget
/// goes to the content, fitted in the preview direction.
pub fn fit_content_with_suffix(content: &str, max_bytes: usize, suffix: &str, direction: Direction) -> String {
    if max_bytes == 0 {
        return String::new();
    }
    let suffix_content = fit_string_to_bytes(suffix, max_bytes, Direction::Head);
    let remaining = max_bytes - suffix_content.len();
    if remaining == 0 {
        return suffix_content;
    }
    format!("{}{}", fit_string_to_bytes(content, remaining, direction), suffix_content)
}

/// TS `serializeOutput` (string path, no artifact store): empty placeholder, passthrough under
/// budget, truncate-with-suffix over budget.
pub fn apply(tool_name: &str, text: &str, budget: &Budget) -> String {
    if text.trim().is_empty() {
        return format!("({tool_name} completed with no output)");
    }
    let original_bytes = text.len();
    let max_model_bytes = budget.max_model_bytes();
    if original_bytes <= max_model_bytes {
        return text.to_string();
    }
    let suffix = format!(
        "\n\n[Tool output truncated by resultBudget: originalBytes={original_bytes}, maxModelBytes={max_model_bytes}, strategy={}]",
        budget.strategy
    );
    fit_content_with_suffix(text, max_model_bytes, &suffix, budget.direction)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ctx_for_tests, Registry, Tool, ToolKind, ToolOutput, ToolResult};
    use serde_json::json;
    use std::sync::Arc;

    #[test]
    fn budgets_come_from_the_contract_dump() {
        let b = Budget::for_tool("SendMessage");
        assert_eq!(b.max_inline_bytes, 4096);
        assert_eq!(b.max_model_bytes, 4096);
        assert_eq!(b.strategy, "truncate");
        assert_eq!(b.direction, Direction::Head);

        let b = Budget::for_tool("Bash");
        assert_eq!((b.max_inline_bytes, b.max_model_bytes), (30_000, 30_000));
        assert_eq!(b.strategy, "artifact");
        assert_eq!(b.direction, Direction::Tail);

        let b = Budget::for_tool("Read");
        assert_eq!((b.max_inline_bytes, b.max_model_bytes), (262_144, 262_144));
    }

    #[test]
    fn mcp_and_default_budgets_match_the_reference() {
        let b = Budget::for_tool("mcp__my_srv__tool");
        assert_eq!((b.max_inline_bytes, b.max_model_bytes), (100_000, 50_000));
        assert_eq!(b.strategy, "truncate");
        assert_eq!(b.direction, Direction::Head);

        let b = Budget::for_tool("NoSuchTool");
        assert_eq!((b.max_inline_bytes, b.max_model_bytes), (100_000, 100_000));
    }

    #[test]
    fn fit_string_to_bytes_head_and_tail() {
        assert_eq!(fit_string_to_bytes("hello world", 5, Direction::Head), "hello");
        assert_eq!(fit_string_to_bytes("hello world", 5, Direction::Tail), "world");
        assert_eq!(fit_string_to_bytes("abc", 10, Direction::Head), "abc");
        assert_eq!(fit_string_to_bytes("abc", 0, Direction::Head), "");
    }

    #[test]
    fn fit_string_to_bytes_never_splits_arabic_or_astral_chars() {
        // Arabic letters are 2 UTF-8 bytes each; an odd budget must drop the partial char.
        let arabic = "مرحبا بالعالم"; // 13 chars
        let fitted = fit_string_to_bytes(arabic, 5, Direction::Head);
        assert_eq!(fitted, "مر"); // 4 bytes; a third char would be 6 > 5
        let fitted = fit_string_to_bytes(arabic, 5, Direction::Tail);
        assert_eq!(fitted, "لم"); // last two chars (4 bytes)
        // Astral chars (4 bytes): budget 6 fits exactly one.
        let emojis = "😀😀😀";
        assert_eq!(fit_string_to_bytes(emojis, 6, Direction::Head), "😀");
        assert_eq!(fit_string_to_bytes(emojis, 6, Direction::Tail), "😀");
    }

    #[test]
    fn fit_content_with_suffix_preserves_the_suffix() {
        let suffix = "\n\n[truncated]"; // 13 bytes
        let out = fit_content_with_suffix("abcdefghij", 15, suffix, Direction::Head);
        assert_eq!(out, "ab\n\n[truncated]");
        let out = fit_content_with_suffix("abcdefghij", 15, suffix, Direction::Tail);
        assert_eq!(out, "ij\n\n[truncated]");
        // Suffix longer than the whole budget: the suffix itself is head-fitted.
        let out = fit_content_with_suffix("abcdefghij", 4, suffix, Direction::Head);
        assert_eq!(out, "\n\n[t");
    }

    #[test]
    fn apply_empty_output_gets_the_reference_placeholder() {
        assert_eq!(apply("Bash", "", &Budget::default_budget()), "(Bash completed with no output)");
        assert_eq!(apply("Read", "  \n ", &Budget::default_budget()), "(Read completed with no output)");
    }

    #[test]
    fn apply_passes_through_under_budget() {
        let b = Budget { max_inline_bytes: 100, max_model_bytes: 50, strategy: "truncate".into(), direction: Direction::Head };
        assert_eq!(apply("X", "short", &b), "short");
    }

    #[test]
    fn apply_truncates_with_the_reference_suffix() {
        let b = Budget { max_inline_bytes: 200, max_model_bytes: 120, strategy: "truncate".into(), direction: Direction::Head };
        let text = "a".repeat(300);
        let out = apply("X", &text, &b);
        let suffix = "\n\n[Tool output truncated by resultBudget: originalBytes=300, maxModelBytes=120, strategy=truncate]";
        assert!(out.ends_with(suffix), "{out}");
        assert!(out.len() <= 120, "{}", out.len());
        assert!(out.starts_with("aaa"));
        // maxModelBytes = min(maxModelBytes, maxInlineBytes): inline caps below model.
        let b = Budget { max_inline_bytes: 80, max_model_bytes: 120, strategy: "truncate".into(), direction: Direction::Head };
        let out = apply("X", &text, &b);
        assert!(out.contains("maxModelBytes=80"), "{out}");
        assert!(out.len() <= 80);
    }

    #[test]
    fn apply_tail_direction_keeps_the_end() {
        let b = Budget { max_inline_bytes: 120, max_model_bytes: 120, strategy: "artifact".into(), direction: Direction::Tail };
        let text = format!("{}{}", "h".repeat(200), "TAIL-MARKER");
        let out = apply("Bash", &text, &b);
        assert!(out.contains("maxModelBytes=120, strategy=artifact]"), "{out}");
        // tail preview: the bytes right before the suffix are the end of the original
        let before_suffix = out.split("\n\n[Tool output truncated").next().unwrap();
        assert!(before_suffix.ends_with("TAIL-MARKER"), "{before_suffix}");
        assert!(!before_suffix.starts_with("hhh") || before_suffix.len() <= 120);
    }

    #[test]
    fn apply_truncates_arabic_on_char_boundaries() {
        let b = Budget { max_inline_bytes: 200, max_model_bytes: 120, strategy: "truncate".into(), direction: Direction::Head };
        let text = "م".repeat(200); // 400 bytes
        let out = apply("X", &text, &b);
        let suffix = "\n\n[Tool output truncated by resultBudget: originalBytes=400, maxModelBytes=120, strategy=truncate]";
        assert!(out.ends_with(suffix));
        assert!(out.len() <= 120);
        let kept = out.trim_end_matches(suffix);
        assert!(kept.chars().all(|c| c == 'م'));
        assert_eq!(kept.len() % 2, 0);
    }

    // ---- Registry integration -------------------------------------------------------------

    struct Fixed {
        name: String,
        out: String,
    }
    impl Tool for Fixed {
        fn name(&self) -> &str {
            &self.name
        }
        fn description(&self) -> String {
            "test".into()
        }
        fn input_schema(&self) -> Value {
            json!({"type":"object"})
        }
        fn kind(&self) -> ToolKind {
            ToolKind::Read
        }
        fn call(&self, _: &crate::ToolCtx, _: Value) -> ToolResult {
            Ok(ToolOutput::ok(self.out.clone()))
        }
        fn max_output_tokens(&self) -> Option<usize> {
            Some(50_000) // same headroom McpTool declares, so the byte budget binds first
        }
    }

    #[test]
    fn registry_applies_the_mcp_budget_to_mcp_tools() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registry::new();
        r.register(Arc::new(Fixed { name: "mcp__srv__big".into(), out: "x".repeat(60_000) }));
        let o = r.execute(&ctx_for_tests(d.path()), "mcp__srv__big", json!({}));
        assert!(!o.is_error);
        assert!(o.text.ends_with("maxModelBytes=50000, strategy=truncate]"), "len={}", o.text.len());
        assert!(o.text.len() <= 50_000, "{}", o.text.len());
    }

    #[test]
    fn registry_marks_empty_success_with_the_placeholder() {
        let d = tempfile::tempdir().unwrap();
        let mut r = Registry::new();
        r.register(Arc::new(Fixed { name: "mcp__srv__empty".into(), out: String::new() }));
        let o = r.execute(&ctx_for_tests(d.path()), "mcp__srv__empty", json!({}));
        assert_eq!(o.text, "(mcp__srv__empty completed with no output)");
    }
}
