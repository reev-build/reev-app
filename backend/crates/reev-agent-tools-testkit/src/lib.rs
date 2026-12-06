//! A registry with every contract tool this tree implements, wired to ports that refuse.
//!
//! The drift guard in `reev-agent-tools` compares the contract file against the schema each
//! handler reports. It used `Registry::with_builtin()`, which registers 13 of the 52 contract
//! tools: the other 39 are implemented and registered by hosts that own their ports (the app,
//! the workflow host, the CLI), so a bare registry cannot reach them and the guard could not
//! compare them. The blind spot was never missing tools - it was tools that exist and cannot be
//! reached without a port.
//!
//! This crate supplies one refusing double per port and builds the registry those tools need.
//! Schemas are the handlers' own, so a comparison against the contract is a real comparison.
//! Calls through these doubles fail with a named configuration error: nothing here pretends to
//! work, and nothing here is linked into a shipped build - it is a dev-dependency, so an
//! integration test under `tests/` can use it and `cargo test` with no flags still runs it.

use std::sync::Arc;

use reev_agent_tools::ports::{
    AutomationPort, CoordinatorResponsePort, DbQueryPort, DynamicWorkflowRunPort, ModelCatalogEntry,
    ModelCatalogPort, OffPeakCreateOutcome, OffPeakPort, ResolveQuestionResult, ResumeWorkflowPort,
    SessionStorePort, SubagentPort, SubmitVerdict, WorkflowEscalatePort, WorkflowSubmitPort,
};
use reev_agent_tools::web::{HttpClient, HttpResponse, SearchHit, SearchProvider};
use reev_agent_tools::workflow_support::{
    ParseFailure, ParsedScriptFile, SavedResolveFailure, SavedResolved, SavedWorkflowFiles,
    ScriptAnalysis, WorkflowScriptAnalyzer,
};
use reev_agent_tools::Registry;
use serde_json::Value;

/// Contract tools nothing in this tree implements, each with the reason. Not an exemption list:
/// the guard asserts that no `Tool` impl in `reev-agent-tools` returns either name, so an entry here
/// is a claim that is checked, and the day one is written the guard goes red and says to remove it.
pub const NOT_IMPLEMENTED: &[(&str, &str)] = &[
    (
        "AskUserQuestion",
        "catalog entry in simple.rs:823 - description, schema, usage - with no Tool impl anywhere; \
         the model cannot ask the user a question mid-run in this build",
    ),
    (
        "ReplyToChannel",
        "reference Feishu/Lark tool with no device equivalent; schema removed in d302",
    ),
];

/// Contract tools registered only under a cargo feature, so this registry has them exactly when a
/// shipped build of the same configuration would. Gated on the same cfg as the registration.
#[cfg(feature = "quickjs")]
pub const FEATURE_GATED: &[&str] = &[];
#[cfg(not(feature = "quickjs"))]
pub const FEATURE_GATED: &[&str] = &["js"];

fn refused(port: &str, tool: &str) -> String {
    format!("{port} is not configured for {tool}: this registry exists to report the tool's schema, not to run it")
}

/// Subagents (`Agent`, `Task`, `SendMessage`).
pub struct NoSubagent;
impl SubagentPort for NoSubagent {
    fn launch(&self, _request: Value, _options: &reev_agent_tools::ports::CallOptions) -> Result<Value, String> {
        Err(refused("SubagentPort", "Agent"))
    }
    fn send_message(&self, _request: Value, _options: &reev_agent_tools::ports::CallOptions) -> Result<Value, String> {
        Err(refused("SubagentPort", "SendMessage"))
    }
}

/// `RespondToCoordinator`.
pub struct NoCoordinator;
impl CoordinatorResponsePort for NoCoordinator {
    fn respond(&self, _request: Value) -> Result<Value, String> {
        Err(refused("CoordinatorResponsePort", "RespondToCoordinator"))
    }
}

/// `submit_result`.
pub struct NoSubmit;
impl WorkflowSubmitPort for NoSubmit {
    fn respond(&self, _request: Value) -> Result<SubmitVerdict, String> {
        Err(refused("WorkflowSubmitPort", "submit_result"))
    }
}

/// `escalate`.
pub struct NoEscalate;
impl WorkflowEscalatePort for NoEscalate {
    fn escalate(&self, _request: Value) -> Result<reev_agent_tools::ports::EscalateOutcome, String> {
        Err(refused("WorkflowEscalatePort", "escalate"))
    }
}

/// `ResolveWorkflowQuestion`.
pub struct NoDynamicRun;
impl DynamicWorkflowRunPort for NoDynamicRun {
    fn resolve_question(&self, _question_id: &str, _answer: &str) -> Result<ResolveQuestionResult, String> {
        Err(refused("DynamicWorkflowRunPort", "ResolveWorkflowQuestion"))
    }
}

/// `ResumeWorkflowRun`.
pub struct NoResume;
impl ResumeWorkflowPort for NoResume {
    fn resume(&self, _run_id: &str) -> Result<String, String> {
        Err(refused("ResumeWorkflowPort", "ResumeWorkflowRun"))
    }
}

/// `CronCreate`, `CronList`, `CronUpdate`, `CronDelete`.
pub struct NoAutomation;
impl AutomationPort for NoAutomation {
    fn create(&self, _input: Value, _session_id: &str, _model: Option<String>) -> Result<Value, String> {
        Err(refused("AutomationPort", "CronCreate"))
    }
    fn list(&self) -> Result<Vec<Value>, String> {
        Err(refused("AutomationPort", "CronList"))
    }
    fn update(&self, _input: Value) -> Result<Value, String> {
        Err(refused("AutomationPort", "CronUpdate"))
    }
    fn delete(&self, _id: &str) -> Result<bool, String> {
        Err(refused("AutomationPort", "CronDelete"))
    }
}

/// `OffPeakCreate`, `OffPeakList`.
pub struct NoOffPeak;
impl OffPeakPort for NoOffPeak {
    fn create(&self, _input: Value, _session_id: &str) -> Result<OffPeakCreateOutcome, String> {
        Err(refused("OffPeakPort", "OffPeakCreate"))
    }
    fn list(&self) -> Result<Vec<Value>, String> {
        Err(refused("OffPeakPort", "OffPeakList"))
    }
}

/// `ListModels`.
pub struct EmptyCatalog;
impl ModelCatalogPort for EmptyCatalog {
    fn list_models(&self) -> Vec<ModelCatalogEntry> {
        vec![]
    }
}

/// `ReadSessionContext`.
pub struct EmptySessions;
impl SessionStorePort for EmptySessions {
    fn get_session(&self, _session_id: &str) -> Result<Option<Value>, String> {
        Ok(None)
    }
    fn messages(&self, _session_id: &str) -> Result<Vec<Value>, String> {
        Ok(vec![])
    }
}

/// `DbQuery`, `DbSchema`, `DbSearch`, `DbProfile`, `DbRules`, `DbLookup`, `DbRelation`, `DbStatus`.
pub struct NoDb;
impl DbQueryPort for NoDb {
    fn available(&self) -> bool {
        false
    }
    fn query(&self, _sql: &str) -> Result<Value, (String, String)> {
        Err(("db_unavailable".into(), refused("DbQueryPort", "DbQuery")))
    }
    fn schema(&self, _scope: Option<&str>) -> Result<Value, (String, String)> {
        Err(("db_unavailable".into(), refused("DbQueryPort", "DbSchema")))
    }
    fn search_entities(&self, _query: &str, _limit: Option<i64>, _entity_type: Option<&str>) -> Result<Value, (String, String)> {
        Err(("db_unavailable".into(), refused("DbQueryPort", "DbSearch")))
    }
    fn read_entity_profile(&self, _entity_id: i64, _entity_type: Option<&str>) -> Result<Value, (String, String)> {
        Err(("db_unavailable".into(), refused("DbQueryPort", "DbProfile")))
    }
}

/// `ListWorkflowRuns`, `GetWorkflowRun`.
pub struct EmptyRuns;
impl reev_agent_tools::workflow_runs::WorkflowRunsPort for EmptyRuns {
    fn list(&self) -> Vec<Value> {
        vec![]
    }
    fn detail(&self, _run_id: &str) -> Option<reev_agent_tools::workflow_runs::WorkflowRunDetail> {
        None
    }
}

/// `WebFetch`.
pub struct NoHttp;
impl HttpClient for NoHttp {
    fn get(&self, _url: &str, _max_bytes: usize) -> Result<HttpResponse, String> {
        Err(refused("HttpClient", "WebFetch"))
    }
}

/// `WebSearch`.
pub struct NoSearch;
impl SearchProvider for NoSearch {
    fn search(&self, _query: &str, _allowed: &[String], _blocked: &[String]) -> Result<Vec<SearchHit>, String> {
        Err(refused("SearchProvider", "WebSearch"))
    }
}

/// The saved-workflow front end (`CreateWorkflow`, `AmendWorkflow`, `FillWorkflowHole`).
pub struct NoAnalyzer;
impl WorkflowScriptAnalyzer for NoAnalyzer {
    fn analyze(&self, _script: &str) -> ScriptAnalysis {
        // Not ok: nothing here claims a script was analysed.
        ScriptAnalysis::default()
    }
}

/// The saved-workflow archive (`SaveWorkflow`, `ListSavedWorkflows`, and the lookup half of the
/// others). No archive on this device, so every lookup says so.
pub struct NoSavedFiles;
impl SavedWorkflowFiles for NoSavedFiles {
    fn resolve(&self, _cwd: &std::path::Path, _name: &str, _scope: Option<&str>) -> Result<SavedResolved, SavedResolveFailure> {
        Err(SavedResolveFailure::NotFound)
    }
    fn list_names(&self, _cwd: &std::path::Path, _scope: &str) -> Vec<String> {
        vec![]
    }
    fn parse(&self, _source: &str) -> Result<ParsedScriptFile, ParseFailure> {
        Err(ParseFailure { reason: "no_archive".into(), detail: "this device has no saved-workflow archive".into() })
    }
    fn validate_args(&self, _declaration: Option<&Value>, _args: Option<&Value>) -> Result<Value, Vec<String>> {
        Ok(serde_json::json!({}))
    }
}

/// Every contract tool this tree implements, registered with a refusing port behind it.
///
/// `Registry::with_builtin()` plus the tools the hosts register. Tools whose constructors need a
/// structured filesystem or analyzer (the saved-workflow family) are not here yet; they are named
/// by the guard as still unreachable, so the count stays honest rather than flattering.
pub fn registry() -> Registry {
    use reev_agent_tools::{agent, automation, catalog, db_tools, messaging, session_context, workflow_ctl, workflow_resume, workflow_runs};

    let mut reg = Registry::with_builtin();
    let sub: Arc<dyn SubagentPort> = Arc::new(NoSubagent);
    reg.register(Arc::new(agent::AgentTool::new(sub.clone())));
    reg.register(Arc::new(agent::TaskTool { inner: agent::AgentTool::new(sub.clone()) }));
    reg.register(Arc::new(messaging::SendMessage { port: sub }));
    reg.register(Arc::new(messaging::RespondToCoordinator { port: Arc::new(NoCoordinator) }));
    reg.register(Arc::new(workflow_ctl::SubmitResult { port: Arc::new(NoSubmit) }));
    reg.register(Arc::new(workflow_ctl::Escalate { port: Arc::new(NoEscalate) }));
    reg.register(Arc::new(workflow_ctl::ResolveWorkflowQuestion { port: Arc::new(NoDynamicRun) }));
    reg.register(Arc::new(workflow_resume::ResumeWorkflowRun { port: Arc::new(NoResume) }));

    let auto: Arc<dyn AutomationPort> = Arc::new(NoAutomation);
    reg.register(Arc::new(automation::CronCreateTool { port: auto.clone() }));
    reg.register(Arc::new(automation::CronListTool { port: auto.clone() }));
    reg.register(Arc::new(automation::CronUpdateTool { port: auto.clone() }));
    reg.register(Arc::new(automation::CronDeleteTool { port: auto }));

    let offpeak: Arc<dyn OffPeakPort> = Arc::new(NoOffPeak);
    reg.register(Arc::new(automation::OffPeakCreateTool { port: offpeak.clone() }));
    reg.register(Arc::new(automation::OffPeakListTool { port: offpeak }));

    reg.register(Arc::new(catalog::ListModels { port: Arc::new(EmptyCatalog) }));
    reg.register(Arc::new(session_context::ReadSessionContext {
        store: Arc::new(EmptySessions),
        lite: None,
        topic_resource: None,
        artifacts: None,
    }));

    let db: Arc<dyn DbQueryPort> = Arc::new(NoDb);
    reg.register(Arc::new(db_tools::DbQueryTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbSchemaTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbSearchTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbProfileTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbRulesTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbLookupTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbRelationTool { port: db.clone() }));
    reg.register(Arc::new(db_tools::DbStatusTool { port: db }));

    let runs: Arc<dyn workflow_runs::WorkflowRunsPort> = Arc::new(EmptyRuns);
    reg.register(Arc::new(workflow_runs::ListWorkflowRuns { port: runs.clone() }));
    reg.register(Arc::new(workflow_runs::GetWorkflowRun { port: runs }));

    reg.register(Arc::new(reev_agent_tools::web::WebFetch { http: Arc::new(NoHttp), allow_private: false }));
    reg.register(Arc::new(reev_agent_tools::web::WebSearch { provider: Arc::new(NoSearch) }));
    reg.register(Arc::new(reev_agent_tools::skill_tool::SkillTool::new(vec![])));

    let analyzer: Arc<dyn WorkflowScriptAnalyzer> = Arc::new(NoAnalyzer);
    let files: Arc<dyn SavedWorkflowFiles> = Arc::new(NoSavedFiles);
    reg.register(Arc::new(reev_agent_tools::workflow_create::CreateWorkflow::new(analyzer.clone(), files.clone())));
    reg.register(Arc::new(reev_agent_tools::workflow_amend::AmendWorkflow::new(analyzer.clone(), files.clone())));
    reg.register(Arc::new(reev_agent_tools::workflow_fill::FillWorkflowHole::new(analyzer)));
    reg.register(Arc::new(reev_agent_tools::saved_workflow_tools::SaveWorkflow::new(files.clone())));
    reg.register(Arc::new(reev_agent_tools::saved_workflow_tools::ListSavedWorkflows::new(files)));
    reg.register(Arc::new(reev_agent_tools::workflow_eval_snippet::EvalWorkflowSnippet::new()));

    // `js` ships only with the embedded QuickJS runtime, under the same cfg as the registration
    // in lib.rs - so this registry has it exactly when a shipped build would.
    #[cfg(feature = "quickjs")]
    reg.register(Arc::new(reev_agent_tools::jsrepl::tool::JsTool::new()));

    reev_agent_tools::tool_search_host::enable(&mut reg, &Default::default());
    reg
}
