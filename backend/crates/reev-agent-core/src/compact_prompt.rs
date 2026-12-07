//! Compaction prompt, ported verbatim from the reference CLI (`core/dist/compact/prompt.js`).
//!
//! `buildCompactPrompt(customInstructions)` is `NO_TOOLS_PREAMBLE + BASE_COMPACT_PROMPT +
//! customInstructionBlock + NO_TOOLS_TRAILER`. The text is the reference's, unchanged: the
//! guarantees it carries (every user message listed, security constraints preserved verbatim)
//! are what keeps a compacted session faithful to what the user actually asked for.

/// Shown before the summary spec: the summary request must not turn into a tool round.
pub const NO_TOOLS_PREAMBLE: &str = r##"CRITICAL: Respond with TEXT ONLY. Do NOT call any tools.

- Do NOT use Read, Bash, Grep, Glob, Edit, Write, or ANY other tool.
- You already have all the context you need in the conversation above.
- Tool calls will be REJECTED and will waste your only turn — you will fail the task.
- Your entire response must be plain text: an <analysis> block followed by a <summary> block.

"##;

/// Repeated after the spec, because the spec is long and the constraint is easy to lose.
pub const NO_TOOLS_TRAILER: &str = "\n\nREMINDER: Do NOT call any tools. Respond with plain text only — an <analysis> block followed by a <summary> block. Tool calls will be rejected and you will fail the task.";

/// The summary spec (nine sections, analysis block first).
pub const BASE_COMPACT_PROMPT: &str = r##"Your task is to create a detailed summary of the conversation so far, paying close attention to the user's explicit requests and your previous actions.
This summary should be thorough in capturing technical details, code patterns, and architectural decisions that would be essential for continuing development work without losing context.

Before providing your final summary, wrap your analysis in <analysis> tags to organize your thoughts and ensure you've covered all necessary points. In your analysis process:

1. Chronologically analyze each message and section of the conversation. For each section thoroughly identify:
   - The user's explicit requests and intents
   - Your approach to addressing the user's requests
   - Key decisions, technical concepts and code patterns
   - Specific details like:
     - file names
     - full code snippets
     - function signatures
     - file edits
   - Errors that you ran into and how you fixed them
   - Pay special attention to specific user feedback that you received, especially if the user told you to do something differently.
   - Note any security-relevant instructions or constraints the user stated (e.g., sensitive files or data to avoid, operations that must not be performed, credential or secret handling rules). These MUST be preserved verbatim in the summary so they continue to apply after compaction.
2. Double-check for technical accuracy and completeness, addressing each required element thoroughly.

Your summary should include the following sections:

1. Primary Request and Intent: Capture all of the user's explicit requests and intents in detail
2. Key Technical Concepts: List all important technical concepts, technologies, and frameworks discussed.
3. Files and Code Sections: Enumerate specific files and code sections examined, modified, or created. Pay special attention to the most recent messages and include full code snippets where applicable and include a summary of why this file read or edit is important.
4. Errors and fixes: List all errors that you ran into, and how you fixed them. Pay special attention to specific user feedback that you received, especially if the user told you to do something differently.
5. Problem Solving: Document problems solved and any ongoing troubleshooting efforts.
6. All user messages: List ALL user messages that are not tool results. These are critical for understanding the users' feedback and changing intent. Preserve any security-relevant instructions or constraints verbatim so they remain in effect after compaction.
7. Pending Tasks: Outline any pending tasks that you have explicitly been asked to work on.
8. Current Work: Describe in detail precisely what was being worked on immediately before this summary request, paying special attention to the most recent messages from both user and assistant. Include file names and code snippets where applicable.
9. Optional Next Step: List the next step that you will take that is related to the most recent work you were doing. IMPORTANT: ensure that this step is DIRECTLY in line with the user's most recent explicit requests, and the task you were working on immediately before this summary request. If your last task was concluded, then only list next steps if they are explicitly in line with the users request. Do not start on tangential requests or really old requests that were already completed without confirming with the user first.
                       If there is a next step, include direct quotes from the most recent conversation showing exactly what task you were working on and where you left off. This should be verbatim to ensure there's no drift in task interpretation.

Here's an example of how your output should be structured:

<example>
<analysis>
[Your thought process, ensuring all points are covered thoroughly and accurately]
</analysis>

<summary>
1. Primary Request and Intent:
   [Detailed description]

2. Key Technical Concepts:
   - [Concept 1]
   - [Concept 2]
   - [...]

3. Files and Code Sections:
   - [File Name 1]
      - [Summary of why this file is important]
      - [Summary of the changes made to this file, if any]
      - [Important Code Snippet]
   - [File Name 2]
      - [Important Code Snippet]
   - [...]

4. Errors and fixes:
    - [Detailed description of error 1]:
      - [How you fixed the error]
      - [User feedback on the error if any]
    - [...]

5. Problem Solving:
   [Description of solved problems and ongoing troubleshooting]

6. All user messages:${" "}
    - [Detailed non tool use user message]
    - [...]

7. Pending Tasks:
   - [Task 1]
   - [Task 2]
   - [...]

8. Current Work:
   [Precise description of current work]

9. Optional Next Step:
   [Optional Next step to take]

</summary>
</example>

Please provide your summary based on the conversation so far, following this structure and ensuring precision and thoroughness in your response.${" "}

There may be additional summarization instructions provided in the included context. If so, remember to follow these instructions when creating the above summary. Examples of instructions include:
<example>
## Compact Instructions
When summarizing the conversation focus on typescript code changes and also remember the mistakes you made and how you fixed them.
</example>

<example>
# Summary instructions
When you are using compact - please focus on test output and code changes. Include file reads verbatim.
</example>"##;

/// Retries when the compaction request itself is too long (reference `MAX_COMPACT_PROMPT_TOO_LONG_RETRIES`).
pub const MAX_COMPACT_PROMPT_TOO_LONG_RETRIES: usize = 3;
/// Marks the turn that was dropped to make a retry fit.
pub const COMPACT_PROMPT_TOO_LONG_RETRY_MARKER: &str = "[earlier conversation truncated for compaction retry]";
/// What the user sees when every retry is still too long.
pub const COMPACT_PROMPT_TOO_LONG_USER_MESSAGE: &str =
    "Conversation too long to compact automatically. Try /compact again after narrowing the active context.";

/// `buildCompactPrompt`: preamble, spec, optional focus instructions, trailer.
pub fn compact_prompt(custom_instructions: Option<&str>) -> String {
    let extra = match custom_instructions.map(str::trim).filter(|s| !s.is_empty()) {
        Some(c) => format!("\n\nAdditional Instructions:\n{c}"),
        None => String::new(),
    };
    format!("{NO_TOOLS_PREAMBLE}{BASE_COMPACT_PROMPT}{extra}{NO_TOOLS_TRAILER}")
}

/// `formatCompactSummary` from the reference (`core/dist/compact/summary.js`): the model is asked for an
/// `<analysis>` block followed by a `<summary>` block, and only the summary is worth keeping. The analysis is
/// the model's own reasoning: storing it would put that reasoning in the next session's context and inflate
/// every stored summary. A reply that carries no `<summary>` tag at all is kept as written - a model that
/// ignores the tag must not produce an empty summary.
pub fn format_compact_summary(text: &str) -> String {
    let mut formatted = text.trim().to_string();
    if formatted.is_empty() {
        return String::new();
    }
    // strip the first analysis block (the reference's regex is not global either)
    if let Some(a) = formatted.find("<analysis>") {
        if let Some(rel) = formatted[a..].find("</analysis>") {
            let end = a + rel + "</analysis>".len();
            formatted.replace_range(a..end, "");
        }
    }
    // unwrap <summary>...</summary> as `Summary:\n...`
    if let Some(o) = formatted.find("<summary>") {
        if let Some(rel) = formatted[o..].find("</summary>") {
            let inner_start = o + "<summary>".len();
            let inner_end = o + rel;
            let inner = formatted[inner_start..inner_end].trim().to_string();
            let end = inner_end + "</summary>".len();
            formatted.replace_range(o..end, &format!("Summary:\n{inner}"));
        }
    }
    // collapse runs of blank lines, as the reference does
    let mut out = String::with_capacity(formatted.len());
    let mut newlines = 0usize;
    for ch in formatted.chars() {
        if ch == '\n' {
            newlines += 1;
            if newlines <= 2 {
                out.push(ch);
            }
        } else {
            newlines = 0;
            out.push(ch);
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompt_matches_the_reference_shape() {
        let p = compact_prompt(None);
        assert!(p.starts_with("CRITICAL: Respond with TEXT ONLY"));
        assert!(p.ends_with("Tool calls will be rejected and you will fail the task."));
        // the nine sections the reference guarantees
        for n in 1..=9 {
            assert!(p.contains(&format!("{n}. ")), "section {n} missing");
        }
        assert!(p.contains("All user messages"));
        assert!(p.contains("MUST be preserved verbatim"));
        assert!(!p.contains("Additional Instructions:"));
    }

    #[test]
    fn format_strips_the_analysis_block_and_unwraps_the_summary() {
        let raw = "<analysis>\nthinking\n\n\nmore thinking\n</analysis>\n\n<summary>\n1. Primary Request and Intent:\n   port the engine\n</summary>";
        let f = format_compact_summary(raw);
        assert!(!f.contains("analysis"), "{f}");
        assert!(!f.contains("thinking"), "{f}");
        assert!(f.starts_with("Summary:\n1. Primary Request and Intent:"), "{f}");
        assert!(!f.contains("\n\n\n"), "blank runs collapsed: {f}");
    }

    #[test]
    fn format_is_idempotent() {
        let raw = "<analysis>thinking</analysis>\n\n<summary>\n1. Primary Request and Intent:\n   port the engine\n</summary>";
        let once = format_compact_summary(raw);
        // An identity formatter is trivially idempotent, so the equality below holds for a formatter
        // that does nothing at all. The first pass has to have produced the canonical form.
        assert!(once.starts_with("Summary:"), "the first pass must produce the canonical form: {once:?}");
        assert!(!once.contains("analysis") && !once.contains("<summary>"), "the tags are gone: {once:?}");
        let twice = format_compact_summary(&once);
        assert_eq!(once, twice, "a second pass must change nothing");
        // an already-formatted summary is byte-identical, including its heading
        let done = "Summary:\n1. Primary Request and Intent:\n   port the engine";
        assert_eq!(format_compact_summary(done), done);
    }

    #[test]
    fn format_keeps_a_reply_with_no_tags() {
        // a model that ignores the tag must still produce a usable summary
        assert_eq!(format_compact_summary("  ملخص بسيط بدون وسوم  "), "ملخص بسيط بدون وسوم");
        assert_eq!(format_compact_summary("<analysis>only reasoning</analysis>"), "");
        assert_eq!(format_compact_summary("   "), "");
    }

    #[test]
    fn focus_instructions_append_in_the_reference_block() {
        let p = compact_prompt(Some("  focus on test output  "));
        assert!(p.contains("\n\nAdditional Instructions:\nfocus on test output\n\nREMINDER"));
        // empty focus adds nothing
        assert_eq!(compact_prompt(Some("   ")), compact_prompt(None));
    }
}

// ---------------------------------------------------------------------------
// Auto-compaction threshold, ported from the reference `core/dist/compact/policy.js`.
// The trigger is NOT a flat percentage of the window: the window is first reduced by an output
// reserve (the summary needs room to be written), then by a fixed buffer. Without the reserve a
// small window fires so late that the summary request itself overflows.
// ---------------------------------------------------------------------------

/// `DEFAULT_AUTOCOMPACT_OUTPUT_RESERVE_TOKENS`.
pub const AUTOCOMPACT_OUTPUT_RESERVE_TOKENS: usize = 32_000;
/// `PREFLIGHT_AUTOCOMPACT_OUTPUT_RESERVE_TOKENS` - the reserve is capped at this.
pub const PREFLIGHT_AUTOCOMPACT_OUTPUT_RESERVE_TOKENS: usize = 21_000;
/// `AUTOCOMPACT_BUFFER_TOKENS`.
pub const AUTOCOMPACT_BUFFER_TOKENS: usize = 13_000;

/// `ZCODE_MOBILE_COMPACT_THRESHOLD_PERCENT`, capped at 100 like the reference.
pub fn mobile_threshold_percent() -> Option<usize> {
    let raw = std::env::var("ZCODE_MOBILE_COMPACT_THRESHOLD_PERCENT").ok()?;
    let n: usize = raw.trim().parse().ok()?;
    (n > 0 && n <= 100).then_some(n)
}

/// Floor for the auto-compact trigger, as a percent of the context window.
///
/// Deliberate deviation from the reference `policy.js`, which is `Math.max(0, effectiveWindow - buffer)`. For any
/// window at or below reserve + buffer (34,000 today) the reference threshold is 0, so `estimated >= threshold`
/// is true on every turn and the engine compacts the whole history every single turn. Measured at a 1,000-token
/// window: 31 summary calls in 32 turns, 84% of all input tokens spent on summaries, prefix cache down to 9.5%.
/// The floor only binds in that broken case: at a real window the reference threshold sits far above it
/// (200k window: 166,000 against a 50,000 floor), so normal sessions are unaffected.
pub const AUTOCOMPACT_MIN_THRESHOLD_PCT: usize = 25;

/// `getAutoCompactThreshold`: (window - reserve - buffer), scaled by the percent when below 100, never below
/// `AUTOCOMPACT_MIN_THRESHOLD_PCT` of the window.
/// `pct_override` is the caller's setting; `None` falls back to the env override, then 100.
pub fn auto_compact_threshold(context_window: usize, max_output_tokens: Option<usize>, pct_override: Option<usize>) -> usize {
    let reserve = max_output_tokens.unwrap_or(AUTOCOMPACT_OUTPUT_RESERVE_TOKENS).min(PREFLIGHT_AUTOCOMPACT_OUTPUT_RESERVE_TOKENS);
    let effective_window = context_window.saturating_sub(reserve.min(context_window));
    let threshold = effective_window.saturating_sub(AUTOCOMPACT_BUFFER_TOKENS).max(context_window * AUTOCOMPACT_MIN_THRESHOLD_PCT / 100);
    let pct = pct_override.or_else(mobile_threshold_percent).unwrap_or(100);
    if pct >= 100 { threshold } else { threshold * pct / 100 }
}

#[cfg(test)]
mod threshold_tests {
    use super::*;

    #[test]
    fn threshold_reserves_output_then_buffer() {
        // 200k window: 200000 - 21000 reserve = 179000, minus 13000 buffer
        assert_eq!(auto_compact_threshold(200_000, None, None), 166_000);
        // small window: the reference formula yields 0 here; the floor keeps it at 25% of the window
        assert_eq!(auto_compact_threshold(32_000, None, None), 8_000);
        assert_eq!(auto_compact_threshold(60_000, None, None), 26_000);
        // a caller percent below 100 scales the threshold, never the raw window
        assert_eq!(auto_compact_threshold(200_000, None, Some(50)), 83_000);
        // a bigger declared max output is capped at the preflight reserve
        assert_eq!(auto_compact_threshold(200_000, Some(64_000), None), 166_000);
    }

    #[test]
    fn threshold_floor_keeps_a_small_window_from_compacting_every_turn() {
        // 16k window with a large declared output reserve: reserve caps at the window, so the reference formula is 0
        assert_eq!(auto_compact_threshold(16_000, Some(64_000), None), 4_000);
        assert_eq!(auto_compact_threshold(1_000, None, None), 250);
        // the floor never binds at a normal window
        assert_eq!(auto_compact_threshold(200_000, None, None), 166_000);
        assert_eq!(auto_compact_threshold(60_000, None, None), 26_000);
        // a caller percent still scales the floored threshold
        assert_eq!(auto_compact_threshold(16_000, Some(64_000), Some(50)), 2_000);
    }
}
