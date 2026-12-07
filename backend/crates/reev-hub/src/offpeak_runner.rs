//! The production `Runner`: an idle-time task's turn, started through the agent client the hub already
//! holds, over the same two wire methods the app speaks - `session/create` then `session/send`.
//!
//! The hub stays ignorant of the engine on purpose: `reev_agent_core::AgentClient::request` is the seam it
//! was already given (`build_registry_with_agent`), so an off-peak run cannot drift from a normal run -
//! there is one code path that knows how to begin a session, and this is a caller of it.

use crate::offpeak_host::{OffPeakHost, Runner, Started};
use reev_agent_core::AgentClient;
use reev_services::off_peak::OffPeakTask;
use serde_json::{json, Value};
use std::sync::Arc;

pub struct AgentClientRunner {
    agent: Arc<dyn AgentClient>,
}

impl AgentClientRunner {
    pub fn new(agent: Arc<dyn AgentClient>) -> Self {
        Self { agent }
    }
}

/// `sessionId` as the wire returns it: at the root, or under `/session` on the CLI patch shape - the same
/// two places `handle_wire` itself looks (`wire.rs:775-776`).
fn session_id(v: &Value) -> Option<String> {
    v.get("sessionId")
        .and_then(Value::as_str)
        .or_else(|| v.pointer("/session/sessionId").and_then(Value::as_str))
        .map(String::from)
}

impl Runner for AgentClientRunner {
    fn start(&self, task: &OffPeakTask) -> Result<Started, String> {
        let mut create = json!({ "cwd": task.workspace_path });
        if let Some(sel) = &task.model_selection {
            create["model"] = sel.clone();
        }
        // The task's own mode, sent as the app's picker sends it. `Mode::parse` (types.rs:158) is the one
        // conversion and the engine applies it before a session exists (rpc.rs:181-182), refusing an unknown
        // value by name. So there is no second match here and no fallback: a mode this engine cannot mean
        // fails the create, and the runner reports that failure instead of running the task under a
        // different permission set than it was created with.
        create["mode"] = json!(task.permission_mode);
        let v = self.agent.request("session/create", create).map_err(|e| format!("session/create: {e}"))?;
        let id = session_id(&v).ok_or_else(|| "session/create returned no sessionId".to_string())?;
        // The prompt goes in as a normal user turn: the engine's queue, permissions and stop path are the
        // same ones a typed message takes.
        self.agent
            .request("session/send", json!({ "sessionId": id, "text": task.prompt }))
            .map_err(|e| format!("session/send: {e}"))?;
        // `conversation_id` is the session id too: the cancel path stops a run by conversation id
        // (`set_stop_running_task`), and one idle-time run is one conversation.
        Ok(Started { conversation_id: Some(id.clone()), session_id: Some(id) })
    }
}

/// Install the production runner on an armed host. One call site (`build_registry_with_agent_shared`), so
/// there is exactly one place a production host gets the ability to start a task.
pub fn install(host: &Arc<OffPeakHost>, agent: Arc<dyn AgentClient>) {
    host.set_runner(Arc::new(AgentClientRunner::new(agent)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use reev_agent_core::AgentError;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder {
        calls: Mutex<Vec<(String, Value)>>,
        create: Mutex<Option<Result<Value, String>>>,
        send: Mutex<Option<Result<Value, String>>>,
    }

    impl AgentClient for Recorder {
        fn request(&self, method: &str, params: Value) -> Result<Value, AgentError> {
            self.calls.lock().unwrap().push((method.to_string(), params.clone()));
            let slot = if method == "session/create" { &self.create } else { &self.send };
            match slot.lock().unwrap().clone() {
                Some(Ok(v)) => Ok(v),
                Some(Err(e)) => Err(AgentError::Closed(e)),
                None => Ok(json!({})),
            }
        }
        fn respond(&self, _id: &Value, _result: Value) {}
        fn respond_error(&self, _id: &Value, _code: i64, _message: &str) {}
        fn set_notification_handler(&self, _f: reev_agent_core::NotifyFn) {}
        fn set_request_handler(&self, _f: reev_agent_core::HostRequestFn) {}
        fn close(&self) {}
    }

    fn task() -> OffPeakTask {
        serde_json::from_value(json!({
            "offPeakTaskId": "offpeak-1",
            "title": "t",
            "prompt": "do it",
            "permissionMode": "default",
            "modelSelection": {"modelId": "GLM-5.3"},
            "workspaceKey": "/ws",
            "workspacePath": "/ws",
            "status": "queued",
            "queuedAt": 1,
            "schedulable": true,
            "createdAt": 1,
            "updatedAt": 1
        }))
        .expect("task fixture")
    }

    #[test]
    fn a_task_becomes_one_session_then_one_prompt() {
        let rec = Arc::new(Recorder::default());
        *rec.create.lock().unwrap() = Some(Ok(json!({"sessionId": "s-1"})));
        *rec.send.lock().unwrap() = Some(Ok(json!({"accepted": true})));
        let started = AgentClientRunner::new(rec.clone()).start(&task()).unwrap();
        assert_eq!(started, Started { conversation_id: Some("s-1".into()), session_id: Some("s-1".into()) });
        let calls = rec.calls.lock().unwrap().clone();
        assert_eq!(calls.len(), 2, "one create, one send: {calls:?}");
        assert_eq!(calls[0].0, "session/create");
        assert_eq!(calls[0].1["cwd"], "/ws");
        assert_eq!(calls[0].1["model"]["modelId"], "GLM-5.3", "the task's model selection is what the session is created with");
        assert_eq!(calls[0].1["mode"], "default", "the task's mode goes to the engine as the app sends it");
        assert_eq!(calls[1].0, "session/send");
        assert_eq!(calls[1].1["sessionId"], "s-1");
        assert_eq!(calls[1].1["text"], "do it");
    }

    #[test]
    fn a_failed_create_never_sends_and_says_which_step_failed() {
        let rec = Arc::new(Recorder::default());
        *rec.create.lock().unwrap() = Some(Err("no such model".into()));
        let err = AgentClientRunner::new(rec.clone()).start(&task()).unwrap_err();
        assert!(err.starts_with("session/create:"), "{err}");
        assert!(err.contains("no such model"), "{err}");
        assert_eq!(rec.calls.lock().unwrap().len(), 1, "a create that failed must not send the prompt into nothing");
    }

    /// An unknown mode is the engine's to refuse (rpc.rs:181-182 parses it before a session exists). The
    /// runner's job is to not swallow or rewrite that refusal - no fallback, no default mode.
    #[test]
    fn a_refused_mode_is_reported_with_its_value_and_nothing_is_sent() {
        let rec = Arc::new(Recorder::default());
        *rec.create.lock().unwrap() = Some(Err("unknown mode dontAsk".into()));
        let err = AgentClientRunner::new(rec.clone()).start(&task()).unwrap_err();
        assert!(err.contains("dontAsk"), "the refusal must name the value: {err}");
        assert_eq!(rec.calls.lock().unwrap().len(), 1, "no prompt goes into a session that was never created");
    }

    #[test]
    fn a_create_without_a_session_id_is_a_named_failure() {
        let rec = Arc::new(Recorder::default());
        *rec.create.lock().unwrap() = Some(Ok(json!({"session": {}})));
        let err = AgentClientRunner::new(rec.clone()).start(&task()).unwrap_err();
        assert!(err.contains("no sessionId"), "{err}");
        assert_eq!(rec.calls.lock().unwrap().len(), 1);
    }
}
