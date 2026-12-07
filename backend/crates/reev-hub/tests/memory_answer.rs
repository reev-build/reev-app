//! The answer half of the memory approval flow: `approveMemory` / `rejectMemory` /
//! `undoMemory` / `pendingMemory` on the `zcode-session` channel reach the engine's
//! `memory/*` RPCs, so a proposal dock's buttons do something instead of naming a dead command.
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;

struct Store;
impl MemoryStorePort for Store {
    fn write(&self, _k: &str, _t: &str, _x: &str) -> Result<String, String> {
        Ok("v1".into())
    }
    fn undo(&self, _k: &str, _v: &str) -> Result<(), String> {
        Ok(())
    }
}

fn boot() -> (reev_protocol::services::ServiceRegistry, Engine, tempfile::TempDir) {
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
    (r, engine, t)
}

/// The answer half: the same proposal is approved, undone and listed back through the session
/// service, so the dock's buttons reach the engine and not a dead command name.
#[test]
fn the_proposal_is_answered_through_the_session_service() {
    let (r, engine, _t) = boot();
    let call = |m: &str, p: Value| r.dispatch(&format!("host/zcode-session/{m}"), p).unwrap();
    let c = call("createSession", json!({"workspacePath": "/w", "workspaceKey": "k1", "mode": "build"})).unwrap();
    let id = c["projection"]["sessionId"].as_str().unwrap().to_string();
    let p = engine.memory_propose(&id, "prefs", "prefers Arabic").unwrap();
    let pid = p["proposalId"].as_str().unwrap();

    let pend = call("pendingMemory", json!({"sessionId": id})).unwrap();
    assert_eq!(pend.as_array().unwrap().len(), 1, "pendingMemory returns the bare proposal list: {pend}");

    let w = call("approveMemory", json!({"proposalId": pid})).unwrap();
    assert_eq!(w["state"], "written");
    // the host refuses a second approval: the surface must show that, not a fake success
    assert!(call("approveMemory", json!({"proposalId": pid})).is_err());
    let u = call("undoMemory", json!({"proposalId": pid})).unwrap();
    assert_eq!(u["state"], "undone");
    assert!(call("pendingMemory", json!({"sessionId": id})).unwrap().as_array().unwrap().is_empty());
}
