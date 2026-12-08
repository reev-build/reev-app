use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[derive(Default)]
struct Port {
    directives: Mutex<Vec<Value>>,
    started: Mutex<Vec<(String, String)>>,
    approvals: Mutex<Vec<(String, String)>>,
    finished: Mutex<Vec<(String, String, String, Vec<String>)>>,
    status: Mutex<HashMap<String, String>>,
    recovered: Mutex<u32>,
    /// scheduler-side cap: exceeded once `turns` reaches it
    cap_turns: Mutex<Option<u64>>,
    off_peak_seen: Mutex<Vec<bool>>,
}
impl AutomationPort for Port {
    fn recover(&self, _: i64) -> usize { *self.recovered.lock().unwrap() += 1; 0 }
    fn tick(&self, _: i64) -> Result<Vec<Value>, String> { Ok(std::mem::take(&mut *self.directives.lock().unwrap())) }
    fn run_started(&self, r: &str, s: &str) { self.started.lock().unwrap().push((r.into(), s.into())); }
    fn needs_approval(&self, r: &str, w: &str, _: i64) -> Option<Value> {
        self.approvals.lock().unwrap().push((r.into(), w.into()));
        self.status.lock().unwrap().insert(r.into(), "needs_approval".into());
        Some(json!({"kind": "approval", "runId": r}))
    }
    fn run_finished(&self, r: &str, st: &str, sum: &str, files: &[String], _: f64, _: i64, _: i64) -> Option<Value> {
        self.finished.lock().unwrap().push((r.into(), st.into(), sum.into(), files.to_vec()));
        Some(json!({"kind": "finished", "runId": r}))
    }
    fn run_status(&self, r: &str) -> Option<String> { self.status.lock().unwrap().get(r).cloned() }
    fn tick_with(&self, now: i64, off_peak: bool) -> Result<Vec<Value>, String> { self.off_peak_seen.lock().unwrap().push(off_peak); self.tick(now) }
    fn budget_check(&self, _r: &str, turns: u64, _t: u64, _u: f64) -> Option<String> {
        self.cap_turns.lock().unwrap().filter(|c| turns >= *c).map(|_| "maxTurns".to_string())
    }
}

fn directive(run: &str, profile: &str, budget: Value) -> Value {
    json!({"runId": run, "automationId": "a1", "name": "صباح الخير", "prompt": "افحص الـ repo", "workspace": "/w", "model": null, "permissionProfile": profile, "budget": budget, "unattended": true})
}
fn ok_budget() -> Value { json!({"maxTurns": 20, "maxTokens": 1_000_000, "maxUsd": 5}) }

fn setup(steps: Vec<Vec<ModelEvent>>, tools: Arc<dyn ToolRuntime>) -> (Engine, Arc<Port>, Arc<AutomationRunner>, Arc<Mutex<Vec<Value>>>) {
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), Arc::new(ScriptedModel::new(steps)), tools));
    let port = Arc::new(Port::default());
    let pushes = Arc::new(Mutex::new(vec![]));
    let p2 = pushes.clone();
    let r = AutomationRunner::new(e.clone(), port.clone(), Arc::new(move |v| p2.lock().unwrap().push(v.clone())));
    (e, port, r, pushes)
}

fn until(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() { return true; }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn tick_until_finished(r: &Arc<AutomationRunner>, port: &Arc<Port>) -> bool {
    until(|| { r.tick(1_000); !port.finished.lock().unwrap().is_empty() })
}

#[test]
fn a_directive_runs_a_tagged_unattended_session_and_reports_the_end() {
    let (e, port, r, pushes) = setup(vec![vec![ModelEvent::Text("كله تمام".into())]], Arc::new(FakeTools));
    assert_eq!(*port.recovered.lock().unwrap(), 1, "recover once at startup");
    port.directives.lock().unwrap().push(directive("run-1", "readonly", ok_budget()));
    assert_eq!(r.tick(1_000), 1);
    let (run, sid) = port.started.lock().unwrap()[0].clone();
    assert_eq!(run, "run-1");
    assert!(tick_until_finished(&r, &port));
    let f = port.finished.lock().unwrap()[0].clone();
    assert_eq!((f.0.as_str(), f.1.as_str(), f.2.as_str()), ("run-1", "ok", "كله تمام"));
    assert_eq!(pushes.lock().unwrap().len(), 1);
    assert!(r.active_runs().is_empty());
    let list = e.handle("session/list", json!({})).unwrap();
    let row = list["sessions"].as_array().unwrap().iter().find(|x| x["sessionId"] == sid.as_str()).cloned().unwrap();
    assert!(format!("{row}").contains("plan"), "readonly profile = plan mode: {row}");
}

#[test]
fn the_step_budget_stops_the_run_and_it_fails_with_the_reason() {
    let steps: Vec<Vec<ModelEvent>> = (0..10).map(|i| vec![tc(&format!("c{i}"), "echo", json!({}))]).collect();
    let (_e, port, r, _) = setup(steps, Arc::new(FakeTools));
    port.directives.lock().unwrap().push(directive("run-b", "acceptEdits", json!({"maxTurns": 3, "maxTokens": 1_000_000, "maxUsd": 5})));
    r.tick(1);
    assert!(tick_until_finished(&r, &port));
    let f = port.finished.lock().unwrap()[0].clone();
    assert_eq!(f.1, "failed");
    assert!(f.2.contains("budget exceeded: 3 model steps"), "{}", f.2);
}

#[test]
fn a_missing_budget_cap_refuses_to_run() {
    let (_e, port, r, _) = setup(vec![vec![ModelEvent::Text("x".into())]], Arc::new(FakeTools));
    port.directives.lock().unwrap().push(directive("run-c", "readonly", json!({"maxTurns": 3})));
    r.tick(1);
    let f = port.finished.lock().unwrap()[0].clone();
    assert_eq!(f.1, "failed");
    assert!(f.2.contains("budget caps are mandatory"));
    assert!(port.started.lock().unwrap().is_empty(), "no session was created");
}

#[test]
fn a_prompting_tool_parks_the_run_and_a_denial_lets_it_finish() {
    // restricted = build mode: the write tool asks. No host is attached: the run parks instead of being denied.
    let steps = vec![vec![tc("c1", "write", json!({"path": "/w/a.txt"}))], vec![ModelEvent::Text("تم".into())]];
    let (_e, port, r, pushes) = setup(steps, Arc::new(FakeTools));
    port.directives.lock().unwrap().push(directive("run-p", "restricted", ok_budget()));
    r.tick(1);
    assert!(until(|| !port.approvals.lock().unwrap().is_empty()), "needsApproval reported");
    assert!(port.approvals.lock().unwrap()[0].1.starts_with("write"));
    assert!(pushes.lock().unwrap().iter().any(|p| p["kind"] == "approval"));
    r.tick(2);
    assert!(port.finished.lock().unwrap().is_empty(), "parked, not finished");
    assert!(r.resolve_approval("run-p", false));
    assert!(tick_until_finished(&r, &port));
    let f = port.finished.lock().unwrap()[0].clone();
    assert_eq!(f.1, "ok");
    assert_eq!(f.3, vec!["/w/a.txt".to_string()], "attempted write is listed as touched");
}

#[test]
fn a_cancelled_run_is_stopped_and_denied() {
    let steps = vec![vec![tc("c1", "write", json!({"path": "/w/b.txt"}))], vec![ModelEvent::Text("x".into())]];
    let (_e, port, r, _) = setup(steps, Arc::new(FakeTools));
    port.directives.lock().unwrap().push(directive("run-x", "restricted", ok_budget()));
    r.tick(1);
    assert!(until(|| !port.approvals.lock().unwrap().is_empty()));
    port.status.lock().unwrap().insert("run-x".into(), "cancelled".into()); // 24h timeout or user cancel in the store
    assert!(tick_until_finished(&r, &port));
    assert_eq!(port.finished.lock().unwrap()[0].1, "cancelled");
}

struct Open;
impl ToolRuntime for Open {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> { vec![] }
    fn permission(&self, _c: &ToolCall, _x: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn execute(&self, c: &ToolCall, _x: &ToolContext, _k: &Cancel) -> ToolOutput { ToolOutput { content: format!("ran {}", c.name), is_error: false } }
}

#[test]
fn the_taint_rule_holds_even_with_bypass_permissions() {
    let steps = vec![vec![tc("c1", "WebFetch", json!({}))], vec![tc("c2", "send_email", json!({}))], vec![ModelEvent::Text("done".into())]];
    let (e, port, r, _) = setup(steps, Arc::new(Open));
    port.directives.lock().unwrap().push(directive("run-t", "bypassPermissions", ok_budget()));
    r.tick(1);
    // yolo would normally never ask; the unattended run parks on the send after reading untrusted content
    assert!(until(|| !port.approvals.lock().unwrap().is_empty()), "send after untrusted content needs approval");
    assert!(port.approvals.lock().unwrap()[0].1.contains("send_email"));
    assert!(r.resolve_approval("run-t", false));
    assert!(tick_until_finished(&r, &port));
    let sid = port.started.lock().unwrap()[0].1.clone();
    let m = e.handle("session/messages", json!({"sessionId": sid})).unwrap();
    assert!(format!("{m}").contains("denied by user"));
}

#[test]
fn profiles_map_to_the_most_restrictive_mode() {
    use reev_agent_core::automation::mode_for_profile;
    assert_eq!(mode_for_profile("readonly"), Mode::Plan);
    assert_eq!(mode_for_profile("unknown"), Mode::Plan);
    assert_eq!(mode_for_profile("restricted"), Mode::Build);
    assert_eq!(mode_for_profile("acceptEdits"), Mode::Edit);
    assert_eq!(mode_for_profile("bypassPermissions"), Mode::Yolo);
}

#[test]
fn the_scheduler_budget_check_runs_per_step_and_stops_the_run() {
    let steps: Vec<Vec<ModelEvent>> = (0..10).map(|i| vec![tc(&format!("c{i}"), "echo", json!({}))]).collect();
    let (_e, port, r, _) = setup(steps, Arc::new(FakeTools));
    *port.cap_turns.lock().unwrap() = Some(2);
    port.directives.lock().unwrap().push(directive("run-s", "acceptEdits", ok_budget()));
    r.tick(1);
    assert!(tick_until_finished(&r, &port));
    let f = port.finished.lock().unwrap()[0].clone();
    assert_eq!(f.1, "failed");
    assert!(f.2.contains("scheduler maxTurns"), "{}", f.2);
}

#[test]
fn tick_passes_the_off_peak_window_state() {
    let (_e, port, r, _) = setup(vec![], Arc::new(FakeTools));
    r.tick(1);
    r.set_off_peak(Arc::new(|| false));
    r.tick(2);
    assert_eq!(*port.off_peak_seen.lock().unwrap(), vec![true, false], "open by default, then the probe's answer");
}
