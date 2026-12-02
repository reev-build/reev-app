#![allow(clippy::type_complexity)]
//! Hub switch: `zcode-session` served by the in-process agent engine, no child process.
//! Responses follow the service interface (bare arrays, snapshots) over CLI shapes; permission and
//! user-input asks are pushed on the `zcode-session` channel and answered with `resolveInteraction`.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn boot(steps: Vec<Vec<ModelEvent>>) -> (reev_protocol::services::ServiceRegistry, Engine, Arc<Mutex<Vec<(String, String, Value)>>>, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let engine = Engine::new(EngineConfig::new(store, model, Arc::new(FakeTools)));
    let client = Arc::new(InProcessClient::new(engine.clone()));
    let r = build_registry_with_agent(
        Bootstrap { home: t.path().join("home"), data_dir: t.path().join("data"), cipher: Cipher::from_secret("s"), oauth_adapters: vec![], runtime: None, agent: None, search: None },
        client,
    );
    let pushed: Arc<Mutex<Vec<(String, String, Value)>>> = Arc::default();
    let p2 = pushed.clone();
    r.set_event_sink(Arc::new(move |c, e, d| p2.lock().unwrap().push((c.to_string(), e.to_string(), d))));
    (r, engine, pushed, t)
}

fn wait_for(pushed: &Arc<Mutex<Vec<(String, String, Value)>>>, kind: &str) -> Value {
    let t0 = std::time::Instant::now();
    loop {
        if let Some(x) = pushed.lock().unwrap().iter().find(|x| x.2["event"]["type"] == kind) {
            return x.2.clone();
        }
        assert!(t0.elapsed() < Duration::from_secs(5), "no {kind} pushed");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn session_service_runs_on_in_process_engine() {
    let (r, engine, _, _t) = boot(vec![vec![ModelEvent::Text("أهلا".into())]]);
    let call = |m: &str, p: Value| r.dispatch(&format!("host/zcode-session/{m}"), p).unwrap();
    let c = call("createSession", json!({"workspacePath": "/w/مشروع", "workspaceKey": "k1", "mode": "build"})).unwrap();
    let id = c["projection"]["sessionId"].as_str().unwrap().to_string();
    assert!(id.starts_with("sess_"));
    assert_eq!(c["session"]["workspace"]["workspaceKey"], "k1");
    assert_eq!(c["protocol"]["name"], "ZCode Protocol");
    let sent = call("sendMessage", json!({"sessionId": id, "content": "مرحبا"})).unwrap();
    assert_eq!(sent["accepted"], true);
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    // service interface: bare arrays of {info, parts}
    let m = call("readSessionMessages", json!({"sessionId": id})).unwrap();
    assert_eq!(m.as_array().unwrap().len(), 2);
    assert_eq!(m[1]["parts"].as_array().unwrap().iter().find(|p| p["type"] == "text").unwrap()["text"], "أهلا");
    let ev = call("readSessionEvents", json!({"sessionId": id})).unwrap();
    assert!(ev.as_array().unwrap().iter().any(|e| e["type"] == "turn.completed"));
    let l = call("listSessions", json!({"workspacePath": "/w/مشروع", "workspaceKey": "k1"})).unwrap();
    assert_eq!(l[0]["title"], "مرحبا");
    let snap = call("setMode", json!({"sessionId": id, "mode": "plan"})).unwrap();
    assert_eq!(snap["session"]["mode"], "plan");
    assert_eq!(call("readSession", json!({"sessionId": id})).unwrap()["settings"]["mode"]["current"], "plan");
    assert!(call("readSession", json!({"sessionId": "nope"})).is_err());
    assert_eq!(call("closeSession", json!({"sessionId": id})).unwrap(), Value::Null);
}

#[test]
fn permission_and_user_input_asks_are_pushed_and_answered() {
    let tc = |id: &str, n: &str, i: Value| ModelEvent::ToolCall(ToolCall { id: id.into(), name: n.into(), input: i });
    let (r, engine, pushed, _t) = boot(vec![vec![tc("c1", "write", json!({"p": 1}))], vec![tc("c2", "ask", json!({"q": "لون؟"}))], vec![ModelEvent::Text("خلصت".into())]]);
    let call = |m: &str, p: Value| r.dispatch(&format!("host/zcode-session/{m}"), p).unwrap();
    let c = call("createSession", json!({"workspacePath": "/w", "workspaceKey": "k", "mode": "build"})).unwrap();
    let id = c["projection"]["sessionId"].as_str().unwrap().to_string();
    call("sendMessage", json!({"sessionId": id, "content": "go"})).unwrap();

    let p = wait_for(&pushed, "permission.request");
    assert_eq!(p["sessionId"], id.as_str());
    let req = &p["event"]["request"];
    assert_eq!(req["toolName"], "write");
    let opts: Vec<&str> = req["options"].as_array().unwrap().iter().map(|o| o["optionId"].as_str().unwrap()).collect();
    assert_eq!(opts, ["allow_once", "allow_session", "deny"]);
    let rid = req["requestId"].as_str().unwrap();
    assert!(call("resolveInteraction", json!({"requestId": rid, "answer": {"optionId": "bogus"}})).is_err());
    call("resolveInteraction", json!({"requestId": rid, "answer": {"optionId": "allow_once"}})).unwrap();
    // answering twice is rejected
    assert!(call("resolveInteraction", json!({"requestId": rid, "answer": {"optionId": "allow_once"}})).is_err());

    let u = wait_for(&pushed, "userInput.request");
    let uid = u["event"]["request"]["requestId"].as_str().unwrap();
    assert_eq!(u["event"]["request"]["prompt"], "لون؟");
    call("resolveInteraction", json!({"requestId": uid, "answer": {"action": "accept", "content": {"answer": "أزرق"}}})).unwrap();
    assert!(engine.wait_idle(&id, Duration::from_secs(5)));
    let m = engine.handle("session/messages", json!({"sessionId": id})).unwrap();
    let outs: Vec<String> = m["messages"].as_array().unwrap().iter().filter(|x| x["role"] == "tool").map(|x| x["parts"][0]["output"].as_str().unwrap().to_string()).collect();
    assert!(outs[0].starts_with("write:"), "{outs:?}");
    assert!(outs[1].starts_with("accept:") && outs[1].contains("أزرق"), "{outs:?}");
    assert!(pushed.lock().unwrap().iter().any(|x| x.2["event"]["type"] == "state.updated"));
}
