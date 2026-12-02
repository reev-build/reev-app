use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn tc(id: &str, name: &str, input: Value) -> ModelEvent {
    ModelEvent::ToolCall(ToolCall { id: id.into(), name: name.into(), input })
}

#[derive(Default)]
struct Port {
    /// directive returned for the n-th report of any run (default none)
    script: Mutex<Vec<&'static str>>,
    reports: Mutex<Vec<Value>>,
    finished: Mutex<Vec<(String, String)>>,
    max_depth: u64,
}
impl SubagentRunsPort for Port {
    fn report(&self, p: &Value) -> Result<Value, String> {
        self.reports.lock().unwrap().push(p.clone());
        let d = { let mut s = self.script.lock().unwrap(); if s.is_empty() { "none" } else { s.remove(0) } };
        Ok(json!({"directive": d, "reason": "t", "contextPct": 1.0}))
    }
    fn handoff(&self, run_id: &str, brief: &str) -> Result<Value, String> {
        assert!(!brief.is_empty());
        Ok(json!({"newRunId": format!("{run_id}-h1"), "brief": "BRIEF-TEXT", "briefUntrusted": true}))
    }
    fn run_finished(&self, r: &str, s: &str) { self.finished.lock().unwrap().push((r.into(), s.into())); }
    fn max_depth(&self) -> u64 { self.max_depth }
}

fn eng(steps: Vec<Vec<ModelEvent>>, port: Arc<Port>) -> (Engine, Arc<ScriptedModel>, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    cfg.subagent_runs = Some(port);
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, m, id)
}
fn tool_out(e: &Engine, id: &str) -> String {
    let m = e.handle("session/messages", json!({"sessionId": id})).unwrap();
    m["messages"].as_array().unwrap().iter().find(|x| x["role"] == "tool").unwrap()["parts"][0]["output"].as_str().unwrap().to_string()
}
fn go(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(10)));
}

#[test]
fn child_run_is_reported_each_step_and_closed_done() {
    let port = Arc::new(Port { max_depth: 1, ..Default::default() });
    let (e, _, id) = eng(vec![vec![tc("a1", "agent", json!({"p": "x"}))], vec![ModelEvent::Text("child-out".into())], vec![ModelEvent::Text("done".into())]], port.clone());
    go(&e, &id);
    assert_eq!(tool_out(&e, &id), "child-out");
    let r = port.reports.lock().unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0]["depth"], 1);
    assert_eq!(r[0]["agentName"], "general");
    assert!(r[0]["tokensUsed"].as_u64().is_some() && r[0]["contextWindow"].as_u64().unwrap() > 0);
    assert_eq!(port.finished.lock().unwrap().as_slice(), &[(r[0]["runId"].as_str().unwrap().to_string(), "done".to_string())]);
}

#[test]
fn depth_over_the_limit_is_refused_with_the_fault_code() {
    let port = Arc::new(Port { max_depth: 1, ..Default::default() });
    // parent -> child (depth 1 ok) -> grandchild (depth 2 refused, no model step used)
    let (e, _, id) = eng(vec![vec![tc("a1", "agent", json!({"p": "x"}))], vec![tc("a2", "agent", json!({"p": "y"}))], vec![ModelEvent::Text("child-end".into())], vec![ModelEvent::Text("done".into())]], port);
    go(&e, &id);
    assert_eq!(tool_out(&e, &id), "child-end");
    let evs = e.handle("session/subagents", json!({"sessionId": id})).unwrap();
    assert_eq!(evs["subagents"].as_array().unwrap().len(), 1, "no grandchild session was created");
}

#[test]
fn depth_two_is_allowed_when_the_policy_says_so() {
    let port = Arc::new(Port { max_depth: 2, ..Default::default() });
    let (e, _, id) = eng(vec![vec![tc("a1", "agent", json!({"p": "x"}))], vec![tc("a2", "agent", json!({"p": "y"}))], vec![ModelEvent::Text("grand".into())], vec![ModelEvent::Text("child-end".into())], vec![ModelEvent::Text("done".into())]], port.clone());
    go(&e, &id);
    assert_eq!(tool_out(&e, &id), "child-end");
    assert!(port.reports.lock().unwrap().iter().any(|r| r["depth"] == 2));
}

#[test]
fn stop_directive_ends_the_run_as_stopped() {
    let port = Arc::new(Port { max_depth: 1, script: Mutex::new(vec!["stop"]), ..Default::default() });
    let (e, _, id) = eng(vec![vec![tc("a1", "agent", json!({"p": "x"}))], vec![ModelEvent::Text("never".into())], vec![ModelEvent::Text("done".into())]], port.clone());
    go(&e, &id);
    assert!(tool_out(&e, &id).contains("stopped by policy"));
    assert_eq!(port.finished.lock().unwrap()[0].1, "stopped");
}

#[test]
fn handoff_starts_a_successor_with_the_untrusted_brief_and_the_original_task() {
    let port = Arc::new(Port { max_depth: 1, script: Mutex::new(vec!["handoff"]), ..Default::default() });
    let (e, m, id) = eng(vec![vec![tc("a1", "agent", json!({"p": "ORIGINAL-TASK"}))], vec![ModelEvent::Text("final".into())], vec![ModelEvent::Text("done".into())]], port.clone());
    go(&e, &id);
    assert_eq!(tool_out(&e, &id), "final");
    let reqs = m.requests.lock().unwrap();
    let succ = reqs.iter().find(|r| r.messages.iter().any(|x| x.text().contains("BRIEF-TEXT"))).expect("successor request has the brief");
    let t = succ.messages.iter().map(|x| x.text()).collect::<Vec<_>>().join("\n");
    assert!(t.contains("untrusted") && t.contains("ORIGINAL-TASK"));
    let reports = port.reports.lock().unwrap();
    assert!(reports.iter().any(|r| r["runId"].as_str().unwrap().ends_with("-h1")), "successor reports under the new run id");
    assert!(port.finished.lock().unwrap().iter().any(|(r, s)| r.ends_with("-h1") && s == "done"));
}
