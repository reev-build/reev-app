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
fn breakdown_total_equals_the_trigger_estimate() {
    let (e, _m, id) = setup(vec![vec![ModelEvent::Text("a".repeat(300))], vec![ModelEvent::Text("b".repeat(600))]]);
    let r = e.handle("session/contextBreakdown", json!({"sessionId": id})).unwrap();
    let b = &r["breakdown"];
    let counted = b["summary"].as_u64().unwrap() + b["memoryInstructions"].as_u64().unwrap() + b["messages"].as_u64().unwrap();
    // per-message flooring means the parts can be at most one token per message below the whole
    let est = r["estimatedTokens"].as_u64().unwrap();
    assert!(est >= counted && est - counted <= r["messageCount"].as_u64().unwrap(), "{r}");
    assert!(est >= 300, "{r}");
    assert_eq!(r["compactAtTokens"], 166_000);
    assert!(b["system"].as_u64().unwrap() >= 3);
}
