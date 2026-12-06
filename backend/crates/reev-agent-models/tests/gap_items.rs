use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message, Part, Role, ToolSpec, Usage};
use reev_agent_models::routing::*;
use reev_agent_models::telemetry::*;
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

/// Simulates a provider prompt cache: tokens of the longest previously seen prefix are cache reads.
struct CacheSim { seen: Mutex<Vec<Vec<String>>>, models: Mutex<Vec<Option<String>>>, fail_model: Option<String> }
impl CacheSim { fn new() -> Self { Self { seen: Default::default(), models: Default::default(), fail_model: None } } }
impl ModelClient for CacheSim {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.models.lock().unwrap().push(req.model.clone());
        if self.fail_model.is_some() && req.model == self.fail_model {
            return Err(ModelError { kind: "config".into(), message: "unknown model".into(), retryable: false });
        }
        let mut keys = vec![format!("sys:{:?}:{}", req.system, req.tools.len())];
        keys.extend(req.messages.iter().map(|m| serde_json::to_string(m).unwrap()));
        let mut seen = self.seen.lock().unwrap();
        let best = seen.iter().map(|p| p.iter().zip(&keys).take_while(|(a, b)| a == b).count()).max().unwrap_or(0);
        seen.push(keys.clone());
        emit(ModelEvent::Reasoning("thinking about it carefully".into()));
        emit(ModelEvent::Text("ok".into()));
        emit(ModelEvent::Usage(Usage { input_tokens: ((keys.len() - best) * 100) as u64, output_tokens: 10, cache_read_tokens: (best * 100) as u64, reasoning_tokens: 0, cache_creation: 0 }));
        Ok(StopReason::EndTurn)
    }
}
fn cancel() -> Cancel { Arc::new(AtomicBool::new(false)) }
fn tool(n: &str) -> ToolSpec { ToolSpec { name: n.into(), description: "d".into(), input_schema: json!({"type":"object"}) } }
fn asst(t: &str) -> Message { let mut m = Message::user("", None); m.role = Role::Assistant; m.parts = vec![Part::Text { text: t.into() }]; m }
fn req(msgs: Vec<Message>) -> ModelRequest { ModelRequest { session_id: None, model: Some("p/m".into()), model_selection: None, thought_level: None, system: Some("sys".into()), messages: msgs.into(), tools: vec![tool("a")] } }

#[test]
fn metering_reports_cache_hits_ttft_reasoning_and_prefix_breaks() {
    let sim = Arc::new(CacheSim::new());
    let m = MeteredClient::new(sim);
    let u1 = Message::user("hello", None);
    let a1 = asst("hi");
    let u2 = Message::user("next", None);
    let mut conv = vec![u1.clone()];
    let mut usage_seen = vec![];
    for step in 0..4 {
        m.stream(&req(conv.clone()), &cancel(), &mut |e| if let ModelEvent::Usage(u) = e { usage_seen.push(u) }).unwrap();
        conv.push(if step % 2 == 0 { a1.clone() } else { u2.clone() });
        let _ = &a1;
    }
    let turns = m.turns();
    assert_eq!(turns.len(), 4);
    assert!(turns[0].prefix.cold && turns[0].cache_hit_ratio == 0.0);
    assert!(turns[1].prefix.stable && turns[1].cache_hit_ratio > 0.4);
    assert!(turns[3].cache_hit_ratio > 0.7, "{}", turns[3].cache_hit_ratio);
    assert!(turns[1].ttft_ms.is_some());
    assert!(turns[1].reasoning_estimated && turns[1].reasoning_tokens > 0);
    assert!(usage_seen[1].reasoning_tokens > 0, "estimate forwarded to the engine");
    let s = m.summary();
    assert_eq!((s.turns, s.warm_turns, s.prefix_breaks), (4, 3, 0));
    assert!(s.warm_hit_ratio > 0.6);

    // editing an old message breaks the prefix and is reported with the first differing index
    let mut edited = conv.clone();
    edited[1] = asst("a different answer");
    m.stream(&req(edited), &cancel(), &mut |_| {}).unwrap();
    let t = m.turns().pop().unwrap();
    assert!(!t.prefix.stable && t.prefix.first_diff == Some(1), "{:?}", t.prefix);
    assert_eq!(m.summary().prefix_breaks, 1);
    // changing the system prompt is a head change
    let mut r = req(edited_with(&conv));
    r.system = Some("other".into());
    m.stream(&r, &cancel(), &mut |_| {}).unwrap();
    assert!(m.turns().pop().unwrap().prefix.head_changed);
}
fn edited_with(c: &[Message]) -> Vec<Message> { c.to_vec() }

#[test]
fn routing_is_sticky_per_user_turn_and_escalates_on_error() {
    let sim = Arc::new(CacheSim::new());
    let pol = RoutePolicy { cheap_model: Some("p/cheap".into()), hard_model: Some("p/hard".into()), ..Default::default() };
    let r = RoutingModelClient::new(sim.clone(), pol.clone());
    let simple = Message::user("what is in README?", None);
    assert_eq!(pol.classify(&req(vec![simple.clone()])), Route::Cheap);
    assert_eq!(pol.classify(&req(vec![Message::user("refactor the auth module to remove the global state", None)])), Route::Hard);
    assert_eq!(pol.classify(&req(vec![Message::user(&"x".repeat(3000), None)])), Route::Hard);
    let mut utility = req(vec![simple.clone()]);
    utility.tools.clear();
    assert_eq!(pol.classify(&utility), Route::Cheap);
    // same user turn, several tool-loop steps: same route every time
    let mut tr = Message::user("", None);
    tr.role = Role::Tool;
    tr.parts = vec![Part::ToolResult { id: "1".into(), name: "Read".into(), output: "ok".into(), is_error: false }];
    let mut conv = vec![simple.clone(), asst("reading"), tr.clone()];
    for _ in 0..3 { r.stream(&req(conv.clone()), &cancel(), &mut |_| {}).unwrap(); conv.push(asst("more")); conv.push(tr.clone()); }
    assert!(sim.models.lock().unwrap().iter().all(|m| m.as_deref() == Some("p/cheap")));
    // a failed tool result escalates to hard
    let mut bad = tr.clone();
    bad.parts = vec![Part::ToolResult { id: "2".into(), name: "Bash".into(), output: "boom".into(), is_error: true }];
    conv.push(bad);
    r.stream(&req(conv), &cancel(), &mut |_| {}).unwrap();
    assert_eq!(sim.models.lock().unwrap().last().unwrap().as_deref(), Some("p/hard"));
    assert_eq!(r.last_route(), Some(Route::Hard));
}

#[test]
fn routing_fails_over_to_hard_when_cheap_model_is_unusable() {
    let mut sim = CacheSim::new();
    sim.fail_model = Some("p/cheap".into());
    let sim = Arc::new(sim);
    let r = RoutingModelClient::new(sim.clone(), RoutePolicy { cheap_model: Some("p/cheap".into()), hard_model: Some("p/hard".into()), ..Default::default() });
    let mut events = 0;
    r.stream(&req(vec![Message::user("list files", None)]), &cancel(), &mut |_| events += 1).unwrap();
    assert!(events > 0);
    let ms = sim.models.lock().unwrap().clone();
    assert_eq!(ms, vec![Some("p/cheap".to_string()), Some("p/hard".to_string())]);
    // without a cheap model configured the request passes through untouched
    let sim2 = Arc::new(CacheSim::new());
    let r2 = RoutingModelClient::new(sim2.clone(), RoutePolicy::default());
    r2.stream(&req(vec![Message::user("hi", None)]), &cancel(), &mut |_| {}).unwrap();
    assert_eq!(sim2.models.lock().unwrap()[0].as_deref(), Some("p/m"));
}

// ---- zcode gap list: warming, hit-rate surface, thread-only overrides ----
mod zgap {
    use reev_agent_core::traits::{ModelClient, ModelEvent, ModelError, ModelRequest, StopReason};
    use reev_agent_core::types::{Cancel, Message, Usage};
    use reev_agent_models::overrides::{OverrideClient, ThreadOverride};
    use reev_agent_models::telemetry::{summarize, MeteredClient};
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    struct Rec(Mutex<Vec<ModelRequest>>);
    impl ModelClient for Rec {
        fn stream_timeout_ms(&self) -> Option<u64> { None }
        fn stream(&self, r: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
            self.0.lock().unwrap().push(r.clone());
            emit(ModelEvent::Usage(Usage { input_tokens: 10, output_tokens: 1, cache_read_tokens: 90, ..Default::default() }));
            Ok(StopReason::EndTurn)
        }
    }
    fn req() -> ModelRequest { ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"p","modelId":"m","options":{}})), thought_level: None, system: Some("s".into()), messages: vec![Message::user("hi", None)].into(), tools: vec![] } }

    #[test]
    fn thread_override_applies_only_to_its_thread() {
        let rec = Arc::new(Rec(Mutex::new(vec![])));
        let oc = OverrideClient::new(rec.clone());
        let r = req();
        let other = { let mut o = req(); o.messages = vec![Message::user("other", None)].into(); o };
        oc.set(&OverrideClient::key(&r), ThreadOverride { model_selection: Some(json!({"providerId":"p2","modelId":"big"})), effort: Some("max".into()) });
        let c: Cancel = Arc::new(Default::default());
        oc.stream(&r, &c, &mut |_| {}).unwrap();
        oc.stream(&other, &c, &mut |_| {}).unwrap();
        let seen = rec.0.lock().unwrap();
        assert_eq!(seen[0].model_selection.as_ref().unwrap()["modelId"], "big");
        assert_eq!(seen[0].model_selection.as_ref().unwrap()["options"]["reasoningLevel"], "max");
        assert_eq!(seen[0].thought_level.as_deref(), Some("max"));
        assert_eq!(seen[1].model_selection.as_ref().unwrap()["modelId"], "m");
        oc.clear(&OverrideClient::key(&r));
        assert!(oc.get(&OverrideClient::key(&r)).is_none());
    }

    #[test]
    fn hit_rate_latest_and_weighted() {
        let rec = Arc::new(Rec(Mutex::new(vec![])));
        let m = MeteredClient::new(rec);
        let c: Cancel = Arc::new(Default::default());
        for _ in 0..3 { m.stream(&req(), &c, &mut |_| {}).unwrap(); }
        let s = summarize(&m.turns());
        assert!((s.latest_hit_rate.unwrap() - 0.9).abs() < 1e-9);
        assert!((s.weighted_hit_rate - 0.9).abs() < 1e-9);
    }
}

mod mock_provider {
    use reev_agent_core::traits::{ModelClient, ModelEvent, ModelRequest, StopReason};
    use reev_agent_core::types::{Cancel, Message, Part, Role};
    use reev_agent_models::core_adapter::CoreModelClient;
    use reev_agent_models::directory::ProviderDirectory;
    use reev_agent_models::mock::*;
    use reev_agent_models::transport::UreqTransport;
    use serde_json::json;
    use std::sync::Arc;

    fn cancel() -> Cancel { Arc::new(std::sync::atomic::AtomicBool::new(false)) }
    fn req(model: &str, msgs: Vec<Message>) -> ModelRequest {
        ModelRequest { session_id: None, model: None, model_selection: Some(json!({"providerId":"mock","modelId":model})), thought_level: None, system: None, messages: msgs.into(), tools: vec![] }
    }
    fn tool_result(id: &str) -> Message {
        let mut m = Message::user("", None); m.role = Role::Tool; m.parts = vec![Part::ToolResult { id: id.into(), name: "x".into(), output: "ok".into(), is_error: false }]; m
    }
    fn run(c: &dyn ModelClient, r: &ModelRequest) -> (Vec<ModelEvent>, Result<StopReason, reev_agent_core::traits::ModelError>) {
        let mut evs = vec![];
        let res = c.stream(r, &cancel(), &mut |e| evs.push(e));
        (evs, res)
    }
    fn text(evs: &[ModelEvent]) -> String { evs.iter().filter_map(|e| if let ModelEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect() }
    fn calls(evs: &[ModelEvent]) -> Vec<(String, serde_json::Value)> { evs.iter().filter_map(|e| if let ModelEvent::ToolCall(c) = e { Some((c.name.clone(), c.input.clone())) } else { None }).collect() }

    #[test]
    fn registered_in_the_registry_and_routes_without_network() {
        let dir = Arc::new(ProviderDirectory::fixed(vec![provider_rule()], None));
        let cm = CoreModelClient::new(dir.clone(), None, Arc::new(UreqTransport::new()));
        cm.set_mock_root("/demo");
        let cat = cm.catalog();
        for s in SCRIPTS { assert!(cat.iter().any(|m| m["modelId"] == s || m.to_string().contains(s)), "{s} missing in catalog"); }
        let (evs, r) = run(&cm, &req("hello-stream", vec![Message::user("hi", None)]));
        assert_eq!(r.unwrap(), StopReason::EndTurn);
        assert!(text(&evs).contains("REEV"));
        // the shipped built-in list carries it too
    }

    #[test]
    fn scripts_follow_the_engine_loop() {
        let c = MockModelClient::fast("/demo");
        let u = Message::user("go", None);
        // edit-file-with-diff: Read -> Edit -> text
        let (e0, r0) = run(&c, &req("edit-file-with-diff", vec![u.clone()]));
        assert_eq!(r0.unwrap(), StopReason::ToolUse);
        assert_eq!(calls(&e0)[0].0, "Read");
        assert_eq!(calls(&e0)[0].1["file_path"], "/demo/hello.py");
        let (e1, _) = run(&c, &req("edit-file-with-diff", vec![u.clone(), tool_result("a")]));
        assert_eq!(calls(&e1)[0].0, "Edit");
        let (e2, r2) = run(&c, &req("edit-file-with-diff", vec![u.clone(), tool_result("a"), tool_result("b")]));
        assert_eq!(r2.unwrap(), StopReason::EndTurn);
        assert!(text(&e2).contains("hello.py"));
        // fan-out: 3 parallel Task calls
        let (f, _) = run(&c, &req("subagent-fan-out", vec![u.clone()]));
        assert_eq!(calls(&f).iter().filter(|c| c.0 == "Task").count(), 3);
        // permission + long terminal use Bash
        assert_eq!(calls(&run(&c, &req("permission-prompt", vec![u.clone()])).0)[0].0, "Bash");
        assert!(calls(&run(&c, &req("long-terminal-command", vec![u.clone()])).0)[0].1["command"].as_str().unwrap().contains("seq 1 20"));
        // 429-then-retry recovers and says so
        let (rt, rr) = run(&c, &req("429-then-retry", vec![u.clone()]));
        assert_eq!(rr.unwrap(), StopReason::EndTurn);
        assert!(rt.iter().any(|e| matches!(e, ModelEvent::Reasoning(t) if t.contains("429"))));
        // context-overflow fails until a compaction summary is present
        let (_, ro) = run(&c, &req("context-overflow", vec![u.clone()]));
        assert_eq!(ro.unwrap_err().kind, "context_overflow");
        let mut summary = Message::user("summary", None); summary.kind = Some("compactSummary".into());
        let (_, ok) = run(&c, &req("context-overflow", vec![summary, u.clone()]));
        assert_eq!(ok.unwrap(), StopReason::EndTurn);
        // unknown script is a config error; a new user message resets the step
        assert_eq!(run(&c, &req("nope", vec![u.clone()])).1.unwrap_err().kind, "config");
        let second = vec![u.clone(), tool_result("a"), Message::user("again", None)];
        assert_eq!(calls(&run(&c, &req("permission-prompt", second)).0).len(), 1);
    }

    #[test]
    fn shipped_builtin_registry_contains_mock() {
        let d = std::env::temp_dir().join(format!("reev-mock-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let dir = ProviderDirectory::from_file(d.join("providers.json"));
        assert!(dir.find_raw("mock").is_some());
    }

    #[test]
    fn cancel_stops_streaming() {
        let c = MockModelClient::fast("/demo");
        let cn = cancel();
        cn.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(c.stream(&req("hello-stream", vec![Message::user("x", None)]), &cn, &mut |_| {}).unwrap(), StopReason::Cancelled);
    }
}
