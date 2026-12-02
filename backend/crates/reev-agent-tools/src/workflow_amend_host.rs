//! [`WorkflowAmendPort`] over the workflow crate's host-side `service::AmendPort`.
//!
//! The workflow service speaks `&mut self` and typed enums; the AmendWorkflow tool speaks `&self` and wire words. This adapter
//! is the engine-side object the tool is given (`AmendWorkflow::with_run_port`).
//!
//! Gap handling: the workflow `RunSnapshot` carries no `stopReason` and no `scriptPath`. A STOPPED run therefore reports
//! `stop_reason: "user"` unless a resolver says otherwise, so the owned-predecessor permission exemption never fires on a run
//! the user may have stopped (the safe direction: it prompts). A run with `superseded_by` reports `superseded`.
use crate::workflow_amend::{AmendAnswer, RetuneAnswer, RunSnapshot, ScriptLookup, WorkflowAmendPort};
use reev_workflow::service::{self as svc, AmendPort};
use reev_workflow::types::RunStatus;
use serde_json::{Map, Value};
use std::sync::Mutex;

pub type StopReasonFn = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;
pub type ScriptPathFn = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

pub struct WorkflowAmendAdapter<P: AmendPort + Send> {
    host: Mutex<P>,
    stop_reason: Option<StopReasonFn>,
    script_path: Option<ScriptPathFn>,
}

impl<P: AmendPort + Send> WorkflowAmendAdapter<P> {
    pub fn new(host: P) -> Self {
        Self { host: Mutex::new(host), stop_reason: None, script_path: None }
    }
    /// Resolve a stopped run's real stop reason (`user` | `model` | `provider` | `interrupted` | `superseded`).
    pub fn with_stop_reason(mut self, f: StopReasonFn) -> Self {
        self.stop_reason = Some(f);
        self
    }
    /// Resolve a run's draft path (the workflow snapshot carries none).
    pub fn with_script_path(mut self, f: ScriptPathFn) -> Self {
        self.script_path = Some(f);
        self
    }
    fn host(&self) -> std::sync::MutexGuard<'_, P> {
        self.host.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn terminal_word(s: Option<RunStatus>) -> Option<String> {
    match s {
        Some(RunStatus::Completed) => Some("completed".into()),
        Some(RunStatus::Errored) => Some("errored".into()),
        Some(RunStatus::Stopped) => Some("stopped".into()),
        // the tool reads an absent status as `running`
        Some(RunStatus::Pending) | Some(RunStatus::Running) | None => None,
    }
}

impl<P: AmendPort + Send> WorkflowAmendPort for WorkflowAmendAdapter<P> {
    fn get_task(&self, run_id: &str) -> Option<RunSnapshot> {
        let s = self.host().get_task(run_id)?;
        let stopped = s.run_status == Some(RunStatus::Stopped) || s.superseded_by.is_some();
        let stop_reason = if s.superseded_by.is_some() {
            Some("superseded".to_string())
        } else if stopped {
            Some(self.stop_reason.as_ref().and_then(|f| f(run_id)).unwrap_or_else(|| "user".into()))
        } else {
            None
        };
        let run_status = if s.superseded_by.is_some() { Some("stopped".to_string()) } else { terminal_word(s.run_status) };
        Some(RunSnapshot {
            name: s.name,
            run_status,
            stop_reason,
            parent_session_id: s.parent_session_id,
            max_concurrency: s.max_concurrency.map(u64::from),
            subagent_model: s.subagent_model,
            model_bindings: match s.model_bindings {
                Some(Value::Object(m)) => Some(m),
                Some(_) | None => None::<Map<String, Value>>,
            },
            script_path: self.script_path.as_ref().and_then(|f| f(run_id)),
        })
    }
    fn get_script(&self, run_id: &str) -> ScriptLookup {
        match self.host().get_script(run_id) {
            Some(s) => ScriptLookup::Found(s),
            None => ScriptLookup::Missing,
        }
    }
    fn default_concurrency(&self) -> Option<u64> {
        self.host().default_concurrency().map(u64::from)
    }
    fn supports_retune(&self) -> bool {
        true
    }
    fn retune_concurrency(&self, run_id: &str, max_concurrency: Option<u64>) -> RetuneAnswer {
        let req = max_concurrency.map(|m| u32::try_from(m).unwrap_or(u32::MAX));
        match self.host().retune_concurrency(run_id, req) {
            Some(svc::RetuneAnswer::Ok { previous, max_concurrency, default_concurrency }) => RetuneAnswer::Ok {
                max_concurrency: u64::from(max_concurrency),
                previous: u64::from(previous),
                default_concurrency: u64::from(default_concurrency),
            },
            Some(svc::RetuneAnswer::Unchanged) => RetuneAnswer::Unchanged { current: None },
            Some(svc::RetuneAnswer::Refused) | None => RetuneAnswer::NotLive,
        }
    }
    fn supports_amend(&self) -> bool {
        true
    }
    fn amend(&self, request: Value) -> Result<AmendAnswer, String> {
        let script_text = request["scriptText"].as_str().ok_or("amend request has no scriptText")?.to_string();
        let predecessor_run_id = request["predecessorRunId"].as_str().ok_or("amend request has no predecessorRunId")?.to_string();
        let req = svc::AmendRequest {
            script_text,
            predecessor_run_id,
            tool_call_id: request["toolCallId"].as_str().unwrap_or_default().to_string(),
            max_concurrency: request["maxConcurrency"].as_u64().map(|m| u32::try_from(m).unwrap_or(u32::MAX)),
            subagent_model: request["subagentModel"].as_str().map(str::to_string),
            model_bindings: request.get("modelBindings").filter(|v| !v.is_null()).cloned(),
            inherit_args: request["inheritArgs"].as_bool().unwrap_or(true),
        };
        Ok(match self.host().amend(req)? {
            svc::AmendAnswer::Ok { run_id, superseded_run_id } => AmendAnswer::Ok { run_id, superseded_run_id },
            svc::AmendAnswer::RunNotFound => AmendAnswer::Refused { reason: "run_not_found".into() },
            svc::AmendAnswer::MissingBoundaries => AmendAnswer::Refused { reason: "missing_boundaries".into() },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default)]
    struct Host {
        snap: Option<svc::RunSnapshot>,
        retune: Option<svc::RetuneAnswer>,
        last: Option<svc::AmendRequest>,
    }
    impl AmendPort for Host {
        fn get_task(&self, _: &str) -> Option<svc::RunSnapshot> { self.snap.clone() }
        fn get_script(&self, id: &str) -> Option<String> { if id == "r1" { Some("سكربت".into()) } else { None } }
        fn default_concurrency(&self) -> Option<u32> { Some(4) }
        fn retune_concurrency(&mut self, _: &str, _: Option<u32>) -> Option<svc::RetuneAnswer> { self.retune.take() }
        fn amend(&mut self, req: svc::AmendRequest) -> Result<svc::AmendAnswer, String> {
            let id = req.predecessor_run_id.clone();
            self.last = Some(req);
            if id == "gone" { Ok(svc::AmendAnswer::RunNotFound) } else { Ok(svc::AmendAnswer::Ok { run_id: "r2".into(), superseded_run_id: Some(id) }) }
        }
    }
    fn snap(status: Option<RunStatus>, sup: Option<&str>) -> svc::RunSnapshot {
        svc::RunSnapshot { parent_session_id: Some("s1".into()), run_status: status, superseded_by: sup.map(Into::into), name: Some("wf".into()), subagent_model: None, max_concurrency: Some(2), model_bindings: Some(json!({"a": "p/m"})) }
    }

    #[test]
    fn snapshot_maps_and_a_stopped_run_is_conservatively_user_stopped() {
        let a = WorkflowAmendAdapter::new(Host { snap: Some(snap(Some(RunStatus::Running), None)), ..Default::default() });
        let s = a.get_task("r1").unwrap();
        assert_eq!((s.run_status.as_deref(), s.stop_reason.as_deref(), s.max_concurrency), (None, None, Some(2)));
        assert_eq!(s.model_bindings.unwrap()["a"], "p/m");
        let a = WorkflowAmendAdapter::new(Host { snap: Some(snap(Some(RunStatus::Stopped), None)), ..Default::default() });
        let s = a.get_task("r1").unwrap();
        assert_eq!((s.run_status.as_deref(), s.stop_reason.as_deref()), (Some("stopped"), Some("user")), "unknown reason must not exempt");
        let a = WorkflowAmendAdapter::new(Host { snap: Some(snap(Some(RunStatus::Stopped), None)), ..Default::default() }).with_stop_reason(Box::new(|_| Some("model".into())));
        assert_eq!(a.get_task("r1").unwrap().stop_reason.as_deref(), Some("model"));
        let a = WorkflowAmendAdapter::new(Host { snap: Some(snap(Some(RunStatus::Completed), Some("r9"))), ..Default::default() });
        let s = a.get_task("r1").unwrap();
        assert_eq!((s.run_status.as_deref(), s.stop_reason.as_deref()), (Some("stopped"), Some("superseded")));
    }

    #[test]
    fn script_default_retune_and_amend_map_both_ways() {
        let a = WorkflowAmendAdapter::new(Host { retune: Some(svc::RetuneAnswer::Ok { previous: 2, max_concurrency: 3, default_concurrency: 4 }), ..Default::default() });
        assert_eq!(a.get_script("r1"), ScriptLookup::Found("سكربت".into()));
        assert_eq!(a.get_script("zz"), ScriptLookup::Missing);
        assert_eq!(a.default_concurrency(), Some(4));
        assert!(a.supports_retune() && a.supports_amend());
        assert_eq!(a.retune_concurrency("r1", Some(3)), RetuneAnswer::Ok { max_concurrency: 3, previous: 2, default_concurrency: 4 });
        assert_eq!(a.retune_concurrency("r1", Some(3)), RetuneAnswer::NotLive, "a host with no answer is not live");
        let r = a.amend(json!({"scriptText": "x", "predecessorRunId": "r1", "toolCallId": "t", "maxConcurrency": 3, "subagentModel": "p/m", "modelBindings": {"a": "p/m"}})).unwrap();
        assert_eq!(r, AmendAnswer::Ok { run_id: "r2".into(), superseded_run_id: Some("r1".into()) });
        let last = a.host().last.clone().unwrap();
        assert_eq!((last.max_concurrency, last.subagent_model.as_deref(), last.inherit_args), (Some(3), Some("p/m"), true));
        assert_eq!(a.amend(json!({"scriptText": "x", "predecessorRunId": "gone"})).unwrap(), AmendAnswer::Refused { reason: "run_not_found".into() });
        assert!(a.amend(json!({"predecessorRunId": "r1"})).is_err());
    }
}
