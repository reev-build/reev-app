//! o125: the engine publishes usage.contextWindow with the per-step usage event - provider-truth
//! used tokens (input + cache_read + cache_creation, what the provider billed as the request's
//! context) and the live per-model context window, which must follow a mid-session model switch
//! rather than keep the build-time window.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// ScriptedModel plus a per-model context window, like the device client stack resolves live.
struct Windowed {
    inner: ScriptedModel,
}
impl Windowed {
    fn new(steps: Vec<Vec<ModelEvent>>) -> Arc<Self> {
        Arc::new(Self { inner: ScriptedModel::new(steps) })
    }
}
impl ModelClient for Windowed {
    fn stream(&self, req: &ModelRequest, cancel: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.inner.stream(req, cancel, emit)
    }
    fn context_window(&self, model: Option<&str>, _sel: Option<&Value>) -> Option<u64> {
        match model {
            Some("m-big") => Some(200_000),
            Some("m-small") => Some(8_000),
            _ => None,
        }
    }
}

fn usage_step(in_tok: u64, cache_read: u64, cache_create: u64) -> Vec<ModelEvent> {
    vec![
        ModelEvent::Usage(Usage { input_tokens: in_tok, output_tokens: 7, cache_read_tokens: cache_read, reasoning_tokens: 0, cache_creation: cache_create }),
        ModelEvent::Text("done".into()),
    ]
}
fn mk(steps: Vec<Vec<ModelEvent>>, model: &str) -> Engine {
    let m = Windowed::new(steps);
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    c.default_model = Some(model.into());
    Engine::new(c)
}
fn session(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
}
fn usage_events(e: &Engine, id: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == "usage").map(|x| x["data"].clone()).collect()
}
fn send(e: &Engine, id: &str, text: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": text})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(5)));
}

#[test]
fn turn_publishes_provider_truth_used_tokens_and_resolved_window() {
    let e = mk(vec![usage_step(5000, 2000, 500)], "m-big");
    let id = session(&e);
    send(&e, &id, "go");
    let u = usage_events(&e, &id);
    assert!(!u.is_empty(), "one usage event per provider usage report");
    let cw = &u.last().unwrap()["contextWindow"];
    assert_eq!(cw["usedTokens"], 7500, "input + cache_read + cache_creation");
    assert_eq!(cw["maxTokens"], 200_000, "the current model's resolved window");
    assert_eq!(u.last().unwrap()["cumulative"]["inputTokens"], 5000);
}

#[test]
fn model_switch_changes_the_reported_window() {
    let e = mk(vec![usage_step(5000, 2000, 500), usage_step(900, 0, 0)], "m-big");
    let id = session(&e);
    send(&e, &id, "one");
    assert_eq!(usage_events(&e, &id).last().unwrap()["contextWindow"]["maxTokens"], 200_000);
    e.handle("session/setModel", json!({"sessionId": id, "model": "m-small"})).unwrap();
    send(&e, &id, "two");
    let u = usage_events(&e, &id);
    let cw = &u.last().unwrap()["contextWindow"];
    assert_eq!(cw["maxTokens"], 8_000, "the window follows the new model, not the build-time one");
    assert_eq!(cw["usedTokens"], 900);
}
