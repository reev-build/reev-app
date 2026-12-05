//! Two listeners on one engine: the hub's, and a second caller's (the CLI's one-shot prompt path).
//!
//! The engine used to hold a single notification slot. A second caller that set a handler silently took
//! it from the hub: the CLI works, the app goes quiet, and nothing on screen names the cause. These tests
//! pin the two halves of the fix: `set` still replaces (existing callers keep their meaning), `add`
//! appends, and both listeners see the same stream.
use reev_agent_core::testing::*;
use reev_agent_core::*;
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Seen = Arc<Mutex<Vec<String>>>;

fn engine_with(steps: Vec<Vec<ModelEvent>>) -> (tempfile::TempDir, Engine) {
    let d = tempfile::tempdir().unwrap();
    let model = Arc::new(ScriptedModel::new(steps));
    let e = Engine::new(EngineConfig::new(Arc::new(FileStore::new(d.path()).unwrap()), model, Arc::new(FakeTools)));
    (d, e)
}

fn listener() -> (Seen, NotifyFn) {
    let seen: Seen = Default::default();
    let s = seen.clone();
    (seen, Arc::new(move |m: &str, _p: serde_json::Value| s.lock().unwrap_or_else(|e| e.into_inner()).push(m.to_string())))
}

fn run_turn(e: &Engine) -> String {
    let id = e.handle("session/create", json!({"cwd": "/w"})).unwrap()["sessionId"].as_str().unwrap().to_string();
    e.handle("session/send", json!({"sessionId": id, "text": "hi"})).unwrap();
    assert!(e.wait_idle(&id, Duration::from_secs(10)), "turn did not finish");
    id
}

fn names(s: &Seen) -> Vec<String> {
    s.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[test]
fn an_added_listener_does_not_take_the_installed_one_slot() {
    let (_d, e) = engine_with(vec![vec![ModelEvent::Text("hi".into())]]);
    let (hub, hub_f) = listener();
    let (cli, cli_f) = listener();
    e.set_notification_handler(hub_f);
    e.add_notification_handler(cli_f);
    run_turn(&e);

    let h = names(&hub);
    let c = names(&cli);
    assert!(!h.is_empty(), "the installed listener got nothing: {h:?}");
    assert!(h.iter().any(|m| m == "state/updated"), "the installed listener missed state/updated: {h:?}");
    assert_eq!(h, c, "both listeners must see the same stream\nhub: {h:?}\ncli: {c:?}");
}

#[test]
fn set_still_replaces_and_add_appends_after_it() {
    let (_d, e) = engine_with(vec![vec![ModelEvent::Text("hi".into())]]);
    let (first, first_f) = listener();
    let (second, second_f) = listener();
    let (third, third_f) = listener();
    e.set_notification_handler(first_f);
    e.set_notification_handler(second_f); // replace: `first` must go quiet
    e.add_notification_handler(third_f); // append: both live listeners hear it
    run_turn(&e);

    let f = names(&first);
    let s = names(&second);
    let t = names(&third);
    assert!(f.is_empty(), "a replaced listener still hears events: {f:?}");
    assert!(!s.is_empty(), "the replacing listener got nothing: {s:?}");
    assert_eq!(s, t, "set and add must differ only in replace-vs-append\nsecond: {s:?}\nthird: {t:?}");
}
