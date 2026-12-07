//! The production assembly installs a runner, and a due task therefore runs.
//!
//! The property is the one the advertising bug taught: a capability that production never installs is
//! indistinguishable from one that does not exist until a user hits it. So this test does not build a
//! host and hand it a fake - it builds the registry the way production builds it and asks the resulting
//! host to dispatch.

use reev_hub::offpeak_host::OffPeakHost;
use reev_services::cipher::Cipher;
use reev_services::off_peak::{CreateOptions, CreateParams};
use serde_json::{json, Value};
use std::sync::Arc;

/// Answers the two calls a run needs, and remembers them.
struct FakeAgent {
    calls: std::sync::Mutex<Vec<String>>,
}

impl reev_agent_core::AgentClient for FakeAgent {
    fn request(&self, method: &str, _params: Value) -> Result<Value, reev_agent_core::AgentError> {
        self.calls.lock().unwrap().push(method.to_string());
        match method {
            "session/create" => Ok(json!({"sessionId": "s-1"})),
            "session/send" => Ok(json!({"accepted": true, "sessionId": "s-1"})),
            _ => Ok(json!({})),
        }
    }
    fn respond(&self, _id: &Value, _result: Value) {}
    fn respond_error(&self, _id: &Value, _code: i64, _message: &str) {}
    fn set_notification_handler(&self, _f: reev_agent_core::NotifyFn) {}
    fn set_request_handler(&self, _f: reev_agent_core::HostRequestFn) {}
    fn close(&self) {}
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

#[test]
fn the_production_registry_installs_a_runner_and_a_due_task_runs() {
    let t = tempfile::tempdir().unwrap();
    let agent = Arc::new(FakeAgent { calls: std::sync::Mutex::new(Vec::new()) });
    // Production assembly, one call: this is `build_registry_with_agent`, the same entry the device uses.
    let _registry = reev_hub::build_registry_with_agent(
        reev_hub::Bootstrap {
            home: t.path().join("home"),
            data_dir: t.path().join("data"),
            cipher: Cipher::from_secret("offpeak-assembly"),
            oauth_adapters: vec![],
            runtime: None,
            agent: None,
            search: None,
        },
        agent.clone(),
    );

    let host = OffPeakHost::shared().expect("production assembly must arm the idle-time host");
    assert!(host.has_runner(), "production assembly must install the runner - an idle-time task with no runner is a capability that only looks present");

    // A due row, written the way a `ready` ticket leaves one.
    let task = host
        .service()
        .repo()
        .create(
            &CreateParams {
                title: "t".into(),
                prompt: "do it".into(),
                permission_mode: "default".into(),
                model_selection: json!({"modelId": "GLM-5.3"}),
                workspace_path: "/ws".into(),
                ..Default::default()
            },
            CreateOptions { schedulable: true, server_ticket_id: Some("tk-test".into()), ..Default::default() },
        )
        .expect("create task");

    let report = host.dispatch_once(now_ms());
    assert_eq!(report.undispatched, 0, "a production host has a runner, so nothing may be left undispatched: {report:?}");
    assert_eq!((report.due, report.claimed, report.started), (1, 1, 1), "{report:?}");
    assert_eq!(host.service().repo().get(&task.off_peak_task_id).unwrap().unwrap().status, "running");
    assert_eq!(agent.calls.lock().unwrap().clone(), vec!["session/create".to_string(), "session/send".to_string()]);
}
