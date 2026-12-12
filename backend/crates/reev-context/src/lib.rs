//! Context/bandwidth engine. Pure functions with deterministic bytes (prompt-cache prefix stability).
//! Port of the reference `reev_ctx.py`; same constants, same behaviour.
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

pub mod cscontext;
pub mod router;
pub mod trace;
pub mod recorder;
pub mod harness;

/// The REEV system prompt (English, with the Arabic-aware section).
pub const SYSTEM_PROMPT: &str = include_str!("system_prompt.md");
pub const CLEARED: &str = "[tool result cleared to save context; re-run the tool if needed]";
pub const SUMMARY_PROMPT: &str = "Summarize the conversation so work can continue with no loss.\nKeep: user goals and constraints (verbatim for exact requirements), decisions and why,\nfiles changed (path + what), commands run and outcomes, failing tests/errors with exact\nmessages, open TODOs, the language the user writes in. Drop: raw file contents, long\nlogs, pleasantries, superseded plans. Max 500 words. Output only the summary.";

fn is_arabic(c: char) -> bool {
    ('\u{0600}'..='\u{06FF}').contains(&c)
}

/// Han, kana, hangul and CJK extension A. The reference doubles Han and nothing else; the ranges
/// are widened here because Japanese and Korean are the same density problem and the app will meet
/// them, and narrowing them again would be a decision to under-count those scripts.
fn is_cjk(c: char) -> bool {
    matches!(c,
        '\u{4e00}'..='\u{9fff}' | '\u{3400}'..='\u{4dbf}' | '\u{3040}'..='\u{30ff}' | '\u{ac00}'..='\u{d7af}')
}

/// Conservative token estimate: Arabic ~1.1 chars/token, CJK ~1.5, everything else ~3.6.
///
/// Arabic and Latin are fitted to a measurement; CJK is not. Two real tokenizers (Anthropic's and a
/// GPT-family one) were run over the shapes a request actually carries - the system prompt, the tool
/// block the registry serializes, a 68 KB Rust file read, a 297 KB tool result, and this app's own
/// English and Arabic string catalogs:
///
///   Latin prose      4.26-4.39 chars/token (Anthropic), 4.56-4.69 (GPT)   -> 3.6, conservative
///   Rust source      3.61 (Anthropic), 4.12 (GPT)                          -> 3.6, exact on Anthropic
///   tool-schema JSON 4.39 (Anthropic), 4.50 (GPT)                          -> 3.6
///   Arabic           1.08-1.16 (Anthropic), 2.76-2.89 (GPT)               -> 1.1
///
/// Arabic was 2.2, which under-counted it by 54% on an Anthropic model: the compaction trigger
/// reached its threshold on a 200k window when the request was already past it. 1.1 is the densest of
/// the four API types this app talks to, so Arabic is accurate there and about 2.5x conservative on a
/// GPT-family model - a bound that wastes context rather than one that overflows.
///
/// Per-provider divisors were considered and refused: this is a pure function of text and no model is
/// in scope at its call sites, and threading a ratio through them is how this crate came to have two
/// formulas in the first place.
///
/// CJK is the reference's doubling taken as a ratio and is NOT measured - there is no zh or ja corpus
/// in this tree. It has the same failure mode Arabic had and should be measured before it is trusted.
pub fn est_tokens(s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let mut ar = 0usize;
    let mut cjk = 0usize;
    let mut other = 0usize;
    for c in s.chars() {
        if is_arabic(c) {
            ar += 1;
        } else if is_cjk(c) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    ((ar as f64 / 1.1) + (cjk as f64 / 1.5) + (other as f64 / 3.6)) as usize + 1
}

pub fn msg_tokens(m: &Value) -> usize {
    est_tokens(&canonical(m)) + 4
}

/// Canonical JSON: sorted keys, no whitespace, UTF-8 as is (stable cache key).
pub fn canonical(v: &Value) -> String {
    fn go(v: &Value, out: &mut String) {
        match v {
            Value::Object(o) => {
                let mut keys: Vec<&String> = o.keys().collect();
                keys.sort();
                out.push('{');
                for (i, k) in keys.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&Value::String((*k).clone()).to_string());
                    out.push(':');
                    go(&o[*k], out);
                }
                out.push('}');
            }
            Value::Array(a) => {
                out.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    go(x, out);
                }
                out.push(']');
            }
            other => out.push_str(&other.to_string()),
        }
    }
    let mut s = String::new();
    go(v, &mut s);
    s
}

// ---------- 1b. command output trimming (keyword-aware) ----------

fn signal_rank(l: &str) -> u8 {
    let low = l.to_ascii_lowercase();
    if ["error", "panicked", "failed", "failures:", "test result", "-->", "traceback", "exception", "fatal"].iter().any(|k| low.contains(k)) {
        2
    } else if ["warning:", "expected", "assert", "left:", "right:"].iter().any(|k| low.contains(k)) {
        1
    } else {
        0
    }
}

/// Trim command output (build/test logs) to about `max_tokens`: first lines, signal lines (error, panic, FAILED,
/// "-->", test result, ...) with one line of context, and the tail, in original order, with a marker for every
/// omitted gap. Never head-only: build and test tools print failure details and the summary at the end.
/// Measured on three real cargo logs: keeps 81% of key lines at 25% of the lines (head+tail 50%, head 9%).
pub fn trim_command_output(text: &str, max_tokens: usize) -> String {
    if est_tokens(text) <= max_tokens {
        return text.to_string();
    }
    let lines: Vec<&str> = text.lines().collect();
    let n = lines.len();
    let budget = (max_tokens as f64 * 3.3) as usize;
    let cost = |i: usize| lines[i].chars().count().min(400) + 1;
    let mut keep = vec![false; n];
    let mut used = 0usize;
    let take = |i: usize, keep: &mut Vec<bool>, used: &mut usize, limit: usize| -> bool {
        if keep[i] {
            return true;
        }
        let c = cost(i);
        if *used + c > limit {
            return false;
        }
        keep[i] = true;
        *used += c;
        true
    };
    // tail first (40% of budget): last lines hold summaries
    let tail_limit = budget * 4 / 10;
    let mut tu = 0usize;
    for i in (0..n).rev() {
        if !take(i, &mut keep, &mut tu, tail_limit) {
            break;
        }
    }
    used += tu;
    // head (15%)
    let head_limit = used + budget * 15 / 100;
    for i in 0..n {
        if !take(i, &mut keep, &mut used, head_limit) {
            break;
        }
    }
    // signal lines with one line of context: strong ones first, then weak ones, until the budget is spent
    for rank in [2u8, 1u8] {
        for (i, line) in lines.iter().enumerate() {
            if signal_rank(line) == rank {
                for j in [i.saturating_sub(1), i, (i + 1).min(n - 1)] {
                    if !take(j, &mut keep, &mut used, budget) && j == i {
                        break;
                    }
                }
            }
        }
    }
    let mut out = String::new();
    let mut i = 0;
    let mut omitted_total = 0;
    // A kept line longer than 400 characters is clipped to fit the budget. The clip used to be
    // silent: a one-million-character line arrived as 400 characters followed by a footer that
    // counted lines only, so the marker next to it said nothing had been lost. Count the clipped
    // characters and name them in the footer.
    let mut clipped_chars = 0usize;
    let mut clipped_lines = 0usize;
    while i < n {
        if keep[i] {
            let line = lines[i];
            let width = line.chars().count();
            if width > 400 {
                clipped_chars += width - 400;
                clipped_lines += 1;
            }
            out.push_str(&line.chars().take(400).collect::<String>());
            out.push('\n');
            i += 1;
        } else {
            let s = i;
            while i < n && !keep[i] {
                i += 1;
            }
            omitted_total += i - s;
            out.push_str(&format!("[... {} lines omitted ...]\n", i - s));
        }
    }
    if clipped_chars > 0 {
        out.push_str(&format!(
            "[{omitted_total} of {n} lines omitted; {clipped_chars} characters clipped from {clipped_lines} long line(s); rerun with a filter such as grep or tail to see more]"
        ));
    } else {
        out.push_str(&format!("[{omitted_total} of {n} lines omitted; rerun with a filter such as grep or tail to see more]"));
    }
    out
}

// ---------- 1. tool output trimming ----------

/// Head + tail with an actionable marker. Apply once, when the result is stored.
pub fn trim_tool_output(text: &str, max_tokens: usize, head_frac: f64) -> String {
    if est_tokens(text) <= max_tokens {
        return text.to_string();
    }
    let lines: Vec<&str> = text.lines().collect();
    let budget = (max_tokens as f64 * 3.3) as usize;
    let hb = (budget as f64 * head_frac) as usize;
    let tb = budget - hb;
    let mut head: Vec<&str> = vec![];
    let mut used = 0;
    for l in &lines {
        let n = l.chars().count() + 1;
        if used + n > hb {
            break;
        }
        head.push(l);
        used += n;
    }
    let mut tail: Vec<&str> = vec![];
    used = 0;
    for l in lines[head.len()..].iter().rev() {
        let n = l.chars().count() + 1;
        if used + n > tb {
            break;
        }
        tail.push(l);
        used += n;
    }
    tail.reverse();
    // The loops above take whole lines, so a line longer than its budget is never taken at all.
    // That broke two ordinary shapes: one line with no newline (minified JSON, one unbroken Arabic
    // paragraph) came back as the marker alone - measured through the tool registry at 101
    // characters and no data - and a huge first line followed by a short one came back starting
    // cleanly at line two, looking complete and missing its head. Fill whichever side came up empty
    // from the edge of the line it broke on, at that side's own budget. Both sides empty is just
    // the case where both fills run.
    let mut head_s = head.join("\n");
    let mut tail_s = tail.join("\n");
    let mut char_fill = false;
    if head_s.is_empty() || tail_s.is_empty() {
        let chars: Vec<char> = text.chars().collect();
        let total = chars.len();
        if head_s.is_empty() {
            let first_line_end = chars.iter().position(|c| *c == '\n').unwrap_or(total);
            head_s = chars[..hb.min(first_line_end)].iter().collect();
            char_fill = true;
        }
        if tail_s.is_empty() {
            let last_line_start = chars.iter().rposition(|c| *c == '\n').map(|i| i + 1).unwrap_or(0);
            let take = tb.min(total - last_line_start);
            tail_s = chars[total - take..].iter().collect();
            char_fill = true;
        }
    }
    // A side is empty when it has no content of the line the loops broke on, not when it has no
    // content at all. With a short first line the whole-line loops filled the head with it and left
    // the long line for the tail, so the tail was filled from the end of that line and its
    // beginning - the part a reader starts from - was never delivered. Frontmatter is not a head:
    // give the head the start of the line it broke on, out of the head budget it has left.
    if !head_s.is_empty() && head.len() < lines.len() {
        let tail_start = lines.len().saturating_sub(tail.len());
        if head.len() < tail_start {
            let room = hb.saturating_sub(head_s.chars().count());
            if room > 0 {
                let take: String = lines[head.len()].chars().take(room).collect();
                if !take.is_empty() {
                    head_s.push('\n');
                    head_s.push_str(&take);
                    char_fill = true;
                }
            }
        }
    }

    let total_chars = text.chars().count();
    let mark = if char_fill {
        let dropped = total_chars - head_s.chars().count() - tail_s.chars().count();
        format!("[... {dropped} characters omitted ({total_chars} chars total). Use grep/offset+limit or a narrower query to see more ...]")
    } else {
        let omitted = lines.len() - head.len() - tail.len();
        format!("[... {omitted} lines omitted ({total_chars} chars total). Use grep/offset+limit or a narrower query to see more ...]")
    };
    let mut out = head_s;
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&mark);
    if !tail_s.is_empty() {
        out.push('\n');
        out.push_str(&tail_s);
    }
    out
}

/// Collapse runs of identical lines: `a  [x3]`.
pub fn collapse_repeats(text: &str) -> (String, usize) {
    let mut out: Vec<String> = vec![];
    let mut prev: Option<&str> = None;
    let mut n = 0usize;
    let mut collapsed = 0usize;
    for l in text.lines() {
        if Some(l) == prev {
            n += 1;
            collapsed += 1;
            continue;
        }
        if n > 0 {
            let last = out.last_mut().unwrap();
            last.push_str(&format!("  [x{}]", n + 1));
        }
        out.push(l.to_string());
        prev = Some(l);
        n = 0;
    }
    if n > 0 {
        let last = out.last_mut().unwrap();
        last.push_str(&format!("  [x{}]", n + 1));
    }
    (out.join("\n"), collapsed)
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' && it.peek() == Some(&'[') {
            let mut look = it.clone();
            look.next();
            let mut ok = false;
            let mut consumed = 1;
            for d in look {
                consumed += 1;
                if d.is_ascii_digit() || d == ';' || d == '?' {
                    continue;
                }
                ok = d.is_ascii_alphabetic();
                break;
            }
            if ok {
                for _ in 0..consumed {
                    it.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Strip ANSI, keep the last frame of `\r` progress lines, collapse repeats.
pub fn clean_terminal(text: &str) -> String {
    clean_terminal_counted(text).0
}

/// `clean_terminal`, and how many lines the repeat collapse removed.
///
/// A caller that tells its reader whether the text was cut has to take the count from here. The
/// collapse is a stage that loses text and leaves nothing else behind: the string it returns is
/// shorter, and no later stage can tell how much of the difference was the collapse. A flag computed
/// on either side of this function cannot see the loss.
pub fn clean_terminal_counted(text: &str) -> (String, usize) {
    let t = strip_ansi(text).replace("\r\n", "\n");
    let t: Vec<&str> = t.split('\n').map(|l| l.rsplit('\r').next().unwrap_or(l)).collect();
    collapse_repeats(&t.join("\n"))
}

// ---------- 2. file-read dedupe ----------

#[derive(Default)]
pub struct ReadCache {
    seen: HashMap<(String, usize, Option<usize>), (String, u32)>,
}

impl ReadCache {
    pub fn new() -> Self {
        Self::default()
    }
    /// Returns the content, or a short "unchanged" stub when identical to an earlier read.
    pub fn filter(&mut self, path: &str, content: &str, turn: u32, offset: usize, limit: Option<usize>) -> String {
        let key = (path.to_string(), offset, limit);
        let sha: String = Sha256::digest(content.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()[..12]
            .to_string();
        let prev = self.seen.insert(key, (sha.clone(), turn));
        match prev {
            Some((psha, pturn)) if psha == sha => format!(
                "[unchanged: {path} identical to the read at turn {pturn} (sha {sha}); content not resent]"
            ),
            _ => content.to_string(),
        }
    }
    /// Call after any edit/write/command that touches `path`.
    pub fn invalidate(&mut self, path: &str) {
        self.seen.retain(|k, _| k.0 != path);
    }
}

/// Edit result for the model: the diff when it is small, otherwise a short summary. The model wrote the new
/// content itself, so a huge diff only repeats it (measured: for heavy edits the diff is LARGER than the file).
pub const EDIT_DIFF_MAX_TOKENS: usize = 600;
pub fn edit_result(path: &str, old: &str, new: &str, ctx: usize) -> String {
    let d = diff_edit_result(path, old, new, ctx);
    if est_tokens(&d) <= EDIT_DIFF_MAX_TOKENS || d.starts_with("[no change") {
        return d;
    }
    let plus = d.lines().filter(|l| l.starts_with('+') && !l.starts_with("+++")).count();
    let minus = d.lines().filter(|l| l.starts_with('-') && !l.starts_with("---")).count();
    // The model has the file from the Read that read-before-edit requires, and it wrote the
    // replacement itself, so its copy plus this edit is the current file. Asking it to Read the file
    // to verify cost a full re-read of a large file to learn what it already knew; the reference's
    // Edit result instead says the state is current and not to read it back (handlers/edit.ts:67-86).
    format!("[edited {path}: +{plus} -{minus} lines, {} lines now; diff omitted because it is large; your copy of the file plus this replacement is current, no need to Read it back]", new.lines().count())
}

/// Minimal line diff (LCS) in unified-ish form, instead of re-sending a whole file after an edit.
pub fn diff_edit_result(path: &str, old: &str, new: &str, ctx: usize) -> String {
    let a_all: Vec<&str> = old.lines().collect();
    let b_all: Vec<&str> = new.lines().collect();
    if a_all == b_all {
        return format!("[no change to {path}]");
    }
    // Trim the common head/tail first: edits are local, so the LCS only runs on the changed middle. This keeps
    // memory and time small on big files (a full n*m table for a 5000-line file is ~100 MB).
    let mut h = 0;
    while h < a_all.len() && h < b_all.len() && a_all[h] == b_all[h] {
        h += 1;
    }
    let mut t = 0;
    while t < a_all.len() - h && t < b_all.len() - h && a_all[a_all.len() - 1 - t] == b_all[b_all.len() - 1 - t] {
        t += 1;
    }
    let a: Vec<&str> = a_all[h..a_all.len() - t].to_vec();
    let b: Vec<&str> = b_all[h..b_all.len() - t].to_vec();
    let (n, m) = (a.len(), b.len());
    let mut ops: Vec<(char, &str)> = a_all[..h].iter().map(|l| (' ', *l)).collect();
    if (n as u64) * (m as u64) > 4_000_000 {
        // Middle too large for an exact LCS: report it as one replaced block.
        ops.extend(a.iter().map(|l| ('-', *l)));
        ops.extend(b.iter().map(|l| ('+', *l)));
    } else {
        let mut lcs = vec![vec![0u32; m + 1]; n + 1];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i][j] = if a[i] == b[j] { lcs[i + 1][j + 1] + 1 } else { lcs[i + 1][j].max(lcs[i][j + 1]) };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n && j < m {
            if a[i] == b[j] {
                ops.push((' ', a[i]));
                i += 1;
                j += 1;
            } else if lcs[i + 1][j] >= lcs[i][j + 1] {
                ops.push(('-', a[i]));
                i += 1;
            } else {
                ops.push(('+', b[j]));
                j += 1;
            }
        }
        while i < n {
            ops.push(('-', a[i]));
            i += 1;
        }
        while j < m {
            ops.push(('+', b[j]));
            j += 1;
        }
    }
    ops.extend(a_all[a_all.len() - t..].iter().map(|l| (' ', *l)));
    let keep: Vec<bool> = (0..ops.len())
        .map(|k| {
            let lo = k.saturating_sub(ctx);
            let hi = (k + ctx + 1).min(ops.len());
            ops[lo..hi].iter().any(|o| o.0 != ' ')
        })
        .collect();
    let mut out = vec![format!("--- a/{path}"), format!("+++ b/{path}")];
    let mut gap = false;
    for (k, (c, l)) in ops.iter().enumerate() {
        if keep[k] {
            if gap {
                out.push("@@".into());
                gap = false;
            }
            out.push(format!("{c}{l}"));
        } else {
            gap = true;
        }
    }
    out.join("\n")
}

// ---------- 3. history management ----------

fn role(m: &Value) -> &str {
    m.get("role").and_then(Value::as_str).unwrap_or("")
}

/// Replace tool results older than the last `keep_recent` (only when bigger than `min_tokens`).
pub fn clear_old_tool_results(msgs: &[Value], keep_recent: usize, min_tokens: usize) -> Vec<Value> {
    let idx: Vec<usize> = msgs.iter().enumerate().filter(|(_, m)| role(m) == "tool").map(|(i, _)| i).collect();
    let victims: std::collections::HashSet<usize> =
        if idx.len() > keep_recent { idx[..idx.len() - keep_recent].iter().copied().collect() } else { Default::default() };
    msgs.iter()
        .enumerate()
        .map(|(i, m)| {
            if victims.contains(&i) && msg_tokens(m) > min_tokens {
                let mut m = m.clone();
                m["content"] = json!(CLEARED);
                m
            } else {
                m.clone()
            }
        })
        .collect()
}

/// Batch clearing: only rewrite history above `trigger` so the cached prefix changes rarely.
pub fn maybe_clear(msgs: &[Value], window: usize, trigger: f64, keep_recent: usize) -> Vec<Value> {
    let total: usize = msgs.iter().map(msg_tokens).sum();
    if (total as f64) < window as f64 * trigger {
        return msgs.to_vec();
    }
    clear_old_tool_results(msgs, keep_recent, 200)
}

/// Deterministic fallback summary (production should prefer a model summary with `SUMMARY_PROMPT`).
pub fn extractive_summary(msgs: &[Value], max_tokens: usize) -> String {
    let (mut goals, mut files, mut cmds, mut errs): (Vec<String>, Vec<String>, Vec<String>, Vec<String>) =
        Default::default();
    for m in msgs {
        let c = m.get("content").and_then(Value::as_str).unwrap_or("");
        if role(m) == "user" && goals.len() < 4 {
            goals.push(c.chars().take(200).collect());
        }
        for w in c.split(|ch: char| !(ch.is_alphanumeric() || "./_-".contains(ch))) {
            if w.contains('/') && files.len() < 25 && !files.iter().any(|f| f == w) {
                if let Some(ext) = w.rsplit('.').next() {
                    if w.contains('.') && (1..=5).contains(&ext.len()) {
                        files.push(w.to_string());
                    }
                }
            }
        }
        if role(m) == "tool" && errs.len() < 5 {
            let low = c.to_lowercase();
            if low.contains("error") || low.contains("failed") || low.contains("panic") {
                errs.push(c.lines().next().unwrap_or("").chars().take(160).collect());
            }
        }
        if let Some(tcs) = m.get("tool_calls").and_then(Value::as_array) {
            for tc in tcs {
                if tc.get("name").and_then(Value::as_str) == Some("run_command") && cmds.len() < 8 {
                    cmds.push(tc.get("args").map(|a| a.to_string()).unwrap_or_default().chars().take(100).collect());
                }
            }
        }
    }
    let s = format!(
        "## Session summary (auto)\n- User goals: {}\n- Files touched: {}\n- Commands run: {}\n- Errors seen: {}",
        goals.join(" | "),
        files.join(", "),
        cmds.join("; "),
        errs.join("; ")
    );
    s.chars().take((max_tokens as f64 * 3.3) as usize).collect()
}

/// Summarize the head when over `trigger * window`; never splits a tool-call/result pair.
pub fn compact(
    msgs: &[Value],
    window: usize,
    trigger: f64,
    keep_tail: usize,
    summarizer: &dyn Fn(&[Value]) -> String,
) -> (Vec<Value>, bool) {
    let total: usize = msgs.iter().map(msg_tokens).sum();
    if (total as f64) < window as f64 * trigger || msgs.len() <= keep_tail + 1 {
        return (msgs.to_vec(), false);
    }
    let mut cut = msgs.len() - keep_tail;
    while cut > 0 && role(&msgs[cut]) == "tool" {
        cut -= 1;
    }
    let summ = json!({"role": "user", "content": format!("<summary>\n{}\n</summary>", summarizer(&msgs[..cut]))});
    let mut out = vec![summ];
    out.extend_from_slice(&msgs[cut..]);
    (out, true)
}

// ---------- 4. tools schema ----------

fn slim_value(v: &Value) -> Value { slim_node(v, false) }

/// `in_properties` is true when this object *is* a `properties` map, i.e. its keys are property
/// names, not schema keywords. The distinction matters: `title` and `examples` are annotations we
/// strip to save tokens, but they are also perfectly ordinary argument names. Stripping them inside
/// `properties` left `required: ["title"]` pointing at a property that was no longer declared, and
/// every provider rejects a schema like that (Gemini 400s on it). A key named `title` or `examples`
/// directly inside `properties` is a property and survives; anywhere else in a schema node it is an
/// annotation and goes.
fn slim_node(v: &Value, in_properties: bool) -> Value {
    match v {
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort();
            let mut m = Map::new();
            for k in keys {
                if !in_properties && matches!(k.as_str(), "examples" | "$schema" | "additionalProperties" | "title") {
                    continue;
                }
                // Only a schema node's own `properties` key opens a property map; a property that
                // happens to be called `properties` is a schema node like any other.
                m.insert(k.clone(), slim_node(&o[k], !in_properties && k == "properties"));
            }
            Value::Object(m)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| slim_node(x, false)).collect()),
        x => x.clone(),
    }
}

/// Deterministic order, short descriptions, no examples/defaults noise.
pub fn slim_tools(tools: &[Value], max_desc: usize) -> Vec<Value> {
    let mut v: Vec<&Value> = tools.iter().collect();
    v.sort_by(|a, b| a["name"].as_str().unwrap_or("").cmp(b["name"].as_str().unwrap_or("")));
    v.into_iter()
        .map(|t| {
            let mut t = slim_value(t);
            let d = t.get("description").and_then(Value::as_str).unwrap_or("").to_string();
            // A description that carries a list (the Skill tool lists its skills) is data, not prose: cutting it
            // mid-entry hides items from the model. Give such lists a larger cap.
            let cap = if d.contains("\n- ") { max_desc.max(2000) } else { max_desc };
            let d = if d.chars().count() > cap {
                let cut: String = d.chars().take(cap).collect();
                format!("{}.", cut.rsplit_once(' ').map(|x| x.0).unwrap_or(&cut))
            } else {
                d
            };
            t["description"] = json!(d);
            t
        })
        .collect()
}

// ---------- 5. request assembly with cache breakpoints ----------

/// Order: stable -> volatile. Dynamic state goes after history as a trailing block, never in `system`.
pub fn build_request(system: &str, tools: &[Value], msgs: &[Value], dynamic_state: &str, cache: bool) -> Value {
    let mut tools = slim_tools(tools, 220);
    if cache {
        if let Some(last) = tools.last_mut() {
            last["cache_control"] = json!({"type": "ephemeral"});
        }
    }
    let mut sys = json!({"type": "text", "text": system});
    if cache {
        sys["cache_control"] = json!({"type": "ephemeral"});
    }
    let mut msgs: Vec<Value> = msgs.to_vec();
    if cache {
        if let Some(last) = msgs.last_mut() {
            last["cache_control"] = json!({"type": "ephemeral"});
        }
    }
    msgs.push(json!({"role": "user", "content": format!("<state>{dynamic_state}</state>")}));
    json!({"system": [sys], "tools": tools, "messages": msgs})
}

// ---------- 6. usage / budget indicator for the composer ----------

/// `{used,window,usable,percent,cached,level,compact_at_percent,label}`. Prefer provider usage numbers
/// (input + cache_read + cache_creation) over the estimate when available.
pub fn context_usage(used: usize, window: usize, cached: usize, reserve_output: usize) -> Value {
    let usable = window.saturating_sub(reserve_output).max(1);
    let pct = ((100.0 * used as f64 / usable as f64).min(100.0) * 10.0).round() / 10.0;
    let level = if pct < 60.0 { "ok" } else if pct < 80.0 { "warn" } else if pct < 92.0 { "high" } else { "critical" };
    json!({"used": used, "window": window, "usable": usable, "percent": pct, "cached": cached,
        "level": level, "compact_at_percent": 75,
        "label": format!("{:.1}k / {:.0}k", used as f64 / 1000.0, usable as f64 / 1000.0)})
}

#[cfg(test)]
mod no_reread_after_a_large_edit_tests {
    use super::edit_result;

    /// A short first line must not cost the head of the line after it. The whole-line loops fill
    /// the head with the frontmatter and leave the long line to the tail, so before this the model
    /// got the title, the marker and the END of the body - 10,685 characters of a 1,000,000
    /// character result, with the beginning gone.
    #[test]
    fn a_short_first_line_does_not_cost_the_head_of_the_long_line() {
        let text = format!("frontmatter\n{}", "y".repeat(1_000_000));
        let out = crate::trim_tool_output(&text, 8000, 0.6);
        assert!(out.starts_with("frontmatter\n"), "{}", &out[..40.min(out.len())]);
        let body: String = out.chars().skip("frontmatter\n".len()).take(64).collect();
        assert!(body.chars().all(|c| c == 'y'), "the head of the long line is not delivered: {body:?}");
        assert!(out.ends_with('y'), "the tail is still delivered");
        assert!(out.chars().count() < 27_000, "{}", out.chars().count());
    }

    /// The lone long line already came back with both ends; the fix must not fill a side twice.
    #[test]
    fn a_lone_long_line_still_keeps_both_ends() {
        let text = "x".repeat(1_000_000);
        let out = crate::trim_tool_output(&text, 8000, 0.6);
        assert!(out.starts_with('x') && out.ends_with('x'), "both ends, one line");
        assert!(out.chars().count() < 27_000, "{}", out.chars().count());
    }

    /// A body that fits comes back whole, with no marker at all.
    #[test]
    fn a_body_that_fits_comes_back_whole() {
        let text = "frontmatter\nshort body\n";
        let out = crate::trim_tool_output(text, 8000, 0.6);
        assert_eq!(out, text);
    }

    /// Bash's own trim is not this function: it takes the line into its tail set first and clips it
    /// from the start, so it keeps the head and its footer names the clip. Measured through the
    /// registry at 524 bytes for a 1,000,000-character line; pinned here so a change to the generic
    /// trim cannot be copied into this one by reflex.
    #[test]
    fn the_shell_trim_still_keeps_the_head_of_a_long_line() {
        let text = "x".repeat(1_000_000);
        let out = crate::trim_command_output(&text, 8000);
        assert!(out.starts_with(&"x".repeat(400)), "the head is kept");
        assert!(!out.contains(&"x".repeat(401)), "and clipped at 400");
        assert!(out.contains("999600 characters clipped from 1 long line"), "{}", &out[out.len().saturating_sub(160)..]);
    }

    /// A kept line longer than 400 characters is clipped to fit the budget. The clip used to be
    /// silent: a one-million-character line arrived as 400 characters followed by a footer that
    /// counted lines only, so the marker beside the cut said nothing had been lost and the model
    /// could not tell a clipped line from a short one.
    #[test]
    fn a_clipped_long_line_is_named_in_the_footer() {
        let text = format!("{}\nsecond line\n", "x".repeat(1_000_000));
        let out = crate::trim_command_output(&text, 8000);
        assert!(out.len() < 1_000, "the line was not clipped: {} bytes", out.len());
        assert!(
            out.contains("999600 characters clipped from 1 long line"),
            "footer does not name the clip: {}",
            &out[out.len().saturating_sub(220)..]
        );
    }

    /// A result whose kept lines all fit keeps the footer it had: the clip clause is not noise
    /// added to every trimmed result.
    #[test]
    fn a_trimmed_result_without_a_long_line_keeps_the_plain_footer() {
        let text: String = (0..20_000).map(|i| format!("line {i}\n")).collect();
        let out = crate::trim_command_output(&text, 8000);
        assert!(out.contains("lines omitted; rerun with a filter"), "{out}");
        assert!(!out.contains("characters clipped"), "{}", &out[out.len().saturating_sub(220)..]);
    }

    /// The over-cap Edit result used to end "Read the file to verify", which on a large file costs a
    /// full re-read to learn what the model already wrote. Pin the receipt instead of the chore.
    #[test]
    fn a_large_edit_result_does_not_ask_for_a_re_read() {
        let old: String = (0..400).map(|i| format!("line {i}\n")).collect();
        let new: String = (0..400).map(|i| format!("LINE {i}\n")).collect();
        let r = edit_result("a.rs", &old, &new, 3);
        assert!(r.starts_with("[edited a.rs: +400 -400 lines"), "{r}");
        assert!(!r.contains("Read the file to verify"), "{r}");
        assert!(r.contains("no need to Read it back"), "{r}");
    }

    /// A small diff is still sent whole: the cap only changes what happens above it.
    #[test]
    fn a_small_edit_result_still_carries_the_diff() {
        let r = edit_result("a.rs", "one\ntwo\n", "one\nTWO\n", 3);
        assert!(r.contains("-two"), "{r}");
        assert!(r.contains("+TWO"), "{r}");
        assert!(!r.contains("no need to Read it back"), "{r}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn u(c: &str) -> Value { json!({"role": "user", "content": c}) }

    #[test]
    fn trim_keeps_head_tail_and_marker() {
        let t: String = (0..5000).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let o = trim_tool_output(&t, 500, 0.6);
        assert!(o.contains("line 0") && o.contains("line 4999") && o.contains("omitted"));
        assert!(est_tokens(&o) < 700);
    }
    #[test]
    fn trim_noop_when_small() { assert_eq!(trim_tool_output("hi", 500, 0.6), "hi"); }
    /// A body with no newline at all - minified JSON, one unbroken Arabic paragraph - has no line
    /// the budget can take, so the line split returned no head and no tail and the caller got the
    /// marker alone. Measured before this fix: a 100,000-character body came back as 101 characters
    /// of marker, which is a fetch that produced nothing. Both ends must survive, and the marker
    /// must say how much was dropped.
    #[test]
    fn a_single_line_body_is_split_by_characters_not_annihilated() {
        let t: String = "\u{0645}".repeat(100_000);
        let o = trim_tool_output(&t, 8000, 0.6);
        let budget = (8000f64 * 3.3) as usize;
        let hb = (budget as f64 * 0.6) as usize;
        let dropped = 100_000 - hb - (budget - hb);
        assert!(o.starts_with('\u{0645}'), "the head survives: {:?}", o.chars().take(20).collect::<String>());
        assert!(o.ends_with('\u{0645}'), "the tail survives: {:?}", o.chars().rev().take(20).collect::<String>());
        assert!(o.contains(&format!("{dropped} characters omitted")), "the marker states what was dropped: {o}");
        assert!(o.chars().count() > 20_000, "the body is not annihilated: {} characters", o.chars().count());
        assert!(!o.contains('\u{FFFD}'), "no character was split at a boundary");
    }
    /// A huge first line followed by a short last line is an ordinary page, and it used to come
    /// back starting cleanly at line two: head gone, tail intact, nothing in the result to say so.
    /// The head must come from the first line's own characters.
    #[test]
    fn a_huge_first_line_does_not_swallow_the_head() {
        let t: String = format!("{}\nshort last line", "\u{0645}".repeat(100_000));
        let o = trim_tool_output(&t, 8000, 0.6);
        assert!(o.starts_with('\u{0645}'), "the head comes from the first line: {:?}", o.chars().take(20).collect::<String>());
        assert!(o.contains("short last line"), "the tail is intact: {:?}", &o[o.len().saturating_sub(60)..]);
        assert!(o.contains("characters omitted"), "the marker says how much was dropped: {o}");
        assert!(!o.contains('\u{FFFD}'), "no character was split at a boundary");
    }
    /// The mirror: a short first line and a huge last line must not lose the tail.
    #[test]
    fn a_huge_last_line_does_not_swallow_the_tail() {
        let t: String = format!("short first line\n{}", "\u{0645}".repeat(100_000));
        let o = trim_tool_output(&t, 8000, 0.6);
        assert!(o.starts_with("short first line"), "the head is intact: {:?}", o.chars().take(20).collect::<String>());
        assert!(o.ends_with('\u{0645}'), "the tail comes from the last line: {:?}", o.chars().rev().take(20).collect::<String>());
        assert!(o.contains("characters omitted"), "the marker says how much was dropped: {o}");
        assert!(!o.contains('\u{FFFD}'), "no character was split at a boundary");
    }
    #[test]
    fn collapse_and_ansi() {
        assert_eq!(clean_terminal("a\na\na\nb"), "a  [x3]\nb");
        assert_eq!(clean_terminal("\x1b[31mred\x1b[0m"), "red");
        assert_eq!(clean_terminal("10%\r50%\r100%\ndone"), "100%\ndone");
    }
    #[test]
    fn read_dedupe_and_invalidate() {
        let mut c = ReadCache::new();
        assert_eq!(c.filter("a.rs", "x", 1, 0, None), "x");
        assert!(c.filter("a.rs", "x", 2, 0, None).starts_with("[unchanged"));
        c.invalidate("a.rs");
        assert_eq!(c.filter("a.rs", "x", 3, 0, None), "x");
        assert_eq!(c.filter("a.rs", "y", 4, 0, None), "y");
    }
    #[test]
    fn edit_result_caps_large_diffs() {
        let old: String = (0..500).map(|i| format!("line {i}\n")).collect();
        let new: String = (0..500).map(|i| format!("changed {i}\n")).collect();
        let r = edit_result("f", &old, &new, 3);
        assert!(r.starts_with("[edited f: +500 -500"), "{r}");
        assert!(est_tokens(&r) < 60);
        let small = old.replace("line 7\n", "line seven\n");
        assert!(edit_result("f", &old, &small, 3).contains("+line seven"));
        assert_eq!(edit_result("f", &old, &old, 3), "[no change to f]");
    }

    #[test]
    fn diff_matches_naive_on_random_edits_and_handles_huge_files() {
        // equivalence with the semantics: applying the diff's +/- lines reproduces the change
        let old: String = (0..400).map(|i| format!("line {i}\n")).collect();
        let mut new = old.clone();
        new = new.replace("line 100\n", "line 100 changed\n").replace("line 399\n", "");
        let d = diff_edit_result("f", &old, &new, 2);
        assert!(d.contains("-line 100\n+line 100 changed") && d.contains("-line 399"), "{d}");
        assert!(d.len() < old.len() / 10);
        // big files with a large changed middle fall back to one block, without a huge table
        let big_a: String = (0..6000).map(|i| format!("a{i}\n")).collect();
        let big_b: String = (0..6000).map(|i| format!("b{i}\n")).collect();
        let t = std::time::Instant::now();
        let d = diff_edit_result("big", &big_a, &big_b, 2);
        assert!(t.elapsed().as_secs() < 5);
        assert!(d.contains("-a0") && d.contains("+b5999"));
        // tiny edit in a big file stays tiny
        let mut big2 = big_a.clone();
        big2.push_str("tail\n");
        let d = diff_edit_result("big", &big_a, &big2, 2);
        assert!(d.len() < 200, "{}", d.len());
    }

    #[test]
    fn diff_smaller_than_file() {
        let old: String = (0..400).map(|i| format!("l{i}")).collect::<Vec<_>>().join("\n");
        let new = old.replace("l200", "L200");
        let d = diff_edit_result("f", &old, &new, 2);
        assert!(d.len() < new.len() / 10);
        assert!(d.contains("-l200") && d.contains("+L200"));
        assert_eq!(diff_edit_result("f", "a", "a", 2), "[no change to f]");
    }
    #[test]
    fn clear_old_keeps_recent_and_structure() {
        let mut msgs = vec![];
        for _ in 0..10 {
            msgs.push(json!({"role": "assistant", "content": "x", "tool_calls": [{"name": "read"}]}));
            msgs.push(json!({"role": "tool", "content": "z".repeat(3000)}));
        }
        let out = clear_old_tool_results(&msgs, 3, 200);
        let flags: Vec<bool> = out.iter().filter(|m| role(m) == "tool").map(|m| m["content"] == CLEARED).collect();
        assert_eq!(flags, [vec![true; 7], vec![false; 3]].concat());
        assert_eq!(out.len(), msgs.len());
    }
    #[test]
    fn compact_never_splits_tool_pair_and_shrinks() {
        let mut msgs = vec![u("build thing in src/a.rs")];
        for _ in 0..30 {
            msgs.push(json!({"role": "assistant", "content": "c", "tool_calls": [{"name": "run_command", "args": "ls"}]}));
            msgs.push(json!({"role": "tool", "content": "y".repeat(4000)}));
        }
        let (out, did) = compact(&msgs, 20000, 0.75, 6, &|h| extractive_summary(h, 600));
        assert!(did && out[0]["content"].as_str().unwrap().starts_with("<summary>"));
        assert_ne!(role(&out[1]), "tool");
        let (a, b): (usize, usize) = (out.iter().map(msg_tokens).sum(), msgs.iter().map(msg_tokens).sum());
        assert!(a < b / 3);
    }
    #[test]
    fn compact_noop_below_trigger() {
        let m = vec![u("hi"); 10];
        assert!(!compact(&m, 200000, 0.75, 6, &|h| extractive_summary(h, 600)).1);
    }
    #[test]
    fn slim_tools_deterministic_and_smaller() {
        let a = vec![
            json!({"name": "b", "description": "word ".repeat(200), "parameters": {"examples": [1], "type": "object"}}),
            json!({"name": "a", "description": "d", "parameters": {"type": "object"}}),
        ];
        let s = slim_tools(&a, 220);
        assert_eq!(s[0]["name"], "a");
        assert!(!canonical(&json!(s)).contains("examples"));
        let mut r = a.clone();
        r.reverse();
        assert_eq!(canonical(&json!(slim_tools(&r, 220))), canonical(&json!(s)));
    }
    #[test]
    fn request_prefix_stable_across_turns() {
        let tools = vec![json!({"name": "t", "description": "d"})];
        let h = vec![u("hi"), json!({"role": "assistant", "content": "yo"})];
        let mut h2 = h.clone();
        h2.push(u("more"));
        let r1 = build_request("SYS", &tools, &h, "time=1", false);
        let r2 = build_request("SYS", &tools, &h2, "time=2", false);
        assert_eq!(canonical(&r1["system"]), canonical(&r2["system"]));
        assert_eq!(canonical(&r1["tools"]), canonical(&r2["tools"]));
        assert_eq!(r1["messages"].as_array().unwrap()[..2], r2["messages"].as_array().unwrap()[..2]);
    }
    #[test]
    fn cache_markers() {
        let r = build_request("S", &[json!({"name": "t", "description": "d"})], &[u("x")], "s", true);
        assert!(r["tools"][0]["cache_control"].is_object() && r["system"][0]["cache_control"].is_object());
        let m = r["messages"].as_array().unwrap();
        assert!(m[m.len() - 2].get("cache_control").is_some() && m[m.len() - 1].get("cache_control").is_none());
    }
    #[test]
    fn usage_levels() {
        assert_eq!(context_usage(10000, 200000, 0, 8192)["level"], "ok");
        assert_eq!(context_usage(185000, 200000, 0, 8192)["level"], "critical");
        assert!(context_usage(10, 200000, 0, 8192)["label"].as_str().unwrap().ends_with("k"));
    }
    /// Arabic is the script this port measured: two tokenizers agree it runs at about 1.1 characters
    /// per token, so 100 Arabic characters cost about 91 against Latin's 28. The assertion is the
    /// measurement's, not a convention's.
    #[test]
    fn arabic_costs_more_per_char() {
        let arabic = est_tokens(&"ا".repeat(100));
        let latin = est_tokens(&"a".repeat(100));
        assert!(arabic > latin, "arabic {arabic}, latin {latin}");
        assert_eq!(arabic, 91); // 100 / 1.1 -> 90 + 1, fitted to 1.08-1.16 chars/token
        assert_eq!(latin, 28); // 100 / 3.6 -> 27 + 1
    }

    /// CJK is the reference's doubling taken as a ratio and has no corpus here to measure it against,
    /// so this asserts only that the script is priced as its own case and not as Latin. It used to
    /// assert Han > Arabic, which was true only because Arabic was under-priced at 2.2.
    #[test]
    fn cjk_is_priced_as_its_own_script() {
        let han = est_tokens(&"你".repeat(100));
        let latin = est_tokens(&"a".repeat(100));
        assert!(han > latin, "han {han}, latin {latin}");
        assert_eq!(han, 67); // 100 / 1.5 -> 66 + 1, unmeasured
    }
    #[test]
    fn system_prompt_has_arabic_section_and_is_stable() {
        assert!(SYSTEM_PROMPT.contains("# Language and Arabic behavior"));
        assert!(SYSTEM_PROMPT.contains("# Context and token discipline"));
        assert!(!SYSTEM_PROMPT.contains("\u{2014}"));
    }

    #[test]
    fn command_trim_keeps_failure_details_real_logs() {
        let fail = include_str!("../tests/fixtures/cargo_test_fail.txt");
        let out = trim_command_output(fail, 400);
        assert!(est_tokens(&out) < est_tokens(fail));
        assert!(out.contains("deliberate failure"), "{out}");
        assert!(out.contains("test result: FAILED"));
        assert!(out.contains("recall_roundtrip_and_prefix ... FAILED"));
        assert!(out.contains("lines omitted"));
        let ce = include_str!("../tests/fixtures/cargo_compile_err.txt");
        let o2 = trim_command_output(ce, 150);
        assert!(o2.contains("mismatched types"), "{o2}");
        assert!(o2.contains("could not compile"));
        assert!(o2.contains("-->"));
        let ok = include_str!("../tests/fixtures/cargo_test_ok.txt");
        let o3 = trim_command_output(ok, 300);
        assert!(o3.contains("test result: ok"));
    }

    #[test]
    fn command_trim_small_untouched_and_utf8_safe() {
        assert_eq!(trim_command_output("ok\n", 100), "ok\n");
        let ar = format!("{}\nerror: خطأ في الملف\n{}", "سطر عادي\n".repeat(400), "نهاية\n".repeat(400));
        let o = trim_command_output(&ar, 200);
        assert!(o.contains("خطأ في الملف"));
        assert!(o.contains("lines omitted"));
    }

    #[test]
    fn slim_tools_keeps_properties_named_title_and_examples() {
        let parameters = json!({
            "type": "object",
            "title": "CronCreate",                                   // annotation: goes
            "examples": [{"title": "standup", "schedule": "0 9 * * 1"}], // annotation: goes
            "properties": {
                "title": {"type": "string", "description": "what to call it", "title": "Title"}, // property: stays
                "examples": {"type": "array", "items": {"type": "string"}},                      // property: stays
                "schedule": {"type": "string", "description": "cron expression"}
            },
            "required": ["title", "schedule"],
            "additionalProperties": false
        });
        let out = slim_tools(&[json!({"name": "CronCreate", "description": "create a cron job", "parameters": parameters})], 220);
        let p = &out[0]["parameters"];
        // The properties survive, so `required` still points at declared properties.
        assert_eq!(p["properties"]["title"]["description"], json!("what to call it"), "{p}");
        assert_eq!(p["properties"]["examples"]["type"], json!("array"), "{p}");
        assert_eq!(p["required"], json!(["title", "schedule"]));
        // Annotations still go, including the one nested inside a property's own schema.
        assert!(p.get("title").is_none(), "annotation title must be stripped: {p}");
        assert!(p.get("examples").is_none(), "annotation examples must be stripped: {p}");
        assert!(p.get("additionalProperties").is_none(), "{p}");
        assert!(p["properties"]["title"].get("title").is_none(), "annotation inside a property schema: {p}");
    }

    #[test]
    fn slim_tools_keeps_skill_lists_whole() {
        let d = "Execute a skill: loads its instructions. Available skills:\n- pdf: Read and fill PDF forms\n- docx: Edit Word documents\n- xlsx: Spreadsheet work\n- release-notes: Draft release notes from commits\n- security-review: Review a diff for vulnerabilities";
        let out = slim_tools(&[json!({"name":"Skill","description":d})], 220);
        assert_eq!(out[0]["description"], d);
        let long_prose = "word ".repeat(100);
        let o2 = slim_tools(&[json!({"name":"X","description":long_prose})], 220);
        assert!(o2[0]["description"].as_str().unwrap().chars().count() <= 221);
    }

    #[test]
    fn build_request_preserves_array_tool_result_content() {
        // media-part tool results (text + image blocks) must reach the provider projection unchanged
        let blocks = json!([{"type":"text","text":"shot"},{"type":"image","source":{"type":"base64","media_type":"image/png","data":"AAAA"}}]);
        let msgs = vec![
            json!({"role":"assistant","content":[{"type":"tool_use","id":"t1","name":"Read","input":{}}]}),
            json!({"role":"user","content":[{"type":"tool_result","tool_use_id":"t1","content":blocks.clone()}]}),
        ];
        for cache in [false, true] {
            let r = build_request("sys", &[], &msgs, "st", cache);
            let m = r["messages"].as_array().unwrap();
            assert_eq!(m[1]["content"][0]["content"], blocks, "cache={cache}");
            assert_eq!(m[1]["content"][0]["tool_use_id"], "t1");
        }
    }
}
