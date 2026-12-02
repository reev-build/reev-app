use reev_workflow::engine::*;
use reev_workflow::errors::*;
use reev_workflow::graph::*;
use reev_workflow::journal::{Journal, MemoryJournal};
use reev_workflow::schema;
use reev_workflow::service::ScriptFrontEnd;
use reev_workflow::types::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Log {
    asks: Vec<(String, String)>,
    worlds: Vec<(String, String)>,
}
struct Mock(Arc<Mutex<Log>>);
impl Driver for Mock {
    fn create_actor_session(&mut self, a: &ActorRef, _p: &Persona, _s: Option<&Value>) -> Result<SessionRef, String> {
        Ok(SessionRef { id: format!("s-{}", a.key()) })
    }
    fn start_ask(&mut self, _s: &SessionRef, i: &InstanceRef, m: &AskMessage) {
        self.0.lock().unwrap().asks.push((i.key(), m.instructions.clone()));
    }
    fn respond_to_submit(&mut self, _i: &InstanceRef, _v: &SubmitVerdict) {}
    fn cancel_ask(&mut self, _i: &InstanceRef) {}
    fn start_world_read(&mut self, i: &InstanceRef, op: &str, _a: &[Value]) {
        self.0.lock().unwrap().worlds.push((i.key(), op.to_string()));
    }
    fn emit(&mut self, _e: &Value) {}
}

fn start(src: &str, args: Value, conc: u32, journal: Option<Box<dyn Journal>>) -> (Engine, Interpreter, Arc<Mutex<Log>>) {
    let p = GraphProgram::parse(src).unwrap();
    let mut c = EngineConfig::new("g1", Caps { max_concurrency: conc }, schema::validator());
    c.ask_specs = p.ask_specs();
    c.script_hash = Some(p.script_hash());
    let log = Arc::new(Mutex::new(Log::default()));
    let mut e = Engine::new(c, journal.unwrap_or_else(|| Box::new(MemoryJournal::new())), Box::new(Mock(log.clone()))).unwrap();
    let mut it = Interpreter::new(&p, Some(&args));
    it.pump(&mut e);
    (e, it, log)
}
fn i(s: &str, o: u32) -> InstanceRef {
    InstanceRef::new(s, o)
}

const PROG: &str = r#"{"version":1,"name":"مراجعة","steps":[
 {"phase":"جمع"},
 {"actor":{"id":"rev","name":"reviewer","persona":"You review."}},
 {"foreach":{"in":"{{args.files}}","as":"f","parallel":true,"do":[
   {"ask":{"id":"r1","actor":"rev","instructions":"راجع {{f}}","as":"note"}},
   {"report":{"id":"rep","item":{"file":"{{f}}","note":"{{note}}"}}}]}},
 {"read":{"id":"w1","op":"read","args":["{{args.files.0}}"],"as":"txt"}}],
 "result":{"n":"{{args.files}}","txt":"{{txt}}"}}"#;

#[test]
fn parallel_foreach_then_read_then_complete() {
    let (mut e, mut it, log) = start(PROG, json!({"files": ["a.rs", "ب.rs"]}), 4, None);
    // actor is single, so asks of one actor are FIFO: only the first is dispatched
    assert_eq!(log.lock().unwrap().asks, vec![("r1@1".to_string(), "راجع a.rs".to_string())]);
    e.ask_turn_ended(&i("r1", 1), "ok1");
    it.pump(&mut e);
    assert_eq!(log.lock().unwrap().asks.len(), 2);
    assert_eq!(log.lock().unwrap().asks[1].1, "راجع ب.rs");
    e.ask_turn_ended(&i("r1", 2), "ok2");
    it.pump(&mut e);
    assert_eq!(e.nodes(&[NodeKind::Report], true).len(), 2);
    assert_eq!(log.lock().unwrap().worlds, vec![("w1@1".to_string(), "read".to_string())]);
    e.world_read_done(&i("w1", 1), WorldOutcome::Ok(json!("contents")));
    it.pump(&mut e);
    assert!(it.is_finished());
    match e.settlement().unwrap() {
        RunSettlement::Completed { artifact } => assert_eq!(artifact, &json!({"n": ["a.rs", "ب.rs"], "txt": "contents"})),
        s => panic!("{s:?}"),
    }
}

#[test]
fn typed_ask_and_ask_failure_fails_run() {
    let src = r#"{"version":1,"steps":[
      {"actor":"a"},
      {"ask":{"id":"t","actor":"a","instructions":"x","schema":{"type":"object","required":["ok"]},"as":"r"}}],
      "result":"{{r.ok}}"}"#;
    let (mut e, mut it, _l) = start(src, json!({}), 2, None);
    e.ask_submit_attempted(&i("t", 1), &json!({"ok": 7}));
    it.pump(&mut e);
    assert!(matches!(e.settlement().unwrap(), RunSettlement::Completed { artifact } if artifact == &json!(7)));

    let (mut e, mut it, _l) = start(src, json!({}), 2, None);
    for _ in 0..=REPAIR_ATTEMPTS {
        e.ask_submit_attempted(&i("t", 1), &json!({}));
    }
    it.pump(&mut e);
    assert!(matches!(e.settlement().unwrap(), RunSettlement::Errored { error } if error.code == ErrorCode::ValidationFailed));
}

#[test]
fn onerror_bind_continues() {
    let src = r#"{"version":1,"steps":[{"actor":"a"},
      {"ask":{"id":"t","actor":"a","instructions":"x","schema":{"type":"object","required":["ok"]},"as":"r","onError":"bind"}}],
      "result":"{{r.error.code}}"}"#;
    let (mut e, mut it, _l) = start(src, json!({}), 2, None);
    for _ in 0..=REPAIR_ATTEMPTS {
        e.ask_submit_attempted(&i("t", 1), &json!({}));
    }
    it.pump(&mut e);
    assert!(matches!(e.settlement().unwrap(), RunSettlement::Completed { artifact } if artifact == &json!("ValidationFailed")));
}

#[test]
fn undefined_variable_is_a_script_error() {
    let src = r#"{"version":1,"steps":[{"log":"{{nope}}"}]}"#;
    let (e, it, _l) = start(src, json!({}), 2, None);
    assert!(it.is_finished());
    assert!(matches!(e.settlement().unwrap(), RunSettlement::Errored { error } if error.message.starts_with("Script error: nope is not defined")));
}

#[test]
fn sequential_foreach_orders_and_interpolates_embedded() {
    let src = r#"{"version":1,"steps":[{"actor":"a"},
      {"foreach":{"in":["x","y"],"as":"v","do":[{"ask":{"id":"q","actor":"a","instructions":"item {{v}} of {{args.n}}"}}]}}]}"#;
    let (mut e, mut it, log) = start(src, json!({"n": 2}), 4, None);
    assert_eq!(log.lock().unwrap().asks[0].1, "item x of 2");
    assert_eq!(log.lock().unwrap().asks.len(), 1);
    e.ask_turn_ended(&i("q", 1), "r");
    it.pump(&mut e);
    assert_eq!(log.lock().unwrap().asks[1].1, "item y of 2");
    e.ask_turn_ended(&i("q", 2), "r");
    it.pump(&mut e);
    assert!(it.is_finished());
}

#[test]
fn resume_replays_cached_steps_through_the_interpreter() {
    let (mut e, mut it, _l) = start(PROG, json!({"files": ["a.rs", "ب.rs"]}), 4, None);
    e.ask_turn_ended(&i("r1", 1), "ok1");
    it.pump(&mut e);
    // run 1 dies here: ask 2 in flight
    let j = e.into_journal();
    let (mut e2, mut it2, l2) = start(PROG, json!({"files": ["a.rs", "ب.rs"]}), 4, Some(j));
    assert_eq!(l2.lock().unwrap().asks, vec![("r1@2".to_string(), "راجع ب.rs".to_string())], "first ask is cached, second restarts live");
    e2.ask_turn_ended(&i("r1", 2), "ok2");
    it2.pump(&mut e2);
    e2.world_read_done(&i("w1", 1), WorldOutcome::Ok(json!("c")));
    it2.pump(&mut e2);
    assert!(matches!(e2.settlement().unwrap(), RunSettlement::Completed { .. }));
}

#[test]
fn validation_diagnostics_and_front_end() {
    let bad = r#"{"version":1,"steps":[
      {"ask":{"id":"x","actor":"ghost","instructions":"i"}},
      {"actor":"x"},
      {"mystery":1},
      {"phase":"p","log":"two keys"}]}"#;
    let a = GraphFrontEnd.analyze(bad, None);
    assert!(!a.ok);
    let m: Vec<&str> = a.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert!(m.iter().any(|x| x.contains("actor \"ghost\" is not declared")));
    assert!(m.iter().any(|x| x.contains("site id \"x\" is used twice")));
    assert!(m.iter().any(|x| x.contains("unknown step kind \"mystery\"")));
    assert!(m.iter().any(|x| x.contains("exactly one key")));
    let junk = GraphFrontEnd.analyze("{not json", None);
    assert!(!junk.ok && junk.diagnostics[0].message.starts_with("invalid JSON"));
    let ok1 = GraphFrontEnd.analyze(PROG, None);
    let ok2 = GraphFrontEnd.analyze(&PROG.replace("\n ", " "), None);
    assert!(ok1.ok && ok1.script_hash == ok2.script_hash, "hash is over canonical JSON, whitespace-insensitive");
}
