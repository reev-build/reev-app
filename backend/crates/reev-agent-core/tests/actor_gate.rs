//! Actor-only tools: `submit_result` / `escalate` are in the model's spec list of workflow actor sessions only, and the
//! tools layer is told what kind of session is calling.
use reev_agent_core::testing::*;
use reev_agent_core::types::SessionKind;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Kinds = Arc<Mutex<Vec<(String, SessionKind)>>>;
struct T(Kinds);
impl ToolRuntime for T {
    fn specs(&self, _mode: Mode) -> Vec<ToolSpec> {
        ["probe", "submit_result", "escalate", "ResolveWorkflowQuestion"].iter().map(|n| ToolSpec { name: n.to_string(), description: n.to_string(), input_schema: json!({"type": "object"}) }).collect()
    }
    fn is_mutating(&self, _c: &ToolCall) -> bool { false }
    fn permission(&self, _c: &ToolCall, _: &ToolContext) -> PermissionNeed { PermissionNeed::Allow }
    fn execute(&self, c: &ToolCall, ctx: &ToolContext, _: &Cancel) -> ToolOutput {
        self.0.lock().unwrap().push((c.name.clone(), ctx.session_kind));
        ToolOutput { content: "ok".into(), is_error: false }
    }
}
fn names(m: &ScriptedModel, i: usize) -> Vec<String> {
    m.requests.lock().unwrap()[i].tools.iter().map(|t| t.name.clone()).collect()
}

#[test]
fn only_actor_sessions_see_submit_result_and_escalate() {
    let kinds: Kinds = Arc::default();
    let model = Arc::new(ScriptedModel::new(vec![
        vec![ModelEvent::Text("main".into())],
        vec![ModelEvent::ToolCall(ToolCall { id: "c1".into(), name: "probe".into(), input: json!({}) })],
        vec![ModelEvent::Text("actor done".into())],
        vec![ModelEvent::Text("sub".into())],
    ]));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), model.clone(), Arc::new(T(kinds.clone()))));
    let main = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": main, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&main, Duration::from_secs(5)));
    let main_tools = names(&model, 0);
    assert!(main_tools.contains(&"probe".to_string()) && main_tools.contains(&"ResolveWorkflowQuestion".to_string()));
    assert!(!main_tools.contains(&"submit_result".to_string()) && !main_tools.contains(&"escalate".to_string()), "{main_tools:?}");

    let v = e.create_actor_session("/w", None, None, None, None, None, Some("actor".into()), &main, None).unwrap();
    let actor = v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(|x| x.as_str())).unwrap().to_string();
    let t = e.run_actor_turn(&actor, "go").unwrap();
    assert_eq!(t.final_text, "actor done");
    let actor_tools = names(&model, 1);
    assert!(actor_tools.contains(&"submit_result".to_string()) && actor_tools.contains(&"escalate".to_string()), "{actor_tools:?}");
    // the tools layer is told the caller is an actor
    assert_eq!(kinds.lock().unwrap().as_slice(), &[("probe".to_string(), SessionKind::WorkflowActor)]);

    // an Agent-tool style child (parent set, not an actor) is a plain subagent
    let v = e.create_session_ex("/w", None, None, None, None, None, None, None, Some(main.clone())).unwrap();
    let sub = v["sessionId"].as_str().or_else(|| v.pointer("/session/sessionId").and_then(|x| x.as_str())).unwrap().to_string();
    e.handle("session/send", json!({"sessionId": sub, "text": "x"})).unwrap();
    assert!(e.wait_idle(&sub, Duration::from_secs(5)));
    let sub_tools = names(&model, 3);
    assert!(!sub_tools.contains(&"submit_result".to_string()), "{sub_tools:?}");
}

#[test]
fn the_actor_marker_survives_a_meta_round_trip_and_defaults_off() {
    let m: SessionMeta = serde_json::from_value(json!({
        "sessionId": "s", "title": "", "cwd": "/", "model": null, "thoughtLevel": null, "mode": "build",
        "createdAt": 1, "updatedAt": 1, "messageCount": 0, "turnCount": 0, "usage": {"inputTokens": 0, "outputTokens": 0}
    })).unwrap();
    assert!(!m.workflow_actor);
    assert_eq!(m.kind(), SessionKind::Main);
    let mut a = m.clone();
    a.workflow_actor = true;
    let back: SessionMeta = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
    assert_eq!(back.kind(), SessionKind::WorkflowActor);
    let mut c = m;
    c.parent_session_id = Some("p".into());
    assert_eq!(c.kind(), SessionKind::Subagent);
}
