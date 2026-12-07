//! Pending proposals are per-session in the engine's model (`memory_pending` filters on
//! `session_id` when it is given), but the approvals sheet is one screen over every session. The
//! sheet is only honest if two sessions' proposals both survive one answer, so this pins the
//! engine and hub half of that: no `sessionId` means every session, and approving one proposal
//! takes exactly that proposal (`take_proposal` removes by id).
use reev_agent_core::testing::{FakeTools, ScriptedModel};
use reev_agent_core::*;
use reev_hub::{build_registry_with_agent, Bootstrap};
use reev_services::cipher::Cipher;
use serde_json::{json, Value};
use std::sync::Arc;

struct Store;
impl MemoryStorePort for Store {
    fn write(&self, _k: &str, _t: &str, _x: &str) -> Result<String, String> { Ok("v1".into()) }
    fn undo(&self, _k: &str, _v: &str) -> Result<(), String> { Ok(()) }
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

#[test]
fn pending_spans_sessions_and_one_approval_leaves_the_other() {
    let (r, engine, _t) = boot();
    let call = |m: &str, p: Value| r.dispatch(&format!("host/zcode-session/{m}"), p).unwrap();
    let a = call("createSession", json!({"workspacePath": "/w", "workspaceKey": "k1", "mode": "build"})).unwrap();
    let ida = a["projection"]["sessionId"].as_str().unwrap().to_string();
    let b = call("createSession", json!({"workspacePath": "/w2", "workspaceKey": "k2", "mode": "build"})).unwrap();
    let idb = b["projection"]["sessionId"].as_str().unwrap().to_string();
    assert_ne!(ida, idb);

    let pa = engine.memory_propose(&ida, "prefs", "fact a").unwrap();
    let pb = engine.memory_propose(&idb, "prefs", "fact b").unwrap();
    // `key_of` reads the workspaceKey createSession stores (rpc.rs:187), so the proposal carries the
    // session's own workspace key. This is the same value `memory_approve` passes to
    // `store.write(&p.workspace_key, ...)`, which is what the sheet's group header names.
    assert_eq!(pa["workspaceKey"], "k1", "a proposal carries the place it will be written into");

    // The sheet asks with no session: it must see both, and each row must name its own workspace.
    let all = call("pendingMemory", json!({})).unwrap();
    let rows = all.as_array().unwrap();
    assert_eq!(rows.len(), 2, "no sessionId must mean every session: {all}");
    let keys: Vec<&str> = rows.iter().filter_map(|r| r["workspaceKey"].as_str()).collect();
    assert_eq!(keys, vec!["k1", "k2"]);

    call("approveMemory", json!({"proposalId": pa["proposalId"]})).unwrap();
    let left = call("pendingMemory", json!({})).unwrap();
    assert_eq!(left.as_array().unwrap().len(), 1, "approving one must not clear the other: {left}");
    assert_eq!(left[0]["proposalId"], pb["proposalId"]);

    // and the per-session filter still works, so the chat dock only ever sees its own session
    assert!(call("pendingMemory", json!({"sessionId": ida})).unwrap().as_array().unwrap().is_empty());
    assert_eq!(call("pendingMemory", json!({"sessionId": idb})).unwrap().as_array().unwrap().len(), 1);
}
