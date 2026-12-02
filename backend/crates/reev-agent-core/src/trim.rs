//! Tool-output trimming (default off): the model sees head + marker + tail of a large result; the stored
//! message keeps the full text (the UI shows it all) and `tool_output_get` returns any part of it.
//! The transform is a pure function of the message, so every request renders the same bytes and the cached
//! prefix never changes. Tokens are bytes/4.
use crate::types::*;

pub const GET_TOOL: &str = "tool_output_get";

pub fn tokens(s: &str) -> usize {
    s.len() / 4
}

fn floor_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}
fn ceil_boundary(s: &str, mut i: usize) -> usize {
    while i < s.len() && !s.is_char_boundary(i) {
        i += 1;
    }
    i.min(s.len())
}

/// Edit/write results carry the change the model must see whole.
fn exempt_tool(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == GET_TOOL || n.contains("edit") || n.contains("write") || n.contains("patch")
}

pub fn trim_text(text: &str, cap_tokens: usize, id: &str) -> Option<String> {
    let total = tokens(text);
    if cap_tokens == 0 || total <= cap_tokens {
        return None;
    }
    let half = cap_tokens / 2 * 4;
    let head_end = floor_boundary(text, half);
    let tail_start = ceil_boundary(text, text.len().saturating_sub(half));
    if tail_start <= head_end {
        return None;
    }
    Some(format!("{}\n[trimmed {} tokens, full text: {} {}]\n{}", &text[..head_end], total - tokens(&text[..head_end]) - tokens(&text[tail_start..]), GET_TOOL, id, &text[tail_start..]))
}

/// A trimmed copy of the message, or None when nothing changes.
pub fn trim_message(m: &Message, cap_tokens: usize) -> Option<Message> {
    if m.role != Role::Tool {
        return None;
    }
    let mut out: Option<Message> = None;
    for (i, p) in m.parts.iter().enumerate() {
        if let Part::ToolResult { id, name, output, is_error: false } = p {
            if exempt_tool(name) {
                continue;
            }
            if let Some(t) = trim_text(output, cap_tokens, id) {
                let c = out.get_or_insert_with(|| m.clone());
                if let Part::ToolResult { output, .. } = &mut c.parts[i] {
                    *output = t;
                }
            }
        }
    }
    out
}

/// `tool_output_get` body: a window of the full text, capped at `cap_tokens` per call.
pub fn window(full: &str, offset_tokens: usize, limit_tokens: Option<usize>, cap_tokens: usize) -> String {
    let limit = limit_tokens.unwrap_or(cap_tokens).min(cap_tokens).max(1);
    let a = ceil_boundary(full, offset_tokens.saturating_mul(4));
    let b = floor_boundary(full, a.saturating_add(limit * 4));
    let b = b.max(a);
    let total = tokens(full);
    let more = if b < full.len() { format!(" next offset {}", tokens(&full[..b])) } else { " end".to_string() };
    format!("[tokens {}..{} of {};{}]\n{}", tokens(&full[..a]), tokens(&full[..b]), total, more, &full[a..b])
}
