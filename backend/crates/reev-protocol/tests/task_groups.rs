#![allow(clippy::type_complexity)]
use reev_protocol::services::ServiceRegistry;
use reev_protocol::services_taskgroups::register_task_groups;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

fn setup() -> (tempfile::TempDir, ServiceRegistry, Arc<Mutex<Vec<(String, String, Value)>>>) {
    let d = tempfile::tempdir().unwrap();
    let mut r = ServiceRegistry::with_defaults();
    reev_protocol::services_settings::register_project(&mut r, d.path()).unwrap();
    register_task_groups(&mut r, d.path()).unwrap();
    reev_protocol::services_taskgroups::register_cloud_content(&mut r);
    let ev = Arc::new(Mutex::new(vec![]));
    let e2 = ev.clone();
    r.set_event_sink(Arc::new(move |c: &str, e: &str, v: Value| e2.lock().unwrap().push((c.into(), e.into(), v))));
    (d, r, ev)
}
fn call(r: &ServiceRegistry, m: &str, p: Value) -> Result<Value, (String, String)> {
    r.dispatch(&format!("host/task-groups/{m}"), p).expect("registered")
}

#[test]
fn save_read_ungroup_broadcast() {
    let (_d, r, ev) = setup();
    assert_eq!(call(&r, "read", json!([])).unwrap()["groups"], json!([]));
    assert!(ev.lock().unwrap().is_empty());
    let g = call(&r, "save", json!([{"title": "  Work ", "color": "blue"}])).unwrap();
    assert_eq!(g["title"], "Work");
    assert_eq!(g["color"], "blue");
    assert_eq!(ev.lock().unwrap().len(), 1);
    assert_eq!(ev.lock().unwrap()[0].2["channel"], "state:task-groups");
    assert_eq!(call(&r, "read", json!([])).unwrap()["groups"].as_array().unwrap().len(), 1);
    call(&r, "ungroup", json!([g["id"]])).unwrap();
    assert_eq!(call(&r, "read", json!([])).unwrap()["groups"], json!([]));
    assert_eq!(ev.lock().unwrap().len(), 2);
}

#[test]
fn validation_and_unavailable_tasks() {
    let (_d, r, _ev) = setup();
    assert_eq!(call(&r, "save", json!([{"title": ""}])).unwrap_err().0, "proto.invalidPayload");
    assert_eq!(call(&r, "save", json!([{"color": "pink"}])).unwrap_err().0, "proto.invalidPayload");
    assert_eq!(call(&r, "save", json!([{"bogus": 1}])).unwrap_err().0, "proto.invalidPayload");
    let t = json!({"hostId": "local", "workspacePath": "/repo", "taskId": "t1"});
    let mismatch = json!({"hostId": "other", "workspacePath": "/repo", "taskId": "t1"});
    assert!(call(&r, "admit", json!([{"tasks": [mismatch]}])).is_err());
    let mv = json!([{"node": {"type": "task", "task": t}, "sourceGroupId": null, "groupId": null}]);
    assert_eq!(call(&r, "move", mv).unwrap_err().0, "task-group.task-unavailable");
    // admitting a task that does not exist registers nothing and does not broadcast
    assert!(call(&r, "admit", json!([{"tasks": [t]}])).is_ok());
    assert_eq!(call(&r, "read", json!([])).unwrap()["members"], json!([]));
    assert!(call(&r, "nope", json!([])).unwrap_err().0.starts_with("fault.service"));
}

#[test]
fn cloud_content_without_registry_refuses_like_original() {
    let (_d, r, _ev) = setup();
    let c = |m: &str, p: Value| r.dispatch(&format!("host/cloud-content/{m}"), p).unwrap();
    assert_eq!(c("readPublishedMedia", json!([{}])).unwrap_err().0, "cloud_content_disabled");
    let ok = json!([{"bundle": {"format": "zip", "url": "https://x/y.zip", "entry": "a.html", "sha256": "a".repeat(64)}}]);
    assert_eq!(c("prepare", ok).unwrap_err().0, "cloud_content_source");
    let bad = json!([{"bundle": {"format": "zip", "url": "u", "entry": "a.html", "sha256": "zz"}}]);
    assert_eq!(c("prepare", bad).unwrap_err().0, "proto.invalidPayload");
    assert!(c("release", json!([{"leaseId": "x"}])).is_ok());
}
