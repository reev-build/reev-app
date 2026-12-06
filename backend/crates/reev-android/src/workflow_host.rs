//! Workflow run host wiring: RunHost + LiveRuns + Wakers, the row sink (v4_workflow reducer state + host events),
//! the `workflow` hub channel backend, and registration of CreateWorkflow / FillWorkflowHole / EvalWorkflowSnippet.
//!
//! Actor sessions: the `Driver` is injected (`DriverFactoryFn`); production uses `reev_workflow::actor_driver::ActorDriver`
//! over the agent engine (see `inproc.rs`), tests use [`UnwiredDriver`], which refuses `create_actor_session`.
//! Journals are files (`<drafts>/runs/<run id>.jsonl`): unsettled runs resume by replay at startup (`resume_unsettled`).
//! Not covered (documented): AmendWorkflow (needs the workflow service's `AmendPort`) and settled runs' rows after a
//! restart (the row state is in memory). Saved workflow archives are real: the store is injected (`SavedWorkflowFiles`),
//! `SaveWorkflow`/`ListSavedWorkflows` are registered against it, and the `workflow` hub channel answers `saved` and
//! `start` on top of `reev_workflow::service::start_saved_workflow`.
use reev_agent_tools::fill_host::FillHost;
use reev_agent_tools::run_backend::{DraftStore, FsDraftStore, LiveRuns};
use reev_agent_tools::run_submit::RunSubmit;
use reev_agent_tools::workflow_create::CreateWorkflow;
use reev_agent_tools::workflow_eval_snippet::EvalWorkflowSnippet;
use reev_agent_tools::workflow_fill::FillWorkflowHole;
use reev_agent_tools::saved_workflow_tools::{ListSavedWorkflows, SaveWorkflow};
use reev_agent_tools::workflow_support::*;
use reev_agent_tools::Registry;
use reev_services::v4_workflow::{reduce_workflow_runs_state, WorkflowRunProgressEnvelope, WorkflowRunsState, ENTRY_LIMITS};
use reev_workflow::engine::Driver;
use reev_workflow::host::{HostConfig, RunHost, RunLink, RunRowSink, RunStartedRow, Wakers};
use reev_workflow::actor_driver::ActorRegistry;
use reev_workflow::file_journal::FileJournal;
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
        if t == "escalation-raised" {
            // an actor asked the main agent a question: the UI shows it and the main agent answers with ResolveWorkflowQuestion
            (self.publish)("escalationRaised", json!({"runId": run_id, "qid": payload.get("qid"), "actor": payload.get("actor"), "question": payload.get("question"), "askedAt": payload.get("askedAt")}));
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

pub struct WorkflowRuntime {
    pub host: Arc<RunHost>,
    pub live: LiveRuns,
    pub sink: Arc<StateSink>,
    runs_dir: std::path::PathBuf,
    pub actors: ActorRegistry,
    /// The saved-workflow archive. Injected, never a stub: `CreateWorkflow` resolves `name` sources
    /// through it, `SaveWorkflow`/`ListSavedWorkflows` write and read it, and the hub's `saved`/`start`
    /// methods answer from it.
    files: Arc<dyn SavedWorkflowFiles>,
}

impl WorkflowRuntime {
    /// `drafts_dir`: where draft scripts live (files_dir/workflows). `publish(event, data)`: host events on channel `workflow`.
    pub fn new(drafts_dir: &Path, publish: EventSink, driver_factory: DriverFactoryFn, files: Arc<dyn SavedWorkflowFiles>) -> Arc<Self> {
        Self::new_with_actors(drafts_dir, publish, driver_factory, ActorRegistry::new(), files)
    }

    /// As `new`, with the process-wide actor registry the driver factory and the control tools share.
    pub fn new_with_actors(
        drafts_dir: &Path,
        publish: EventSink,
        driver_factory: DriverFactoryFn,
        actors: ActorRegistry,
        files: Arc<dyn SavedWorkflowFiles>,
    ) -> Arc<Self> {
        let _ = std::fs::create_dir_all(drafts_dir);
        let runs_dir = drafts_dir.join("runs");
        let _ = std::fs::create_dir_all(&runs_dir);
        let drafts: Arc<dyn DraftStore> = Arc::new(FsDraftStore::new(drafts_dir));
        let wakers = Wakers::new();
        let live = LiveRuns::new(drafts).with_on_filled(wakers.hook());
        let sink = StateSink::new(publish);
        let host = RunHost::new(HostConfig {
            registry: Arc::new(live.clone()),
            sink: sink.clone(),
            wakers,
            driver_factory,
            journal_factory: {
                // one `<run id>.jsonl` per run under `<drafts>/runs`: a run survives an app restart and resumes by replay
                let dir = runs_dir.clone();
                Box::new(move |id| match FileJournal::open(&dir.join(format!("{id}.jsonl"))) {
                    Ok(j) => Box::new(j),
                    Err(e) => {
                        log::warn!(target: "REEV", "workflow journal for {id} is memory-only: {e}");
                        Box::new(MemoryJournal::new())
                    }
                })
            },
            validate_factory: Box::new(|| Box::new(|schema, payload| reev_workflow::schema::validate(schema, payload))),
            default_concurrency: DEFAULT_CONCURRENCY,
            limits: SandboxLimits::default(),
            id_gen: None,
        });
        Arc::new(Self { host, live, sink, runs_dir, actors, files })
    }

    /// Resume every run whose journal never settled (call once at startup, after the agent engine is installed).
    /// Returns `(run id, error)` for the runs that could not resume.
    pub fn resume_unsettled(&self) -> Vec<(String, String)> {
        let mut failed = vec![];
        for id in reev_workflow::file_journal::unsettled_runs(&self.runs_dir) {
            if let Err(e) = self.host.resume(&id) {
                log::warn!(target: "REEV", "workflow run {id} did not resume: {e}");
                failed.push((id, e));
            }
        }
        failed
    }

    /// Journal-backed stop reason: live engine first, then the settled record.
    pub fn stop_reason(&self, run_id: &str) -> Option<String> {
        self.live.stop_reason(run_id).or_else(|| self.sink.settled_stop_reason(run_id))
    }

    /// Backend of the `workflow` hub channel: `runs`, `status {runId}`, `cancel {runId}`,
    /// `questions`, and the saved-workflow pair `saved` (list both archives) / `start {name,
    /// scope?, args?, cwd?}` (launch one through `start_saved_workflow`).
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        let run_id = args.get("runId").and_then(Value::as_str);
        match method {
            "runs" => Ok(self.sink.runs()),
            "status" => Ok(self.sink.run(run_id.ok_or("runId required")?).unwrap_or(Value::Null)),
            // questions actors escalated to the main agent and nobody has answered yet
            "questions" => Ok(json!({"questions": self.actors.pending_questions()})),
            "cancel" => Ok(json!({"cancelled": self.host.cancel(run_id.ok_or("runId required")?, StopReason::User)})),
            // Saved workflows, both archives, with the files that could not be read named rather
            // than skipped (the pane shows them so they can be fixed).
            "saved" => {
                let list = self.files.list(&self.cwd_of(args));
                Ok(json!({
                    "workflows": list
                        .workflows
                        .iter()
                        .map(|r| json!({
                            "name": r.name,
                            "description": r.description,
                            "whenToUse": r.when_to_use,
                            "args": r.args_decl,
                            "scope": r.scope,
                            "path": r.path,
                        }))
                        .collect::<Vec<_>>(),
                    "invalid": list
                        .invalid
                        .iter()
                        .map(|b| json!({"path": b.path, "reason": b.reason}))
                        .collect::<Vec<_>>(),
                }))
            }
            "start" => {
                let name = args.get("name").and_then(Value::as_str).ok_or("name required")?;
                let scope = args.get("scope").and_then(Value::as_str);
                let launch_args = args.get("args").filter(|v| !v.is_null());
                let store = ArchiveStore { files: self.files.clone(), cwd: self.cwd_of(args) };
                let mut port = LaunchRunPort(self.host.clone());
                let mut host = HubLaunchHost { n: 0, host: self.host.clone() };
                match reev_workflow::service::start_saved_workflow(
                    &store,
                    &TsFrontEnd,
                    Some(&mut port),
                    &mut host,
                    name,
                    scope,
                    launch_args,
                ) {
                    Ok((run_id, message)) => Ok(json!({"runId": run_id, "message": message})),
                    Err(rejected) => Err(rejected.message.unwrap_or_else(|| {
                        format!("the workflow could not be started ({})", rejected.reason.as_str())
                    })),
                }
            }
            _ => Err(format!("unknown workflow method: {method}")),
        }
    }

    /// The workspace a saved-workflow call is about: `cwd` from the request, else the process cwd.
    fn cwd_of(&self, args: &Value) -> std::path::PathBuf {
        args.get("cwd")
            .and_then(Value::as_str)
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| std::path::PathBuf::from("."))
    }

    /// Register CreateWorkflow, FillWorkflowHole, EvalWorkflowSnippet, SaveWorkflow and
    /// ListSavedWorkflows. `skill_probe`: whether the dynamic-workflows skill is loaded.
    pub fn register_tools(self: &Arc<Self>, reg: &mut Registry, skill_probe: Option<SkillProbe>) {
        let analyzer: Arc<dyn WorkflowScriptAnalyzer> = Arc::new(FrontEndAnalyzer(TsFrontEnd));
        let mut create = CreateWorkflow::new(analyzer.clone(), self.files.clone())
            .with_run_port(Arc::new(RunSubmit::new(self.host.clone())));
        let mut fill = FillWorkflowHole::new(analyzer).with_port(Arc::new(FillHost::new(self.live.run_host())));
        let mut eval = EvalWorkflowSnippet::new().with_port(Arc::new(reev_agent_tools::jsrepl::snippet_port::JsReplSnippetPort::new()));
        // The archive tools: without these the model can describe a saved workflow and never
        // write or find one (SaveWorkflow had a contract and no handler; ListSavedWorkflows had
        // neither a handler nor a registered schema).
        let mut save = SaveWorkflow::new(self.files.clone());
        let list = ListSavedWorkflows::new(self.files.clone());
        if let Some(p) = skill_probe {
            create = create.with_skill_probe(p.clone());
            fill = fill.with_skill_probe(p.clone());
            eval = eval.with_skill_probe(p.clone());
            save = save.with_skill_probe(p);
        }
        reg.register(Arc::new(create));
        reg.register(Arc::new(fill));
        reg.register(Arc::new(eval));
        reg.register(Arc::new(save));
        reg.register(Arc::new(list));
    }

    /// Install the hub channel backend.
    pub fn install_hub_handler(self: &Arc<Self>) {
        let me = self.clone();
        reev_hub::set_workflow_handler(Arc::new(move |m, a| me.call(m, a)));
    }
}

/// `reev_workflow::service::SavedStore` over the archive, resolved against one workspace.
struct ArchiveStore {
    files: Arc<dyn SavedWorkflowFiles>,
    cwd: std::path::PathBuf,
}

impl reev_workflow::service::SavedStore for ArchiveStore {
    fn resolve(&self, name: &str, scope: Option<&str>) -> reev_workflow::service::SavedLookup {
        use reev_workflow::service::{SavedLookup, SavedWorkflow};
        match self.files.resolve(&self.cwd, name, scope) {
            Ok(r) => SavedLookup::Found(SavedWorkflow {
                name: r.name,
                scope: r.scope,
                path: r.path,
                script: r.script,
                description: String::new(),
                args_schema: r.args_decl,
            }),
            Err(SavedResolveFailure::InvalidName { detail }) => SavedLookup::InvalidName(detail),
            Err(SavedResolveFailure::NotFound) => SavedLookup::NotFound,
            Err(SavedResolveFailure::ParseError { path, detail })
            | Err(SavedResolveFailure::ReadError { path, detail }) => {
                SavedLookup::Unreadable { path, detail }
            }
        }
    }

    fn validate_args(
        &self,
        schema: Option<&Value>,
        args: Option<&Value>,
    ) -> Result<Value, Vec<String>> {
        self.files.validate_args(schema, args)
    }
}

/// `RunPort` over the run host: a launched saved workflow is an ordinary submitted run.
struct LaunchRunPort(Arc<RunHost>);

impl reev_workflow::service::RunPort for LaunchRunPort {
    fn submit(&mut self, req: reev_workflow::service::SubmitRequest) -> Result<String, String> {
        let v = json!({
            "scriptText": req.script_text,
            "name": req.name,
            "args": req.args,
            "toolCallId": req.tool_call_id,
            "modelBindings": req.model_bindings,
        });
        let submit = reev_workflow::host::SubmitRequest::from_json(&v)?;
        self.0.submit(submit)
    }
}

/// Ids for the launch turn's tool call, and the answer to "is this host already running something".
/// The reference mints a fresh id per launch; this only has to be unique within the process.
struct HubLaunchHost {
    n: u64,
    /// The run host this launch would submit into. The busy predicate must read its live state:
    /// `LaunchHost::has_active_or_queued_turn_work` defaults to `false`, so a host that implements
    /// only `mint_id` inherits "never busy" and start_saved_workflow's SessionBusy guard never fires.
    host: Arc<RunHost>,
}

impl reev_workflow::service::LaunchHost for HubLaunchHost {
    fn has_active_or_queued_turn_work(&self) -> bool {
        self.host.live_count() > 0
    }
    fn mint_id(&mut self) -> String {
        self.n += 1;
        format!("hub-{}-{}", std::process::id(), self.n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn rt() -> (Arc<WorkflowRuntime>, Arc<Mutex<Vec<(String, Value)>>>, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("wf-host-{}-{:?}", std::process::id(), std::thread::current().id()));
        let ev: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(vec![]));
        let e2 = ev.clone();
        let files: Arc<dyn SavedWorkflowFiles> =
            Arc::new(reev_agent_tools::saved_workflow_store::FsSavedWorkflows::new(dir.join("home/.zcode/workflows")));
        let rt = WorkflowRuntime::new(&dir, Arc::new(move |n, d| lock(&e2).push((n.to_string(), d))), Box::new(|_| Box::new(UnwiredDriver)), files);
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

    /// The two hub methods the saved-workflows pane calls: `saved` lists both archives through the
    /// injected store, and `start` on an unknown name is refused in words the pane can show.
    #[test]
    fn hub_lists_saved_workflows_and_refuses_an_unknown_name() {
        let (rt, _ev, dir) = rt();
        let files = reev_agent_tools::saved_workflow_store::FsSavedWorkflows::new(dir.join("home/.zcode/workflows"));
        files
            .save(
                &dir,
                &reev_agent_tools::workflow_support::SavedWorkflowDraft {
                    name: "nightly".into(),
                    description: "Audit the repo".into(),
                    when_to_use: None,
                    args_decl: None,
                    script: "return 1;".into(),
                    scope: "project".into(),
                    overwrite: false,
                },
            )
            .unwrap();
        let listed = rt.call("saved", &json!({"cwd": dir.to_string_lossy()})).unwrap();
        assert_eq!(listed["workflows"][0]["name"], json!("nightly"), "{listed}");
        assert_eq!(listed["workflows"][0]["scope"], json!("project"));
        assert_eq!(listed["invalid"], json!([]));

        let err = rt
            .call("start", &json!({"name": "nope", "cwd": dir.to_string_lossy()}))
            .unwrap_err();
        assert!(err.contains("No saved workflow named 'nope'"), "{err}");
    }

    /// The launch guard reads as present and protected nothing: HubLaunchHost implemented only
    /// `mint_id`, so it inherited LaunchHost's `has_active_or_queued_turn_work` default of `false`
    /// and a second start mid-run launched a second run instead of refusing.
    #[test]
    fn a_second_start_while_a_run_is_live_is_refused_as_busy() {
        let (rt, ev, dir) = rt();
        let files = reev_agent_tools::saved_workflow_store::FsSavedWorkflows::new(dir.join("home/.zcode/workflows"));
        // Blocks on a hole, so the run stays live until it is cancelled.
        files
            .save(
                &dir,
                &reev_agent_tools::workflow_support::SavedWorkflowDraft {
                    name: "slow".into(),
                    description: "waits at a hole".into(),
                    when_to_use: None,
                    args_decl: None,
                    script: "const v = await hole<number>(\"how many\", \"pick\");\nreturn v;".into(),
                    scope: "project".into(),
                    overwrite: false,
                },
            )
            .unwrap();
        let cwd = dir.to_string_lossy().to_string();
        let first = rt.call("start", &json!({"name": "slow", "cwd": cwd})).expect("first start launches");
        let t = Instant::now();
        while !lock(&ev).iter().any(|(n, _)| n == "holeReached") {
            assert!(t.elapsed() < Duration::from_secs(10), "the first run never went live: {first}");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(rt.host.live_count(), 1);
        // Mid-run: refused as busy, and no second run exists.
        let err = rt.call("start", &json!({"name": "slow", "cwd": cwd})).unwrap_err();
        assert!(err.contains("session_busy"), "{err}");
        assert_eq!(rt.host.live_count(), 1, "a refused start must not leave a second run behind");
        // Control: the predicate cannot pass by always saying busy - an idle host still launches.
        let run_id = first["runId"].as_str().unwrap().to_string();
        assert!(rt.call("cancel", &json!({"runId": run_id})).unwrap()["cancelled"].as_bool().unwrap_or(false));
        assert!(rt.host.join(&run_id, Duration::from_secs(10)));
        assert_eq!(rt.host.live_count(), 0);
        let again = rt.call("start", &json!({"name": "slow", "cwd": cwd})).expect("an idle host launches");
        assert!(again["runId"].is_string(), "{again}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
