use reev_workflow::engine::*;
use reev_workflow::engine_holes::*;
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
fn fill(site: &str, code: &str, hash: &str) -> HoleFill {
    let mut specs = std::collections::HashMap::new();
    specs.insert("a1".to_string(), AskSpec { typed: false, schema: None });
    specs.insert(format!("{site}/ask#1"), AskSpec { typed: false, schema: None });
    let mut ph = std::collections::HashMap::new();
    ph.insert(format!("{site}/ask#1"), "Plan".to_string());
    HoleFill {
        site_id: site.into(),
        code: code.into(),
        script_text: format!("// effective {hash}\n"),
        script_hash: hash.into(),
        ask_specs: specs,
        site_phases: ph,
        phase_names: vec!["Plan".into()],
        holes: None,
        script_path: Some("/d/x.ts".into()),
        filled_by: Some("sess-main".into()),
    }
}
fn code_of(v: &Value) -> String {
    v["code"].as_str().unwrap().to_string()
}
const H: &str = "hole#e40c292c";

#[test]
fn hole_parks_records_and_fill_resolves_every_branch() {
    let (mut e, log) = mk(cfg(2), None);
    e.set_clock(|| 1000);
    let t1 = e.hole(H, "decide groups", Some("how to group"));
    let t2 = e.hole(H, "decide groups", None);
    assert!(e.drain_settled().is_empty());
    assert_eq!(e.open_holes().len(), 2);
    assert_eq!(e.open_holes()[0].ordinal, 1);
    assert_eq!(e.open_holes()[1].ordinal, 2);
    let reached: Vec<Value> = log.lock().unwrap().events.iter().filter(|x| x["type"] == "hole-reached").cloned().collect();
    assert_eq!(reached.len(), 2);
    assert_eq!(reached[0]["prompt"], "how to group");
    assert!(reached[1].get("prompt").is_none());
    assert_eq!(reached[0]["instance"]["siteId"], H);
    // no node row for a hole
    assert!(e.nodes(&[NodeKind::Ask], false).is_empty());

    assert!(e.fill_hole(fill(H, "(async () => { return 1; })", "h2")).is_ok());
    let s = e.drain_settled();
    assert_eq!(s.len(), 2);
    assert!(s.iter().all(|x| x.1.as_ref().map(code_of).unwrap() == "(async () => { return 1; })"));
    assert!(s.iter().any(|x| x.0 == t1) && s.iter().any(|x| x.0 == t2));
    assert!(e.open_holes().is_empty());
    let ev = log.lock().unwrap().events.iter().find(|x| x["type"] == "hole-filled").cloned().unwrap();
    assert_eq!(ev["siteId"], H);
    assert_eq!(ev["filledBy"], "sess-main");
    assert_eq!(ev["scriptPath"], "/d/x.ts");
    assert_eq!(ev["phaseNames"], json!(["Plan"]));
    assert_eq!(ev["filledAt"], 1000);
    // later reach answered from memory: no park, no event, ordinal still minted
    let t3 = e.hole(H, "decide groups", None);
    let s = e.drain_settled();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].0, t3);
    assert_eq!(log.lock().unwrap().events.iter().filter(|x| x["type"] == "hole-reached").count(), 2);
    // the swapped tables serve a new ask site
    let a = e.create_actor("act", None, None).unwrap();
    let _t = e.ask(&format!("{H}/ask#1"), &a, "go");
    assert_eq!(log.lock().unwrap().asks.len(), 1);
}

#[test]
fn script_row_is_updated_text_and_hash_together() {
    let mut c = cfg(2);
    c.script_text = Some("orig".into());
    c.script_hash = Some("h1".into());
    let (mut e, _l) = mk(c, None);
    let _t = e.hole(H, "n", None);
    assert!(e.fill_hole(fill(H, "(async () => {})", "h2")).is_ok());
    let r = e.journal().get_run("run-1").unwrap();
    assert_eq!(r.script_text.as_deref(), Some("// effective h2\n"));
    assert_eq!(r.script_hash.as_deref(), Some("h2"));
    assert_eq!(r.status, Some(RunStatus::Running));
    // resume with the effective hash passes; the old hash is now a mismatch
    let j = e.into_journal();
    let mut c2 = cfg(2);
    c2.script_hash = Some("h2".into());
    let (e2, _) = mk(c2, Some(j));
    let j = e2.into_journal();
    let mut c3 = cfg(2);
    c3.script_hash = Some("h1".into());
    let r = Engine::new(c3, j, Box::new(Mock(Arc::new(Mutex::new(Log::default())))));
    assert_eq!(r.err().unwrap().code, ErrorCode::ScriptHashMismatch);
}

#[test]
fn fill_not_waiting_and_settled_write_and_emit_nothing() {
    let (mut e, log) = mk(cfg(2), None);
    let n = log.lock().unwrap().events.len();
    assert_eq!(e.fill_hole(fill(H, "c", "h2")), FillHoleResult::NotWaiting);
    assert_eq!(e.journal().get_run("run-1").unwrap().script_hash, None);
    assert_eq!(log.lock().unwrap().events.len(), n);
    assert_eq!(FillHoleResult::NotWaiting.to_json(), json!({"ok": false, "reason": "not_waiting"}));
    let _t = e.hole(H, "n", None);
    e.stop(StopReason::User, None, None);
    let m = log.lock().unwrap().events.len();
    assert_eq!(e.fill_hole(fill(H, "c", "h2")), FillHoleResult::Settled);
    assert_eq!(log.lock().unwrap().events.len(), m);
    assert!(!log.lock().unwrap().events.iter().any(|x| x["type"] == "hole-filled"));
}

#[test]
fn settlement_rejects_parked_holes_and_later_reach() {
    let (mut e, _l) = mk(cfg(2), None);
    let t = e.hole(H, "n", None);
    e.stop(StopReason::User, None, None);
    let s = e.drain_settled();
    assert!(s.iter().any(|x| x.0 == t && x.1.is_err()));
    let t2 = e.hole(H, "n", None);
    assert!(e.drain_settled().iter().any(|x| x.0 == t2 && x.1.is_err()));
}

#[test]
fn resume_while_waiting_re_reaches_and_notifies_again_but_a_filled_run_does_not() {
    let (mut e, _l) = mk(cfg(2), None);
    e.set_clock(|| 5);
    let _t = e.hole(H, "decide", Some("p"));
    e.stop(StopReason::User, None, None);
    let j = e.into_journal();
    // resumed: the script re-reaches the site, a fresh hole-reached is recorded
    let (mut e2, l2) = mk(cfg(2), Some(j));
    let _t = e2.hole(H, "decide", Some("p"));
    assert_eq!(l2.lock().unwrap().events.iter().filter(|x| x["type"] == "hole-reached").count(), 1);
    assert_eq!(e2.open_holes().len(), 1);
    let evs = e2.journal().list_events("run-1", &reev_workflow::journal::ListEvents::all());
    assert_eq!(evs.iter().filter(|x| x.event["type"] == "hole-reached").count(), 2);
    // after a process death nothing is parked: the projection reports it waiting only when parked
    let types = std::collections::HashMap::new();
    let meta = std::collections::HashMap::new();
    let h = e2.hole_entries(&types, &meta);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].state, "waiting");
    assert_eq!(h[0].ordinal, 2);
    assert!(e2.fill_hole(fill(H, "c", "h2")).is_ok());
    let h = e2.hole_entries(&types, &meta);
    assert_eq!(h[0].state, "filled");
    assert_eq!(h[0].filled_by.as_deref(), Some("sess-main"));
    let j = e2.into_journal();
    let (e3, _) = mk(cfg(2), Some(j));
    // fresh life: no parked branch, so the unfilled-by-projection rule drops nothing filled and shows no waiting
    let h = e3.hole_entries(&types, &meta);
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].state, "filled");
}

#[test]
fn dead_process_unfilled_hole_is_not_reported_waiting() {
    let (mut e, _l) = mk(cfg(2), None);
    let _t = e.hole(H, "n", None);
    let j = e.into_journal();
    let (e2, _) = mk(cfg(2), Some(j));
    assert!(e2.hole_entries(&Default::default(), &Default::default()).is_empty());
}

#[test]
fn prompt_is_bounded_in_utf16_units_with_arabic() {
    let (mut e, log) = mk(cfg(2), None);
    let long = "س".repeat(5000);
    let _t = e.hole(H, "n", Some(&long));
    let p = log.lock().unwrap().events.iter().find(|x| x["type"] == "hole-reached").unwrap()["prompt"].as_str().unwrap().to_string();
    assert_eq!(p.encode_utf16().count(), HOLE_PROMPT_MAX_CHARS);
    assert!(p.ends_with('…'));
    assert_eq!(bound_hole_prompt("قصير"), "قصير");
}

#[test]
fn birth_phase_stamped_on_hole_reached() {
    let (mut e, log) = mk(cfg(2), None);
    e.enter_phase("Plan");
    let _t = e.hole(H, "n", None);
    let ev = log.lock().unwrap().events.iter().find(|x| x["type"] == "hole-reached").cloned().unwrap();
    assert_eq!(ev["phaseName"], "Plan");
}
