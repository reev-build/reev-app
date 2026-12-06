use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

/// Streams one chunk, then reports the stop reason the provider gave.
struct Capped(StopReason);
impl ModelClient for Capped {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        e(ModelEvent::Text("partial".into()));
        Ok(self.0)
    }
    /// What the model would accept, as the real client resolves it from the catalog.
    fn output_limit(&self, _m: Option<&str>, _s: Option<&serde_json::Value>) -> Option<u64> { Some(8192) }
}

fn run(stop: StopReason) -> serde_json::Value {
    let d = tempfile::tempdir().unwrap();
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), Arc::new(Capped(stop)), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let evs = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    let arr = evs["events"].as_array().unwrap().clone();
    // the step's own session.updated is the one carrying the stop reason
    let step = arr.iter().find(|x| x["payload"].get("stopReason").is_some()).unwrap_or_else(|| panic!("no session.updated with a stopReason: {evs}")).clone();
    step
}

/// A step the provider cut off, or one it refused, is not a clean `stop`: the wire carries what really
/// happened so the client can say so instead of closing the turn as a finished answer.
#[test]
fn a_cut_off_step_carries_its_own_stop_reason() {
    assert_eq!(run(StopReason::MaxTokens)["payload"]["stopReason"], json!("maxTokens"));
    assert_eq!(run(StopReason::Refusal)["payload"]["stopReason"], json!("refusal"));
    // and a normal end still says stop
    assert_eq!(run(StopReason::EndTurn)["payload"]["stopReason"], json!("stop"));
}

/// The turn ends with a notice the app renders: a session.updated carrying a banner, which is the only
/// signal that reaches the user (the failed-turn banner needs phase "error", and this turn did not fail).
fn notice(stop: StopReason) -> Option<serde_json::Value> {
    let d = tempfile::tempdir().unwrap();
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), Arc::new(Capped(stop)), Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let evs = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    evs["events"].as_array().unwrap().iter().find(|x| x["payload"]["kind"] == "turn_notice").cloned()
}

#[test]
fn a_cut_off_or_refused_turn_ends_with_a_banner_the_app_renders() {
    let cut = notice(StopReason::MaxTokens).expect("a maxTokens turn ends with a turn_notice");
    let b = &cut["payload"]["detail"]["banner"];
    assert_eq!(b["code"], json!("max_tokens"));
    assert_eq!(b["level"], json!("warning"));
    assert_eq!(b["dismissible"], json!(true));
    assert!(b["text"]["ar"].as_str().unwrap().contains("اتقطع"), "{b}");
    assert!(b["text"]["en"].as_str().unwrap().contains("output limit"), "{b}");
    assert_eq!(cut["payload"]["detail"]["stopReason"], json!("maxTokens"));
    // the limit the model accepts, so the banner can say what it was cut off at
    assert_eq!(b["params"]["limit"], json!(8192), "{b}");
    assert!(b["text"]["ar"].as_str().unwrap().contains("8192"), "{b}");
    assert!(b["text"]["en"].as_str().unwrap().contains("8192 tokens"), "{b}");

    let refused = notice(StopReason::Refusal).expect("a refusal turn ends with a turn_notice");
    assert_eq!(refused["payload"]["detail"]["banner"]["code"], json!("refusal"));
    assert!(refused["payload"]["detail"]["banner"]["text"]["ar"].as_str().unwrap().contains("وقف الرد"));

    // a turn that simply ended is not noticed at all
    assert!(notice(StopReason::EndTurn).is_none(), "a clean end must not raise a banner");
}

/// The step's session.updated used to carry constants: contextWindow 200_000 and toolCallCount 0, whatever
/// the model's real window was or however many tools the step asked for.
#[test]
fn the_step_payload_carries_the_live_window_and_the_step_tool_count() {
    let d = tempfile::tempdir().unwrap();
    let mut cfg = EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), Arc::new(Capped(StopReason::EndTurn)), Arc::new(FakeTools));
    cfg.context_window = Some(123_456);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)));
    let evs = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 100000})).unwrap();
    let step = evs["events"].as_array().unwrap().iter().find(|x| x["payload"].get("stopReason").is_some()).unwrap().clone();
    assert_eq!(step["payload"]["contextWindow"], json!(123_456), "{step}");
    assert_eq!(step["payload"]["toolCallCount"], json!(0), "{step}");

    // a step that asks for a tool counts it
    let d2 = tempfile::tempdir().unwrap();
    let model = ScriptedModel::new(vec![
        vec![ModelEvent::Text("hi".into()), ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "echo".into(), input: json!({}) })],
        vec![ModelEvent::Text("done".into())],
    ]);
    let e2 = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d2.path()).unwrap()), Arc::new(model), Arc::new(FakeTools)));
    let id2 = e2.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e2.handle("session/send", json!({"sessionId": id2, "text": "hi"})).unwrap();
    assert!(e2.wait_idle(&id2, Duration::from_secs(10)));
    let evs2 = e2.handle_wire("session/events", json!({"sessionId": id2, "afterSeq": 0, "limit": 100000})).unwrap();
    let counts: Vec<u64> = evs2["events"].as_array().unwrap().iter().filter(|x| x["payload"].get("toolCallCount").is_some()).map(|x| x["payload"]["toolCallCount"].as_u64().unwrap()).collect();
    assert!(counts.contains(&1), "a step with one tool call must say so: {counts:?}");
}
