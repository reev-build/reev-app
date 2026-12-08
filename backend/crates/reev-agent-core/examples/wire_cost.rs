//! Where the tokens actually go: a scripted multi-turn session with a mock model that records every
//! ModelRequest the engine builds. No network, no real model - the request side is what is measured.
//!
//! Categories are read off the request itself: the system prompt, the tool block (serialized as the
//! provider receives it), and each message by what it is - conversation history, a tool result, an
//! injected block (instructions, listings, hooks), the compaction summary, or the compaction prompt.
//! Tokens use the engine's own convention (chars / 3, `estimate_tokens`).
//!
//! Run it:
//!
//! ```text
//! cargo run -p reev-agent-core --example wire_cost
//! TOOL_TRIM=1 TRIM_CAP=500 cargo run -p reev-agent-core --example wire_cost
//! LONG_USER=1 cargo run -p reev-agent-core --example wire_cost
//! ```
//!
//! Switches: `TOOL_TRIM` turns on the engine's tool-output trim cap, `TRIM_CAP` sets it in tokens
//! (default 2000) and also prints the engine's own `session/trimStats`; `LONG_USER` gives one turn a
//! pasted error log so the history row is more than one-liners.
//!
//! What it is not: a production session. One shape of session, five turns, no network, and the tool
//! outputs are synthetic sizes. Read the shares, not the absolute totals.

use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Seen {
    rows: Mutex<Vec<Row>>,
    seen_ids: Mutex<std::collections::HashSet<String>>,
}

struct Row {
    label: String,
    carried: usize,
    system: usize,
    tools: usize,
    history: usize,
    tool_results: usize,
    injected: usize,
    summary: usize,
    other: usize,
}

/// Scripted host: a tool call on the first step of a turn, a short answer on the next, and a summary
/// when the request is the compaction prompt. Deterministic, so the same run produces the same table.
struct Mock {
    step: Mutex<usize>,
    seen: Arc<Seen>,
    turn: Mutex<usize>,
}

impl ModelClient for Mock {
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let is_compact = req.messages.last().map(|m| m.kind.as_deref() == Some("compactPrompt")).unwrap_or(false);
        let mut row = Row {
            label: if is_compact { "compact".into() } else { format!("turn {}", *self.turn.lock().unwrap()) },
            carried: 0,
            system: req.system.as_deref().map(str::len).unwrap_or(0),
            tools: serde_json::to_string(&req.tools).map(|s| s.len()).unwrap_or(0),
            history: 0,
            tool_results: 0,
            injected: 0,
            summary: 0,
            other: 0,
        };
        for m in req.messages.iter() {
            let n: usize = m
                .parts
                .iter()
                .map(|p| match p {
                    Part::Text { text } | Part::Reasoning { text, .. } => text.chars().count(),
                    Part::ToolCall { input, name, .. } => input.to_string().chars().count() + name.len(),
                    Part::ToolResult { output, .. } => output.chars().count(),
                    Part::ToolMedia { images, .. } => images.len() * 4000,
                })
                .sum();
            if !self.seen.seen_ids.lock().unwrap().insert(m.id.clone()) {
                row.carried += n;
            }
            match m.kind.as_deref() {
                Some("compactSummary") => row.summary += n,
                Some("compactPrompt") => row.other += n,
                Some(_) => row.injected += n,
                None if m.role == Role::Tool => row.tool_results += n,
                None => row.history += n,
            }
        }
        self.seen.rows.lock().unwrap().push(row);

        if is_compact {
            emit(ModelEvent::Text("Summary of the work so far: read two files, ran a build.".into()));
            return Ok(StopReason::EndTurn);
        }
        let mut step = self.step.lock().unwrap();
        let s = *step;
        *step += 1;
        if s % 2 == 0 {
            let turn = *self.turn.lock().unwrap();
            let call = match turn {
                1 => ToolCall { id: format!("c{turn}r"), name: "Read".into(), input: json!({"file_path": "/w/src/main.rs"}) },
                2 => ToolCall { id: format!("c{turn}b"), name: "Bash".into(), input: json!({"command": "cargo test"}) },
                3 => ToolCall { id: format!("c{turn}r"), name: "Read".into(), input: json!({"file_path": "/w/src/lib.rs"}) },
                4 => ToolCall { id: format!("c{turn}b"), name: "Bash".into(), input: json!({"command": "cargo test --all"}) },
                _ => ToolCall { id: format!("c{turn}g"), name: "Grep".into(), input: json!({"pattern": "fn main"}) },
            };
            emit(ModelEvent::ToolCall(call));
            Ok(StopReason::ToolUse)
        } else {
            emit(ModelEvent::Text(format!("Done with step {s}.")));
            *self.turn.lock().unwrap() += 1;
            Ok(StopReason::EndTurn)
        }
    }
    fn stream_timeout_ms(&self) -> Option<u64> {
        None
    }
    fn context_window(&self, _m: Option<&str>, _s: Option<&Value>) -> Option<u64> {
        Some(20_000)
    }
}

struct Files;
impl ToolRuntime for Files {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![
            ToolSpec {
                name: "Read".into(),
                description: "Read a file from the local filesystem. Returns the file contents with line numbers, truncated when long.".into(),
                input_schema: json!({"type":"object","properties":{"file_path":{"type":"string","description":"path to read"},"offset":{"type":"number"},"limit":{"type":"number"}},"required":["file_path"]}),
            },
            ToolSpec {
                name: "Bash".into(),
                description: "Run a shell command in the workspace and return its combined output.".into(),
                input_schema: json!({"type":"object","properties":{"command":{"type":"string"},"timeout":{"type":"number"},"description":{"type":"string"}},"required":["command"]}),
            },
            ToolSpec {
                name: "Grep".into(),
                description: "Search file contents by pattern and return matching lines with their paths.".into(),
                input_schema: json!({"type":"object","properties":{"pattern":{"type":"string"},"path":{"type":"string"},"output_mode":{"type":"string"}},"required":["pattern"]}),
            },
        ]
    }
    fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed {
        PermissionNeed::Allow
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool {
        false
    }
    fn is_parallel_safe(&self, c: &ToolCall) -> bool {
        c.name == "Read" || c.name == "Grep"
    }
    fn execute(&self, c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput {
        match c.name.as_str() {
            "Read" => ToolOutput { content: "   1\tpub fn handler(req: Request) -> Response {\n".repeat(60), is_error: false },
            "Bash" => ToolOutput { content: "test result: ok. 12 passed; 0 failed\n".repeat(180), is_error: false },
            _ => ToolOutput { content: "src/main.rs:1:fn main() {}".into(), is_error: false },
        }
    }
}

fn main() {
    let seen = Arc::new(Seen::default());
    let model = Arc::new(Mock { step: Mutex::new(0), seen: seen.clone(), turn: Mutex::new(1) });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(Files));
    cfg.system_prompt = Some(
        "You are a coding agent working in a Rust workspace. Prefer reading before editing, keep answers short, \
         and never run destructive commands. Report what you changed and what you did not verify. \
         ".repeat(8),
    );
    cfg.project_instructions = Some(Arc::new(|_cwd: &str| format!("Project conventions:\n{}", "- Use tabs for indentation in this workspace.\n".repeat(30))));
    cfg.reply_language_rule = true;
    cfg.agent_listing = Some(Arc::new(|_cwd: &str| Some("Available agent types and the tools they have access to:\n- general-purpose: general work (Tools: *)\n- Explore: read-only search (Tools: Read, Grep, Glob)".to_string())));
    if std::env::var("TOOL_TRIM").is_ok() {
        // the engine's existing cap: a tool result over this many tokens is trimmed and the model gets
        // a get-tool to read the rest
        let cap: usize = std::env::var("TRIM_CAP").ok().and_then(|v| v.parse().ok()).unwrap_or(2000);
        cfg.tool_output_trim_tokens = Some(cap);
    }
    cfg.context_window = Some(20_000);
    cfg.compact_threshold_pct = 100;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for t in 1..=5 {
        // LONG_USER=1 gives turn 3 a realistic long user message (a pasted error log), so the history
        // row measures something instead of a floor of one-line turns.
        let text = if std::env::var("LONG_USER").is_ok() && t == 3 {
            format!(
                "task {t}: this fails on CI and I cannot see why. Here is the whole log:\n{}",
                "error[E0308]: mismatched types --> src/lib.rs:41:5\n   |\n 41|     let n: usize = cfg.limit;\n   |                       ^^^^^^^^^^ expected `usize`, found `Option<usize>`\n".repeat(40)
            )
        } else {
            format!("task {t}: check the build")
        };
        e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
        let _ = e.wait_idle(&id, std::time::Duration::from_secs(5));
    }
    if std::env::var("TOOL_TRIM").is_ok() {
        let t = e.handle("session/trimStats", json!({"sessionId": id})).unwrap();
        println!("engine's own trim measurement: {t}");
    }
    let rows = seen.rows.lock().unwrap();
    println!("{:<4} {:<10} {:>8} {:>8} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9}", "#", "request", "system", "tools", "history", "toolres", "injected", "summary", "other", "total");
    let (mut ts, mut tt, mut th, mut tr, mut ti, mut tsu, mut to) = (0, 0, 0, 0, 0, 0, 0);
    let mut carried = 0usize;
    for (i, r) in rows.iter().enumerate() {
        let total = r.system + r.tools + r.history + r.tool_results + r.injected + r.summary + r.other;
        println!(
            "{:<4} {:<10} {:>8} {:>8} {:>9} {:>9} {:>9} {:>8} {:>8} {:>9}",
            i + 1, r.label, r.system, r.tools, r.history, r.tool_results, r.injected, r.summary, r.other, total
        );
        ts += r.system;
        tt += r.tools;
        th += r.history;
        tr += r.tool_results;
        ti += r.injected;
        tsu += r.summary;
        to += r.other;
        carried += r.carried;
    }
    let tot = ts + tt + th + tr + ti + tsu + to;
    println!("\nchars over {} requests (tokens at chars/3 in brackets):", rows.len());
    for (n, v) in [("system", ts), ("tools", tt), ("history", th), ("tool results", tr), ("injected", ti), ("summary", tsu), ("other", to)] {
        println!("  {:<14} {:>9} chars  {:>8} tok  {:>5.1}%", n, v, v / 3, 100.0 * v as f64 / tot as f64);
    }
    println!("  {:<14} {:>9} chars  {:>8} tok", "TOTAL", tot, tot / 3);
    println!("\nof which carried from an earlier request (re-sent, not new): {carried} chars, {} tok, {:.1}% of the total", carried / 3, 100.0 * carried as f64 / tot as f64);
    let turns = rows.iter().filter(|r| r.label.starts_with("turn")).count();
    println!("per request: {} tok; the 5 turns cost {} tok in total", tot / 3 / rows.len().max(1), tot / 3);
    let _ = turns;
}
