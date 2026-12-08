//! The production assembly installs a runner, and a due task therefore runs.
//!
//! The property is the one the advertising bug taught: a capability that production never installs is
//! indistinguishable from one that does not exist until a user hits it. So this test does not build a
//! host and hand it a fake - it builds the registry the way production builds it and asks the resulting
//! host to dispatch.
//!
//! Building it the way production builds it is also why this test has two dispatchers. The assembly arms
//! the dispatch loop (`off-peak-run`), and the test drives a pass of its own; either may take the due row
//! first, and neither is wrong. So the assertions are about the row and the runner - the task leaves
//! `queued` once, the runner starts it once - and never about which pass did it. A `DispatchReport`
//! describes one pass, and a pass that lost the race honestly reports nothing due: `due: 0` when the row
//! was already claimed before it looked, `due: 1, claimed: 0` when the row was claimed between its scan
//! and its claim.

use reev_hub::offpeak_host::OffPeakHost;
use reev_services::cipher::Cipher;
use reev_services::off_peak::{CreateOptions, CreateParams};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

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

/// Wait for a state that another thread produces, and fail on it rather than hang on it.
///
/// This is a bounded wait on something observable (the row, the runner's calls, the loop's own flag), not
/// a sleep that lets an ordering work out: the wait never makes a wrong dispatch right, and a dispatcher
/// that never acts reds the test after the deadline with the last state it saw.
fn wait_until(what: &str, mut state: impl FnMut() -> Result<(), String>) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let last = match state() {
            Ok(()) => return,
            Err(last) => last,
        };
        if Instant::now() >= deadline {
            panic!("waited 10s for {what} and it never happened; last state: {last}");
        }
        std::thread::sleep(Duration::from_millis(1));
    }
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

    // One pass of our own. It may find the row, or the armed loop may have taken it already: both are the
    // product working. What a pass does promise is that it starts every claim it takes, and that it never
    // leaves a due task it could not attempt unnamed.
    let report = host.dispatch_once(now_ms());
    assert_eq!(report.undispatched, 0, "a production host has a runner, so nothing may be left undispatched: {report:?}");
    assert_eq!(report.started, report.claimed, "a pass starts every claim it takes: {report:?}");

    // The dispatch itself, asserted where it is observable and whichever dispatcher got there: the row
    // leaves `queued` once, and the runner is asked to start it once.
    wait_until("the due task to be running under the production host", || {
        let status = host.service().repo().get(&task.off_peak_task_id).ok().flatten().map(|r| r.status).unwrap_or_else(|| "missing".into());
        let calls = agent.calls.lock().unwrap().clone();
        let loop_started = host.dispatch_loop_started();
        if status == "running" && loop_started {
            Ok(())
        } else {
            Err(format!("status={status} calls={calls:?} dispatch_loop_started={loop_started}"))
        }
    });
    assert_eq!(
        agent.calls.lock().unwrap().clone(),
        vec!["session/create".to_string(), "session/send".to_string()],
        "one dispatch starts one session; a second start would open a second conversation for one task"
    );
    assert_eq!(host.service().repo().get(&task.off_peak_task_id).unwrap().unwrap().status, "running");

    // Exactly once, where there is no race to reason about: a pass run after the row is running finds
    // nothing due and claims and starts nothing.
    let after = host.dispatch_once(now_ms());
    assert_eq!((after.due, after.claimed, after.started), (0, 0, 0), "a dispatched row is not dispatchable again: {after:?}");
}
