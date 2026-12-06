//! Router observe + advisory tiers: records per turn, escalation, user signal, stats, no behaviour change when off.
use reev_agent_core::traits::{ModelClient, ModelError, ModelEvent, ModelRequest, StopReason};
use reev_agent_core::types::{Cancel, Message, Part, ToolCall, ToolSpec};
use reev_agent_models::route_observe::{advise_tier, ObservingModelClient, RouteObserver, Tier, TierConfig};
use reev_agent_models::routing::{RoutePolicy, RoutingModelClient};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

struct Fake { seen: Mutex<Vec<Option<String>>>, bad_args: bool }
impl ModelClient for Fake {
    fn stream_timeout_ms(&self) -> Option<u64> { None }
    fn stream(&self, req: &ModelRequest, _c: &Cancel, emit: &mut dyn FnMut(ModelEvent)) -> Result<StopReason, ModelError> {
        self.seen.lock().unwrap().push(req.model.clone());
        if self.bad_args { emit(ModelEvent::ToolCall(ToolCall { id: "c".into(), name: "read".into(), input: json!({"_arguments_error": "cut"}) })); }
        emit(ModelEvent::Text("ok".into()));
        emit(ModelEvent::Usage(reev_agent_core::types::Usage { input_tokens: 100, output_tokens: 10, cache_read_tokens: 0, reasoning_tokens: 0, cache_creation: 0 }));
        Ok(StopReason::EndTurn)
    }
}
fn tools() -> Vec<ToolSpec> { vec![ToolSpec { name: "read".into(), description: "d".into(), input_schema: json!({"type":"object"}) }] }
fn req(msgs: Vec<Message>) -> ModelRequest { ModelRequest { session_id: None, model: None, model_selection: None, thought_level: None, system: None, messages: msgs.into(), tools: tools() } }
fn user(text: &str) -> Message { Message::user(text, None) }
fn setup(bad: bool) -> (Arc<Fake>, Arc<RoutingModelClient>, ObservingModelClient, Arc<RouteObserver>) {
    let fake = Arc::new(Fake { seen: Default::default(), bad_args: bad });
    let mut p = RoutePolicy::default(); p.cheap_model = Some("p/small".into()); p.hard_model = Some("p/big".into());
    let routing = Arc::new(RoutingModelClient::new(fake.clone(), p));
    let obs = Arc::new(RouteObserver::new());
    let oc = ObservingModelClient::new(routing.clone(), Some(routing.clone()), obs.clone());
    (fake, routing, oc, obs)
}

#[test]
fn off_by_default_records_nothing_and_changes_nothing() {
    let (fake, _r, oc, obs) = setup(false);
    oc.stream(&req(vec![user("hi")]), &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
    obs.flush();
    assert!(obs.records().is_empty());
    assert_eq!(fake.seen.lock().unwrap()[0].as_deref(), Some("p/small"));
}

#[test]
fn records_one_outcome_per_turn_with_advice_next_to_actual_and_user_signal() {
    let (_f, _r, oc, obs) = setup(false);
    obs.set_enabled(true);
    let c = Arc::new(AtomicBool::new(false));
    // turn 1: short, cheap, fine
    let u1 = user("hi"); let id1 = u1.id.clone();
    oc.stream(&req(vec![u1.clone()]), &c, &mut |_| {}).unwrap();
    // turn 2: hard keyword + a big refactor: routed hard (T1 actual), advisory says T2
    let u2 = user("please refactor the architecture of the sync layer");
    oc.stream(&req(vec![u1, u2]), &c, &mut |_| {}).unwrap();
    obs.flush();
    let recs = obs.records();
    assert_eq!(recs.len(), 2);
    assert_eq!((recs[0].route.as_str(), recs[0].advised_tier, recs[0].actual_tier, recs[0].outcome), ("cheap", Tier::T0, Some(Tier::T0), "ok"));
    assert_eq!((recs[1].route.as_str(), recs[1].advised_tier, recs[1].actual_tier), ("hard", Tier::T2, Some(Tier::T1)));
    assert_eq!((recs[0].input_tokens, recs[0].output_tokens, recs[0].steps), (100, 10, 1));
    // the "retry with stronger model" button
    let r = obs.call("provider.routeOutcome.mark", &json!({"turnId": id1, "event": "retry_stronger"})).unwrap();
    assert_eq!(r["outcome"], "struggled");
    assert!(obs.call("provider.routeOutcome.mark", &json!({"turnId": id1, "event": "bogus"})).is_err());
    let s = obs.call("provider.routeStats", &json!({})).unwrap();
    assert_eq!(s["turns"], 2);
    assert_eq!(s["advisory"]["compared"], 2);
    assert_eq!(s["advisory"]["disagree"], 1);
    let small = s["models"].as_array().unwrap().iter().find(|m| m["model"] == "p/small").unwrap();
    assert_eq!((small["struggled"].as_u64(), small["retryStrongerPresses"].as_u64()), (Some(1), Some(1)));
    assert!(!s.to_string().contains("sync layer"), "no message content stored");
}

#[test]
fn tool_errors_schema_invalid_and_escalation_make_a_turn_struggled() {
    let (_f, _r, oc, obs) = setup(true);
    obs.set_enabled(true);
    let c = Arc::new(AtomicBool::new(false));
    let u = user("hi");
    let failing = Message { parts: vec![Part::ToolResult { id: "c".into(), name: "read".into(), output: "boom".into(), is_error: true }], ..Message::user("", None) };
    oc.stream(&req(vec![u.clone()]), &c, &mut |_| {}).unwrap(); // cheap
    oc.stream(&req(vec![u, failing]), &c, &mut |_| {}).unwrap(); // failed tool on cheap -> escalates to hard in the router
    obs.flush();
    let r = &obs.records()[0];
    assert!(r.escalated && r.schema_invalid == 2 && r.tool_errors == 1 && r.steps == 2);
    assert_eq!(r.outcome, "struggled");
}

#[test]
fn recent_struggles_bump_the_advice_and_tiers_map_models() {
    let p = RoutePolicy::default();
    let r = req(vec![user("hi")]);
    assert_eq!(advise_tier(&p, &r, 0), Tier::T0);
    assert_eq!(advise_tier(&p, &r, 2), Tier::T1);
    let mut t = TierConfig::default();
    t.tiers[2] = vec!["p/strong".into()];
    assert_eq!(t.tier_of_model("p/strong"), Some(Tier::T2));
    assert_eq!(t.tier_of_model("x"), None);
}

#[test]
fn outcomes_persist_to_sqlite() {
    let (_f, _r, oc, obs) = setup(false);
    let path = std::env::temp_dir().join(format!("ro-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    obs.open_store(path.to_str().unwrap()).unwrap();
    obs.set_enabled(true);
    oc.stream(&req(vec![user("hi")]), &Arc::new(AtomicBool::new(false)), &mut |_| {}).unwrap();
    obs.flush();
    let c = rusqlite::Connection::open(&path).unwrap();
    let n: i64 = c.query_row("SELECT count(*) FROM route_outcomes", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
    let _ = std::fs::remove_file(path);
}
