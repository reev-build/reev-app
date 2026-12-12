//! A probe, not a fix: it prints what each stage reports for the same moment of one real turn,
//! and asserts only that each stage answered - that both numbers exist and are positive.
//!
//! The survey read the stages; this prints their numbers side by side for one scripted turn with a
//! tool call, so the readings that can be checked are checked. Every disagreement it finds is
//! printed with a D-number and the word defect beside it, never asserted: a measurement that fails
//! when the thing it measured is repaired is a contract, and these are not contracts.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// ScriptedModel with a live context window, as a real adapter reports it.
struct Windowed {
    inner: Arc<ScriptedModel>,
    win: u64,
}
impl ModelClient for Windowed {
    fn stream_timeout_ms(&self) -> Option<u64> {
        None
    }
    fn stream(
        &self,
        req: &ModelRequest,
        cancel: &Cancel,
        emit: &mut dyn FnMut(ModelEvent),
    ) -> Result<StopReason, ModelError> {
        self.inner.stream(req, cancel, emit)
    }
    fn context_window(&self, _model: Option<&str>, _selection: Option<&Value>) -> Option<u64> {
        Some(self.win)
    }
}

/// The same mapping `estimate_tokens` uses, so both estimators see the identical text.
fn part_text(m: &Message) -> String {
    let mut s = String::new();
    for p in &m.parts {
        match p {
            Part::Text { text } | Part::Reasoning { text, .. } => s.push_str(text),
            Part::ToolCall { input, name, .. } => {
                s.push_str(&input.to_string());
                s.push_str(name);
            }
            Part::ToolResult { output, .. } => s.push_str(output),
            Part::ToolMedia { .. } => {}
        }
    }
    s
}

#[test]
fn the_stages_report_different_numbers_for_the_same_moment() {
    let m = Arc::new(ScriptedModel::new(vec![
        vec![ModelEvent::ToolCall(ToolCall {
            id: "c1".into(),
            name: "read".into(),
            input: json!({"path": "/w/a.txt"}),
        })],
        vec![ModelEvent::Text("done".into())],
    ]));
    let mut cfg = EngineConfig::new(
        Arc::new(MemStore::new()),
        Arc::new(Windowed { inner: m.clone(), win: 128_000 }),
        Arc::new(FakeTools),
    );
    // what the Android host sets at build time (inproc.rs)
    cfg.context_window = Some(200_000);
    let e = Engine::new(cfg);
    let id = e
        .handle("session/create", json!({"cwd": "/w"}))
        .unwrap()["sessionId"]
        .as_str()
        .unwrap()
        .to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "x".repeat(4_000)}))
        .unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    let b = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    let snap = e.wire_snapshot(&id).expect("the v4 snapshot");
    let proj_used = snap["projection"]["contextUsed"].as_u64().unwrap_or(0);
    let proj_win = snap["projection"]["contextWindow"].as_u64().unwrap_or(0);
    let rt = snap["runtime"]["contextUsage"].clone();

    let req_text = {
        let reqs = m.requests.lock().unwrap();
        let last = reqs.last().expect("the turn sent a request");
        last.messages.iter().map(part_text).collect::<Vec<_>>().join("\n")
    };
    let chars = req_text.chars().count();
    let est = reev_context::est_tokens(&req_text);

    println!("--- the same moment, four stages ---");
    println!("request messages: {chars} chars -> est_tokens {est} (the one estimator, every stage)");
    println!("popup  session/contextBreakdown: estimatedTokens={} usedPct={:?} contextWindow={} compactAtTokens={}",
        b["estimatedTokens"], b["usedPct"], b["contextWindow"], b["compactAtTokens"]);
    println!("  breakdown: {}", b["breakdown"]);
    println!("  countedInEstimate: {}  outsideEstimate: {}", b["countedInEstimate"], b["outsideEstimate"]);
    println!("snapshot projection.contextUsed={proj_used} projection.contextWindow={proj_win}");
    println!("snapshot runtime.contextUsage: {rt}");
    println!("  used has a source field: {}", rt["used"].get("source").is_some());

    // Print only, from here down. Every line below records a disagreement the survey found, and a
    // disagreement is a defect: asserting one would turn it into an expectation and red the gate on
    // the day it is fixed. The assertions that stay are the ones that remain true either way - both
    // numbers exist and are positive - so this file can only fail if a stage stops reporting at all.
    assert!(est > 0, "the estimator answers for a non-empty request");
    let est_popup = b["estimatedTokens"].as_u64().unwrap_or(0);
    let sys = b["breakdown"]["system"].as_u64().unwrap_or(0);
    let tools = b["breakdown"]["tools"].as_u64().unwrap_or(0);
    assert!(est_popup > 0 && proj_used > 0, "both numerators answer: {b} {snap}");
    assert!(b["breakdown"]["messages"].as_u64().unwrap_or(0) > 0, "the rows answer: {b}");
    // D1 was two estimators. With one, the stages' own numbers and the estimator must agree; the
    // tolerance is the message-boundary characters this probe's join adds, nothing more.
    // The row is the block the estimator measures: the headline now also carries system and tools.
    let msgs_row: u64 = ["summary", "memoryInstructions", "messages"].iter().map(|k| b["breakdown"][k].as_u64().unwrap_or(0)).sum();
    let d1_gap = (msgs_row as i64 - est as i64).abs();
    println!("D1: popup message rows {msgs_row} against est_tokens {est} over the same text -> {}",
        if d1_gap <= 8 { "gone: one estimator, and the stages report it".to_string() } else { format!("STILL THERE: a gap of {d1_gap} tokens") });
    let popup_win = b["contextWindow"].as_u64().unwrap_or(0);
    println!("D2: popup contextWindow {popup_win} vs projection {proj_win} -> {}",
        if popup_win == proj_win { "gone: one window for one moment".to_string() } else { format!("STILL THERE: {popup_win} vs {proj_win}") });
    println!("D3: popup estimatedTokens {est_popup} vs projection.contextUsed {proj_used} -> {}",
        if est_popup == proj_used { "gone: one numerator for one moment".to_string() } else { format!("STILL THERE: {est_popup} vs {proj_used}") });
    let source = rt.get("source").and_then(|v| v.as_str()).unwrap_or("");
    println!("D4: runtime.contextUsage.used present={} source={:?} -> {}",
        rt.get("used").is_some(), if source.is_empty() { None } else { Some(source) },
        if source == "estimate" { "gone: the number says what it is".to_string() } else { "STILL THERE: no provenance on the number".to_string() });
    let rows: u64 = ["summary", "memoryInstructions", "messages", "system", "tools"]
        .iter()
        .map(|k| b["breakdown"][k].as_u64().unwrap_or(0))
        .sum();
    println!("D5: popup number {est_popup} vs the sum of its rows {rows} -> {}",
        if est_popup == rows { "gone: the number is its rows".to_string() } else { format!("STILL THERE: {} unaccounted", est_popup as i64 - rows as i64) });
}

/// D3 asks whether the two numerators part company once the view has been rewritten. A compaction
/// is the only thing that makes them different, so this runs one: a 1k live window, two turns.
#[test]
fn after_a_compaction_the_two_numerators_part_company() {
    let m = Arc::new(ScriptedModel::new(vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("sum".into())],
        vec![ModelEvent::Text("a2".into())],
    ]));
    let mut cfg = EngineConfig::new(
        Arc::new(MemStore::new()),
        Arc::new(Windowed { inner: m.clone(), win: 1_000 }),
        Arc::new(FakeTools),
    );
    cfg.context_window = Some(200_000);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "u1"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "x".repeat(3_600)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));

    let b = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    let snap = e.wire_snapshot(&id).unwrap();
    let popup = b["estimatedTokens"].as_u64().unwrap_or(0);
    let proj = snap["projection"]["contextUsed"].as_u64().unwrap_or(0);
    let used = snap["runtime"]["contextUsage"]["used"].as_u64().unwrap_or(0);
    println!("--- after a compaction ---");
    println!("popup estimatedTokens={popup} (model view)");
    println!("projection.contextUsed={proj} runtime.contextUsage.used={used} (all messages)");
    println!("popup contextWindow={} projection.contextWindow={}", b["contextWindow"], snap["projection"]["contextWindow"]);
    // Same rule as the first scenario: the numbers are printed, not pinned.
    assert!(popup > 0 && proj > 0, "both numerators answer after a compaction");
    println!("D3 (defect): after a rewrite, popup {popup} vs projection {proj} vs runtime {used}");
}
