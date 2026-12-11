//! What one big file costs on the wire, measured through the real tools.
//!
//! The engine runs against the actual Read and Bash implementations, on real files this example
//! writes into a temp directory, with a scripted model that asks for them in order. Nothing here is
//! simulated except the model: the numbers are the tool results the engine actually put on the
//! wire, and the request totals that carried them.
//!
//! What it answers: a Read of a 248 KB file costs about 24,500 tokens and rides every later request
//! until compaction; a Read of a 4.3 MB file is clamped and comes back as a partial view with the
//! offset to continue from; a Bash `cat` of the same file is trimmed to about 14,500 characters.
//! The reference's ceilings - READ_MAX_FILE_SIZE_BYTES 256 KB and READ_MAX_OUTPUT_TOKENS 25,000
//! (contracts/src/tools/read.ts) - are the budget Read now uses, so a 248 KB read sends what the
//! reference sends. `PAGING=1` measures what paging a big file to the end costs.
//!
//! Run it:
//!
//! ```text
//! cargo run -p reev-agent-tools --example read_cost
//! ```

use reev_agent_core::testing::*;
use reev_agent_core::*;
use reev_agent_tools::runtime::{AgentTools, ToolsConfig};
use reev_agent_tools::Registry;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Seen {
    requests: Mutex<Vec<usize>>,
    tokens: Mutex<Vec<usize>>,
    results: Mutex<Vec<(String, String, String, bool)>>,
}

struct Mock {
    queue: Mutex<Vec<ToolCall>>,
    seen: Arc<Seen>,
    /// Some(path) pages a whole file with offset reads until the footer stops offering one.
    paging: Option<String>,
}

/// The same part in the engine's own token vocabulary. The table used to print `chars / 3`, which
/// after D1 is a number in a vocabulary nothing else in the repo uses.
fn part_tokens(p: &Part) -> usize {
    match p {
        Part::Text { text } | Part::Reasoning { text, .. } => reev_context::est_tokens(text),
        Part::ToolCall { input, name, .. } => reev_context::est_tokens(&format!("{input}{name}")),
        Part::ToolResult { output, .. } => reev_context::est_tokens(output),
        Part::ToolMedia { images, .. } => images.len() * 1111,
    }
}

fn part_len(p: &Part) -> usize {
    match p {
        Part::Text { text } | Part::Reasoning { text, .. } => text.chars().count(),
        Part::ToolCall { input, name, .. } => input.to_string().chars().count() + name.len(),
        Part::ToolResult { output, .. } => output.chars().count(),
        Part::ToolMedia { images, .. } => images.len() * 4000,
    }
}

impl ModelClient for Mock {
    fn stream(
        &self,
        req: &ModelRequest,
        _c: &Cancel,
        emit: &mut dyn FnMut(ModelEvent),
    ) -> Result<StopReason, ModelError> {
        let mut total = req.system.as_deref().map(str::len).unwrap_or(0);
        let mut tok = req.system.as_deref().map(reev_context::est_tokens).unwrap_or(0);
        let tools_json = serde_json::to_string(&req.tools).unwrap_or_default();
        total += tools_json.len();
        tok += reev_context::est_tokens(&tools_json);
        for m in req.messages.iter() {
            for p in m.parts.iter() {
                total += part_len(p);
                tok += part_tokens(p);
                if let Part::ToolResult { id, name, output, is_error, .. } = p {
                    let mut r = self.seen.results.lock().unwrap();
                    if !r.iter().any(|e| &e.0 == id) {
                        r.push((id.clone(), name.clone(), output.clone(), *is_error));
                    }
                }
            }
        }
        self.seen.requests.lock().unwrap().push(total);
        self.seen.tokens.lock().unwrap().push(tok);

        let next = if let Some(path) = self.paging.clone() {
            // Page the file: follow the footer's "pass offset=N" until it stops offering one.
            let last = req
                .messages
                .iter()
                .rev()
                .flat_map(|m| m.parts.iter().rev())
                .find_map(|p| match p {
                    Part::ToolResult { name, output, .. } if name == "Read" => Some(output.clone()),
                    _ => None,
                });
            match last {
                None => Some(ToolCall {
                    id: "p1".into(),
                    name: "Read".into(),
                    input: json!({"file_path": path}),
                }),
                Some(text) => {
                    let n = self.seen.requests.lock().unwrap().len();
                    let next_offset = text
                        .lines()
                        .rev()
                        .find_map(|l| l.split("pass offset=").nth(1).map(|t| t.to_string()))
                        .and_then(|t| t.split(|c: char| !c.is_ascii_digit()).next().map(str::to_string))
                        .and_then(|t| t.parse::<usize>().ok());
                    match next_offset {
                        Some(o) if n < 60 => Some(ToolCall {
                            id: format!("p{}", n + 1),
                            name: "Read".into(),
                            input: json!({"file_path": path, "offset": o}),
                        }),
                        _ => None,
                    }
                }
            }
        } else {
            let mut q = self.queue.lock().unwrap();
            if q.is_empty() {
                None
            } else {
                Some(q.remove(0))
            }
        };
        match next {
            Some(c) => {
                emit(ModelEvent::ToolCall(c));
                Ok(StopReason::ToolUse)
            }
            None => {
                emit(ModelEvent::Text("done".into()));
                Ok(StopReason::EndTurn)
            }
        }
    }

    fn stream_timeout_ms(&self) -> Option<u64> {
        None
    }

    fn context_window(&self, _m: Option<&str>, _s: Option<&Value>) -> Option<u64> {
        Some(1_000_000)
    }
}

fn line(i: usize) -> String {
    format!("    let value_{i:05} = compute_{i:05}(input, options).unwrap_or_default(); // row {i}\n")
}

fn main() {
    let dir = std::env::temp_dir().join(format!("wire-read-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("big.rs");
    let mid = dir.join("mid.rs");

    // big: 4.3 MB, 50,000 lines. mid: 248 KB, 3,000 lines. Both ordinary source shapes.
    let mut s = String::new();
    for i in 0..50_000 {
        s.push_str(&line(i));
    }
    std::fs::write(&big, &s).unwrap();
    let mut s = String::new();
    for i in 0..3_000 {
        s.push_str(&line(i));
    }
    std::fs::write(&mid, &s).unwrap();
    let big_bytes = std::fs::metadata(&big).unwrap().len();
    let mid_bytes = std::fs::metadata(&mid).unwrap().len();

    let b = big.to_string_lossy().into_owned();
    let m = mid.to_string_lossy().into_owned();
    let queue = vec![
        ("c1", "Read mid.rs (248 KB, no limit)", "Read", json!({"file_path": m})),
        ("c2", "Read big.rs (4.3 MB, no limit)", "Read", json!({"file_path": b})),
        ("c3", "Bash cat big.rs", "Bash", json!({"command": format!("cat {b}")})),
        ("c4", "Read big.rs limit=2000", "Read", json!({"file_path": b, "limit": 2000})),
        ("c5", "Read mid.rs limit=2000", "Read", json!({"file_path": m, "limit": 2000})),
    ];
    let labels: Vec<(String, String)> =
        queue.iter().map(|(id, what, _, _)| (id.to_string(), what.to_string())).collect();
    let calls: Vec<ToolCall> = queue
        .into_iter()
        .map(|(id, _, name, input)| ToolCall { id: id.to_string(), name: name.to_string(), input })
        .collect();

    let paging_mode = std::env::var("PAGING").is_ok();
    let paging = if paging_mode { Some(mid.to_string_lossy().into_owned()) } else { None };
    let seen = Arc::new(Seen::default());
    let model = Arc::new(Mock { queue: Mutex::new(calls), seen: seen.clone(), paging });
    let mut tools = ToolsConfig::default();
    tools.tool_search = reev_agent_tools::tool_search_host::ToolSearchConfig::off();
    let rt = Arc::new(AgentTools::new(Registry::with_builtin(), tools));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model, rt);
    cfg.system_prompt = Some("You are a coding agent.".into());
    cfg.context_window = Some(1_000_000);
    let e = Engine::new(cfg);
    let id = e
        .handle("session/create", json!({"cwd": dir.to_string_lossy(), "mode": "yolo"}))
        .unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "look at the file"})).unwrap();
    let _ = e.wait_idle(&id, std::time::Duration::from_secs(60));

    println!("big.rs {big_bytes} bytes (50,000 lines), mid.rs {mid_bytes} bytes (3,000 lines)\n");
    println!("{:<5} {:<30} {:<6} {:>10} {:>9}", "call", "what", "tool", "chars", "tokens");
    let results = seen.results.lock().unwrap();
    for (cid, name, output, is_error) in results.iter() {
        let what = labels
            .iter()
            .find(|(id, _)| id == cid)
            .map(|(_, w)| w.clone())
            .unwrap_or_else(|| cid.clone());
        println!(
            "{:<5} {:<30} {:<6} {:>10} {:>9} {}",
            cid,
            what,
            name,
            output.chars().count(),
            reev_context::est_tokens(output),
            if *is_error { "[error]" } else { "" }
        );
    }
    println!();
    let reqs = seen.requests.lock().unwrap();
    let toks = seen.tokens.lock().unwrap();
    for (n, total) in reqs.iter().enumerate() {
        println!("request {} total on the wire: {:>9} chars  {:>8} tok", n + 1, total, toks[n]);
    }
    let sum: usize = reqs.iter().sum();
    let sum_tok: usize = toks.iter().sum();
    println!("\n{} requests, {} chars / {} tok in total", reqs.len(), sum, sum_tok);
    if paging_mode {
        println!(
            "paging mid.rs to the end took {} reads; the last read returned {} chars",
            results.len(),
            results.last().map(|r| r.2.chars().count()).unwrap_or(0)
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}
