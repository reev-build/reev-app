use reev_workflow::engine::*;
use reev_workflow::errors::*;
use reev_workflow::journal::MemoryJournal;
use reev_workflow::types::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Log {
    asks: Vec<(String, String)>,
    verdicts: Vec<(String, SubmitVerdict)>,
    cancelled: Vec<String>,
    worlds: Vec<(String, String)>,
    events: Vec<Value>,
    sessions: u32,
}
struct Mock(Arc<Mutex<Log>>);
impl Driver for Mock {
    fn create_actor_session(&mut self, a: &ActorRef, _p: &Persona, _s: Option<&Value>) -> Result<SessionRef, String> {
        let mut l = self.0.lock().unwrap();
        l.sessions += 1;
        Ok(SessionRef { id: format!("s-{}", a.key()) })
    }
    fn start_ask(&mut self, _s: &SessionRef, i: &InstanceRef, m: &AskMessage) {
        self.0.lock().unwrap().asks.push((i.key(), m.instructions.clone()));
    }
    fn respond_to_submit(&mut self, i: &InstanceRef, v: &SubmitVerdict) {
        self.0.lock().unwrap().verdicts.push((i.key(), v.clone()));
    }
    fn cancel_ask(&mut self, i: &InstanceRef) {
        self.0.lock().unwrap().cancelled.push(i.key());
    }
    fn start_world_read(&mut self, i: &InstanceRef, op: &str, _a: &[Value]) {
        self.0.lock().unwrap().worlds.push((i.key(), op.to_string()));
    }
    fn emit(&mut self, e: &Value) {
        self.0.lock().unwrap().events.push(e.clone());
    }
}

fn validator() -> ValidateFn {
    // schema {"need": "<key>"}: object must contain that key
    Box::new(|schema, v| {
        let need = schema.get("need").and_then(Value::as_str).unwrap_or("");
        if v.get(need).is_some() {
            vec![]
        } else {
            vec![Violation { path: "/".into(), expected: format!("key {need}"), got: "missing".into() }]
        }
    })
}

fn cfg(conc: u32) -> EngineConfig {
    let mut c = EngineConfig::new("run-1", Caps { max_concurrency: conc }, validator());
    c.ask_specs.insert("a1".into(), AskSpec { typed: false, schema: None });
    c.ask_specs.insert("t1".into(), AskSpec { typed: true, schema: Some(json!({"need": "ok"})) });
    c
}
fn mk(c: EngineConfig, j: Option<Box<dyn reev_workflow::journal::Journal>>) -> (Engine, Arc<Mutex<Log>>) {
    let log = Arc::new(Mutex::new(Log::default()));
    let e = Engine::new(c, j.unwrap_or_else(|| Box::new(MemoryJournal::new())), Box::new(Mock(log.clone()))).unwrap();
    (e, log)
}
fn inst(s: &str, o: u32) -> InstanceRef {
    InstanceRef::new(s, o)
}
fn types(l: &Log) -> Vec<String> {
    l.events.iter().map(|e| e["type"].as_str().unwrap().to_string()).collect()
}

#[test]
fn per_actor_fifo_and_arabic_instructions() {
    let (mut e, log) = mk(cfg(4), None);
    let a = e.create_actor("act", Some("باحث"), None).unwrap();
    let ar = "لخّص الملف ده بالمصري 😀";
    let t1 = e.ask("a1", &a, ar);
    let t2 = e.ask("a1", &a, "second");
    assert_eq!(log.lock().unwrap().asks.len(), 1, "same actor is FIFO");
    assert_eq!(log.lock().unwrap().asks[0].1, ar);
    e.ask_turn_ended(&inst("a1", 1), "تمام");
    assert_eq!(log.lock().unwrap().asks.len(), 2);
    e.ask_turn_ended(&inst("a1", 2), "done");
    let s = e.drain_settled();
    assert_eq!(s.len(), 2);
    assert_eq!(s[0], (t1, Ok(json!("تمام"))));
    assert_eq!(s[1], (t2, Ok(json!("done"))));
    let head = log.lock().unwrap().events.iter().find(|x| x["type"] == "node-queued").unwrap()["instructionsHead"].clone();
    assert_eq!(head, json!(ar));
}

#[test]
fn concurrency_cap_across_actors_and_retune() {
    let (mut e, log) = mk(cfg(1), None);
    let a = e.create_actor("act", None, None).unwrap();
    let b = e.create_actor("act", None, None).unwrap();
    e.ask("a1", &a, "x");
    e.ask("a1", &b, "y");
    assert_eq!(log.lock().unwrap().asks.len(), 1);
    assert!(e.set_max_concurrency(2.0));
    assert!(!e.set_max_concurrency(2.0));
    assert_eq!(log.lock().unwrap().asks.len(), 2);
    assert!(types(&log.lock().unwrap()).contains(&"run-caps-changed".to_string()));
    assert_eq!(e.journal().get_run("run-1").unwrap().caps.unwrap().max_concurrency, 2);
}

#[test]
fn typed_repair_then_accept_and_string_payload_parse() {
    let (mut e, log) = mk(cfg(2), None);
    let a = e.create_actor("act", None, None).unwrap();
    let t = e.ask("t1", &a, "go");
    let i = inst("t1", 1);
    e.ask_submit_attempted(&i, &json!({"bad": 1}));
    assert!(matches!(log.lock().unwrap().verdicts[0].1, SubmitVerdict::Reject(_)));
    assert!(types(&log.lock().unwrap()).contains(&"node-repairing".to_string()));
    e.ask_submit_attempted(&i, &json!("{\"ok\": 5}"));
    assert_eq!(log.lock().unwrap().verdicts[1].1, SubmitVerdict::Accept);
    assert_eq!(e.drain_settled(), vec![(t, Ok(json!({"ok": 5})))]);
}

#[test]
fn typed_repair_budget_exhausted_fails_validation() {
    let (mut e, log) = mk(cfg(2), None);
    let a = e.create_actor("act", None, None).unwrap();
    let t = e.ask("t1", &a, "go");
    let i = inst("t1", 1);
    for _ in 0..=REPAIR_ATTEMPTS {
        e.ask_submit_attempted(&i, &json!({}));
    }
    let s = e.drain_settled();
    assert_eq!(s[0].0, t);
    assert_eq!(s[0].1.as_ref().unwrap_err().code, ErrorCode::ValidationFailed);
    assert_eq!(log.lock().unwrap().cancelled, vec!["t1@1".to_string()]);
}

#[test]
fn typed_nudge_then_result_not_submitted() {
    let (mut e, log) = mk(cfg(2), None);
    let a = e.create_actor("act", None, None).unwrap();
    let t = e.ask("t1", &a, "go");
    let i = inst("t1", 1);
    for _ in 0..NUDGE_ATTEMPTS {
        e.ask_turn_ended(&i, "no");
    }
    assert_eq!(log.lock().unwrap().verdicts.len() as u32, NUDGE_ATTEMPTS);
    e.ask_turn_ended(&i, "final words");
    let s = e.drain_settled();
    assert_eq!(s[0].0, t);
    assert_eq!(s[0].1.as_ref().unwrap_err().code, ErrorCode::ResultNotSubmitted);
}

#[test]
fn world_read_ok_failed_and_bounded_input() {
    let (mut e, _log) = mk(cfg(2), None);
    let t = e.world_read("w1", "read", vec![json!("x")]);
    e.world_read_done(&inst("w1", 1), WorldOutcome::Ok(json!("data")));
    let t2 = e.world_read("w1", "run", vec![json!("ls")]);
    e.world_read_done(&inst("w1", 2), WorldOutcome::Failed("boom".into()));
    let s = e.drain_settled();
    assert_eq!(s[0], (t, Ok(json!("data"))));
    assert_eq!(s[1].0, t2);
    assert_eq!(s[1].1.as_ref().unwrap_err().code, ErrorCode::DriverError);
    assert_eq!(e.nodes(&[NodeKind::WorldRun], false).len(), 1);
    let big = "ي".repeat(5000);
    let _ = e.world_read("w1", "read", vec![json!(big)]);
    let rec = e.journal().get_node("run-1", "w1", 3, false).unwrap();
    assert_eq!(rec.input.unwrap()["truncated"], json!(true));
}

#[test]
fn report_caps_and_settlement_first_wins() {
    let (mut e, _l) = mk(cfg(2), None);
    e.report("r1", &json!({"k": 1}), None);
    assert_eq!(e.nodes(&[NodeKind::Report], true).len(), 1);
    e.report("r1", &json!("x".repeat(REPORT_MAX_ITEM_BYTES + 1)), None);
    assert_eq!(e.status(), RunStatus::Errored);
    let first = e.settlement().cloned();
    e.complete(json!(1));
    assert_eq!(e.settlement().cloned(), first, "first settlement wins");
    match first.unwrap() {
        RunSettlement::Errored { error } => assert_eq!(error.code, ErrorCode::ReportCapExceeded),
        _ => panic!(),
    }
}

#[test]
fn settle_rejects_pending_and_inflight_tickets_and_cancels() {
    let (mut e, log) = mk(cfg(1), None);
    let a = e.create_actor("act", None, None).unwrap();
    let t1 = e.ask("a1", &a, "x");
    let t2 = e.ask("a1", &a, "y");
    let w = e.world_read("w1", "read", vec![]);
    e.stop(StopReason::User, None, None);
    let s = e.drain_settled();
    let ids: Vec<Ticket> = s.iter().map(|x| x.0).collect();
    assert!(ids.contains(&t1) && ids.contains(&t2) && ids.contains(&w));
    assert!(s.iter().all(|x| x.1.is_err()));
    assert_eq!(log.lock().unwrap().cancelled, vec!["a1@1".to_string()]);
    assert_eq!(e.status(), RunStatus::Stopped);
    let t = e.ask("a1", &a, "z");
    assert!(e.drain_settled().iter().any(|x| x.0 == t && x.1.is_err()));
}

#[test]
fn duplicate_actor_name_fails_run() {
    let (mut e, _l) = mk(cfg(2), None);
    e.create_actor("act", Some("dup"), None).unwrap();
    let err = e.create_actor("act", Some("dup"), None).unwrap_err();
    assert_eq!(err.code, ErrorCode::DuplicateActorName);
    assert_eq!(e.status(), RunStatus::Errored);
}

#[test]
fn birth_phase_is_stamped_and_phases_count() {
    let (mut e, log) = mk(cfg(2), None);
    e.enter_phase("  جمع  ");
    e.enter_phase("جمع");
    let a = e.create_actor("act", None, None).unwrap();
    e.ask("a1", &a, "x");
    let l = log.lock().unwrap();
    let pe: Vec<_> = l.events.iter().filter(|x| x["type"] == "phase-entered").collect();
    assert_eq!(pe[1]["ordinal"], json!(2));
    let q = l.events.iter().find(|x| x["type"] == "node-queued").unwrap();
    assert_eq!(q["phaseName"], json!("جمع"));
}

#[test]
fn resume_replays_cached_and_continues_live() {
    // run 1: two asks on one actor, first completes, second is in flight; then run is dropped.
    let (mut e, _l) = mk(cfg(2), None);
    let a = e.create_actor("act", None, None).unwrap();
    e.ask("a1", &a, "one");
    e.ask("a1", &a, "two");
    e.ask_turn_ended(&inst("a1", 1), "r1");
    e.ask_stats(&inst("a1", 1), AskStats { tokens: 10, ..Default::default() });
    let j = e.into_journal();
    // run 2: same script
    let (mut e2, l2) = mk(cfg(2), Some(j));
    assert_eq!(e2.spent_tokens(), 10);
    let a = e2.create_actor("act", None, None).unwrap();
    let t1 = e2.ask("a1", &a, "one");
    let t2 = e2.ask("a1", &a, "two");
    e2.end_slice();
    let s = e2.drain_settled();
    assert_eq!(s, vec![(t1, Ok(json!("r1")))], "first is cached, second needs a live ask");
    assert_eq!(l2.lock().unwrap().asks.len(), 1, "only the in-flight ask restarts");
    assert_eq!(l2.lock().unwrap().asks[0].1, "two");
    e2.ask_turn_ended(&inst("a1", 2), "r2");
    assert_eq!(e2.drain_settled(), vec![(t2, Ok(json!("r2")))]);
}

#[test]
fn resume_detects_input_hash_mismatch() {
    let (mut e, _l) = mk(cfg(2), None);
    let a = e.create_actor("act", None, None).unwrap();
    e.ask("a1", &a, "one");
    e.ask_turn_ended(&inst("a1", 1), "r1");
    let j = e.into_journal();
    let (mut e2, _l2) = mk(cfg(2), Some(j));
    let a = e2.create_actor("act", None, None).unwrap();
    let t = e2.ask("a1", &a, "DIFFERENT");
    let s = e2.drain_settled();
    assert_eq!(s[0].0, t);
    assert_eq!(s[0].1.as_ref().unwrap_err().code, ErrorCode::InputHashMismatch);
    assert_eq!(e2.status(), RunStatus::Errored);
}

#[test]
fn resume_detects_script_hash_mismatch() {
    let mut c = cfg(2);
    c.script_hash = Some("aaa".into());
    let (e, _l) = mk(c, None);
    let j = e.into_journal();
    let mut c2 = cfg(2);
    c2.script_hash = Some("bbb".into());
    let r = Engine::new(c2, j, Box::new(Mock(Arc::new(Mutex::new(Log::default())))));
    assert_eq!(r.err().unwrap().code, ErrorCode::ScriptHashMismatch);
}

#[test]
fn truncate_utf16_is_surrogate_safe() {
    assert_eq!(truncate_utf16("ab😀cd", 3), "ab");
    assert_eq!(truncate_utf16("ab😀cd", 4), "ab😀");
}

#[test]
fn record_event_accepts_driver_types_and_rejects_engine_owned() {
    let (mut e, log) = mk(cfg(1), None);
    e.record_event(json!({"type": "escalation-raised", "qid": "q1", "actor": "a1@1", "question": "ok?", "askedAt": 1}))
        .expect("driver event type is accepted");
    assert!(types(&log.lock().unwrap()).contains(&"escalation-raised".to_string()));
    let before = log.lock().unwrap().events.len();
    for t in [
        "run-started",
        "run-settled",
        "node-queued",
        "node-settled",
        "hole-reached",
        "hole-filled",
        "actor-created",
        "usage-updated",
        "report",
        "phase-entered",
        "log",
        "concurrency-changed",
    ] {
        assert!(e.record_event(json!({"type": t})).is_err(), "{t} must be rejected as engine-owned");
    }
    assert!(e.record_event(json!({"qid": "q2"})).is_err(), "missing type rejected");
    assert_eq!(log.lock().unwrap().events.len(), before, "rejected events are neither journaled nor emitted");
    e.stop(StopReason::User, None, None);
    assert!(e.record_event(json!({"type": "escalation-raised"})).is_err(), "settled run rejects record_event");
}
