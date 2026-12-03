use reev_workflow::engine::*;
use reev_workflow::errors::*;
use reev_workflow::journal::MemoryJournal;
use reev_workflow::ports::*;
use reev_workflow::types::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// Driver wired to the bridges exactly like the reference wiring: start_ask registers the
// session, respond_to_submit delivers the verdict back into the bridge.
struct Mock {
    submit: Arc<SubmitBridge>,
    sessions: Mutex<HashMap<String, String>>, // instance key -> session id
}
impl Driver for Mock {
    fn create_actor_session(&mut self, a: &ActorRef, _p: &Persona, _s: Option<&Value>) -> Result<SessionRef, String> {
        Ok(SessionRef { id: "sess-main".to_string() })
    }
    fn start_ask(&mut self, sess: &SessionRef, i: &InstanceRef, m: &AskMessage) {
        self.sessions.lock().unwrap().insert(i.key(), sess.id.clone());
        self.submit.ask_started(&sess.id, i, m.typed);
    }
    fn respond_to_submit(&mut self, i: &InstanceRef, v: &SubmitVerdict) {
        let sid = self.sessions.lock().unwrap().get(&i.key()).cloned().unwrap_or_default();
        self.submit.on_verdict(&sid, i, v);
    }
    fn cancel_ask(&mut self, i: &InstanceRef) {
        self.submit.ask_cancelled(i);
    }
    fn start_world_read(&mut self, _i: &InstanceRef, _op: &str, _a: &[Value]) {}
    fn emit(&mut self, _e: &Value) {}
}

fn validator() -> ValidateFn {
    Box::new(|schema, v| {
        let need = schema.get("need").and_then(Value::as_str).unwrap_or("");
        if v.get(need).is_some() {
            vec![]
        } else {
            vec![Violation { path: "$".into(), expected: format!("object with key {need}"), got: "other".into() }]
        }
    })
}

fn engine_with_ask(typed: bool) -> (Engine, Arc<SubmitBridge>) {
    let mut c = EngineConfig::new("dwfrun-t1", Caps { max_concurrency: 4 }, validator());
    let spec = if typed { AskSpec { typed: true, schema: Some(json!({"need": "ok"})) } } else { AskSpec { typed: false, schema: None } };
    c.ask_specs.insert("a1".into(), spec);
    let bridge = Arc::new(SubmitBridge::new());
    let d = Mock { submit: bridge.clone(), sessions: Mutex::new(HashMap::new()) };
    let e = Engine::new(c, Box::new(MemoryJournal::new()), Box::new(d)).unwrap();
    (e, bridge)
}

fn start_one(e: &mut Engine) -> (String, InstanceRef) {
    let actor = e.create_actor("act", Some("كاتب"), None).unwrap();
    e.ask("a1", &actor, "اكتب ملخص");
    let sess = "sess-main".to_string();
    (sess, InstanceRef::new("a1", 1))
}

#[test]
fn submit_accept_reject_repair_and_guards() {
    let (mut e, bridge) = engine_with_ask(true);
    let (sess, _i) = start_one(&mut e);
    // unknown session: synthetic rejection, engine never hears it
    let v = bridge.respond("nobody", &json!({"ok": 1}), &mut e).unwrap();
    assert!(matches!(v, PortSubmitVerdict::Reject(ref vs) if vs[0].expected == "no active ask is awaiting a submitted result" && vs[0].path == "$" && vs[0].got == "submit_result call"));
    // schema violation -> repair-channel rejection with the validator's violations
    let v = bridge.respond(&sess, &json!({"no": 1}), &mut e).unwrap();
    assert!(matches!(v, PortSubmitVerdict::Reject(ref vs) if vs.len() == 1 && vs[0].expected.contains("ok")));
    // fixed payload accepted; the bridge marked the ask accepted
    let v = bridge.respond(&sess, &json!({"ok": true}), &mut e).unwrap();
    assert_eq!(v, PortSubmitVerdict::Accept);
    assert!(bridge.was_accepted(&sess));
}

#[test]
fn submit_json_string_payload_is_parsed_once() {
    let (mut e, bridge) = engine_with_ask(true);
    let (sess, _i) = start_one(&mut e);
    // models sometimes serialize the result as a JSON string; the engine parses it once
    let v = bridge.respond(&sess, &json!("{\"ok\": 1}"), &mut e).unwrap();
    assert_eq!(v, PortSubmitVerdict::Accept);
}

#[test]
fn submit_untyped_ask_gets_synthetic_rejection() {
    let (mut e, bridge) = engine_with_ask(false);
    let (sess, _i) = start_one(&mut e);
    let v = bridge.respond(&sess, &json!({"ok": 1}), &mut e).unwrap();
    assert!(matches!(v, PortSubmitVerdict::Reject(ref vs) if vs[0].expected == "this ask does not accept submit_result; provide your answer as your final message"));
    // nothing settled engine-side: the ask is still live
    assert!(e.is_live(&InstanceRef::new("a1", 1)));
}

#[test]
fn submit_repair_budget_exhaustion_cancels() {
    let (mut e, bridge) = engine_with_ask(true);
    let (sess, i) = start_one(&mut e);
    for _ in 0..3 {
        assert!(matches!(bridge.respond(&sess, &json!({}), &mut e).unwrap(), PortSubmitVerdict::Reject(_)));
    }
    // the 4th attempt exhausts the budget: the engine cancels the ask and the caller is failed
    let r = bridge.respond(&sess, &json!({}), &mut e);
    assert_eq!(r.unwrap_err(), "The ask was cancelled by the engine.");
    assert!(!e.is_live(&i));
    // a submit after settlement never hangs: the engine ignored it, the bridge unparks
    let r = bridge.respond(&sess, &json!({"ok": 1}), &mut e);
    assert_eq!(r.unwrap_err(), "the ask is no longer awaiting a submitted result");
}

#[test]
fn escalate_no_active_ask_and_budget() {
    let b = EscalateBridge::new("dwfrun-x1");
    let mut rec = |_: Value| Ok(());
    // no session at all
    let o = b.escalate("s1", "actor#1@1", None, "ق?", None, 1, &mut rec).unwrap();
    assert!(matches!(o, EscalateOutcome::Refused { reason: "no_active_ask", .. }));
    b.ask_started("s1");
    // The budget is per-ask: three escalations park and are answered inside one ask, the
    // fourth is refused. (Withdrawing mid-ask is the cancelAsk path below, not this one:
    // startAsk RESETS the budget, so a park->startAsk loop would never exhaust it.)
    for _ in 0..MAX_ESCALATIONS_PER_ASK {
        let b2 = &b;
        std::thread::scope(|s| {
            let h = s.spawn(|| {
                let mut rec = |_: Value| Ok(());
                b2.escalate("s1", "actor#1@1", Some("poet"), "سؤال", Some("  "), 2, &mut rec)
            });
            let mut qid = String::new();
            for _ in 0..2000 {
                if let Some(first) = b2.pending_questions().first() {
                    qid = first["qid"].as_str().unwrap().to_string();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(!qid.is_empty(), "escalation never parked");
            assert!(matches!(b2.resolve(&qid, "الجواب"), ResolveOutcome::Resolved { .. }));
            let r = h.join().unwrap().unwrap();
            assert!(matches!(r, EscalateOutcome::Answered { .. }));
        });
    }
    let o = b.escalate("s1", "actor#1@1", None, "q", None, 3, &mut rec).unwrap();
    match o {
        EscalateOutcome::Refused { reason, message } => {
            assert_eq!(reason, "budget_exhausted");
            assert_eq!(message, ESCALATION_BUDGET_EXHAUSTED);
        }
        _ => panic!("expected budget refusal"),
    }
    // A new ask resets the budget (reference startAsk): this escalate parks instead of being
    // refused. cancelAsk then withdraws it, and the parked caller is failed with the verbatim
    // cancellation wording (a rejected call, like the reference's rejected deferred).
    b.ask_started("s1");
    let b2 = &b;
    std::thread::scope(|s| {
        let h = s.spawn(|| {
            let mut rec = |_: Value| Ok(());
            b2.escalate("s1", "actor#1@1", Some("poet"), "سؤال", Some("  "), 2, &mut rec)
        });
        for _ in 0..2000 {
            if !b2.pending_questions().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!b2.pending_questions().is_empty(), "escalation never parked after budget reset");
        b2.ask_finished("s1"); // cancelAsk withdraws the parked question
        let r = h.join().unwrap();
        let e = r.unwrap_err();
        assert!(e.starts_with("Escalation dwfq-") && e.ends_with("was cancelled along with its ask."), "{e}");
    });
}

#[test]
fn escalate_answered_roundtrip() {
    let b = EscalateBridge::new("dwfrun-abc123");
    b.ask_started("s1");
    std::thread::scope(|s| {
        let b2 = &b;
        let h = s.spawn(|| {
            let mut events = vec![];
            let mut rec = |e: Value| {
                events.push(e);
                Ok(())
            };
            let o = b2.escalate("s1", "actor#1@1", Some("poet"), "إيه المطلوب؟", Some("سياق"), 42, &mut rec).unwrap();
            (o, events)
        });
        let mut qid = String::new();
        for _ in 0..200 {
            let p = b.pending_questions();
            if let Some(first) = p.first() {
                qid = first["qid"].as_str().unwrap().to_string();
                assert_eq!(first["actorName"], "poet");
                assert_eq!(first["question"], "إيه المطلوب؟");
                assert_eq!(first["context"], "سياق");
                assert_eq!(first["askedAt"], 42);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!qid.is_empty(), "question was parked");
        assert_eq!(qid, "dwfq-abc123-1");
        // double answer: second resolve reports already_resolved
        assert!(matches!(b.resolve(&qid, "الجواب"), ResolveOutcome::Resolved { .. }));
        assert!(matches!(b.resolve(&qid, "again"), ResolveOutcome::Refused { reason: "already_resolved", .. }));
        let (o, events) = h.join().unwrap();
        match o {
            EscalateOutcome::Answered { answer, qid: q } => {
                assert_eq!(answer, "الجواب");
                assert_eq!(q, qid);
            }
            _ => panic!("expected answer"),
        }
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["type"], "escalation-raised");
        assert_eq!(events[0]["qid"], qid);
        // after resolution the run has no parked questions
        assert!(b.pending_questions().is_empty());
    });
}

#[test]
fn escalate_record_failure_withdraws() {
    let b = EscalateBridge::new("dwfrun-f1");
    b.ask_started("s1");
    let mut rec = |_: Value| Err("journal full".to_string());
    let r = b.escalate("s1", "actor#1@1", None, "q", None, 1, &mut rec);
    assert_eq!(r.unwrap_err(), "journal full");
    assert!(b.pending_questions().is_empty());
    assert!(matches!(b.resolve("dwfq-f1-1", "a"), ResolveOutcome::Refused { reason: "run_not_in_flight", .. }));
}

#[test]
fn escalate_unknown_question_message() {
    let b = EscalateBridge::new("dwfrun-z");
    match b.resolve("dwfq-nope-9", "a") {
        ResolveOutcome::Refused { reason, message } => {
            assert_eq!(reason, "unknown_question");
            assert!(message.contains("Unknown question id dwfq-nope-9"));
            assert!(message.contains("pendingQuestions"));
        }
        _ => panic!("expected refusal"),
    }
}

#[test]
fn registry_retired_history_is_bounded() {
    let r = EscalationRegistry::new();
    for i in 0..300 {
        let qid = format!("q-{i}");
        r.park(
            ParkedQuestionInput { qid: qid.clone(), run_id: "r".into(), actor: "a".into(), actor_name: None, question: "q".into(), context: None, asked_at: 0 },
            |_| {},
        );
        r.resolve(&qid, "a");
    }
    // the first ids were evicted: honest unknown_question, not a wrong answer
    assert!(matches!(r.resolve("q-0", "a"), ResolveOutcome::Refused { reason: "unknown_question", .. }));
    // recent ids still remember they were resolved
    assert!(matches!(r.resolve("q-299", "a"), ResolveOutcome::Refused { reason: "already_resolved", .. }));
}

#[test]
fn id_fragments_escape_and_dedup() {
    assert_eq!(sanitize_id_segment("my_actor#1"), "my__actor_1");
    assert_eq!(question_id_fragments("dwfrun-abc123"), vec!["abc123".to_string()]);
    let frags = question_id_fragments("dwfrun-abcdefghijklmnop");
    assert_eq!(frags[0], "abcdefgh");
    assert_eq!(frags[1], "abcdefghijklmnop");
    assert_eq!(frags.len(), 2);
    // Arabic in run ids folds to ASCII safely
    assert_eq!(sanitize_id_segment("تشغيل-1"), "_____-1");
}
