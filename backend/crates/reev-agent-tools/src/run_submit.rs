//! Adapters from `reev_workflow::host` to the tools crate (feature `run-host`):
//! [`RunSubmit`] implements [`WorkflowRunSubmitPort`] over a `RunHost`, and [`LiveRuns`] is the host's
//! [`EngineRegistry`].
//!
//! Wiring (the integrator's side):
//! ```ignore
//! let wakers = Wakers::new();
//! let live = LiveRuns::new(drafts).with_on_filled(wakers.hook());
//! let host = RunHost::new(HostConfig { registry: Arc::new(live.clone()), wakers, /* sink, factories */ .. });
//! let submit = RunSubmit::new(host.clone());              // CreateWorkflow's WorkflowRunSubmitPort
//! let fill = FillHost::new(live.run_host());              // FillWorkflowHole's FillHolePort
//! ```
use crate::run_backend::LiveRuns;
use crate::workflow_support::WorkflowRunSubmitPort;
use reev_workflow::engine::Engine;
use reev_workflow::host::{EngineRegistry, RunHost, SubmitRequest};
use serde_json::Value;
use std::sync::{Arc, Mutex};

pub struct RunSubmit {
    host: Arc<RunHost>,
}

impl RunSubmit {
    pub fn new(host: Arc<RunHost>) -> Self {
        Self { host }
    }
}

impl WorkflowRunSubmitPort for RunSubmit {
    fn submit(&self, request: Value) -> Result<String, String> {
        self.host.submit(SubmitRequest::from_json(&request)?)
    }
    fn default_concurrency(&self) -> Option<u64> {
        Some(self.host.default_concurrency() as u64)
    }
}

impl EngineRegistry for LiveRuns {
    fn register(&self, run_id: &str, engine: Arc<Mutex<Engine>>, script_path: Option<&str>) {
        if let Some(p) = script_path {
            self.adopt_draft(run_id, p);
        }
        LiveRuns::register(self, run_id, engine);
    }
    fn unregister(&self, run_id: &str) {
        LiveRuns::unregister(self, run_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill_host::FillHost;
    use crate::run_backend::{DraftStore, MemoryDraftStore};
    use crate::workflow_fill::{FillHolePort, FillHoleResult as ToolResult};
    use reev_workflow::engine::Driver;
    use reev_workflow::hole::hole_site_id;
    use reev_workflow::host::{HostConfig, NullSink, Wakers};
    use reev_workflow::journal::MemoryJournal;
    use reev_workflow::script::qjs::SandboxLimits;
    use reev_workflow::types::*;
    use serde_json::json;
    use std::time::{Duration, Instant};

    struct Quiet;
    impl Driver for Quiet {
        fn create_actor_session(&mut self, a: &ActorRef, _: &Persona, _: Option<&Value>) -> Result<SessionRef, String> {
            Ok(SessionRef { id: a.key() })
        }
        fn start_ask(&mut self, _: &SessionRef, _: &InstanceRef, _: &AskMessage) {}
        fn respond_to_submit(&mut self, _: &InstanceRef, _: &SubmitVerdict) {}
        fn cancel_ask(&mut self, _: &InstanceRef) {}
        fn start_world_read(&mut self, _: &InstanceRef, _: &str, _: &[Value]) {}
        fn emit(&mut self, _: &Value) {}
    }

    fn stack() -> (RunSubmit, LiveRuns, Arc<RunHost>, Arc<MemoryDraftStore>) {
        let drafts = Arc::new(MemoryDraftStore::new());
        let wakers = Wakers::new();
        let live = LiveRuns::new(drafts.clone()).with_on_filled(wakers.hook());
        let host = RunHost::new(HostConfig {
            registry: Arc::new(live.clone()),
            sink: Arc::new(NullSink),
            wakers,
            driver_factory: Box::new(|_| Box::new(Quiet)),
            journal_factory: Box::new(|_| Box::new(MemoryJournal::new())),
            validate_factory: Box::new(|| Box::new(|_, _| vec![])),
            default_concurrency: 3,
            limits: SandboxLimits::default(),
            id_gen: None,
        });
        (RunSubmit::new(host.clone()), live, host, drafts)
    }

    #[test]
    fn submit_then_fill_workflow_hole_end_to_end() {
        let (submit, live, host, drafts) = stack();
        assert_eq!(submit.default_concurrency(), Some(3));
        let id = submit
            .submit(json!({
                "scriptText": "const k = 20;\nconst v = await hole<number>(\"how many\", \"pick\");\nreturn k + v;",
                "cwd": "/w", "name": "R", "parentSessionId": "s1", "toolCallId": "tc1", "trace": null
            }))
            .unwrap();
        let port = FillHost::new(live.run_host());
        let site = hole_site_id("how many");
        let t = Instant::now();
        loop {
            let snap = port.get_task(&id);
            if snap.as_ref().and_then(|s| s.holes.as_ref()).map(|h| h.iter().any(|x| x.state == "waiting")).unwrap_or(false) {
                break;
            }
            assert!(t.elapsed() < Duration::from_secs(10), "hole never parked");
            std::thread::sleep(Duration::from_millis(5));
        }
        let out = port.fill_hole(json!({"runId": id, "holeId": site, "body": "return k + 2;", "parentSessionId": "s1", "toolCallId": "tc2", "trace": null}));
        assert!(matches!(out, ToolResult::Ok { .. }), "{out:?}");
        assert!(drafts.text_of(&id).unwrap().contains("async () =>"));
        assert!(host.join(&id, Duration::from_secs(10)));
        assert!(!host.is_live(&id));
        assert!(live.stop_reason(&id).is_none(), "unregistered after the run settles");
    }

    #[test]
    fn script_path_is_adopted_and_bad_requests_are_refused() {
        let (submit, _live, host, drafts) = stack();
        let id = submit.submit(json!({"scriptText": "return 1;", "scriptPath": "/w/d.ts"})).unwrap();
        assert!(host.join(&id, Duration::from_secs(10)));
        assert_eq!(drafts.path_of(&id).as_deref(), Some("/w/d.ts"));
        assert!(submit.submit(json!({"name": "x"})).is_err());
    }
}
