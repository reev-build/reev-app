//! Workflow run host wiring: RunHost + LiveRuns + Wakers, the row sink (v4_workflow reducer state + host events),
//! the `workflow` hub channel backend, and registration of CreateWorkflow / FillWorkflowHole / EvalWorkflowSnippet.
//!
//! Actor sessions: the `Driver` is injected (`DriverFactoryFn`); production uses `reev_workflow::actor_driver::ActorDriver`
//! over the agent engine (see `inproc.rs`), tests use [`UnwiredDriver`], which refuses `create_actor_session`.
//! Journals are files (`<drafts>/runs/<run id>.jsonl`): unsettled runs resume by replay at startup (`resume_unsettled`).
//! Not covered (documented): the amend UI and the workflow service's `AmendPort` - AmendWorkflow itself is
//! registered, over the run host, with the host's live model catalog for a requested subagent model - and settled
//! runs' rows after a restart (the row state is in memory). Saved workflow archives are real: the store is injected (`SavedWorkflowFiles`),
//! `SaveWorkflow`/`ListSavedWorkflows` are registered against it, and the `workflow` hub channel answers `saved` and
//! `start` on top of `reev_workflow::service::start_saved_workflow`.
use reev_agent_tools::fill_host::FillHost;
use reev_agent_tools::run_backend::{DraftStore, FsDraftStore, LiveRuns};
use reev_agent_tools::workflow_amend::AmendWorkflow;
use reev_agent_tools::workflow_amend_host::WorkflowAmendAdapter;
use reev_agent_tools::run_submit::RunSubmit;
use reev_agent_tools::workflow_create::CreateWorkflow;
use reev_agent_tools::workflow_eval_snippet::EvalWorkflowSnippet;
use reev_agent_tools::workflow_fill::FillWorkflowHole;
use reev_agent_tools::saved_workflow_tools::{ListSavedWorkflows, SaveWorkflow};
use reev_agent_tools::ports::ModelCatalogPort;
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

/// `ListWorkflowRuns` / `GetWorkflowRun` over the app's own reduced run state (`StateSink`) and the
/// live runs (`LiveRuns`). The two sources are deliberately different: the list is the app's tracked
/// runs - the same rows the run panel shows, capped by the reducer - and the detail is the run itself,
/// so state, waiting holes and pending questions come from one backend.
/// `service::AmendPort` over the run host and its journal.
///
/// Four of the five methods read state the host already holds; `amend` is the only write: it mints a
/// successor run from the predecessor's stored script and supersedes the predecessor.
///
/// `get_task` reads TWO sources, which the next reader will otherwise assume is one:
/// - the journal record answers parent session, status, superseded_by, name and the concurrency cap;
/// - `subagent_model` and `model_bindings` are not in the record - they are launch fields, and the
///   app's reduced run row (the same row the runs pane shows) is where they survive.
///
/// A run whose row has been evicted from the reducer, or whose journal predates the record, therefore
/// reports those two as `None`. The amend service then reads a requested model as changed and mints a
/// successor instead of answering Unchanged: the safe direction, since it does the work rather than
/// refusing a real change. `amend_with_a_model_whose_launch_row_is_gone_mints_a_successor` pins it.
struct AmendHost {
    host: Arc<RunHost>,
    sink: Arc<StateSink>,
}

fn snapshot_of(rec: &reev_workflow::types::RunRecord, row: Option<&Value>) -> reev_workflow::service::RunSnapshot {
    let field = |k: &str| row.and_then(|r| r.get(k)).filter(|v| !v.is_null()).cloned();
    reev_workflow::service::RunSnapshot {
        parent_session_id: rec.parent_session_id.clone(),
        run_status: rec.status,
        superseded_by: rec.superseded_by.clone(),
        name: rec.name.clone(),
        subagent_model: field("subagentModel").and_then(|v| v.as_str().map(str::to_string)),
        max_concurrency: rec.caps.map(|c| c.max_concurrency),
        model_bindings: field("modelBindings"),
    }
}

impl reev_workflow::service::AmendPort for AmendHost {
    fn get_task(&self, run_id: &str) -> Option<reev_workflow::service::RunSnapshot> {
        let rec = self.host.journal(run_id).get_run(run_id)?;
        let row = self.sink.run(run_id);
        Some(snapshot_of(&rec, row.as_ref()))
    }
    fn get_script(&self, run_id: &str) -> Option<String> {
        self.host.journal(run_id).get_run(run_id)?.script_text.filter(|s| !s.is_empty())
    }
    fn default_concurrency(&self) -> Option<u32> {
        Some(self.host.default_concurrency())
    }
    fn retune_concurrency(&mut self, run_id: &str, max_concurrency: Option<u32>) -> Option<reev_workflow::service::RetuneAnswer> {
        let default_concurrency = self.host.default_concurrency();
        let next = max_concurrency.unwrap_or(default_concurrency);
        let (previous, changed) = self.host.with_engine(run_id, |e| {
            let previous = e.caps().max_concurrency;
            (previous, e.set_max_concurrency(next as f64))
        })?;
        Some(if changed {
            reev_workflow::service::RetuneAnswer::Ok { previous, max_concurrency: next, default_concurrency }
        } else {
            reev_workflow::service::RetuneAnswer::Unchanged
        })
    }
    fn amend(&mut self, req: reev_workflow::service::AmendRequest) -> Result<reev_workflow::service::AmendAnswer, String> {
        let predecessor = &req.predecessor_run_id;
        let rec = self
            .host
            .journal(predecessor)
            .get_run(predecessor)
            .ok_or_else(|| format!("No journal for run {predecessor}."))?;
        let mut launch_extra = Map::new();
        if let Some(m) = req.subagent_model.clone() {
            launch_extra.insert("subagentModel".into(), json!(m));
        }
        if let Some(b) = req.model_bindings.clone() {
            launch_extra.insert("modelBindings".into(), b);
        }
        let submit = reev_workflow::host::SubmitRequest {
            script_text: req.script_text,
            cwd: rec.cwd,
            name: rec.name,
            // `inherit_args` is what makes an amend a change of settings rather than a fresh run.
            args: if req.inherit_args { rec.args } else { None },
            parent_session_id: rec.parent_session_id,
            tool_call_id: Some(req.tool_call_id.clone()),
            script_path: None,
            max_concurrency: req.max_concurrency,
            launch_extra,
        };
        // Submit the successor FIRST. A submit that fails must leave the predecessor live and unstopped;
        // superseding first would turn a refused amend into a dead run with nothing to replace it.
        let successor = self.host.submit(submit)?;
        // Then supersede. A live predecessor is stopped with the reason and the successor's id, which is
        // what makes its row read `superseded` rather than `stopped`; a settled one is left alone (the
        // service refuses a completed predecessor before reaching here).
        if self.host.is_live(predecessor) {
            self.host.with_engine(predecessor, |e| {
                e.stop(reev_workflow::types::StopReason::Superseded, None, Some(successor.clone()))
            });
        }
        Ok(reev_workflow::service::AmendAnswer::Ok { run_id: successor, superseded_run_id: Some(predecessor.clone()) })
    }
}

/// `ResumeWorkflowRun` over the run host: the same script replays from the journal, journaled sites
/// settle from it and only the unfinished work reruns. The host's refusals (already live, already
/// settled, no journal for the id, changed script hash) are the useful half of a failure here - they
/// are what tells the model to amend the run or start a fresh one - so they pass through unchanged.
struct ResumeHost {
    host: Arc<RunHost>,
}

impl reev_agent_tools::ports::ResumeWorkflowPort for ResumeHost {
    fn resume(&self, run_id: &str) -> Result<String, String> {
        self.host.resume(run_id)
    }
}

pub struct RunsReadPort {
    sink: Arc<StateSink>,
    live: LiveRuns,
}

impl RunsReadPort {
    pub fn new(sink: Arc<StateSink>, live: LiveRuns) -> Self {
        Self { sink, live }
    }
}

impl reev_agent_tools::workflow_runs::WorkflowRunsPort for RunsReadPort {
    fn list(&self) -> Vec<serde_json::Value> {
        let g = self.sink.runs();
        let mut rows = g["runs"].as_array().cloned().unwrap_or_default();
        // The reducer appends a run the first time it sees it and evicts from the front, so the
        // newest run is last; the tool's model-facing contract says newest first.
        rows.reverse();
        rows
    }

    fn detail(&self, run_id: &str) -> Option<reev_agent_tools::workflow_runs::WorkflowRunDetail> {
        use reev_agent_tools::workflow_fill::FillHolePort;
        use reev_workflow::run_host::HoleRunBackend;
        // One backend gives state, holes and the parked set: get_task projects the snapshot,
        // ask_specs is the run's registered ask table (the questions it is waiting on).
        let snap = reev_agent_tools::fill_host::FillHost::new(self.live.run_host()).get_task(run_id)?;
        let mut asks: Vec<(String, bool, Option<serde_json::Value>)> = self
            .live
            .ask_specs(run_id)
            .into_iter()
            .map(|(id, spec)| (id, spec.typed, spec.schema))
            .collect();
        // A HashMap has no asking order; sort by id so two calls answer the same list.
        asks.sort_by(|a, b| a.0.cmp(&b.0));
        Some(reev_agent_tools::workflow_runs::WorkflowRunDetail {
            run_id: run_id.to_string(),
            name: snap.name,
            status: snap.run_status,
            stop_reason: snap.stop_reason,
            script_path: snap.script_path,
            parent_session_id: snap.parent_session_id,
            holes: snap
                .holes
                .unwrap_or_default()
                .into_iter()
                .map(|h| json!({"site_id": h.site_id, "name": h.name, "type": h.type_text, "state": h.state, "line": h.line}))
                .collect(),
            pending_questions: asks
                .into_iter()
                .map(|(id, typed, schema)| json!({"id": id, "typed": typed, "schema": schema}))
                .collect(),
        })
    }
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
            // Resume a stopped run from its journal (`RunHost::resume`): the same script replays,
            // journaled sites settle from the journal and only unfinished work reruns. The host's own
            // reason comes back for a run that is live, already settled, journal-less or changed.
            "resume" => self
                .host
                .resume(run_id.ok_or("runId required")?)
                .map(|id| json!({"runId": id})),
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
                        // The code beside the prose: the pane picks its own localized sentence
                        // from it, and the prose stays for logs and as the fallback.
                        .map(|b| json!({"path": b.path, "reason": b.reason, "code": b.code}))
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
    /// `model_catalog`: the host's live catalog, which AmendWorkflow resolves a requested subagent
    /// model against (`None` = the typecheck-only host, where a requested model is refused).
    pub fn register_tools(
        self: &Arc<Self>,
        reg: &mut Registry,
        skill_probe: Option<SkillProbe>,
        model_catalog: Option<Arc<dyn ModelCatalogPort>>,
    ) {
        let analyzer: Arc<dyn WorkflowScriptAnalyzer> = Arc::new(FrontEndAnalyzer(TsFrontEnd));
        let mut create = CreateWorkflow::new(analyzer.clone(), self.files.clone())
            .with_run_port(Arc::new(RunSubmit::new(self.host.clone())));
        let mut fill = FillWorkflowHole::new(analyzer.clone()).with_port(Arc::new(FillHost::new(self.live.run_host())));
        let mut eval = EvalWorkflowSnippet::new().with_port(Arc::new(reev_agent_tools::jsrepl::snippet_port::JsReplSnippetPort::new()));
        // The archive tools: without these the model can describe a saved workflow and never
        // write or find one (SaveWorkflow had a contract and no handler; ListSavedWorkflows had
        // neither a handler nor a registered schema).
        let mut save = SaveWorkflow::new(self.files.clone());
        let list = ListSavedWorkflows::new(self.files.clone());
        // AmendWorkflow: the five-method port over the run host and its journal, with the two resolvers
        // the adapter takes (a stopped run's real stop reason, and the draft a run was launched from).
        let mut amend = AmendWorkflow::new(analyzer, self.files.clone()).with_run_port(Arc::new(
            WorkflowAmendAdapter::new(AmendHost { host: self.host.clone(), sink: self.sink.clone() })
                .with_stop_reason(self.live.stop_reason_fn())
                .with_script_path(self.live.script_path_fn()),
        ));
        if let Some(p) = skill_probe {
            create = create.with_skill_probe(p.clone());
            fill = fill.with_skill_probe(p.clone());
            eval = eval.with_skill_probe(p.clone());
            save = save.with_skill_probe(p.clone());
            amend = amend.with_skill_probe(p);
        }
        // The amend tool's catalog. `AmendWorkflow::with_catalog` had no caller at all, so every
        // requested `subagent_model` came back workflow_subagent_model_unresolved while the same
        // name resolved fine through ListModels in the same session.
        if let Some(c) = model_catalog {
            amend = amend.with_catalog(c);
        }
        reg.register(Arc::new(create));
        reg.register(Arc::new(fill));
        reg.register(Arc::new(eval));
        reg.register(Arc::new(save));
        reg.register(Arc::new(list));
        // The read pair. Both are named by other tools' descriptions and by three workflow messages,
        // and until now neither existed: ListWorkflowRuns for the ids, GetWorkflowRun for the state,
        // the holes a run is waiting at and the questions it is waiting on.
        let runs: Arc<dyn reev_agent_tools::workflow_runs::WorkflowRunsPort> =
            Arc::new(RunsReadPort::new(self.sink.clone(), self.live.clone()));
        reg.register(Arc::new(reev_agent_tools::workflow_runs::ListWorkflowRuns { port: runs.clone() }));
        reg.register(Arc::new(reev_agent_tools::workflow_runs::GetWorkflowRun { port: runs }));
        // ResumeWorkflowRun: `RunHost::resume` has existed (and been tested) while the tool was declared
        // in the contract and registered nowhere, so the model was offered a name the registry did not
        // hold. One call site is all it ever needed.
        reg.register(Arc::new(reev_agent_tools::workflow_resume::ResumeWorkflowRun {
            port: Arc::new(ResumeHost { host: self.host.clone() }),
        }));
        // The last unregistered workflow tool: declared in the contract since the beginning, and the
        // port it needs is the five methods on `AmendHost` above.
        reg.register(Arc::new(amend));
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
    fn resume_is_reachable_and_answers_the_hosts_own_reason() {
        let (rt, _ev, dir) = rt();
        // No journal for this id: the arm is reachable from the channel and the reason is the run
        // host's own, not a channel-level stub.
        let err = rt.call("resume", &json!({"runId": "nope"})).unwrap_err();
        assert!(err.contains("No journal for run nope"), "{err}");
        assert!(rt.call("resume", &Value::Null).is_err(), "runId is required");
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

    /// AmendWorkflow's catalog, through the registration the host actually runs.
    ///
    /// `AmendWorkflow::with_catalog` existed and nothing called it, so `resolve_amend_subagent_model_choice`
    /// refused every requested model with `workflow_subagent_model_unresolved` while the same name
    /// resolved fine through ListModels in the same session. This drives the production path - the
    /// host's own `register_tools`, the same `live_catalog` the boot path wires - and the negative
    /// control is the same call with the catalog left out, which has to refuse.
    #[test]
    fn the_amend_tool_resolves_a_requested_subagent_model_from_the_live_catalog() {
        use reev_agent_tools::Tool as _;
        // One provider, one model, in the shape the directory produces: the rows ListModels serves.
        let directory = Arc::new(reev_agent_models::directory::ProviderDirectory::fixed(
            vec![json!({
                "providerId": "mine", "providerName": "Mine",
                "config": {
                    "personalModelIds": ["glm-5"],
                    "api": {"type": "openai-chat-completions", "baseUrl": "https://api.example.com/v1"},
                    "access": {"type": "api-key", "apiKey": "k"}
                }
            })],
            None,
        ));
        let catalog = crate::model_catalog::live_catalog(&directory);
        let entries = catalog.list_models();
        assert_eq!(entries.len(), 1, "the fixed directory has to produce one model: {entries:?}");
        let requested = format!("{}/{}", entries[0].provider_id, entries[0].model_id);
        let ctx = reev_agent_tools::ToolCtx::new(
            std::path::Path::new("/tmp"),
            reev_agent_tools::perm::Permissions::new(reev_agent_tools::perm::Mode::Yolo, vec![]),
            Arc::new(reev_agent_tools::perm::DenyAsker),
        );

        // A real run: the amend tool reads its predecessor through the run port, and the model is
        // resolved against the snapshot that comes back.
        let (rt, _ev, tmp) = rt();
        let id = submit(&rt, "return 1;");
        assert!(rt.host.join(&id, Duration::from_secs(10)), "the run has to settle before it can be amended");
        let input = json!({"run_id": id, "subagent_model": requested});

        let mut reg = Registry::with_builtin();
        rt.register_tools(&mut reg, None, Some(catalog));
        let wired = reg
            .get("AmendWorkflow")
            .expect("the host registers AmendWorkflow")
            .resolve_input(&ctx, &input);
        let wired = wired.unwrap_or_else(|e| {
            assert!(
                !e.message.contains("workflow_subagent_model_unresolved"),
                "the requested model was refused even though the live catalog carries it: {}",
                e.message
            );
            panic!("the amend did not get past model resolution: {}", e.message)
        });
        let resolved = wired["subagent_model"].as_str().unwrap_or_default();
        assert!(
            resolved.starts_with(&requested),
            "the requested model has to come back resolved, not dropped: {resolved:?}"
        );

        // Negative control: the same call, the same registration, with the catalog left out.
        let mut bare = Registry::with_builtin();
        rt.register_tools(&mut bare, None, None);
        let bare = bare
            .get("AmendWorkflow")
            .expect("the host registers AmendWorkflow")
            .resolve_input(&ctx, &input)
            .expect_err("a requested model with no catalog is refused");
        assert!(bare.message.contains("workflow_subagent_model_unresolved"), "{}", bare.message);

        let _ = std::fs::remove_dir_all(tmp);
    }

    /// The contract offers ten workflow tools; this asserts that every one of them has a handler in
    /// the registry this host builds. `tools_register_into_a_registry` checks three names by hand,
    /// which is why ResumeWorkflowRun could sit in the contract, be offered to the model, and have
    /// no handler while every test in the tree passed.
    ///
    /// The list below is what may be missing, with the blocker named, and it is compared both ways:
    /// a new unregistered tool fails this test, and registering one of these fails it too until the
    /// entry comes off the list with it. Source text cannot answer this question - a name in a
    /// schema or a doc comment is not a handler, and toolset_coverage.rs says so in its own header -
    /// so the answer is read from the registry itself.
    ///
    /// This test was deleted on the belief that its missing set was empty once AmendWorkflow and
    /// ResumeWorkflowRun were registered. It was not empty: the run at bd00ac7f
    /// reported `left: ["ResolveWorkflowQuestion"]` against `right: ["AmendWorkflow",
    /// "ResumeWorkflowRun"]`, which is a stale entry AND a tool the contract offers with no handler
    /// here. Deleting the check because a red is predicted is how the predicted red stops being
    /// visible; the entries move, the check does not go.
    #[test]
    fn every_contract_workflow_tool_has_a_handler() {
        const KNOWN_UNREGISTERED: &[(&str, &str)] = &[
            (
                "ResolveWorkflowQuestion",
                "workflow: registered by inproc.rs:614 with SubmitResult and Escalate, not by WorkflowHost::register_tools, so the registry this test builds cannot see it - the app's registry does serve it. It belongs here rather than in the served set because this test reads one registration function, and moving it out would mean asserting a name the function does not register.",
            ),
        ];
        let (rt, _ev, dir) = rt();
        let mut reg = Registry::with_builtin();
        rt.register_tools(&mut reg, None, None);
        let names = reg.names();
        let mut missing: Vec<&str> = reev_agent_tools::contract::all()
            .iter()
            .map(|c| c.name.as_str())
            .filter(|n| n.contains("Workflow"))
            .filter(|n| !names.iter().any(|x| x == n))
            .collect();
        missing.sort_unstable();
        let mut expected: Vec<&str> = KNOWN_UNREGISTERED.iter().map(|(n, _)| *n).collect();
        expected.sort_unstable();
        assert_eq!(
            missing, expected,
            "the workflow contract offers {} tool(s) this host does not serve: {:?}. The served list is the registry, not the contract (runtime.rs:531), so each one is a capability the model never sees rather than a call that fails - a missing feature, which is why it can sit here without a session going red. Known and accepted, with the blocker named: {:?}. A name new to that list needs a handler or an entry with its blocker; a known name that is now registered needs its entry removed.",
            missing.len(), missing, KNOWN_UNREGISTERED
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What the model can call is the registry, not the contract. `AgentTools::specs`
    /// (reev-agent-tools/src/runtime.rs:531) builds the block from
    /// `Registry::model_definitions()` minus the deferred set, and nothing else reads
    /// contract/tools.json for it - `contract::get` is a tool fetching its own schema, and
    /// `contract::all()` appears only in drift tests.
    ///
    /// So the two directions are not equal, and only one of them is a bug:
    /// - served but not declared: the model is offered a tool with no contract entry. That is the
    ///   failure this asserts against.
    /// - declared but not served: the tool is invisible to the model. A missing feature, not a
    ///   failed turn - the reason a contract tool can sit unserved without anything going red.
    ///   Printed rather than asserted, because it cannot break a session and a permanently red test
    ///   gets ignored. The handler question is asserted by every_contract_workflow_tool_has_a_handler,
    ///   which reads the registry and compares against a named list.
    #[test]
    fn every_served_workflow_tool_is_declared() {
        let (rt, _ev, dir) = rt();
        let mut reg = Registry::with_builtin();
        rt.register_tools(&mut reg, None, None);
        let served: Vec<String> = reg
            .model_definitions()
            .iter()
            .filter_map(|d| d["name"].as_str().map(str::to_string))
            .collect();
        let declared: Vec<&str> = reev_agent_tools::contract::all()
            .iter()
            .map(|c| c.name.as_str())
            .collect();

        let mut undeclared: Vec<&str> = served
            .iter()
            .map(String::as_str)
            .filter(|n| n.contains("Workflow"))
            .filter(|n| !declared.contains(n))
            .collect();
        undeclared.sort_unstable();
        assert!(
            undeclared.is_empty(),
            "this host serves workflow tool(s) the contract does not declare: {:?}. The model is offered them with no schema, because the served list is the registry (runtime.rs:531), so a user can call a tool whose contract nobody wrote. Declare it in contract/tools.json or stop registering it.",
            undeclared
        );

        let mut absent: Vec<&str> = declared
            .iter()
            .copied()
            .filter(|n| n.contains("Workflow"))
            .filter(|n| !served.iter().any(|s| s == n))
            .collect();
        absent.sort_unstable();
        println!(
            "workflow tools the contract declares and this host does not serve (invisible to the model, so a missing feature rather than a failed turn): {absent:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The record read-back has to happen on a host whose journal is the device's own: a fresh
    /// in-memory journal per call proves nothing about production, which is what the FileJournal is.
    #[test]
    fn amend_reads_a_settled_runs_record_from_the_file_journal() {
        use reev_workflow::service::AmendPort;
        let (rt, _ev, dir) = rt();
        let id = submit(&rt, "return 1;");
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        let h = AmendHost { host: rt.host.clone(), sink: rt.sink.clone() };
        let snap = h.get_task(&id).expect("the file journal answers after settlement");
        assert_eq!(snap.parent_session_id.as_deref(), Some("s1"));
        assert_eq!(snap.run_status, Some(reev_workflow::types::RunStatus::Completed));
        assert!(snap.superseded_by.is_none());
        assert_eq!(h.get_script(&id).as_deref(), Some("return 1;"));
        assert_eq!(h.default_concurrency(), Some(rt.host.default_concurrency()));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The ordering constraint, tested on the path that can break it: a successor that fails to submit
    /// must leave the predecessor live and unstopped. Superseding first would turn a refused amend into
    /// a dead run with nothing to replace it.
    #[test]
    fn a_refused_amend_leaves_the_predecessor_live_and_unstopped() {
        use reev_workflow::service::{AmendPort, AmendRequest};
        let (rt, ev, dir) = rt();
        let id = submit(&rt, "const v = await hole<number>(\"how many\", \"pick\");\nreturn v;");
        let t = Instant::now();
        while !lock(&ev).iter().any(|(n, _)| n == "holeReached") {
            assert!(t.elapsed() < Duration::from_secs(10), "no holeReached event");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(rt.host.is_live(&id));
        let mut h = AmendHost { host: rt.host.clone(), sink: rt.sink.clone() };
        let attempt = h.amend(AmendRequest {
                script_text: "interface A { x: Foo }\nreturn 1;".into(),
                predecessor_run_id: id.clone(),
                tool_call_id: "t1".into(),
                max_concurrency: None,
                subagent_model: None,
                model_bindings: None,
                inherit_args: true,
            });
        let err = match attempt {
            Err(e) => e,
            Ok(_) => panic!("a successor whose script does not compile must be refused"),
        };
        assert!(!err.is_empty(), "the host's refusal has to say something");
        assert!(rt.host.is_live(&id), "a refused amend must leave the predecessor running");
        assert_eq!(rt.call("cancel", &json!({"runId": id})).unwrap()["cancelled"], true);
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        assert_eq!(rt.stop_reason(&id).as_deref(), Some("user"), "never superseded by a refused amend");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The behaviour a missing launch row creates, named for its reason: a run whose launch row is gone
    /// cannot prove its model is unchanged, so amending with a model set mints a successor instead of
    /// answering Unchanged. Doing the work beats refusing a real change - and this is a documented,
    /// tested behaviour rather than a note, because a behaviour nobody can find in the tests becomes a
    /// bug report at 3am.
    #[test]
    fn amend_with_a_model_whose_launch_row_is_gone_mints_a_successor() {
        use reev_workflow::service::{amend_workflow_run_settings, AmendInput, Analysis, ScriptFrontEnd, Tri};
        // A model the service can canonicalise: with no catalog it refuses a *requested* model
        // (SUBAGENT_MODEL_UNAVAILABLE), which is a different refusal than the one under test.
        struct Cat;
        impl reev_workflow::service::ModelCatalog for Cat {
            fn resolve(&self, text: &str) -> Result<String, String> {
                Ok(text.to_string())
            }
        }
        struct Fe;
        impl ScriptFrontEnd for Fe {
            fn analyze(&self, _s: &str, _b: Option<&Value>) -> Analysis {
                Analysis { ok: true, diagnostics: vec![], script_hash: "h".into(), warnings: vec![], fanout_names: vec![], unbound_models: vec![], model_bindings: None }
            }
        }
        let (rt, ev, dir) = rt();
        let id = submit(&rt, "const v = await hole<number>(\"how many\", \"pick\");\nreturn v;");
        let t = Instant::now();
        while !lock(&ev).iter().any(|(n, _)| n == "holeReached") {
            assert!(t.elapsed() < Duration::from_secs(10), "no holeReached event");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(rt.call("cancel", &json!({"runId": id})).unwrap()["cancelled"], true);
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        // A sink that never saw the run: the journal record still answers, the launch fields are gone.
        let blind: Arc<StateSink> = StateSink::new(Arc::new(|_, _| {}));
        let mut h = AmendHost { host: rt.host.clone(), sink: blind };
        let mut mint = || "m1".to_string();
        let out = amend_workflow_run_settings(
            Some(&mut h),
            &Fe,
            Some(&Cat),
            "s1",
            &mut mint,
            AmendInput { run_id: &id, subagent_model: Tri::Value("provider/model"), max_concurrency: Tri::Omitted },
        );
        let ok = out.expect("a run with no launch row must still be amendable");
        assert!(!ok.retuned, "a model change is not a retune");
        assert_eq!(ok.superseded_run_id.as_deref(), Some(id.as_str()), "the predecessor is superseded, not replaced silently");
        assert_ne!(ok.run_id, id, "a successor run, not the same id");
        // The successor re-runs the same script, so it parks at its own hole: live, not settled.
        assert!(rt.host.is_live(&ok.run_id), "the successor is the run that now owns the work");
        let _ = rt.call("cancel", &json!({"runId": ok.run_id.clone()}));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn tools_register_into_a_registry() {
        let (rt, _ev, dir) = rt();
        let mut reg = Registry::with_builtin();
        rt.register_tools(&mut reg, None, None);
        let names = reg.names();
        // The whole workflow family the contract declares, in one assertion: what this function
        // registers IS what the model is offered (`AgentTools::specs` reads the registry), so a name
        // missing here is a capability the model cannot see and cannot call.
        for n in [
            "CreateWorkflow",
            "FillWorkflowHole",
            "EvalWorkflowSnippet",
            "SaveWorkflow",
            "ListSavedWorkflows",
            "ListWorkflowRuns",
            "GetWorkflowRun",
            "ResumeWorkflowRun",
            "AmendWorkflow",
        ] {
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

    /// What this breaks to fail: the `code` field on an invalid entry. The store has carried one
    /// since `an_invalid_saved_workflow_carries_a_code_a_surface_can_branch_on`, but the RPC used
    /// to send only the prose, so the pane had to show English in an Arabic UI or drop the reason.
    #[test]
    fn saved_carries_the_invalid_code_the_pane_branches_on() {
        let (rt, _ev, dir) = rt();
        let project = dir.join(".zcode/workflows");
        std::fs::create_dir_all(&project).unwrap();
        // Reads, does not parse: no sentinel block.
        std::fs::write(project.join("broken.dwf.ts"), "not a workflow file\n").unwrap();
        let listed = rt.call("saved", &json!({"cwd": dir.to_string_lossy()})).unwrap();
        let bad = &listed["invalid"][0];
        assert_eq!(bad["code"], json!("parse_error"), "{listed}");
        assert!(
            !bad["reason"].as_str().unwrap_or_default().is_empty(),
            "the prose survives beside the code: {listed}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ListWorkflowRuns serves the app's reduced state, newest first. The reducer appends a run and
    /// evicts from the front, so the port has to reverse to match the description's "newest first".
    #[test]
    fn runs_read_port_lists_the_sinks_runs_newest_first() {
        use reev_agent_tools::workflow_runs::WorkflowRunsPort;
        let (rt, _ev, dir) = rt();
        let first = submit(&rt, "return 1;");
        assert!(rt.host.join(&first, Duration::from_secs(10)));
        let second = submit(&rt, "return 2;");
        assert!(rt.host.join(&second, Duration::from_secs(10)));
        let port = RunsReadPort::new(rt.sink.clone(), rt.live.clone());
        let rows = port.list();
        let ids: Vec<&str> = rows.iter().filter_map(|r| r["runId"].as_str()).collect();
        assert_eq!(ids, vec![second.as_str(), first.as_str()], "both runs, newest first: {rows:?}");
        assert!(port.detail("run_does_not_exist").is_none(), "an untracked id is None, not an empty detail");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The detail is the live run, not a cached row: a run parked at a hole reports that hole waiting.
    /// That is the state the FillWorkflowHole messages tell the model to read from here.
    #[test]
    fn runs_read_port_detail_shows_a_waiting_hole() {
        use reev_agent_tools::workflow_runs::WorkflowRunsPort;
        let (rt, ev, dir) = rt();
        let id = submit(&rt, "const v = await hole<number>(\"how many\", \"pick\");\nreturn v;");
        let t = Instant::now();
        while !lock(&ev).iter().any(|(n, _)| n == "holeReached") {
            assert!(t.elapsed() < Duration::from_secs(10), "no holeReached event");
            std::thread::sleep(Duration::from_millis(5));
        }
        let port = RunsReadPort::new(rt.sink.clone(), rt.live.clone());
        let d = port.detail(&id).expect("the live run is known");
        assert!(matches!(d.status.as_deref(), Some("running") | Some("pending")), "a parked run is not settled: {d:?}");
        assert_eq!(d.holes.len(), 1, "one hole: {d:?}");
        assert_eq!((d.holes[0]["name"].clone(), d.holes[0]["type"].clone(), d.holes[0]["state"].clone()), (json!("how many"), json!("number"), json!("waiting")), "{:?}", d.holes[0]);
        assert!(d.pending_questions.is_empty(), "a hole is not a question: {:?}", d.pending_questions);
        assert_eq!(rt.call("cancel", &json!({"runId": id})).unwrap()["cancelled"], true);
        assert!(rt.host.join(&id, Duration::from_secs(10)));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The list's description and the list's real bound are the same number. The reducer is the source
    /// of truth (`WORKFLOW_RUNS_LIMITS.max_runs`): widen or narrow it and this fails here, rather than
    /// the model-facing description quietly promising an archive the app does not keep.
    #[test]
    fn the_run_list_cap_matches_the_reducer_and_the_description() {
        let reducer_cap = reev_services::v4_workflow::limits::WORKFLOW_RUNS_LIMITS.max_runs;
        assert_eq!(
            reev_agent_tools::workflow_runs::RUN_LIST_CAP, reducer_cap,
            "RUN_LIST_CAP has to be the reducer's max_runs, or the tool promises runs the sink has already dropped"
        );
        let st = reev_agent_tools::simple::find("ListWorkflowRuns").expect("the list tool has a model-facing entry");
        assert!(
            st.description.contains(&reducer_cap.to_string()),
            "the description has to name the {reducer_cap}-run bound: {}",
            st.description
        );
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
