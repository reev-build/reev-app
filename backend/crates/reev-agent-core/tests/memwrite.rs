//! Agent memory writes: propose -> approve/reject -> undo, redaction, workspace key, approval off.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Store {
    log: Mutex<Vec<String>>,
}
impl MemoryStorePort for Store {
    fn write(&self, key: &str, topic: &str, text: &str) -> Result<String, String> {
        let mut l = self.log.lock().unwrap();
        l.push(format!("w {key} {topic} {text}"));
        Ok(format!("v{}", l.len()))
    }
    fn undo(&self, key: &str, v: &str) -> Result<(), String> {
        self.log.lock().unwrap().push(format!("u {key} {v}"));
        Ok(())
    }
}

fn setup(approval: bool) -> (Engine, String, Arc<Store>) {
    let store = Arc::new(Store::default());
    let m = Arc::new(ScriptedModel::new(vec![]));
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools));
    cfg.memory_store = Some(store.clone());
    cfg.memory_approval = approval;
    let e = Engine::new(cfg);
    let id = e.handle("session/create", json!({"cwd": "/w", "workspace": {"id": "ws-1"}})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id, store)
}

fn ev_types(e: &Engine, id: &str) -> Vec<String> {
    let r = e.handle("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 500})).unwrap();
    r["events"].as_array().unwrap().iter().map(|x| x["type"].as_str().unwrap().to_string()).filter(|t| t.starts_with("memory.")).collect()
}

#[test]
fn propose_redacts_waits_then_approve_and_undo() {
    let (e, id, st) = setup(true);
    let p = e.handle("memory/propose", json!({"sessionId": id, "topic": "prefs", "text": "المستخدم يفضل العربية. api_key=sk-abcdefghijklmnop1234"})).unwrap();
    assert_eq!((p["state"].as_str(), p["workspaceKey"].as_str()), (Some("pending"), Some("ws-1")));
    assert!(p["redactions"].as_u64().unwrap() >= 1 && !p["text"].as_str().unwrap().contains("sk-abc"));
    assert!(st.log.lock().unwrap().is_empty(), "nothing written before approval");
    let pid = p["proposalId"].as_str().unwrap().to_string();
    assert_eq!(e.handle("memory/pending", json!({"sessionId": id})).unwrap()["proposals"].as_array().unwrap().len(), 1);
    let w = e.handle("memory/approve", json!({"proposalId": pid, "text": "المستخدم يفضل العربية (معدّل)"})).unwrap();
    assert_eq!(w["state"], "written");
    assert!(st.log.lock().unwrap()[0].contains("w ws-1 prefs المستخدم يفضل العربية (معدّل)"));
    assert!(e.handle("memory/approve", json!({"proposalId": pid})).is_err(), "no double write");
    let u = e.handle("memory/undo", json!({"proposalId": pid})).unwrap();
    assert_eq!(u["state"], "undone");
    assert_eq!(st.log.lock().unwrap()[1], "u ws-1 v1");
    assert_eq!(ev_types(&e, &id), ["memory.proposed", "memory.updated", "memory.undone"]);
}

#[test]
fn reject_writes_nothing() {
    let (e, id, st) = setup(true);
    let p = e.handle("memory/propose", json!({"sessionId": id, "text": "a fact"})).unwrap();
    e.handle("memory/reject", json!({"proposalId": p["proposalId"]})).unwrap();
    assert!(st.log.lock().unwrap().is_empty());
    assert!(e.handle("memory/approve", json!({"proposalId": p["proposalId"]})).is_err());
    assert_eq!(e.handle("memory/pending", json!({})).unwrap()["proposals"].as_array().unwrap().len(), 0);
}

#[test]
fn approval_off_writes_at_once_with_undo() {
    let (e, id, st) = setup(false);
    let p = e.handle("memory/propose", json!({"sessionId": id, "text": "fact"})).unwrap();
    assert_eq!(p["state"], "written");
    assert_eq!(st.log.lock().unwrap().len(), 1);
    assert!(e.handle("memory/undo", json!({"proposalId": p["proposalId"]})).is_ok());
}

#[test]
fn only_secrets_is_refused_and_no_store_errors() {
    let (e, id, _) = setup(true);
    let v: Result<Value, _> = e.handle("memory/propose", json!({"sessionId": id, "text": "   "}));
    assert!(v.is_err());
    let m = Arc::new(ScriptedModel::new(vec![]));
    let e2 = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools)));
    let id2 = e2.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    assert!(e2.handle("memory/propose", json!({"sessionId": id2, "text": "x"})).is_err());
}

/// The client boundary. The hub forwards exactly the envelopes `wire.rs` produces, as
/// `session.event` pushes (`reev-protocol/src/services/mod.rs`, `AgentBackend::attach`), so a
/// kind that the wire conversion drops is a question the user can never be asked and can never
/// answer. Before the family was routed, the four kinds a client has to answer sat in wire.rs's
/// declared-silent list (`SILENT_KINDS`), which is the dead end the catch-all used to be: the
/// engine held a pending proposal and no client ever heard about it.
#[test]
fn the_whole_family_reaches_the_client_boundary() {
    let (e, id, _) = setup(true);
    let p = e.handle("memory/propose", json!({"sessionId": id, "topic": "prefs", "text": "fact one"})).unwrap();
    let pid = p["proposalId"].as_str().unwrap().to_string();
    e.handle("memory/approve", json!({"proposalId": pid})).unwrap();
    e.handle("memory/undo", json!({"proposalId": pid})).unwrap();
    let p2 = e.handle("memory/propose", json!({"sessionId": id, "text": "fact two"})).unwrap();
    e.handle("memory/reject", json!({"proposalId": p2["proposalId"]})).unwrap();

    let w = e.handle_wire("session/events", json!({"sessionId": id, "afterSeq": 0, "limit": 500})).unwrap();
    let evs = w["events"].as_array().unwrap();
    let of = |ty: &str| evs.iter().find(|x| x["type"] == ty).unwrap_or_else(|| panic!("{ty} never reached the wire: {evs:#?}"));
    let prop = &of("memory.proposed")["payload"]["proposal"];
    assert_eq!(prop["proposalId"], p["proposalId"]);
    assert_eq!(prop["state"], "pending");
    assert_eq!(prop["topic"], "prefs");
    assert_eq!(of("memory.updated")["payload"]["proposal"]["state"], "written");
    assert_eq!(of("memory.updated")["payload"]["undoable"], true);
    assert_eq!(of("memory.undone")["payload"]["proposal"]["state"], "undone");
    assert_eq!(of("memory.rejected")["payload"]["proposal"]["proposalId"], p2["proposalId"]);
}

/// The fifth kind is the extractor's own count summary (`engine/memextract.rs:154`). It keeps its
/// declared silence, because no client reads it and a reason is written down for it in
/// `SILENT_KINDS`. Declared silence is not the old catch-all: an undeclared kind panics under
/// `cfg(test)` in `note_unrouted`, so this test passing is the proof that the silence is recorded
/// rather than forgotten.
#[test]
fn extracted_is_declared_silent_not_dropped() {
    let mut c = reev_agent_core::wire::WireConv::new("sess_x");
    let ev = Event { seq: 1, ts: 5, kind: "memory.extracted".into(), data: json!({"proposals": 2, "tokens": 40}) };
    let out = c.feed_auto(&ev, false);
    assert!(out.is_empty(), "memory.extracted has no client reader: {out:#?}");
}
