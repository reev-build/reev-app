use reev_agent_core::testing::*;
use reev_agent_core::*;
use reev_agent_tools::mcp_sampling::*;
use reev_agent_tools::mcp_sampling_host::*;
use serde_json::{json, Value};
use std::sync::Arc;

fn setup(reply: &str, answer: Option<&'static str>) -> (Engine, Arc<ScriptedModel>, String, SamplingGate) {
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text(reply.into()), ModelEvent::Usage(Usage { input_tokens: 7, output_tokens: 3, ..Default::default() })]]));
    let mut c = EngineConfig::new(Arc::new(MemStore::new()), m.clone(), Arc::new(FakeTools));
    c.default_model = Some("m-host".into());
    let e = Engine::new(c);
    if let Some(a) = answer {
        let e2 = e.clone();
        e.set_request_handler(Arc::new(move |id, method, p: Value| {
            assert_eq!(method, "interaction/requestPermission");
            assert_eq!(p["toolName"], "mcp_sampling");
            let e3 = e2.clone();
            std::thread::spawn(move || e3.respond(&id, json!({"decision": a})));
        }));
    }
    let sid = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    let s2 = sid.clone();
    let session: SessionOf = Arc::new(move || Some(s2.clone()));
    let gate = SamplingGate::new(["srv".to_string()], Policy::default(), Arc::new(EngineSampler { engine: e.clone(), session: session.clone() }), Arc::new(EngineApprover { engine: e.clone(), session }));
    (e, m, sid, gate)
}
fn params() -> Value {
    json!({"messages": [{"role": "user", "content": {"type": "text", "text": "لخّص: hello"}}], "systemPrompt": "be brief", "maxTokens": 100})
}

#[test]
fn approved_request_runs_on_the_host_model_isolated_from_the_session() {
    let (e, m, sid, gate) = setup("ملخص", Some("allow"));
    let r = gate.handle("srv", "sampling/createMessage", &params()).unwrap();
    assert_eq!(r["content"]["text"], "ملخص");
    assert_eq!(r["model"], "m-host");
    let req = m.requests.lock().unwrap()[0].clone();
    assert!(req.tools.is_empty());
    assert_eq!(req.system.as_deref(), Some("be brief"));
    assert_eq!(req.messages.len(), 1);
    let msgs = e.handle("session/messages", json!({"sessionId": sid})).unwrap();
    assert_eq!(msgs["total"], 0, "the session history is untouched");
    let ev = e.handle("session/events", json!({"sessionId": sid})).unwrap();
    let kinds: Vec<&str> = ev["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap()).collect();
    assert!(kinds.contains(&"permission.requested") && kinds.contains(&"mcp.sampling"));
    let u = e.handle("session/usage", json!({"sessionId": sid})).unwrap();
    assert!(u.to_string().contains('7'), "{u}");
}

#[test]
fn denied_no_host_and_unlisted_server_never_reach_the_model() {
    let (_e, m, _s, gate) = setup("x", Some("deny"));
    assert_eq!(gate.handle("srv", "sampling/createMessage", &params()).unwrap_err().0, USER_REJECTED);
    assert!(m.requests.lock().unwrap().is_empty());
    let (_e, m, _s, gate) = setup("x", None);
    assert_eq!(gate.handle("srv", "sampling/createMessage", &params()).unwrap_err().0, USER_REJECTED, "no host = no approval");
    assert!(m.requests.lock().unwrap().is_empty());
    let (_e, m, _s, gate) = setup("x", Some("allow"));
    assert_eq!(gate.handle("other", "sampling/createMessage", &params()).unwrap_err().0, USER_REJECTED);
    assert!(m.requests.lock().unwrap().is_empty());
}

#[test]
fn an_oversized_reply_is_clipped_to_the_requested_tokens() {
    let (_e, _m, _s, gate) = setup(&"ب".repeat(5000), Some("allow"));
    let mut p = params();
    p["maxTokens"] = json!(10);
    let r = gate.handle("srv", "sampling/createMessage", &p).unwrap();
    assert!(r["content"]["text"].as_str().unwrap().chars().count() <= 80);
}
