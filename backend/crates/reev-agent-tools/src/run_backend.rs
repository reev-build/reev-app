//! Process-level run host: the [`HoleRunBackend`] that `reev_workflow::run_host::HoleRunHost` runs over, backed by the
//! engines of the runs this process hosts. `FillHost::new(live_runs.fill_host())` is what `FillWorkflowHole` is given.
//!
//! * Every live run registers its `Arc<Mutex<Engine>>` here (`register`) and unregisters when its host is torn down. A run
//!   not registered is `run_not_found`.
//! * Snapshot facts come from the journal's run record (`status`, `stop_reason`, `name`, `parent_session_id`) and the
//!   engine's hole projection (journal events + parked set). Nothing is inferred: `stop_reason` is the journaled column.
//! * The draft (`scriptPath`) lives behind [`DraftStore`]; a fill rewrites it in place, or mints one when the run had none
//!   (and then reports the minted path in `hole-filled`). The draft is written only after the engine is known to accept the
//!   fill (the engine lock is held across check, draft write and `Engine::fill_hole`), so a refused fill never touches it.
//! * After a fill the engine's parked tickets are settled in its buffer; the runner that owns the script drains them. The
//!   `on_filled` hook (called with the run id after the engine lock is released) is how the runner learns to do so.
//!
//! Std only (no tokio, no desktop deps): safe on Android.
use crate::workflow_amend_host::{ScriptPathFn, StopReasonFn};
use reev_workflow::engine::Engine;
use reev_workflow::engine_holes::{FillHoleResult, HoleFill};
use reev_workflow::hole::{HoleEntry, HoleMeta};
use reev_workflow::run_host::{CommitRejection, FillCommitted, HoleRunBackend, HoleRunHost, RunInfo};
use reev_workflow::types::AskSpec;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

/// Where a run's draft script lives.
pub trait DraftStore: Send + Sync {
    /// The run's current draft path, if it has one.
    fn path_of(&self, run_id: &str) -> Option<String>;
    /// Rewrite the run's draft in place, or mint one when it has none. Returns the path written.
    fn write(&self, run_id: &str, text: &str) -> Result<String, String>;
    /// Record the draft a run was launched from, so a fill rewrites it in place. Default: no-op.
    fn adopt(&self, _run_id: &str, _path: &str) {}
}

/// Drafts as files under a directory (`<dir>/<run id>.workflow.ts`). Paths seeded with `adopt` (a draft the run was
/// launched from) are rewritten in place.
pub struct FsDraftStore {
    dir: PathBuf,
    paths: Mutex<HashMap<String, String>>,
}

impl FsDraftStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into(), paths: Mutex::new(HashMap::new()) }
    }
    pub fn adopt(&self, run_id: &str, path: impl Into<String>) {
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).insert(run_id.to_string(), path.into());
    }
}

fn file_stem(run_id: &str) -> String {
    let s: String = run_id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    if s.is_empty() { "run".into() } else { s }
}

impl DraftStore for FsDraftStore {
    fn adopt(&self, run_id: &str, path: &str) {
        FsDraftStore::adopt(self, run_id, path)
    }
    fn path_of(&self, run_id: &str) -> Option<String> {
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).get(run_id).cloned()
    }
    fn write(&self, run_id: &str, text: &str) -> Result<String, String> {
        let existing = self.path_of(run_id);
        let path = match existing {
            Some(p) => PathBuf::from(p),
            None => {
                std::fs::create_dir_all(&self.dir).map_err(|e| format!("draft dir {}: {e}", self.dir.display()))?;
                self.dir.join(format!("{}.workflow.ts", file_stem(run_id)))
            }
        };
        std::fs::write(&path, text).map_err(|e| format!("draft write {}: {e}", path.display()))?;
        let shown = path.to_string_lossy().to_string();
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).insert(run_id.to_string(), shown.clone());
        Ok(shown)
    }
}

/// In-memory drafts (tests, hosts with no filesystem).
#[derive(Default)]
pub struct MemoryDraftStore {
    drafts: Mutex<HashMap<String, (String, String)>>,
}

impl MemoryDraftStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn adopt(&self, run_id: &str, path: &str, text: &str) {
        self.drafts.lock().unwrap_or_else(|e| e.into_inner()).insert(run_id.to_string(), (path.to_string(), text.to_string()));
    }
    pub fn text_of(&self, run_id: &str) -> Option<String> {
        self.drafts.lock().unwrap_or_else(|e| e.into_inner()).get(run_id).map(|d| d.1.clone())
    }
}

impl DraftStore for MemoryDraftStore {
    fn adopt(&self, run_id: &str, path: &str) {
        let mut g = self.drafts.lock().unwrap_or_else(|e| e.into_inner());
        let text = g.get(run_id).map(|d| d.1.clone()).unwrap_or_default();
        g.insert(run_id.to_string(), (path.to_string(), text));
    }
    fn path_of(&self, run_id: &str) -> Option<String> {
        self.drafts.lock().unwrap_or_else(|e| e.into_inner()).get(run_id).map(|d| d.0.clone())
    }
    fn write(&self, run_id: &str, text: &str) -> Result<String, String> {
        let mut g = self.drafts.lock().unwrap_or_else(|e| e.into_inner());
        let path = g.get(run_id).map(|d| d.0.clone()).unwrap_or_else(|| format!("/drafts/{}.workflow.ts", file_stem(run_id)));
        g.insert(run_id.to_string(), (path.clone(), text.to_string()));
        Ok(path)
    }
}

type FilledHook = Arc<dyn Fn(&str) + Send + Sync>;

/// The engines this process hosts. Cheap to clone (shared state).
#[derive(Clone)]
pub struct LiveRuns {
    runs: Arc<Mutex<HashMap<String, Arc<Mutex<Engine>>>>>,
    drafts: Arc<dyn DraftStore>,
    on_filled: Option<FilledHook>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl LiveRuns {
    pub fn new(drafts: Arc<dyn DraftStore>) -> Self {
        Self { runs: Arc::new(Mutex::new(HashMap::new())), drafts, on_filled: None }
    }
    /// Called with the run id after a fill committed (engine lock released): the runner drains the engine's settled tickets.
    pub fn with_on_filled(mut self, f: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.on_filled = Some(Arc::new(f));
        self
    }
    /// Seed a run's draft path (see [`DraftStore::adopt`]).
    pub fn adopt_draft(&self, run_id: &str, path: &str) {
        self.drafts.adopt(run_id, path);
    }
    pub fn register(&self, run_id: &str, engine: Arc<Mutex<Engine>>) {
        lock(&self.runs).insert(run_id.to_string(), engine);
    }
    pub fn unregister(&self, run_id: &str) -> Option<Arc<Mutex<Engine>>> {
        lock(&self.runs).remove(run_id)
    }
    fn engine(&self, run_id: &str) -> Option<Arc<Mutex<Engine>>> {
        lock(&self.runs).get(run_id).cloned()
    }

    /// The journaled stop reason of a stopped run (`user` | `model` | `provider` | `interrupted` | `superseded`).
    pub fn stop_reason(&self, run_id: &str) -> Option<String> {
        let e = self.engine(run_id)?;
        let g = lock(&e);
        let rec = g.journal().get_run(run_id)?;
        if rec.superseded_by.is_some() {
            return Some("superseded".into());
        }
        rec.stop_reason.map(|r| r.as_str().to_string())
    }
    /// The resolver for `WorkflowAmendAdapter::with_stop_reason`.
    pub fn stop_reason_fn(&self) -> StopReasonFn {
        let me = self.clone();
        Box::new(move |id| me.stop_reason(id))
    }
    /// The resolver for `WorkflowAmendAdapter::with_script_path`.
    pub fn script_path_fn(&self) -> ScriptPathFn {
        let me = self.clone();
        Box::new(move |id| me.drafts.path_of(id))
    }
    /// What `FillWorkflowHole` is given: `FillHost::new(live.run_host())`.
    pub fn run_host(&self) -> Arc<HoleRunHost<LiveRuns>> {
        Arc::new(HoleRunHost::new(self.clone()))
    }
}

fn launch_field(e: &Engine, key: &str) -> Option<Value> {
    e.journal()
        .list_events(e.run_id(), &reev_workflow::journal::ListEvents::all())
        .into_iter()
        .find(|s| s.event.get("type").and_then(Value::as_str) == Some("run-launched"))
        .and_then(|s| s.event.get(key).cloned())
        .filter(|v| !v.is_null())
}

impl HoleRunBackend for LiveRuns {
    fn run_info(&self, run_id: &str) -> Option<RunInfo> {
        let eng = self.engine(run_id)?;
        let g = lock(&eng);
        let rec = g.journal().get_run(run_id)?;
        Some(RunInfo {
            name: rec.name.clone(),
            description: None,
            run_status: rec.status.map(|s| s.as_str().to_string()),
            stop_reason: if rec.superseded_by.is_some() { Some("superseded".into()) } else { rec.stop_reason.map(|r| r.as_str().to_string()) },
            script_path: self.drafts.path_of(run_id),
            parent_session_id: rec.parent_session_id.clone(),
            model_bindings: launch_field(&g, "modelBindings"),
        })
    }
    fn recorded_script(&self, run_id: &str) -> Option<String> {
        let eng = self.engine(run_id)?;
        let g = lock(&eng);
        g.journal().get_run(run_id)?.script_text
    }
    fn ask_specs(&self, run_id: &str) -> HashMap<String, AskSpec> {
        self.engine(run_id).map(|e| lock(&e).ask_specs().clone()).unwrap_or_default()
    }
    fn hole_entries(&self, run_id: &str, types: &HashMap<String, String>, meta: &HashMap<String, HoleMeta>) -> Vec<HoleEntry> {
        self.engine(run_id).map(|e| lock(&e).hole_entries(types, meta)).unwrap_or_default()
    }
    fn commit_fill(&self, run_id: &str, mut fill: HoleFill) -> Result<FillCommitted, CommitRejection> {
        let eng = self.engine(run_id).ok_or_else(|| CommitRejection::Fault(format!("run {run_id} is not hosted by this process")))?;
        let committed = {
            let mut g = lock(&eng);
            if g.settlement().is_some() {
                return Err(CommitRejection::Settled);
            }
            // Only a PARKED (open) hole is committable. An already filled site must refuse: two fills planned against the
            // same pre-fill script (e.g. two FillHost instances racing) would otherwise both commit, emit a duplicate
            // `hole-filled` and the second would silently drop the first body. The check and `fill_hole` run under one
            // engine lock, so exactly one fill wins.
            let waiting = g.open_holes().iter().any(|h| h.site_id == fill.site_id);
            if !waiting {
                return Err(CommitRejection::NotWaiting);
            }
            let had_draft = self.drafts.path_of(run_id).is_some();
            let path = self.drafts.write(run_id, &fill.script_text).map_err(CommitRejection::Fault)?;
            if !had_draft {
                fill.script_path = Some(path.clone());
            }
            match g.fill_hole(fill) {
                FillHoleResult::Ok => FillCommitted { script_path: Some(path) },
                FillHoleResult::NotWaiting => return Err(CommitRejection::NotWaiting),
                FillHoleResult::Settled => return Err(CommitRejection::Settled),
            }
        };
        if let Some(f) = &self.on_filled {
            f(run_id);
        }
        Ok(committed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fill_host::FillHost;
    use crate::workflow_fill::{FillHolePort, FillHoleResult as ToolResult};
    use reev_workflow::engine::{Driver, EngineConfig};
    use reev_workflow::hole::hole_site_id;
    use reev_workflow::journal::MemoryJournal;
    use reev_workflow::types::*;
    use serde_json::json;

    const SCRIPT: &str = "phase(\"intro\");\nconst a = agent(\"x\");\nconst v = await hole<string>(\"decide groups\", \"how to group\");\nphase(\"wrap up\");\nawait a.ask(\"go\");\n";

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

    fn engine() -> Arc<Mutex<Engine>> {
        let mut c = EngineConfig::new("r1", Caps { max_concurrency: 2 }, Box::new(|_, _| vec![]));
        c.ask_specs.insert("ask#1".into(), AskSpec { typed: false, schema: None });
        c.script_text = Some(SCRIPT.into());
        c.script_hash = Some("h1".into());
        c.name = Some("Run".into());
        c.parent_session_id = Some("s1".into());
        Arc::new(Mutex::new(Engine::new(c, Box::new(MemoryJournal::new()), Box::new(Quiet)).unwrap()))
    }

    fn request(hole: &str, body: &str) -> Value {
        json!({"runId": "r1", "holeId": hole, "body": body, "parentSessionId": "s1", "toolCallId": "tc1", "trace": null})
    }

    #[test]
    fn fill_through_fillhost_mints_draft_updates_script_and_releases_the_branch() {
        let drafts = Arc::new(MemoryDraftStore::new());
        let hits = Arc::new(Mutex::new(vec![]));
        let h2 = hits.clone();
        let live = LiveRuns::new(drafts.clone()).with_on_filled(move |id| h2.lock().unwrap().push(id.to_string()));
        let eng = engine();
        live.register("r1", eng.clone());
        let id = hole_site_id("decide groups");
        let ticket = eng.lock().unwrap().hole(&id, "decide groups", Some("how to group"));
        let port = FillHost::new(live.run_host());
        let snap = port.get_task("r1").unwrap();
        assert_eq!(snap.holes.as_ref().unwrap()[0].state, "waiting");
        assert_eq!(snap.parent_session_id.as_deref(), Some("s1"));
        assert_eq!(snap.script_path, None);
        let out = port.fill_hole(request(&id, "return \"g\";"));
        let ToolResult::Ok { script_text, script_path, .. } = out else { panic!("{out:?}") };
        assert!(script_text.contains("async () => {"));
        assert_eq!(script_path.as_deref(), drafts.path_of("r1").as_deref());
        assert!(script_path.is_some());
        assert_eq!(drafts.text_of("r1").as_deref(), Some(script_text.as_str()));
        // the engine took the effective script on the run row, text and hash together
        let rec = eng.lock().unwrap().journal().get_run("r1").unwrap();
        assert_eq!(rec.script_text.as_deref(), Some(script_text.as_str()));
        assert_ne!(rec.script_hash.as_deref(), Some("h1"));
        // the parked branch is released with the code
        let settled = eng.lock().unwrap().drain_settled();
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0].0, ticket);
        assert!(settled[0].1.as_ref().unwrap()["code"].as_str().unwrap().contains("return"));
        assert_eq!(*hits.lock().unwrap(), vec!["r1".to_string()]);
        // snapshot now reports filled and the minted draft; the minted path is in hole-filled
        let snap = port.get_task("r1").unwrap();
        assert_eq!(snap.holes.as_ref().unwrap()[0].state, "filled");
        assert_eq!(snap.script_path, drafts.path_of("r1"));
        let ev = eng.lock().unwrap().journal().list_events("r1", &reev_workflow::journal::ListEvents::all()).into_iter().find(|e| e.event["type"] == "hole-filled").unwrap();
        assert_eq!(ev.event["scriptPath"].as_str(), script_path.as_deref());
    }

    #[test]
    fn existing_draft_is_rewritten_in_place_and_not_reminted() {
        let drafts = Arc::new(MemoryDraftStore::new());
        drafts.adopt("r1", "/w/d.ts", SCRIPT);
        let live = LiveRuns::new(drafts.clone());
        let eng = engine();
        live.register("r1", eng.clone());
        let id = hole_site_id("decide groups");
        let _t = eng.lock().unwrap().hole(&id, "decide groups", None);
        let port = FillHost::new(live.run_host());
        assert_eq!(port.get_task("r1").unwrap().script_path.as_deref(), Some("/w/d.ts"));
        let out = port.fill_hole(request(&id, "return \"g\";"));
        assert!(matches!(out, ToolResult::Ok { .. }), "{out:?}");
        assert_eq!(drafts.path_of("r1").as_deref(), Some("/w/d.ts"));
        assert!(drafts.text_of("r1").unwrap().contains("async () =>"));
        let ev = eng.lock().unwrap().journal().list_events("r1", &reev_workflow::journal::ListEvents::all()).into_iter().find(|e| e.event["type"] == "hole-filled").unwrap();
        assert!(ev.event.get("scriptPath").is_none());
    }

    #[test]
    fn a_second_fill_of_the_same_hole_is_refused_and_keeps_the_first_body() {
        let drafts = Arc::new(MemoryDraftStore::new());
        let live = LiveRuns::new(drafts.clone());
        let eng = engine();
        live.register("r1", eng.clone());
        let id = hole_site_id("decide groups");
        let _t = eng.lock().unwrap().hole(&id, "decide groups", None);
        let (a, b) = (FillHost::new(live.run_host()), FillHost::new(live.run_host()));
        let first = a.fill_hole(request(&id, "return \"one\";"));
        assert!(matches!(first, ToolResult::Ok { .. }), "{first:?}");
        let second = b.fill_hole(request(&id, "return \"two\";"));
        assert!(!matches!(second, ToolResult::Ok { .. }), "second fill must not commit: {second:?}");
        let text = drafts.text_of("r1").unwrap();
        assert!(text.contains("one") && !text.contains("two"), "{text}");
        let n = eng.lock().unwrap().journal().list_events("r1", &reev_workflow::journal::ListEvents::all()).into_iter().filter(|e| e.event["type"] == "hole-filled").count();
        assert_eq!(n, 1);
    }

    #[test]
    fn concurrent_double_fill_commits_exactly_once() {
        for _ in 0..20 {
            let drafts = Arc::new(MemoryDraftStore::new());
            let live = LiveRuns::new(drafts.clone());
            let eng = engine();
            live.register("r1", eng.clone());
            let id = hole_site_id("decide groups");
            let _t = eng.lock().unwrap().hole(&id, "decide groups", None);
            let bar = Arc::new(std::sync::Barrier::new(2));
            let hs: Vec<_> = ["one", "two"]
                .into_iter()
                .map(|w| {
                    let port = FillHost::new(live.run_host());
                    let (bar, id) = (bar.clone(), id.clone());
                    std::thread::spawn(move || {
                        bar.wait();
                        matches!(port.fill_hole(request(&id, &format!("return \"{w}\";"))), ToolResult::Ok { .. })
                    })
                })
                .collect();
            let oks = hs.into_iter().map(|h| h.join().unwrap()).filter(|x| *x).count();
            assert_eq!(oks, 1, "exactly one fill wins");
            let n = eng.lock().unwrap().journal().list_events("r1", &reev_workflow::journal::ListEvents::all()).into_iter().filter(|e| e.event["type"] == "hole-filled").count();
            assert_eq!(n, 1);
        }
    }

    #[test]
    fn not_waiting_and_unknown_run_refuse_and_leave_the_draft_alone() {
        let drafts = Arc::new(MemoryDraftStore::new());
        let live = LiveRuns::new(drafts.clone());
        let eng = engine();
        live.register("r1", eng.clone());
        let id = hole_site_id("decide groups");
        let port = FillHost::new(live.run_host());
        // not reached yet: nothing parked
        let out = port.fill_hole(request(&id, "return \"g\";"));
        assert!(matches!(&out, ToolResult::Refused { reason, .. } if reason == "hole_not_waiting"), "{out:?}");
        assert!(drafts.path_of("r1").is_none());
        let mut req = request(&id, "x");
        req["runId"] = json!("nope");
        assert!(matches!(&port.fill_hole(req), ToolResult::Refused { reason, .. } if reason == "run_not_found"));
        assert!(port.get_task("nope").is_none());
    }

    #[test]
    fn stop_reason_comes_from_the_journal_column_not_a_default() {
        let live = LiveRuns::new(Arc::new(MemoryDraftStore::new()));
        let eng = engine();
        live.register("r1", eng.clone());
        assert_eq!(live.stop_reason("r1"), None);
        eng.lock().unwrap().stop(StopReason::Provider, None, None);
        assert_eq!(live.stop_reason("r1").as_deref(), Some("provider"));
        assert_eq!((live.stop_reason_fn())("r1").as_deref(), Some("provider"));
        assert_eq!(live.stop_reason("missing"), None);
        // a settled run refuses a fill
        let id = hole_site_id("decide groups");
        let out = FillHost::new(live.run_host()).fill_hole(request(&id, "return 1;"));
        assert!(matches!(out, ToolResult::Refused { .. }), "{out:?}");
        // superseded wins
        let eng2 = engine();
        eng2.lock().unwrap().stop(StopReason::Superseded, None, Some("r2".into()));
        live.register("r1", eng2);
        assert_eq!(live.stop_reason("r1").as_deref(), Some("superseded"));
    }

    #[test]
    fn fs_draft_store_mints_then_rewrites_and_sanitizes_names() {
        let dir = std::env::temp_dir().join(format!("reev-drafts-{}", std::process::id()));
        let st = FsDraftStore::new(&dir);
        let p1 = st.write("run/../x:1", "a").unwrap();
        assert!(p1.ends_with("run____x_1.workflow.ts"), "{p1}");
        let p2 = st.write("run/../x:1", "b").unwrap();
        assert_eq!(p1, p2);
        assert_eq!(std::fs::read_to_string(&p2).unwrap(), "b");
        assert_eq!(st.path_of("run/../x:1").as_deref(), Some(p1.as_str()));
        std::fs::remove_dir_all(&dir).ok();
    }
}
