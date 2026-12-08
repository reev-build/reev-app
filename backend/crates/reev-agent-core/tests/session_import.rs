//! `session/import`: the seeding path an importer calls, and the three promises it makes - no model call, an
//! id that makes a retry a collision instead of a second copy, and the source's own times on the row.

use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

fn engine(script: Vec<Vec<ModelEvent>>) -> (Engine, Arc<ScriptedModel>, Arc<FakeHooks>) {
    let model = Arc::new(ScriptedModel::new(script));
    let hooks = Arc::new(FakeHooks { seen: Mutex::new(vec![]), block_tool: None });
    let mut cfg = EngineConfig::new(Arc::new(MemStore::new()), model.clone(), Arc::new(FakeTools));
    cfg.hooks = Some(hooks.clone());
    (Engine::new(cfg), model, hooks)
}

fn claude(messages: serde_json::Value, title: &str) -> serde_json::Value {
    json!({"source": "claudeCode", "title": title, "messages": messages})
}

fn messages_of(e: &Engine, sid: &str) -> Vec<serde_json::Value> {
    let r = e.handle("session/messages", json!({"sessionId": sid})).unwrap();
    r.as_array().cloned().or_else(|| r["messages"].as_array().cloned()).unwrap()
}

#[test]
fn an_import_writes_the_history_and_costs_no_model_call() {
    // A script with one answer in it, so the "no model call" assertion is not the silence of an engine that could
    // not have answered anyway: the positive control at the end proves this fixture does record requests.
    let (e, model, hooks) = engine(vec![vec![ModelEvent::Text("ok".into())]]);
    let r = e
        .handle(
            "session/import",
            json!({"sessionId": "ses_claude-4f1c", "cwd": "/w/proj", "importedHistory": claude(
                json!([
                    {"role": "user", "content": "why does the build fail", "timestamp": 500},
                    {"role": "assistant", "content": "the lockfile is stale", "timestamp": 600}
                ]),
                "build failure")}),
        )
        .unwrap();
    assert_eq!(r["imported"], json!(true));
    assert_eq!(r["alreadyImported"], json!(false));
    assert_eq!(r["sessionId"], json!("ses_claude-4f1c"));
    assert_eq!(r["messageCount"], json!(2));
    // The whole point of importing history instead of replaying it: no turn, so no request.
    assert!(model.requests.lock().unwrap().is_empty(), "an import must not call the model");
    assert_eq!(r["session"]["turnCount"], json!(0));
    assert_eq!(r["session"]["title"], json!("build failure"));
    // History, not a session the user just opened: a SessionStart hook has nothing to greet.
    assert!(hooks.seen.lock().unwrap().is_empty(), "an import must not run the SessionStart hook: {:?}", hooks.seen.lock().unwrap());
    let msgs = messages_of(&e, "ses_claude-4f1c");
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0]["role"], json!("user"));
    assert_eq!(msgs[1]["role"], json!("assistant"));
    // Positive control: the same engine does record a request once a turn is actually run.
    e.handle("session/send", json!({"sessionId": "ses_claude-4f1c", "text": "and then?"})).unwrap();
    assert!(e.wait_idle("ses_claude-4f1c", std::time::Duration::from_secs(5)));
    assert_eq!(model.requests.lock().unwrap().len(), 1, "the recorder is live in this fixture");
}

#[test]
fn the_row_carries_the_source_times_not_the_import_time() {
    let (e, _m, _h) = engine(vec![]);
    let before = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
    let r = e
        .handle(
            "session/import",
            json!({"sessionId": "ses_claude-times", "cwd": "/w", "importedHistory": json!({"source": "claudeCode", "createdAt": 1000, "messages": [
                {"role": "user", "content": "a", "timestamp": 2000},
                {"role": "assistant", "content": "b", "timestamp": 9000}
            ]})}),
        )
        .unwrap();
    assert_eq!(r["session"]["createdAt"], json!(1000));
    assert_eq!(r["session"]["updatedAt"], json!(9000));
    assert!(r["session"]["updatedAt"].as_u64().unwrap() < before, "the row must not read as brand new");
    // and it is what the list hands the sidebar, which is where the sort reads it
    let list = e.handle("session/list", json!({})).unwrap();
    let row = list["sessions"].as_array().unwrap().iter().find(|s| s["sessionId"] == json!("ses_claude-times")).expect("imported row is listed");
    assert_eq!(row["createdAt"], json!(1000));
    assert_eq!(row["updatedAt"], json!(9000));
}

#[test]
fn a_second_import_of_the_same_source_is_already_imported_and_adds_nothing() {
    let (e, _m, _h) = engine(vec![]);
    let params = json!({"sessionId": "ses_claude-twice", "cwd": "/w", "importedHistory": claude(
        json!([{"role": "user", "content": "one", "timestamp": 10}, {"role": "assistant", "content": "two", "timestamp": 20}]),
        "t")});
    let first = e.handle("session/import", params.clone()).unwrap();
    assert_eq!(first["imported"], json!(true));
    let second = e.handle("session/import", params).expect("a collision is an answer, not a failure");
    assert_eq!(second["imported"], json!(false));
    assert_eq!(second["alreadyImported"], json!(true));
    assert_eq!(second["sessionId"], json!("ses_claude-twice"));
    assert_eq!(messages_of(&e, "ses_claude-twice").len(), 2, "a re-import must not double the history");
}

#[test]
fn a_refused_import_leaves_no_session_and_the_same_id_can_be_retried() {
    let (e, _m, _h) = engine(vec![]);
    let bad = e.handle("session/import", json!({"sessionId": "ses_claude-retry", "cwd": "/w", "importedHistory": claude(
        json!([{"role": "system", "content": "not a message role"}]), "t")}));
    assert!(bad.is_err());
    assert!(e.handle("session/read", json!({"sessionId": "ses_claude-retry"})).is_err(), "a refused import must not leave a half-made session");
    let good = e.handle("session/import", json!({"sessionId": "ses_claude-retry", "cwd": "/w", "importedHistory": claude(
        json!([{"role": "user", "content": "ok", "timestamp": 5}]), "t")})).unwrap();
    assert_eq!(good["imported"], json!(true));
}

#[test]
fn an_import_with_no_messages_is_refused() {
    let (e, _m, _h) = engine(vec![]);
    let r = e.handle("session/import", json!({"sessionId": "ses_claude-empty", "cwd": "/w", "importedHistory": claude(json!([]), "t")}));
    assert!(r.is_err(), "an empty import would be a row with no history");
    assert!(e.handle("session/read", json!({"sessionId": "ses_claude-empty"})).is_err());
}

#[test]
fn an_id_the_engine_cannot_adopt_is_refused_rather_than_aliased() {
    let (e, _m, _h) = engine(vec![]);
    // An aliased import would be unfindable by the id the importer derived, and every retry would import again.
    let r = e.handle("session/import", json!({"sessionId": "claude-4f1c", "cwd": "/w", "importedHistory": claude(
        json!([{"role": "user", "content": "x", "timestamp": 1}]), "t")}));
    assert!(r.is_err());
    assert!(e.handle("session/read", json!({"sessionId": "claude-4f1c"})).is_err());
}

#[test]
fn a_session_created_the_ordinary_way_still_fires_the_start_hook() {
    // The quiet flag belongs to the import, not to creation: this is the control that keeps it from swallowing
    // every new session's hook.
    let (e, _m, hooks) = engine(vec![]);
    e.handle("session/create", json!({"cwd": "/w", "sessionId": "sess_plain"})).unwrap();
    assert_eq!(hooks.seen.lock().unwrap().iter().filter(|(n, _)| n == "session_start").count(), 1);
}
