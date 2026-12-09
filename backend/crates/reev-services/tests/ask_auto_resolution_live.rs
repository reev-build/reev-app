//! The switch has to reach the engine that is running, not only the file the next boot reads.
//!
//! `setting/update` persisted `askUserQuestionAutoResolutionEnabled` and told the UI it had changed while
//! the engine kept counting: a person turned auto-resolution off, the screen agreed, and the countdown
//! answered the question anyway. The host that owns the engine attaches `set_ask_auto_resolution`; this
//! asserts the write reaches it, with the value the person chose.
use reev_services::cipher::Cipher;
use reev_services::rpc::Services;
use serde_json::json;
use std::sync::{Arc, Mutex};

#[test]
fn a_settings_write_reaches_the_running_engine() {
    let d = tempfile::tempdir().unwrap();
    let svcs = Services::open(&d.path().join("hub-state"), Cipher::from_secret("t"), vec![]);
    let seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    svcs.set_ask_auto_resolution(Arc::new(move |on: bool| {
        s2.lock().unwrap_or_else(|e| e.into_inner()).push(on);
        0
    }));
    svcs.call("setting", "update", &[json!({"askUserQuestionAutoResolutionEnabled": false})]).unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![false], "the running engine hears the switch");
    svcs.call("setting", "update", &[json!({"askUserQuestionAutoResolutionEnabled": true})]).unwrap();
    assert_eq!(*seen.lock().unwrap(), vec![false, true], "and it hears it turn back on");
}

#[test]
fn an_unrelated_settings_write_does_not_touch_the_switch() {
    let d = tempfile::tempdir().unwrap();
    let svcs = Services::open(&d.path().join("hub-state"), Cipher::from_secret("t"), vec![]);
    let seen: Arc<Mutex<Vec<bool>>> = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    svcs.set_ask_auto_resolution(Arc::new(move |on: bool| {
        s2.lock().unwrap_or_else(|e| e.into_inner()).push(on);
        0
    }));
    svcs.call("setting", "update", &[json!({"keepAwake": true})]).unwrap_or(serde_json::Value::Null);
    assert!(seen.lock().unwrap().is_empty(), "a write that does not name the switch must not apply it");
}
