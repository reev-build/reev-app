//! Compaction measures against the LIVE model window (model.context_window resolved for the
//! session's current model/selection), then EngineConfig.context_window, then DEFAULT_WINDOW.
//! The usage badge already used that chain; the compactor used to read only the build-time
//! value, so a session on a 32k model compacted against 200k (provider hard-error first) and a
//! session on a 1M model compacted at 166k (wasted context and cache).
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
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.inner.stream(req, cancel, emit)
    }
    fn context_window(&self, _model: Option<&str>, _selection: Option<&Value>) -> Option<u64> {
        Some(self.win)
    }
}

fn setup(win: u64, steps: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(
        Arc::new(MemStore::new()),
        Arc::new(Windowed { inner: m.clone(), win }),
        Arc::new(FakeTools),
    );
    // build-time default, resolved once at hub build in the real wiring (inproc.rs)
    cfg.context_window = Some(200_000);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, id)
}

#[test]
fn smaller_live_window_compacts_at_the_live_threshold() {
    // live 1k window; ~1200 estimated tokens clears any threshold <= 100% of 1k but is far
    // below the 166k the build-time 200k window would have used - compaction proves which window won.
    // Two user turns: the compactor keeps the last turn (compact_keep_turns), so one message alone
    // is "nothing to compact".
    let (e, m, id) = setup(1_000, vec![
        vec![ModelEvent::Text("a1".into())],
        vec![ModelEvent::Text("sum".into())],
        vec![ModelEvent::Text("a2".into())],
    ]);
    e.handle("session/send", json!({"sessionId": id, "text": "u1"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "x".repeat(3600)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 3, "turn 1, then the compaction summary, then turn 2: {reqs:?}");
    assert!(reqs[1].messages.last().unwrap().text().starts_with("CRITICAL: Respond with TEXT ONLY."), "second request is the compaction summary: {:?}", reqs[1].messages.last());
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    assert_eq!(r["contextWindow"], json!(1_000), "{r}");
    assert!(r["compactAtTokens"].as_u64().unwrap() < 166_000, "{r}");
}

#[test]
fn larger_live_window_does_not_compact_early() {
    // ~200k estimated tokens: at the build-time 200k window this crosses the pinned 166_000
    // threshold and compacts; at the live 1M window it must not.
    let (e, m, id) = setup(1_000_000, vec![vec![ModelEvent::Text("a1".into())], vec![ModelEvent::Text("a2".into())]]);
    e.handle("session/send", json!({"sessionId": id, "text": "u1"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    e.handle("session/send", json!({"sessionId": id, "text": "x".repeat(600_000)})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let reqs = m.requests.lock().unwrap();
    assert_eq!(reqs.len(), 2, "no summary request: the live 1M window is nowhere near full: {reqs:?}");
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    assert_eq!(r["contextWindow"], json!(1_000_000), "{r}");
    assert!(r["estimatedTokens"].as_u64().unwrap() >= 166_000, "the estimate itself clears the old 200k threshold: {r}");
    assert!(r["compactAtTokens"].as_u64().unwrap() > 166_000, "threshold is the live window's, not 166_000: {r}");
}
