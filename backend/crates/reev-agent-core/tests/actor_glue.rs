//! Workflow-glue additions (overlay98): `Engine::session_meta`, the per-session system suffix, and
//! permanent provider errors surfaced as `ActorTurnEnd::ProviderStop`.
use reev_agent_core::engine::actor::ActorTurnEnd;
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn session_meta_returns_parent_info() {
    let model = Arc::new(ScriptedModel::new(vec![]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), model, Arc::new(FakeTools)));
    let v = e
        .create_session_ex("/w", Some("gpt-x".into()), Some(json!({"id": "sel"})), Some(json!({"ws": 1})), Some(Mode::Plan), Some("high".into()), None, None, None)
        .unwrap();
    let id = v["sessionId"].as_str().unwrap().to_string();
    let info = e.session_meta(&id).expect("session_meta finds the session");
    assert_eq!(info.session_id, id);
    assert_eq!(info.cwd, "/w");
    assert_eq!(info.model.as_deref(), Some("gpt-x"));
    assert_eq!(info.model_selection, Some(json!({"id": "sel"})));
    assert_eq!(info.workspace, Some(json!({"ws": 1})));
    assert_eq!(info.mode, Mode::Plan);
    assert_eq!(info.thought_level.as_deref(), Some("high"));
    assert_eq!(info.parent_session_id, None);
    assert!(e.session_meta("no-such-session").is_none());
}

#[test]
fn system_suffix_appended_after_base_before_language_rule() {
    let model = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())], vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model.clone(), Arc::new(FakeTools));
    cfg.system_prompt = Some("BASE".into());
    cfg.reply_language_rule = true;
    let e = Engine::new(cfg);
    let v = e.create_session_with_suffix("/w", None, None, None, None, None, None, None, None, Some("PERSONA".into())).unwrap();
    let id = v["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let sys = model.requests.lock().unwrap()[0].system.clone().expect("system prompt is set");
    assert!(sys.starts_with("BASE\n\nPERSONA\n\n"), "suffix follows the base prompt: {sys:?}");
    assert!(sys.ends_with(reev_agent_core::text::REPLY_LANGUAGE_RULE), "language rule stays last: {sys:?}");

    // a session without a suffix keeps the base untouched (prefix stability)
    let v2 = e.create_session_ex("/w", None, None, None, None, None, None, None, None).unwrap();
    let id2 = v2["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id2, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id2, Duration::from_secs(5)));
    let sys2 = model.requests.lock().unwrap()[1].system.clone().expect("system prompt is set");
    assert!(sys2.starts_with("BASE\n\n") && !sys2.contains("PERSONA"), "{sys2:?}");
}

#[test]
fn system_override_replaces_the_base_before_instructions_then_suffix() {
    let model = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("ok".into())]]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model.clone(), Arc::new(FakeTools));
    cfg.system_prompt = Some("BASE".into());
    cfg.project_instructions = Some(Arc::new(|_cwd: &str| "INSTR".to_string()));
    let e = Engine::new(cfg);
    let v = e
        .create_session_with_system("/w", None, None, None, None, None, None, None, None, Some("PERSONA".into()), Some("OVERRIDE".into()))
        .unwrap();
    let id = v["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    let sys = model.requests.lock().unwrap()[0].system.clone().expect("system prompt is set");
    // override -> project instructions -> suffix; the configured base is gone
    assert!(sys.starts_with("OVERRIDE\n\nINSTR"), "override replaces the base, instructions still append: {sys:?}");
    assert!(sys.contains("INSTR\n\nPERSONA"), "the suffix still follows the instructions: {sys:?}");
    assert!(!sys.contains("BASE"), "the configured base prompt must not leak in: {sys:?}");
}

struct FailModel(&'static str, bool);
impl ModelClient for FailModel {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, _r: &ModelRequest, _c: &Cancel, _e: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        Err(ModelError { kind: self.0.into(), message: "provider said no".into(), retryable: self.1 })
    }
}

#[test]
fn permanent_provider_error_maps_to_provider_stop() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(FailModel("auth", false)), Arc::new(FakeTools)));
    let main = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let v = e.create_actor_session("/w", None, None, None, None, None, None, &main, None).unwrap();
    let actor = v["sessionId"].as_str().unwrap().to_string();
    let t = e.run_actor_turn(&actor, "go").unwrap();
    assert_eq!(
        t.ended,
        ActorTurnEnd::ProviderStop { kind: "auth".into(), message: "model error (auth): provider said no".into() },
        "a permanent provider error stops the run instead of failing the ask"
    );
}

#[test]
fn transient_provider_error_stays_an_error() {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(FailModel("network", true)), Arc::new(FakeTools)));
    let main = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let v = e.create_actor_session("/w", None, None, None, None, None, None, &main, None).unwrap();
    let actor = v["sessionId"].as_str().unwrap().to_string();
    let t = e.run_actor_turn(&actor, "go").unwrap();
    assert!(matches!(t.ended, ActorTurnEnd::Error(_)), "a retryable error is not a ProviderStop: {:?}", t.ended);
}
