//! What the existing tool-output trim actually saves, measured on the real `trim::trim_message`.
//!
//! The input shape is a turn: one user message, one assistant text, three tool results. Message text
//! sizes come from a real 1,601-message session measured in the observation database (mean user+assistant
//! message 680 bytes; the tools lane's own figure for its 1,601-message session was 1,582 bytes, so both
//! are carried). Tool-result sizes are carried as a parameter, because that is the number that decides
//! the cap and it differs by an order of magnitude between a chat transcript (mean 719 bytes, max 11,182,
//! nothing over 32 KB) and a shell-heavy session (Bash results cap at 10,000,000 bytes, page text at
//! 60,000 chars).
use reev_agent_core::trim;
use reev_agent_core::*;

fn text_msg(id: &str, role: Role, bytes: usize) -> Message {
    Message { id: id.into(), role, parts: vec![Part::Text { text: "x".repeat(bytes) }], ts: 0, turn_id: None, kind: None, keep_from: None }
}

fn tool_msg(id: &str, bytes: usize) -> Message {
    Message {
        id: id.into(),
        role: Role::Tool,
        parts: vec![Part::ToolResult { id: format!("call_{id}"), name: "Bash".into(), output: "y".repeat(bytes), is_error: false }],
        ts: 0,
        turn_id: None,
        kind: None,
        keep_from: None,
    }
}

/// Bytes the model is handed for this history at `cap` (None = trim off, the shipped state).
fn request_bytes(history: &[Message], cap: Option<usize>) -> usize {
    history
        .iter()
        .map(|m| match cap {
            None => rendered_bytes(m),
            Some(c) => trim::trim_message(m, c).map(|t| rendered_bytes(&t)).unwrap_or_else(|| rendered_bytes(m)),
        })
        .sum()
}

fn rendered_bytes(m: &Message) -> usize {
    m.parts
        .iter()
        .map(|p| match p {
            Part::Text { text } => text.len(),
            // The signature is part of what the model is handed (history replays it verbatim), so it
            // counts in the measurement. Naming the field instead of `..` is deliberate: the next
            // field added to Reasoning breaks this test on purpose, which is the whole point of the
            // feature that added it.
            Part::Reasoning { text, signature } => text.len() + signature.as_deref().map_or(0, str::len),
            Part::ToolResult { output, .. } => output.len(),
            Part::ToolCall { input, .. } => input.to_string().len(),
            _ => 0,
        })
        .sum()
}

/// Build `turns` turns, return the history prefixes at the requested turn numbers.
fn history_at(turns: usize, msg_bytes: usize, tool_bytes: usize, marks: &[usize]) -> Vec<(usize, Vec<Message>)> {
    let mut h: Vec<Message> = Vec::new();
    let mut out = Vec::new();
    for t in 1..=turns {
        h.push(text_msg(&format!("u{t}"), Role::User, msg_bytes));
        h.push(text_msg(&format!("a{t}"), Role::Assistant, msg_bytes));
        for k in 0..3 {
            h.push(tool_msg(&format!("t{t}_{k}"), tool_bytes));
        }
        if marks.contains(&t) {
            out.push((t, h.clone()));
        }
    }
    out
}

/// The caps the table measures, in the order `Row::caps` stores them.
const CAPS: [usize; 4] = [4_000, 8_000, 16_000, 32_000];

/// One measured turn: bytes handed to the model with trim off, and at each cap in `CAPS`.
struct Row {
    turn: usize,
    off: usize,
    caps: [usize; 4],
}

fn table(label: &str, msg_bytes: usize, tool_bytes: usize) -> Vec<Row> {
    let marks = [50usize, 200, 500];
    let hist = history_at(500, msg_bytes, tool_bytes, &marks);
    println!("\n{label}: message {msg_bytes} B, tool result {tool_bytes} B x3 per turn");
    println!("{:>5} {:>12} {:>12} {:>12} {:>12} {:>12} {:>8}", "turn", "trim off", "cap 4k tok", "cap 8k tok", "cap 16k tok", "cap 32k tok", "tool %");
    let mut rows = Vec::new();
    for (t, h) in &hist {
        let off = request_bytes(h, None);
        let caps = CAPS.map(|c| request_bytes(h, Some(c)));
        let tool_bytes_total: usize = h.iter().filter(|m| m.role == Role::Tool).map(rendered_bytes).sum();
        println!("{t:>5} {off:>12} {:>12} {:>12} {:>12} {:>12} {:>7.1}%", caps[0], caps[1], caps[2], caps[3], 100.0 * tool_bytes_total as f64 / off as f64);
        rows.push(Row { turn: *t, off, caps });
    }
    rows
}

#[test]
fn trim_savings_by_cap_and_tool_result_size() {
    // A chat transcript's tool results (measured: mean 719 B, max 11,182 B in a real session).
    let transcript = table("transcript-sized results", 1_582, 719);
    // A shell-heavy turn: one 40 KB result and two small ones is a middle case.
    let shell = table("shell-ish results", 1_582, 40_000);
    // A capped Bash result (bash.rs:15 caps at 10,000,000 bytes) is the worst case the engine allows.
    let bash = table("capped-bash results", 1_582, 200_000);

    // The invariant that has to hold at any result size, both ways: trimming hands the model no more
    // than trim-off does, and a bigger cap hands it no less than a smaller one.
    for (label, rows) in [("transcript", &transcript), ("shell", &shell), ("bash", &bash)] {
        for r in rows {
            assert!(
                r.caps[0] <= r.caps[1] && r.caps[1] <= r.caps[2] && r.caps[2] <= r.caps[3] && r.caps[3] <= r.off,
                "{label} turn {}: caps are not monotone: off {} caps {:?}",
                r.turn,
                r.off,
                r.caps
            );
        }
    }

    // The relationship the table exists to show: the cap binds only on tool-heavy history.
    // 719 B results sit under the per-message budget, so trim is a no-op at every cap.
    for r in &transcript {
        assert_eq!(r.caps, [r.off; 4], "turn {}: small results should pass through untouched", r.turn);
    }
    // 40 KB results are trimmed, and only by the caps that are below what the turn needs: 16k and 32k
    // leave the turn exactly as trim-off did.
    let sh = shell.last().unwrap();
    assert!(sh.caps[0] < sh.caps[1], "4k must trim more than 8k: {:?}", sh.caps);
    assert!(sh.caps[1] < sh.off, "8k still trims 40 KB results: {} vs {}", sh.caps[1], sh.off);
    assert_eq!(sh.caps[2], sh.off, "16k leaves a 40 KB-result turn alone");
    assert_eq!(sh.caps[3], sh.off, "32k leaves a 40 KB-result turn alone");
    // 200 KB results bind at every cap, so each step up hands over strictly more and none of them is
    // trim-off.
    let ba = bash.last().unwrap();
    assert!(
        ba.caps[0] < ba.caps[1] && ba.caps[1] < ba.caps[2] && ba.caps[2] < ba.caps[3] && ba.caps[3] < ba.off,
        "every cap must bind on 200 KB results: off {} caps {:?}",
        ba.off,
        ba.caps
    );
    // And the share the 4k cap saves grows with the result size.
    let frac = |r: &Row| 1.0 - r.caps[0] as f64 / r.off as f64;
    let tr = transcript.last().unwrap();
    assert!(
        frac(tr) < frac(sh) && frac(sh) < frac(ba),
        "savings at 4k should grow with result size: {:.3} {:.3} {:.3}",
        frac(tr),
        frac(sh),
        frac(ba)
    );
}
