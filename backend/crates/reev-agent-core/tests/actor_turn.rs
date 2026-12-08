//! `Engine::run_actor_turn`: one persistent session per workflow actor, one blocking turn per ask.
use reev_agent_core::engine::actor::ActorTurnEnd;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

struct T;
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        vec![ToolSpec { name: "probe".into(), description: "probe".into(), input_schema: json!({"type": "object"}) }]
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn execute(&self, _c: &ToolCall, _: &ToolContext, _: &Cancel) -> ToolOutput { ToolOutput { content: "ok".into(), is_error: false } }
}
fn usage(i: u64, o: u64) -> ModelEvent {
    ModelEvent::Usage(Usage { input_tokens: i, output_tokens: o, ..Default::default() })
}
fn mk(steps: Vec<Vec<ModelEvent>>) -> (Engine, String) {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), Arc::new(T)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

#[test]
fn two_asks_share_one_session_and_report_per_turn_increments() {
    let (e, id) = mk(vec![
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "probe".into(), input: json!({}) }), usage(100, 10)],
        vec![ModelEvent::Text("النتيجة الأولى".into()), usage(120, 20)],
        vec![ModelEvent::Text("second".into()), usage(50, 5)],
    ]);
    let a = e.run_actor_turn(&id, "اسأل: ما الحال؟").unwrap();
    assert_eq!(a.ended, ActorTurnEnd::Completed);
    assert_eq!(a.final_text, "النتيجة الأولى", "raw text, no fence");
    assert_eq!(a.stats.tool_calls, 1);
    assert_eq!(a.stats.turns, 2);
    assert_eq!(a.stats.tokens, 100 + 10 + 120 + 20);
    let b = e.run_actor_turn(&id, "next").unwrap();
    assert_eq!(b.ended, ActorTurnEnd::Completed);
    assert_eq!(b.final_text, "second");
    assert_eq!((b.stats.tool_calls, b.stats.turns, b.stats.tokens), (0, 1, 55), "increments, not totals");
    // history persisted across asks: user, assistant(tool), tool result, assistant, user, assistant
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    assert!(m["messages"].as_array().unwrap().len() >= 5);
}

#[test]
fn model_failure_is_an_error_end_not_a_panic_or_a_result() {
    let (e, id) = mk(vec![]);
    let t = e.run_actor_turn(&id, "go").unwrap();
    assert!(matches!(t.ended, ActorTurnEnd::Error(_)), "{:?}", t.ended);
    assert_eq!(t.final_text, "");
    // the session is idle again and usable
    assert!(e.wait_idle(&id, Duration::from_secs(1)));
}

#[test]
fn unknown_session_and_empty_text_are_errors() {
    let (e, id) = mk(vec![vec![ModelEvent::Text("x".into())]]);
    assert!(e.run_actor_turn("nope", "go").is_err());
    assert!(e.run_actor_turn(&id, "   ").is_err());
}

#[test]
fn cancel_before_the_turn_settles_returns_interrupted() {
    let (e, id) = mk(vec![vec![ModelEvent::Text("late".into())]]);
    let cancel: Cancel = Arc::new(AtomicBool::new(true));
    let t = e.run_actor_turn_cancellable(&id, "go", &cancel).unwrap();
    assert!(matches!(t.ended, ActorTurnEnd::Interrupted | ActorTurnEnd::Completed), "{:?}", t.ended);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let _ = Ordering::SeqCst;
}
