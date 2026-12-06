//! The incremental model view must equal `model_view(history)` on every request, across appends,
//! multi-step tool turns, compaction and edit/rewind.
use reev_agent_core::engine::model_view;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct M {
    reqs: Mutex<Vec<Vec<Message>>>,
}
impl ModelClient for M {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        let last = req.messages.last().map(|m| m.text()).unwrap_or_default();
        if last.starts_with("Summarize the conversation") {
            emit(ModelEvent::Text("ملخص".into()));
            return Ok(StopReason::EndTurn);
        }
        self.reqs.lock().unwrap().push(req.messages.to_vec());
        let tool_results = req.messages.iter().rev().take_while(|m| m.kind.is_none()).filter(|m| m.role == Role::Tool).count();
        if last.starts_with("tool:") && tool_results < 2 {
            emit(ModelEvent::ToolCall(ToolCall { id: format!("c{}", req.messages.len()), name: "echo".into(), input: json!({"t": 1}) }));
            return Ok(StopReason::ToolUse);
        }
        emit(ModelEvent::Text("تمام ".repeat(15)));
        Ok(StopReason::EndTurn)
    }
}

fn history(e: &Engine, id: &str) -> Vec<Message> {
    let v = e.messages(id, 0, 1_000_000).unwrap();
    serde_json::from_value(v["messages"].clone()).unwrap()
}

#[test]
fn incremental_view_equals_model_view_always() {
    let m = Arc::new(M::default());
    let mut cfg = EngineConfig::new(Arc::new(MemStore::default()), m.clone(), Arc::new(FakeTools));
    cfg.context_window = Some(900);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let mut compactions = 0;
    for i in 0..30 {
        let text = if i % 4 == 0 { format!("tool: {i}") } else { format!("سؤال {i} {}", "كلام ".repeat(25)) };
        let before = m.reqs.lock().unwrap().len();
        e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
        assert!(e.wait_idle(&id, Duration::from_secs(10)));
        let all = history(&e, &id);
        compactions = all.iter().filter(|x| x.kind.as_deref() == Some("compactSummary")).count();
        // the turn's last request saw everything except the final assistant message
        let reqs = m.reqs.lock().unwrap();
        assert!(reqs.len() > before);
        let want = model_view(&all[..all.len() - 1]);
        assert_eq!(reqs.last().unwrap(), &want, "turn {i}");
        if i == 14 {
            drop(reqs);
            // rewrite mid-session: the cache must not serve the old rows
            let first = all.iter().find(|x| x.role == Role::User && x.kind.is_none()).unwrap().id.clone();
            e.handle("session/editUserQuery", json!({"sessionId": id, "target": {"rowId": 1, "entityId": first}, "newText": "معدل"})).ok();
            assert!(e.wait_idle(&id, Duration::from_secs(10)));
            let all = history(&e, &id);
            let reqs = m.reqs.lock().unwrap();
            assert_eq!(reqs.last().unwrap(), &model_view(&all[..all.len() - 1]), "after edit");
        }
    }
    assert!(compactions > 0, "compaction happened");
}
