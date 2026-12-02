//! Workflow run host wiring: RunHost + LiveRuns + Wakers, the row sink (v4_workflow reducer state + host events),
//! the `workflow` hub channel backend, and registration of CreateWorkflow / FillWorkflowHole / EvalWorkflowSnippet.
//!
//! Actor sessions: the `Driver` is injected (`DriverFactoryFn`). Until the engine lane's `run_actor_turn` lands the default is
//! [`UnwiredDriver`], which refuses `create_actor_session` so a run fails cleanly instead of hanging.
//! Not covered (documented): AmendWorkflow (needs the workflow service's `AmendPort` over a persistent journal; the journal is
//! in-memory `MemoryJournal` for now, so runs do not survive a process restart and resume-from-journal is out), and saved
//! workflow archives (`NoSavedFiles`: `name` sources resolve to not-found).
use reev_agent_tools::fill_host::FillHost;
use reev_agent_tools::run_backend::{DraftStore, FsDraftStore, LiveRuns};
use reev_agent_tools::run_submit::RunSubmit;
use reev_agent_tools::workflow_create::CreateWorkflow;
use reev_agent_tools::workflow_eval_snippet::EvalWorkflowSnippet;
use reev_agent_tools::workflow_fill::FillWorkflowHole;
use reev_agent_tools::workflow_support::*;
use reev_agent_tools::Registry;
use reev_services::v4_workflow::{reduce_workflow_runs_state, WorkflowRunProgressEnvelope, WorkflowRunsState, ENTRY_LIMITS};
use reev_workflow::engine::Driver;
use reev_workflow::host::{HostConfig, RunHost, RunLink, RunRowSink, RunStartedRow, Wakers};
use reev_workflow::journal::MemoryJournal;
use reev_workflow::script::qjs::SandboxLimits;
use reev_workflow::script::TsFrontEnd;
use reev_workflow::types::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

pub const DEFAULT_CONCURRENCY: u32 = 4;
pub type DriverFactoryFn = Box<dyn Fn(&RunLink) -> Box<dyn Driver> + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Refuses actor sessions (the agent-loop driver is not wired yet): the run fails with a clear message.
pub struct UnwiredDriver;
impl Driver for UnwiredDriver {
    fn create_actor_session(&mut self, _: &ActorRef, _: &Persona, _: Option<&Value>) -> Result<SessionRef, String> {
        Err("workflow actors are not connected to the agent loop in this build".into())
    }
    fn start_ask(&mut self, _: &SessionRef, _: &InstanceRef, _: &AskMessage) {}
    fn respond_to_submit(&mut self, _: &InstanceRef, _: &SubmitVerdict) {}
    fn cancel_ask(&mut self, _: &InstanceRef) {}
    fn start_world_read(&mut self, _: &InstanceRef, _: &str, _: &[Value]) {}
    fn emit(&mut self, _: &Value) {}
}

type EventSink = Arc<dyn Fn(&str, Value) + Send + Sync>;

/// Folds engine events into the v4 workflowRuns state (reducer) and publishes `workflow/<event>` host events.
/// No titles, scripts or args leave through the events: only ids, status and the hole prompt the main agent needs.
pub struct StateSink {
    state: Mutex<WorkflowRunsState>,
    seq: Mutex<HashMap<String, i64>>,
    settled_stop: Mutex<HashMap<String, String>>,
    publish: EventSink,
}

impl StateSink {
    pub fn new(publish: EventSink) -> Arc<Self> {
        Arc::new(Self { state: Mutex::new(WorkflowRunsState::default()), seq: Mutex::new(HashMap::new()), settled_stop: Mutex::new(HashMap::new()), publish })
    }
    fn next_seq(&self, run_id: &str) -> i64 {
        let mut g = lock(&self.seq);
        let n = g.entry(run_id.to_string()).or_insert(0);
        *n += 1;
        *n
    }
    fn apply(&self, run_id: &str, tool_call_id: Option<&str>, event_type: &str, payload: &Map<String, Value>) -> bool {
        let seq = self.next_seq(run_id);
        let mut st = lock(&self.state);
        let env = WorkflowRunProgressEnvelope { run_id: Some(run_id), tool_call_id, sequence: Some(seq), event_type: Some(event_type), payload: Some(payload), actor_session_id: None };
        match reduce_workflow_runs_state(Some(&st), &env, &ENTRY_LIMITS) {
            Some(next) => {
                *st = next;
                true
            }
            None => false,
        }
    }
    pub fn runs(&self) -> Value {
        let g = lock(&self.state);
        json!({"revision": g.revision, "runs": g.runs})
    }
    pub fn run(&self, run_id: &str) -> Option<Value> {
        lock(&self.state).runs.iter().find(|r| r.get("runId").and_then(Value::as_str) == Some(run_id)).cloned()
    }
    /// Stop reason of a run that already settled (the engine is unregistered by then).
    pub fn settled_stop_reason(&self, run_id: &str) -> Option<String> {
        lock(&self.settled_stop).get(run_id).cloned()
    }
}

impl RunRowSink for StateSink {
    fn run_started(&self, row: &RunStartedRow) {
        let mut payload = match &row.launch {
            Value::Object(m) => m.clone(),
            _ => Map::new(),
        };
        if let Some(n) = &row.name {
            payload.insert("name".into(), json!(n));
        }
        if self.apply(&row.run_id, row.tool_call_id.as_deref(), "run-started", &payload) {
            (self.publish)("runsChanged", json!({"runId": row.run_id, "status": "running"}));
        }
    }
    fn run_delta(&self, run_id: &str, event: &Value) {
        let Some(t) = event.get("type").and_then(Value::as_str) else { return };
        let Some(payload) = event.as_object() else { return };
        let tool_call_id = lock(&self.state)
            .runs
            .iter()
            .find(|r| r.get("runId").and_then(Value::as_str) == Some(run_id))
            .and_then(|r| r.get("toolCallId").and_then(Value::as_str).map(str::to_string));
        let changed = self.apply(run_id, tool_call_id.as_deref(), t, payload);
        if t == "hole-reached" {
            // the main agent is told a hole is waiting (prompt is already length-bounded by the engine)
            (self.publish)("holeReached", json!({"runId": run_id, "holeId": payload.get("siteId").or(payload.get("holeId")), "name": payload.get("name"), "prompt": payload.get("prompt")}));
        }
        if changed {
            (self.publish)("runsChanged", json!({"runId": run_id}));
        }
    }
    fn run_settled(&self, run_id: &str, settlement: &Value) {
        if let Some(r) = settlement.get("stopReason").and_then(Value::as_str) {
            lock(&self.settled_stop).insert(run_id.to_string(), r.to_string());
        }
        (self.publish)("runSettled", json!({"runId": run_id, "status": settlement.get("status")}));
    }
}

struct NoSavedFiles;
impl SavedWorkflowFiles for NoSavedFiles {
    fn resolve(&self, _: &Path, _: &str, _: Option<&str>) -> Result<SavedResolved, SavedResolveFailure> {
        Err(SavedResolveFailure::NotFound)
    }
    fn list_names(&self, _: &Path, _: &str) -> Vec<String> {
        vec![]
    }
    fn parse(&self, _: &str) -> Result<ParsedScriptFile, ParseFailure> {
        Err(ParseFailure { reason: "unsupported".into(), detail: "saved workflow files are not available on this device".into() })
    }
    fn validate_args(&self, _: Option<&Value>, args: Option<&Value>) -> Result<Value, Vec<String>> {
        Ok(args.cloned().unwrap_or_else(|| json!({})))
    }
}


/// Minimal device world reader: `files.read|exists|list` sandboxed under the run's cwd (arg 0 = path, relative or absolute).
/// `git.*` and `world.run` are not available on device and fail with a plain message.
pub struct DeviceWorld {
    pub root: std::path::PathBuf,
}
impl DeviceWorld {
    fn resolve(&self, arg: Option<&Value>) -> Result<std::path::PathBuf, String> {
        let raw = arg.and_then(Value::as_str).ok_or("path argument required")?;
        let p = std::path::Path::new(raw);
        let joined = if p.is_absolute() { p.to_path_buf() } else { self.root.join(p) };
        let root = std::fs::canonicalize(&self.root).map_err(|e| e.to_string())?;
        // canonicalize the deepest existing ancestor so a missing leaf still gets the escape check
        let mut probe = joined.clone();
        while !probe.exists() {
            if !probe.pop() {
                break;
            }
        }
        let real = std::fs::canonicalize(&probe).map_err(|e| e.to_string())?;
        if !real.starts_with(&root) {
            return Err("path escapes the run's working directory".into());
        }
        Ok(joined)
    }
}
impl reev_workflow::actor_driver::WorldReader for DeviceWorld {
    fn read(&self, op: &str, args: &[Value]) -> reev_workflow::engine::WorldOutcome {
        use reev_workflow::engine::WorldOutcome as W;
        let path = match op {
            "files.read" | "files.exists" | "files.list" => match self.resolve(args.first()) {
                Ok(p) => p,
                Err(e) => return W::Failed(e),
            },
            _ => return W::Failed(format!("{op} is not available on this device")),
        };
        match op {
            "files.exists" => W::Ok(json!(path.exists())),
            "files.read" => match std::fs::read_to_string(&path) {
                Ok(t) => W::Ok(json!(t)),
                Err(e) => W::Failed(e.to_string()),
            },
            _ => match std::fs::read_dir(&path) {
                Ok(rd) => {
                    let mut names: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                    names.sort();
                    W::Ok(json!(names))
                }
                Err(e) => W::Failed(e.to_string()),
            },
        }
    }
}

pub struct WorkflowRuntime {
    pub host: Arc<RunHost>,
    pub live: LiveRuns,
    pub sink: Arc<StateSink>,
}

impl WorkflowRuntime {
    /// `drafts_dir`: where draft scripts live (files_dir/workflows). `publish(event, data)`: host events on channel `workflow`.
    pub fn new(drafts_dir: &Path, publish: EventSink, driver_factory: DriverFactoryFn) -> Arc<Self> {
        let _ = std::fs::create_dir_all(drafts_dir);
        let drafts: Arc<dyn DraftStore> = Arc::new(FsDraftStore::new(drafts_dir));
        let wakers = Wakers::new();
        let live = LiveRuns::new(drafts).with_on_filled(wakers.hook());
        let sink = StateSink::new(publish);
        let host = RunHost::new(HostConfig {
            registry: Arc::new(live.clone()),
            sink: sink.clone(),
            wakers,
            driver_factory,
            journal_factory: Box::new(|_| Box::new(MemoryJournal::new())),
            validate_factory: Box::new(|| Box::new(|schema, payload| reev_workflow::schema::validate(schema, payload))),
            default_concurrency: DEFAULT_CONCURRENCY,
            limits: SandboxLimits::default(),
            id_gen: None,
        });
        Arc::new(Self { host, live, sink })
    }

    /// Journal-backed stop reason: live engine first, then the settled record.
    pub fn stop_reason(&self, run_id: &str) -> Option<String> {
        self.live.stop_reason(run_id).or_else(|| self.sink.settled_stop_reason(run_id))
    }

    /// Backend of the `workflow` hub channel: `runs`, `status {runId}`, `cancel {runId}`.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        let run_id = args.get("runId").and_then(Value::as_str);
        match method {
            "runs" => Ok(self.sink.runs()),
            "status" => Ok(self.sink.run(run_id.ok_or("runId required")?).unwrap_or(Value::Null)),
            "cancel" => Ok(json!({"cancelled": self.host.cancel(run_id.ok_or("runId required")?, StopReason::User)})),
            _ => Err(format!("unknown workflow method: {method}")),
        }
    }

    /// Register CreateWorkflow, FillWorkflowHole and EvalWorkflowSnippet. `skill_probe`: whether the dynamic-workflows skill is loaded.
    pub fn register_tools(self: &Arc<Self>, reg: &mut Registry, skill_probe: Option<SkillProbe>) {
        let analyzer: Arc<dyn WorkflowScriptAnalyzer> = Arc::new(FrontEndAnalyzer(TsFrontEnd));
        let mut create = CreateWorkflow::new(analyzer.clone(), Arc::new(NoSavedFiles)).with_run_port(Arc::new(RunSubmit::new(self.host.clone())));
        let mut fill = FillWorkflowHole::new(analyzer).with_port(Arc::new(FillHost::new(self.live.run_host())));
        let mut eval = EvalWorkflowSnippet::new().with_port(Arc::new(reev_agent_tools::jsrepl::snippet_port::JsReplSnippetPort::new()));
        if let Some(p) = skill_probe {
            create = create.with_skill_probe(p.clone());
            fill = fill.with_skill_probe(p.clone());
            eval = eval.with_skill_probe(p);
        }
        reg.register(Arc::new(create));
        reg.register(Arc::new(fill));
        reg.register(Arc::new(eval));
    }

    /// Install the hub channel backend.
    pub fn install_hub_handler(self: &Arc<Self>) {
        let me = self.clone();
        reev_hub::set_workflow_handler(Arc::new(move |m, a| me.call(m, a)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn device_world_reads_inside_the_root_and_refuses_escapes() {
        use reev_workflow::actor_driver::WorldReader;
        use reev_workflow::engine::WorldOutcome as W;
        let d = std::env::temp_dir().join(format!("wf-world-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "hi").unwrap();
        let w = DeviceWorld { root: d.clone() };
        assert!(matches!(w.read("files.read", &[json!("a.txt")]), W::Ok(v) if v == json!("hi")));
        assert!(matches!(w.read("files.exists", &[json!("nope")]), W::Ok(v) if v == json!(false)));
        assert!(matches!(w.read("files.read", &[json!("../../etc/passwd")]), W::Failed(_)));
        assert!(matches!(w.read("files.read", &[json!("/etc/passwd")]), W::Failed(_)));
        assert!(matches!(w.read("git.status", &[]), W::Failed(_)));
        let _ = std::fs::remove_dir_all(&d);
    }

    fn rt() -> (Arc<WorkflowRuntime>, Arc<Mutex<Vec<(String, Value)>>>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("wf-host-{}-{:?}", std::process::id(), std::thread::current().id()));
        let ev: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(vec![]));
        let e2 = ev.clone();
        let rt = WorkflowRuntime::new(&dir, Arc::new(move |n, d| lock(&e2).push((n.to_string(), d))), Box::new(|_| Box::new(UnwiredDriver)));
        (rt, ev, dir)
    }
    fn submit(rt: &WorkflowRuntime, script: &str) -> String {
        rt.host.submit(reev_workflow::host::SubmitRequest::from_json(&json!({"scriptText": script, "toolCallId": "tc1", "parentSessionId": "s1"})).unwrap()).unwrap()
    }

    #[test]
    fn run_state_events_and_status_channel() {
        let (rt, ev, dir) = rt();
        let id = submit(&rt, "return 1;");
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        let st = rt.call("status", &json!({"runId": id})).unwrap();
        assert_eq!(st["status"], "completed", "{st}");
        assert_eq!(rt.call("runs", &Value::Null).unwrap()["runs"].as_array().unwrap().len(), 1);
        assert!(lock(&ev).iter().any(|(n, _)| n == "runsChanged"));
        assert!(lock(&ev).iter().any(|(n, d)| n == "runSettled" && d["runId"] == json!(id)));
        assert!(!rt.host.is_live(&id));
        assert!(rt.call("bogus", &Value::Null).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn hole_notifies_then_cancel_stops_with_user_reason() {
        let (rt, ev, dir) = rt();
        let id = submit(&rt, "const v = await hole<number>(\"how many\", \"pick\");\nreturn v;");
        let t = Instant::now();
        while !lock(&ev).iter().any(|(n, _)| n == "holeReached") {
            assert!(t.elapsed() < Duration::from_secs(10), "no holeReached event");
            std::thread::sleep(Duration::from_millis(5));
        }
        let held = lock(&ev).iter().find(|(n, _)| n == "holeReached").unwrap().1.clone();
        assert_eq!(held["runId"], json!(id));
        assert_eq!(rt.call("cancel", &json!({"runId": id})).unwrap()["cancelled"], true);
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        assert_eq!(rt.stop_reason(&id).as_deref(), Some("user"), "settled stop reason survives unregister");
        assert_eq!(rt.call("cancel", &json!({"runId": id})).unwrap()["cancelled"], false, "already gone");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn actor_ask_fails_cleanly_when_the_driver_is_unwired() {
        let (rt, _ev, dir) = rt();
        let id = submit(&rt, "const a = await createActor({name: \"w\"});\nreturn await a.ask(\"hi\");");
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        let st = rt.call("status", &json!({"runId": id})).unwrap();
        assert!(matches!(st["status"].as_str(), Some("errored") | Some("stopped")), "{st}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tools_register_into_a_registry() {
        let (rt, _ev, dir) = rt();
        let mut reg = Registry::with_builtin();
        rt.register_tools(&mut reg, None);
        let names = reg.names();
        for n in ["CreateWorkflow", "FillWorkflowHole", "EvalWorkflowSnippet"] {
            assert!(names.iter().any(|x| x == n), "{n} missing in {names:?}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
