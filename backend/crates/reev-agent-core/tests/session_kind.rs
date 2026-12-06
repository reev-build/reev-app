//! A session's kind is written at creation and survives a restart. Lineage is not kind: a fork keeps its parent
//! and is still a root the user owns, so it can spawn children - before this field, the only way to ask was
//! "does it have a parent", and every fork answered yes.
use reev_agent_core::engine::ForkTarget;
use reev_agent_core::store::{FileStore, SessionStore};
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

fn req() -> SubagentRequest {
    SubagentRequest { description: "d".into(), prompt: "p".into(), agent_type: "general".into(), parent_tool_call_id: String::new() }
}

fn eng(steps: Vec<Vec<ModelEvent>>) -> (Engine, String) {
    let m = Arc::new(ScriptedModel::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(MemStore::new()), m, Arc::new(FakeTools)));
    let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    (e, id)
}

fn label(e: &Engine, id: &str) -> String {
    e.handle("session/read", json!({"sessionId": id})).unwrap()["session"]["sessionKind"].as_str().unwrap_or("<none>").to_string()
}

fn subs(e: &Engine, id: &str) -> Vec<Value> {
    e.handle("session/subagents", json!({"sessionId": id})).unwrap()["subagents"].as_array().cloned().unwrap_or_default()
}

fn go(e: &Engine, id: &str) {
    e.handle("session/send", json!({"sessionId": id, "text": "go"})).unwrap();
    assert!(e.wait_idle(id, Duration::from_secs(10)));
}

#[test]
fn a_fork_keeps_its_parent_and_can_spawn() {
    let (e, id) = eng(vec![vec![ModelEvent::Text("hi".into())], vec![ModelEvent::Text("child".into())]]);
    go(&e, &id);
    assert_eq!(label(&e, &id), "interactive");

    let f = e.fork_session(&id, ForkTarget::LatestCheckpoint, None).unwrap();
    let fid = f["forkedSessionId"].as_str().unwrap().to_string();
    // lineage survives: the row still says where it came from, and reads as a fork to the client
    assert_eq!(f["snapshot"]["session"]["parentSessionId"], id.as_str());
    assert_eq!(label(&e, &fid), "fork");
    // and it is not one of the parent's subagents
    assert!(subs(&e, &id).is_empty(), "a fork is not a subagent: {:?}", subs(&e, &id));

    // the fork can spawn. Before the kind field this was refused as "subagents cannot spawn subagents".
    let r = e.spawn_subagent(&fid, req(), false).unwrap();
    assert_eq!(label(&e, &r.child_session_id), "subagent");
    assert_eq!(subs(&e, &fid).len(), 1, "the child the fork spawned is listed under the fork");
    assert!(subs(&e, &id).is_empty(), "and not under the session the fork came from");
}

#[test]
fn a_child_run_and_a_workflow_actor_still_cannot_spawn() {
    let (e, id) = eng(vec![vec![ModelEvent::Text("child".into())], vec![ModelEvent::Text("x".into())]]);
    let r = e.spawn_subagent(&id, req(), false).unwrap();
    let err = e.spawn_subagent(&r.child_session_id, req(), false).unwrap_err();
    assert!(err.contains("subagents cannot spawn subagents"), "{err}");

    // a workflow actor is refused too, and was before the field: it also carries a parent
    let a = e.create_actor_session("/w", None, None, None, None, None, None, &id, None).unwrap();
    let aid = a["sessionId"].as_str().unwrap().to_string();
    assert_eq!(label(&e, &aid), "subagent");
    let err = e.spawn_subagent(&aid, req(), false).unwrap_err();
    assert!(err.contains("subagents cannot spawn subagents"), "{err}");
}

#[test]
fn the_kind_survives_a_restart() {
    let d = tempfile::tempdir().unwrap();
    let fid;
    {
        let store = Arc::new(FileStore::new(d.path()).unwrap());
        let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("hi".into())], vec![ModelEvent::Text("child".into())]]));
        let e = Engine::new(EngineConfig::new(store, m, Arc::new(FakeTools)));
        let id = e.handle("session/create", json!({"cwd": "/w", "mode": "yolo"})).unwrap()["sessionId"].as_str().unwrap().to_string();
        go(&e, &id);
        fid = e.fork_session(&id, ForkTarget::LatestCheckpoint, None).unwrap()["forkedSessionId"].as_str().unwrap().to_string();
    }
    // a second engine on the same store: the fork's meta comes back from disk, not from the live map
    let store = Arc::new(FileStore::new(d.path()).unwrap());
    let saved = store.load(&fid).unwrap().unwrap();
    assert_eq!(saved.meta.kind, Some(SessionKind::Main), "the kind is persisted, not re-derived on load");
    assert!(saved.meta.parent_session_id.is_some(), "and lineage is still there");
    let m = Arc::new(ScriptedModel::new(vec![vec![ModelEvent::Text("child".into())]]));
    let e2 = Engine::new(EngineConfig::new(store, m, Arc::new(FakeTools)));
    assert_eq!(label(&e2, &fid), "fork");
    e2.spawn_subagent(&fid, req(), false).unwrap();
}

#[test]
fn an_old_meta_without_the_field_keeps_the_answer_it_had() {
    let base = |extra: Value| -> SessionMeta {
        let mut v = json!({
            "sessionId": "ses1", "title": "t", "cwd": "/tmp", "model": null, "thoughtLevel": null,
            "mode": "build", "createdAt": 1, "updatedAt": 1, "messageCount": 0, "turnCount": 0,
            "usage": {"inputTokens": 0, "outputTokens": 0}
        });
        for (k, x) in extra.as_object().unwrap() { v[k] = x.clone(); }
        serde_json::from_value(v).unwrap()
    };
    // written before the field: a child stays a child, a root stays a root, neither is relabelled
    let old_child = base(json!({"parentSessionId": "ses0"}));
    assert_eq!(old_child.kind, None);
    assert_eq!(old_child.kind(), SessionKind::Subagent);
    assert_eq!(base(json!({})).kind(), SessionKind::Main);
    // and the field, when present, wins over the derivation
    assert_eq!(base(json!({"parentSessionId": "ses0", "kind": "main"})).kind(), SessionKind::Main);
    assert_eq!(base(json!({"kind": "workflow_actor"})).kind(), SessionKind::WorkflowActor);
    // the stored spelling is snake_case, which is what a hand-written or future meta will carry
    assert_eq!(serde_json::to_value(SessionKind::WorkflowActor).unwrap(), json!("workflow_actor"));

    // The label has to agree with the kind. It is what the sessions index reads to decide whether a
    // session is a conversation of its own (hub.rs index_sync_locked, and the cold seed's
    // kind_label filter), so a meta written before the field - a child to kind() - must not read as a
    // fork to the label: that published the child as a separate conversation in the sidebar.
    assert_eq!(old_child.kind_label(), "subagent", "a child is a child to both readers");
    assert_eq!(base(json!({})).kind_label(), "interactive");
    assert_eq!(
        base(json!({"parentSessionId": "ses0", "kind": "main"})).kind_label(),
        "fork",
        "a fork is the only thing that reads fork: it carries the field"
    );
}
