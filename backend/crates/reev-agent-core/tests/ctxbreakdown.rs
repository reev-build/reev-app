//! compact focus instructions and session/contextBreakdown (same estimate the compaction trigger uses).
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

fn setup(steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(200_000);
    cfg.system_prompt = Some("sys prompt".into());
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    for t in ["u1", "u2"] {
        e.handle("session/send", json!({"sessionId": id, "text": t})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(5)));
    }
    (e, m, id)
}

#[test]
fn compact_instructions_extend_only_the_summary_request() {
    let (e, m, id) = setup(vec![vec![ModelEvent::Text("a1".into())], vec![ModelEvent::Text("a2".into())], vec![ModelEvent::Text("sum".into())]]);
    e.handle("session/compact", json!({"sessionId": id, "instructions": "ركز على ملفات الـ Rust"})).unwrap();
    let reqs = m.requests.lock().unwrap();
    let last = reqs[2].messages.last().unwrap().text();
    assert!(last.contains("ركز على ملفات الـ Rust") && last.starts_with("CRITICAL: Respond with TEXT ONLY."), "{last}");
    assert_eq!(reqs[2].messages.first().unwrap().text(), "u1", "history prefix untouched");
}

#[test]
fn a_compacted_block_is_counted_once_at_its_own_size() {
    // The summary rides the view as one message, and the estimate must count it at the size the view
    // gives it. Counting it twice inflates the number that decides both the compaction trigger and the
    // forced tool trim, so a session that has compacted compacts again too early and trims tools early.
    // The assertion is against the block's size as the model is handed it, not against a literal, so it
    // survives the assembler changing the wrapper text.
    let (e, m, id) = setup(vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("a2".into())],
        vec![ModelEvent::Text("s".repeat(2000))],
        vec![ModelEvent::Text("a3".into())],
    ]);
    e.handle("session/compact", json!({"sessionId": id})).unwrap();
    e.handle("session/send", json!({"sessionId": id, "text": "u3"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let block = {
        let reqs = m.requests.lock().unwrap();
        reqs.last().unwrap().messages.iter().find(|x| x.kind.as_deref() == Some("compactSummary")).expect("the summary is in the request the model is handed").clone()
    };
    let chars: usize = block.parts.iter().map(|p| match p { Part::Text { text } => text.chars().count(), _ => 0 }).sum();
    assert!(chars > 0, "the block has text");
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    let counted = r["breakdown"]["summary"].as_u64().unwrap() as usize;
    // The expected size is the estimator's own answer for the block, not a formula written out again
    // here: a test that mirrors the engine's arithmetic keeps a second copy of it alive, which is how
    // this file and the engine ended up with two formulas to disagree with.
    let expected = reev_context::est_tokens(&block.parts.iter().filter_map(|p| match p {
        Part::Text { text } => Some(text.as_str()),
        _ => None,
    }).collect::<String>());
    assert!(counted + 1 >= expected, "the block is counted at least at its own size: counted {counted} for {chars} chars: {r}");
    assert!(counted <= expected + 1, "counted once, not twice: counted {counted}, once would be {expected}, for {chars} chars: {r}");
    let counted_all = counted + r["breakdown"]["memoryInstructions"].as_u64().unwrap() as usize + r["breakdown"]["messages"].as_u64().unwrap() as usize;
    // The headline is the whole request, so it covers every row the popup draws - system and tools
    // included. It used to be the messages alone while the rows still showed the other two, which is
    // how a number and the rows under it came to differ by their sum.
    let every_row = counted_all + r["breakdown"]["system"].as_u64().unwrap() as usize + r["breakdown"]["tools"].as_u64().unwrap() as usize;
    let est = r["estimatedTokens"].as_u64().unwrap() as usize;
    assert_eq!(est, every_row, "the number is the sum of its rows: {r}");
}

#[test]
fn a_compaction_that_removes_content_reports_a_smaller_after_value() {
    // estimatedTokensAfter is the figure the app shows for a compaction and anything gated on the new
    // size reads; reporting the before value there says a compaction saved nothing. The turn being
    // compacted is far larger than the summary that replaces it, so "strictly less" is true for a real
    // reason rather than by a hair.
    let (e, _m, id) = setup(vec![
        vec![ModelEvent::Text("a".repeat(4000))],
        vec![ModelEvent::Text("b".repeat(100))],
        vec![ModelEvent::Text("short summary".into())],
    ]);
    let v = e.handle("session/compact", json!({"sessionId": id})).unwrap();
    let before = v["estimatedTokensBefore"].as_u64().unwrap();
    let after = v["estimatedTokensAfter"].as_u64().unwrap();
    // 4,000 characters is ~1,111 tokens at the estimator's 3.6 characters per token (it was ~1,333
    // under the old chars/3). The claim is that the compacted turn dominates the before value.
    assert!(before > 1000, "the compacted turn is what is being measured (a 4000-char answer is ~1111 tokens): {v}");
    assert!(after < before, "a compaction that removed content must report a smaller after-value: before {before} after {after}");
}

#[test]
fn breakdown_total_equals_the_trigger_estimate() {
    let (e, _m, id) = setup(vec![vec![ModelEvent::Text("a".repeat(300))], vec![ModelEvent::Text("b".repeat(600))]]);
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    let b = &r["breakdown"];
    let counted = b["summary"].as_u64().unwrap() + b["memoryInstructions"].as_u64().unwrap() + b["messages"].as_u64().unwrap()
        + b["system"].as_u64().unwrap() + b["tools"].as_u64().unwrap();
    // One number over one request: the headline equals the rows, with no per-message slack left to
    // hide a block in. `messages` is the view's own estimate less the two blocks drawn separately.
    let est = r["estimatedTokens"].as_u64().unwrap();
    assert_eq!(est, counted, "the number is the sum of its rows: {r}");
    // The two answers are 300 and 600 characters, ~250 tokens at 3.6 characters per token. Asserted
    // against the estimator rather than against a literal from the old chars/3 formula.
    let answers = reev_context::est_tokens(&"a".repeat(300).to_string()) + reev_context::est_tokens(&"b".repeat(600).to_string());
    assert!(est >= answers as u64, "the estimate reaches both answers ({answers}): {r}");
    assert_eq!(r["compactAtTokens"], 166_000);
    assert!(b["system"].as_u64().unwrap() >= 3);
}

/// A window nobody knows is not a share of 200k. The badge already refuses to invent a denominator when
/// the host cannot resolve the window; the popup used to resolve DEFAULT_WINDOW and print a percentage
/// of it. What this breaks to fail: the old answer, `contextWindow: 200000, usedPct: <n>`, for a session
/// whose model has no declared window.
#[test]
fn an_unknown_window_reports_no_percentage() {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("a1".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.context_window = None;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "u1"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    assert_eq!(r["contextWindow"], json!(0), "no window, no denominator: {r}");
    assert!(r["usedPct"].is_null(), "and no percentage of one: {r}");
    assert!(r["compactAtTokens"].as_u64().unwrap() > 0, "compaction still acts on a number, named as a fallback: {r}");
    assert!(r["estimatedTokens"].as_u64().unwrap() > 0, "the estimate itself is still reported: {r}");
}
