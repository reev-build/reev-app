//! Hot-loop bench: one turn of 200 steps with 5 tool calls each (1000 tool results).
//! Prints wall time and message count. Bytes/allocation counts need a counting allocator (unsafe, forbidden in
//! this workspace): see tests/perf_alloc_probe.rs.txt, copy it to a scratch crate with unsafe allowed.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Looper;
impl ModelClient for Looper {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let step = req.messages.iter().filter(|m| m.role == Role::Assistant).count();
        if step >= 200 {
            emit(ModelEvent::Text("خلصت".into()));
            return Ok(StopReason::EndTurn);
        }
        for k in 0..5 {
            emit(ModelEvent::ToolCall(ToolCall { id: format!("c{step}_{k}"), name: "echo".into(), input: json!({"text": format!("نص {step} {k} {}", "س".repeat(100))}) }));
        }
        Ok(StopReason::ToolUse)
    }
}

#[test]
fn two_hundred_steps_one_thousand_tool_results() {
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), Arc::new(Looper), Arc::new(FakeTools));
    cfg.max_steps = 400;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let t0 = Instant::now();
    e.handle("session/send", json!({"sessionId": id, "text": "ابدأ"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(100)));
    let dt = t0.elapsed();
    let total = e.handle("session/messages", json!({"sessionId": id, "limit": 1})).unwrap()["total"].as_u64().unwrap();
    eprintln!("PERF steps=200 results=1000 msgs={total} time={dt:?}");
    assert!(total >= 400);
    assert!(dt < Duration::from_secs(30));
}
