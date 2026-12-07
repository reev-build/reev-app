//! Memory proposals at the hub boundary. The engine emits `memory.proposed` and the session
//! service forwards whatever the wire layer produced as a `zcode-session/event` push
//! (`reev-protocol/src/services/mod.rs`, `AgentBackend::attach`), so a proposal that the wire
//! conversion drops never leaves the process: the engine holds a pending write and the client
//! is never asked. This boots the real registry over the in-process engine and reads the sink.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Store;
impl MemoryStorePort for Store {
    fn write(&self, _k: &str, _t: &str, _x: &str) -> Result<String, String> {
        Ok("v1".into())
    }
    fn undo(&self, _k: &str, _v: &str) -> Result<(), String> {
        Ok(())
    }
}

fn boot() -> (reev_protocol::services::ServiceRegistry, Engine, Arc<Mutex<Vec<(String, String, Value)>>>, tempfile::TempDir) {
    let t = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(vec![]));
    let store = Arc::new(FileStore::new(t.path().join("sessions")).unwrap());
    let mut cfg = EngineConfig::new(store, model, Arc::new(FakeTools));
    cfg.memory_store = Some(Arc::new(Store));
    cfg.memory_approval = true;
    let engine = Engine::new(cfg);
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
        // interaction pushes carry their type at event.type; engine envelopes ride a
        // `session.event` push and carry theirs one level down, at event.event.type.
        if let Some(x) = pushed.lock().unwrap().iter().find(|x| {
            x.2["event"]["type"] == kind || x.2["event"]["event"]["type"] == kind
        }) {
            return x.2.clone();
        }
        assert!(t0.elapsed() < Duration::from_secs(5), "no {kind} pushed; sink holds {:?}", pushed.lock().unwrap().iter().map(|x| x.2["event"]["type"].clone()).collect::<Vec<_>>());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_pending_proposal_is_pushed_to_the_client() {
    let (r, engine, pushed, _t) = boot();
    let call = |m: &str, p: Value| r.dispatch(&format!("host/zcode-session/{m}"), p).unwrap();
    let c = call("createSession", json!({"workspacePath": "/w", "workspaceKey": "k1", "mode": "build"})).unwrap();
    let id = c["projection"]["sessionId"].as_str().unwrap().to_string();

    // the extractor's path: engine -> memory.proposed
    let p = engine.memory_propose(&id, "prefs", "prefers Arabic").unwrap();
    assert_eq!(p["state"], "pending", "approval on by default: the write must wait");

    let push = wait_for(&pushed, "memory.proposed");
    assert_eq!(push["sessionId"], id.as_str());
    let prop = &push["event"]["event"]["payload"]["proposal"];
    assert_eq!(prop["proposalId"], p["proposalId"]);
    assert_eq!(prop["state"], "pending");
    assert_eq!(prop["text"], "prefers Arabic");
    assert_eq!(prop["topic"], "prefs");
}
