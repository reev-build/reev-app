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
    fn stream_timeout_ms(&self) -> Option<u64> { None }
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

/// The context-menu contract: usage.breakdown in fixed source order (zero/unknown sources
/// omitted) and usage.cache.hitRate, both riding the same per-step usage event.
const BREAKDOWN_SOURCE_ORDER: [&str; 7] = [
    "messages", "system_prompt", "meta_user_context", "skills", "tool_prompt",
    "system_tool_schemas", "mcp_tool_schemas",
];

fn mk_with_prompt(steps: Vec<Vec<ModelEvent>>, model: &str, tools: Arc<dyn ToolRuntime>) -> Engine {
    let m = Windowed::new(steps);
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m, tools);
    c.default_model = Some(model.into());
    c.system_prompt = Some("sys prompt".into());
    Engine::new(c)
}

fn breakdown_of(u: &Value) -> &Vec<Value> {
    u["breakdown"].as_array().expect("breakdown array")
}

#[test]
fn usage_event_carries_breakdown_in_fixed_order_and_hit_rate() {
    let e = mk_with_prompt(vec![usage_step(5000, 2000, 500)], "m-big", Arc::new(FakeTools));
    let id = session(&e);
    // long enough to clear per-message flooring in the token estimate
    send(&e, &id, &"review this diff and tell me what breaks".repeat(6));
    let u = usage_events(&e, &id);
    let last = u.last().unwrap();
    let b = breakdown_of(last);
    // at least messages and system_prompt, both non-zero
    let find = |s: &str| b.iter().find(|x| x["source"] == s).and_then(|x| x["tokens"].as_u64());
    assert!(find("messages").unwrap_or(0) > 0, "{b:?}");
    assert!(find("system_prompt").unwrap_or(0) > 0, "{b:?}");
    assert!(find("system_tool_schemas").unwrap_or(0) > 0, "{b:?}");
    // every row has tokens > 0 (no zero rows) and sources follow the fixed order
    assert!(b.iter().all(|x| x["tokens"].as_u64().unwrap_or(0) > 0), "{b:?}");
    let idx: Vec<usize> = b
        .iter()
        .map(|x| BREAKDOWN_SOURCE_ORDER.iter().position(|s| *s == x["source"].as_str().unwrap()).expect("known source"))
        .collect();
    assert!(idx.windows(2).all(|w| w[0] < w[1]), "fixed order, not sorted by size: {b:?}");
    // the parts never exceed what the provider billed for the request (double-count guard)
    let sum: u64 = b.iter().map(|x| x["tokens"].as_u64().unwrap()).sum();
    let used = last["contextWindow"]["usedTokens"].as_u64().unwrap();
    assert!(sum <= used, "sum {sum} must be at or under usedTokens {used}: {b:?}");
    // session-aggregate cache hit rate: cache_read / (input + cache_read)
    let hit = last["cache"]["hitRate"].as_f64().expect("hitRate present");
    assert!((hit - 2000.0 / 7000.0).abs() < 1e-9, "{hit}");
}

#[test]
fn mcp_tools_land_in_their_own_source() {
    struct McpTools;
    impl ToolRuntime for McpTools {
        fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
            vec![
                ToolSpec { name: "mcp__srv__search".into(), description: "search".into(), input_schema: json!({"type": "object"}) },
                ToolSpec { name: "echo".into(), description: "echo".into(), input_schema: json!({"type": "object"}) },
            ]
        }
        fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
        fn is_mutating(&self, _c: &ToolCall) -> bool { false }
        fn execute(&self, _c: &ToolCall, _ctx: &ToolContext, _cancel: &Cancel) -> ToolOutput {
            ToolOutput { content: "ok".into(), is_error: false }
        }
    }
    let e = mk_with_prompt(vec![usage_step(5000, 2000, 500)], "m-big", Arc::new(McpTools));
    let id = session(&e);
    send(&e, &id, "go");
    let u = usage_events(&e, &id);
    let b = breakdown_of(u.last().unwrap());
    let find = |s: &str| b.iter().find(|x| x["source"] == s).and_then(|x| x["tokens"].as_u64());
    assert!(find("mcp_tool_schemas").unwrap_or(0) > 0, "{b:?}");
    assert!(find("system_tool_schemas").unwrap_or(0) > 0, "{b:?}");
}

#[test]
fn no_usage_report_means_no_breakdown_at_all() {
    // a turn whose provider reported no usage (and a session before its first response)
    // publishes no usage event, so no breakdown key ever reaches the shell
    let e = mk_with_prompt(vec![vec![ModelEvent::Text("hi".into())]], "m-big", Arc::new(FakeTools));
    let id = session(&e);
    assert!(usage_events(&e, &id).is_empty(), "nothing before the first response");
    send(&e, &id, "go");
    assert!(usage_events(&e, &id).is_empty(), "no usage report, no breakdown");
}
