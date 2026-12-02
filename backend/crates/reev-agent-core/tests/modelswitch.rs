//! Mid-run model switching: pending switch, response-boundary apply, reconnect reconciliation, subagents.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn tc(id: &str, name: &str) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input: json!({}) })
}
fn txt(t: &str) -> Vec<ModelEvent> {
    vec![ModelEvent::Text(t.into())]
}
fn mk(steps: Vec<Vec<ModelEvent>>, gate: Option<Arc<dyn Fn(Option<&str>, Option<&Value>) -> Result<(), String> + Send + Sync>>, store: Arc<dyn SessionStore>) -> (Engine, Arc<ScriptedModel>) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut c = EngineConfig::new(store, m.clone(), Arc::new(FakeTools));
    c.default_model = Some("m-old".into());
    c.model_gate = gate;
    (Engine::new(c), m)
}
fn session(e: &Engine) -> String {
    e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string()
}
fn kinds(e: &Engine, id: &str) -> Vec<String> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap().to_string()).collect()
}
fn events_of(e: &Engine, id: &str, kind: &str) -> Vec<Value> {
    e.handle("session/events", json!({"sessionId": id})).unwrap()["events"].as_array().unwrap().iter().filter(|x| x["type"] == kind).map(|x| x["data"].clone()).collect()
}
fn wait_for(e: &Engine, id: &str, kind: &str) {
    let t = Instant::now();
    while !kinds(e, id).iter().any(|k| k == kind) {
        assert!(t.elapsed() < Duration::from_secs(5), "timeout waiting for {kind}");
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn start_with_tool(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    wait_for(e, id, "tool.started");
}
fn req_models(m: &ScriptedModel) -> Vec<Option<String>> {
    m.requests.lock().unwrap().iter().map(|r| r.model.clone()).collect()
}
fn set(e: &Engine, id: &str, model: &str, extra: Value) -> Result<Value, RpcError> {
    let mut p = json!({"sessionId": id, "model": model});
    for (k, v) in extra.as_object().unwrap() {
        p[k] = v.clone();
    }
    e.handle("session/setModel", p)
}
fn mem() -> Arc<dyn SessionStore> {
    Arc::new(MemStore::new())
}

#[test]
fn idle_session_switches_immediately() {
    let (e, m) = mk(vec![txt("a")], None, mem());
    let id = session(&e);
    let r = set(&e, &id, "m-new", json!({})).unwrap();
    assert_eq!(r["modelSwitch"]["active"]["model"], "m-new");
    assert!(r["modelSwitch"]["pending"].is_null());
    assert_eq!(events_of(&e, &id, "model.switchApplied")[0]["boundary"], "idle");
    assert!(events_of(&e, &id, "model.switchQueued").is_empty());
    e.handle("session/send", json!({"sessionId": id, "text": "x"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m), [Some("m-new".to_string())]);
}

#[test]
fn switch_during_a_tool_call_applies_at_the_next_step_never_mid_response() {
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], None, mem());
    let id = session(&e);
    start_with_tool(&e, &id);
    let r = set(&e, &id, "m-new", json!({})).unwrap();
    assert_eq!(r["modelSwitch"]["active"]["model"], "m-old", "still the old model while the tool runs");
    assert_eq!(r["modelSwitch"]["pending"]["to"]["model"], "m-new");
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m), [Some("m-old".to_string()), Some("m-new".to_string())]);
    let k = kinds(&e, &id);
    let q = k.iter().position(|x| x == "model.switchQueued").unwrap();
    let a = k.iter().position(|x| x == "model.switchApplied").unwrap();
    assert!(q < a);
    assert_eq!(events_of(&e, &id, "model.switchApplied")[0]["boundary"], "step");
    assert_eq!(events_of(&e, &id, "model.switchApplied")[0]["cacheReset"], true);
    let st = e.handle("session/modelState", json!({"sessionId": id})).unwrap();
    assert!(st["pending"].is_null());
    assert_eq!(st["active"]["model"], "m-new");
}

#[test]
fn double_switch_last_wins_and_supersede_is_reported() {
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], None, mem());
    let id = session(&e);
    start_with_tool(&e, &id);
    set(&e, &id, "m-a", json!({})).unwrap();
    set(&e, &id, "m-b", json!({})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m)[1], Some("m-b".to_string()));
    assert_eq!(events_of(&e, &id, "model.switchSuperseded").len(), 1);
    assert_eq!(events_of(&e, &id, "model.switchApplied").len(), 1);
}

#[test]
fn switching_back_to_the_active_model_cancels_the_pending_one() {
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], None, mem());
    let id = session(&e);
    start_with_tool(&e, &id);
    set(&e, &id, "m-a", json!({})).unwrap();
    let r = set(&e, &id, "m-old", json!({})).unwrap();
    assert!(r["modelSwitch"]["pending"].is_null());
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m), [Some("m-old".to_string()), Some("m-old".to_string())]);
    assert_eq!(events_of(&e, &id, "model.switchCancelled")[0]["reason"], "reverted");
}

#[test]
fn cancel_rpc_drops_the_pending_switch() {
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], None, mem());
    let id = session(&e);
    start_with_tool(&e, &id);
    let sw = set(&e, &id, "m-a", json!({})).unwrap()["modelSwitch"]["pending"]["switchId"].as_str().unwrap().to_string();
    let r = e.handle("session/cancelModelSwitch", json!({"sessionId": id, "switchId": "other"})).unwrap();
    assert!(!r["pending"].is_null(), "a different switch id does not cancel it");
    let r = e.handle("session/cancelModelSwitch", json!({"sessionId": id, "switchId": sw})).unwrap();
    assert!(r["pending"].is_null());
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m)[1], Some("m-old".to_string()));
}

#[test]
fn unentitled_model_is_refused_at_request_and_rechecked_at_apply() {
    let allow = Arc::new(AtomicBool::new(true));
    let a2 = allow.clone();
    let gate: Arc<dyn Fn(Option<&str>, Option<&Value>) -> Result<(), String> + Send + Sync> = Arc::new(move |m, _| {
        if m == Some("m-pro") && !a2.load(Ordering::SeqCst) {
            Err("plan does not include m-pro".into())
        } else if m == Some("m-banned") {
            Err("not entitled".into())
        } else {
            Ok(())
        }
    });
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], Some(gate), mem());
    let id = session(&e);
    // refused at request: model unchanged, error returned, switchFailed emitted, nothing pending
    assert!(set(&e, &id, "m-banned", json!({})).is_err());
    assert_eq!(events_of(&e, &id, "model.switchFailed")[0]["stage"], "queue");
    let st = e.handle("session/modelState", json!({"sessionId": id})).unwrap();
    assert_eq!(st["active"]["model"], "m-old");
    assert!(st["pending"].is_null());
    // accepted while queued, entitlement lost before the boundary: stays on the old model
    start_with_tool(&e, &id);
    set(&e, &id, "m-pro", json!({})).unwrap();
    allow.store(false, Ordering::SeqCst);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m)[1], Some("m-old".to_string()));
    let f = events_of(&e, &id, "model.switchFailed");
    assert_eq!(f[1]["stage"], "apply");
    assert_eq!(f[1]["stillActive"]["model"], "m-old");
    assert!(e.handle("session/modelState", json!({"sessionId": id})).unwrap()["pending"].is_null());
}

#[test]
fn client_switch_id_makes_a_resend_idempotent() {
    let (e, _m) = mk(vec![vec![tc("c1", "pwait")], txt("done")], None, mem());
    let id = session(&e);
    start_with_tool(&e, &id);
    let a = set(&e, &id, "m-a", json!({"clientSwitchId": "c-1"})).unwrap();
    let b = set(&e, &id, "m-a", json!({"clientSwitchId": "c-1"})).unwrap();
    assert_eq!(b["modelSwitch"]["duplicate"], true);
    assert_eq!(a["modelSwitch"]["switchSeq"], b["modelSwitch"]["switchSeq"]);
    assert!(e.wait_idle(&id, Duration::from_secs(5)));
    // a resend after it was applied is still a no-op
    let c = set(&e, &id, "m-a", json!({"clientSwitchId": "c-1"})).unwrap();
    assert_eq!(c["modelSwitch"]["duplicate"], true);
    assert_eq!(events_of(&e, &id, "model.switchQueued").len(), 1);
    assert_eq!(events_of(&e, &id, "model.switchApplied").len(), 1);
}

#[test]
fn pending_switch_survives_a_restart_and_reconciles_on_reconnect() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e, _m) = mk(vec![], None, store.clone());
    let id = session(&e);
    // simulate "queued, then the process died before the boundary"
    let mut meta = store.load(&id).unwrap().unwrap().meta;
    meta.pending_switch = Some(PendingSwitch { switch_id: "sw-x".into(), model: Some("m-new".into()), model_selection: None, queued_at: 1, client_id: Some("c-9".into()), origin: "user".into() });
    meta.switch_seq = 3;
    store.save_meta(&meta).unwrap();
    let store2: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e2, m2) = mk(vec![txt("hi")], None, store2);
    // the stale client still thinks it is on seq 2
    let st = e2.handle("session/modelState", json!({"sessionId": id, "clientSwitchSeq": 2})).unwrap();
    assert_eq!(st["appliedOnReconcile"], true);
    assert_eq!(st["active"]["model"], "m-new");
    assert_eq!(st["clientStale"], true);
    assert_eq!(events_of(&e2, &id, "model.switchApplied")[0]["boundary"], "reconnect");
    // a resend of the same client id after the reconnect is a no-op
    let r = set(&e2, &id, "m-new", json!({"clientSwitchId": "c-9"})).unwrap();
    assert_eq!(r["modelSwitch"]["duplicate"], true);
    e2.handle("session/send", json!({"sessionId": id, "text": "x"})).unwrap();
    assert!(e2.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m2), [Some("m-new".to_string())]);
}

#[test]
fn pending_switch_on_a_restored_session_applies_at_the_next_turn_start() {
    let dir = tempfile::tempdir().unwrap();
    let store: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e, _m) = mk(vec![], None, store.clone());
    let id = session(&e);
    let mut meta = store.load(&id).unwrap().unwrap().meta;
    meta.pending_switch = Some(PendingSwitch { switch_id: "sw-y".into(), model: Some("m-new".into()), model_selection: None, queued_at: 1, client_id: None, origin: "user".into() });
    store.save_meta(&meta).unwrap();
    let store2: Arc<dyn SessionStore> = Arc::new(FileStore::new(dir.path()).unwrap());
    let (e2, m2) = mk(vec![txt("hi")], None, store2);
    e2.handle("session/send", json!({"sessionId": id, "text": "x"})).unwrap();
    assert!(e2.wait_idle(&id, Duration::from_secs(5)));
    assert_eq!(req_models(&m2), [Some("m-new".to_string())]);
    assert_eq!(events_of(&e2, &id, "model.switchApplied")[0]["boundary"], "step");
}

fn child_running(e: &Engine, parent: &str) -> String {
    let v = e.create_session_ex("/w", Some("m-old".into()), None, None, None, None, None, None, Some(parent.to_string())).unwrap();
    let cid = v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(Value::as_str)).unwrap().to_string();
    e.handle("session/send", json!({"sessionId": cid, "text": "work"})).unwrap();
    wait_for(e, &cid, "tool.started");
    cid
}

#[test]
fn subagents_keep_their_pinned_model_unless_the_switch_is_propagated() {
    // pinned (default)
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("child done")], None, mem());
    let parent = session(&e);
    let child = child_running(&e, &parent);
    let r = set(&e, &parent, "m-new", json!({})).unwrap();
    assert_eq!(r["modelSwitch"]["active"]["model"], "m-new", "parent is idle, so it switches at once");
    assert!(e.handle("session/modelState", json!({"sessionId": parent})).unwrap()["subagents"][0]["pending"].is_null());
    assert!(e.wait_idle(&child, Duration::from_secs(5)));
    assert_eq!(req_models(&m), [Some("m-old".to_string()), Some("m-old".to_string())], "child never saw the parent's switch");
    // new subagents start on the parent's current model
    let c2 = e.create_session_ex("/w", None, None, None, None, None, None, None, Some(parent.clone()));
    assert!(c2.is_ok());

    // propagate: the child gets its own pending switch and applies it at its own boundary
    let (e, m) = mk(vec![vec![tc("c1", "pwait")], txt("child done")], None, mem());
    let parent = session(&e);
    let child = child_running(&e, &parent);
    let r = set(&e, &parent, "m-new", json!({"propagateToSubagents": true})).unwrap();
    assert_eq!(r["modelSwitch"]["active"]["model"], "m-new");
    let cs = e.handle("session/modelState", json!({"sessionId": child})).unwrap();
    assert_eq!(cs["pending"]["origin"], "parent");
    assert!(e.wait_idle(&child, Duration::from_secs(5)));
    assert_eq!(req_models(&m), [Some("m-old".to_string()), Some("m-new".to_string())]);
    assert_eq!(events_of(&e, &child, "model.switchApplied")[0]["boundary"], "step");
}

#[test]
fn queued_event_states_the_subagent_policy() {
    let (e, _m) = mk(vec![vec![tc("c1", "pwait")], vec![tc("c2", "pwait")], txt("a"), txt("b")], None, mem());
    let parent = session(&e);
    start_with_tool(&e, &parent);
    let child = child_running(&e, &parent);
    set(&e, &parent, "m-new", json!({})).unwrap();
    let q = &events_of(&e, &parent, "model.switchQueued")[0];
    assert_eq!(q["subagents"]["policy"], "pinned");
    assert_eq!(q["subagents"]["inFlight"][0], child.as_str());
    assert_eq!(q["appliesAt"], "nextResponseBoundary");
    assert!(e.wait_idle(&parent, Duration::from_secs(5)));
    assert!(e.wait_idle(&child, Duration::from_secs(5)));
}
