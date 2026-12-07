//! Host-injected ports for the contract tools (Rust equivalent of the reference's
//! `ToolExecutionContext` ports: subagentPort, coordinatorResponsePort, workflowSubmitPort,
//! workflowEscalatePort, dynamicWorkflowRunPort, automationPort, offPeakPort, modelCatalogPort,
//! toolSearch). The engine/Android host implements these; the tools crate ships fakes in tests.
//!
//! Request bodies are plain `serde_json::Value` objects mirroring the TS object literals field for
//! field (camelCase), so the wire between tool and host is the contract itself.

use serde_json::Value;

use crate::contract::Violation;

/// Per-call model options passed alongside port requests (TS `{signal, model, modelOverride}`).
#[derive(Debug, Clone, Default)]
pub struct CallOptions {
    /// `providerId/modelId` of the session model.
    pub model: Option<String>,
    pub model_override: Option<String>,
}

/// Launches and messages local subagents (TS `SubagentPort`).
pub trait SubagentPort: Send + Sync {
    /// TS `subagentPort.launch(request, options)`; returns the raw Agent output object
    /// (`completed` or `async_launched` variant of the Agent output schema).
    fn launch(&self, request: Value, options: &CallOptions) -> Result<Value, String>;
    /// TS `subagentPort.sendMessage(request, options)`; returns the raw SendMessage output object.
    fn send_message(&self, request: Value, options: &CallOptions) -> Result<Value, String>;
}

/// TS `CoordinatorResponsePort` (present only in subagent sessions).
pub trait CoordinatorResponsePort: Send + Sync {
    /// TS `coordinatorResponsePort.respond({childToolCallId, summary, message, trace})`;
    /// returns the raw RespondToCoordinator output object.
    fn respond(&self, request: Value) -> Result<Value, String>;
}

/// Engine verdict on a workflow actor's `submit_result` (TS `WorkflowSubmitPort.respond`).
#[derive(Debug, Clone, PartialEq)]
pub enum SubmitVerdict {
    Accept,
    /// Rejection carries the per-field violations; the tool renders them as an error tool_result
    /// so the model fixes and retries in-session (the "repair channel").
    Reject(Vec<Violation>),
}

pub trait WorkflowSubmitPort: Send + Sync {
    fn respond(&self, request: Value) -> Result<SubmitVerdict, String>;
}

/// TS `WorkflowEscalatePort.escalate` outcome.
#[derive(Debug, Clone, PartialEq)]
pub enum EscalateOutcome {
    /// The main agent answered; the actor's turn continues with this text.
    Answered { answer: String, qid: String },
    /// Budget spent or no in-flight ask; `message` is the host-written wording, passed through verbatim.
    Refused { message: String, reason: String },
}

pub trait WorkflowEscalatePort: Send + Sync {
    fn escalate(&self, request: Value) -> Result<EscalateOutcome, String>;
}

/// TS `DynamicWorkflowRunPort.resolveQuestion` result: `reason` is one of
/// `unknown_question` / `already_resolved` / `run_not_in_flight` (any other value maps to the
/// UNKNOWN_QUESTION code with the reason appended, as in the reference).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolveQuestionResult {
    pub ok: bool,
    pub qid: String,
    pub reason: String,
    pub message: String,
}

/// Run-introspection port (grows with the workflow family in Phase C; the question-answering
/// half ships now).
pub trait DynamicWorkflowRunPort: Send + Sync {
    fn resolve_question(&self, question_id: &str, answer: &str) -> Result<ResolveQuestionResult, String>;
}

/// Replay a stopped workflow run from its journal (`RunHost::resume`): the same script runs again,
/// journaled sites settle from the journal and only unfinished work reruns. Errors are the run
/// host's own reason (already live, already settled, no journal, changed script hash) and travel to
/// the model verbatim, because it has to be able to act on them.
pub trait ResumeWorkflowPort: Send + Sync {
    fn resume(&self, run_id: &str) -> Result<String, String>;
}

/// TS `AutomationPort` (workspace-persistent scheduled automations backing CronCreate/List/Update/Delete).
pub trait AutomationPort: Send + Sync {
    /// `input` is the validated CronCreate input; `session_id`/`model` come from the runtime,
    /// never from model-controlled input.
    fn create(&self, input: Value, session_id: &str, model: Option<String>) -> Result<Value, String>;
    fn list(&self) -> Result<Vec<Value>, String>;
    fn update(&self, input: Value) -> Result<Value, String>;
    /// Returns whether the automation existed.
    fn delete(&self, id: &str) -> Result<bool, String>;
}

/// TS `OffPeakCreateOutcome`: business failures are classified host-side and translated by the tool.
#[derive(Debug, Clone, PartialEq)]
pub enum OffPeakCreateOutcome {
    Ok { task: Value },
    /// `error_category`: quota_3103 | eligibility_3101 | client_validation | network | other
    Err { failure_stage: String, error_category: String, error_code: String },
}

pub trait OffPeakPort: Send + Sync {
    fn create(&self, input: Value, session_id: &str) -> Result<OffPeakCreateOutcome, String>;
    fn list(&self) -> Result<Vec<Value>, String>;
    /// Whether a real idle-time service stands behind this port. The runtime advertises the two tools
    /// only when one does: a tool the model can see and cannot use teaches it to try, fail and try
    /// again, and a user reads the refusal as the app being broken. On 2026-12-06 a phone answered
    /// "OffPeakPort is not configured for OffPeakList" because the tools were advertised with this
    /// placeholder behind them.
    fn configured(&self) -> bool {
        true
    }
}

/// The port every tool runtime starts with: no service, and it says so through `configured()`, which
/// is what keeps `OffPeakCreate`/`OffPeakList` off the wire until a host hands in a real one.
///
/// The reference keeps the handlers in the table and gates the port, and this runtime did the same
/// until 2026-12-06: the tools were advertised with this placeholder behind them, so the model could
/// see them, call them and be refused, and the refusal reached a user's phone as "OffPeakPort is not
/// configured for OffPeakList". Advertising a tool nobody can use is the worse half of that trade:
/// absent is honest, and `configured()` is the one line that turns them back on.
pub struct UnconfiguredOffPeak;

impl OffPeakPort for UnconfiguredOffPeak {
    fn create(&self, _input: Value, _session_id: &str) -> Result<OffPeakCreateOutcome, String> {
        Err("Idle-time tasks are unavailable in this build: this host has no idle-time task service, so no idle-time task can be created. Retrying with different parameters will not help.".into())
    }
    fn list(&self) -> Result<Vec<Value>, String> {
        Err("Idle-time tasks are unavailable in this build: this host has no idle-time task service, so there is nothing to list.".into())
    }
    fn configured(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod unconfigured_tests {
    use super::*;

    /// What a host with no idle-time service returns is a sentence the model relays, and on 2026-12-06
    /// one reached a phone verbatim: "OffPeakPort is not configured for OffPeakList: this host has no
    /// idle-time task service, so there are no idle-time tasks to list. Tell the user idle-time tasks are
    /// unavailable in this build." Two things were wrong with it as a sentence a person reads: it named an
    /// internal port, and it carried an instruction to the model. Both survived the relay. What it says now
    /// is true, readable, and still tells the model that retrying will not help.
    #[test]
    fn the_placeholder_says_what_a_user_can_read() {
        let p = UnconfiguredOffPeak;
        let errs = [p.create(Value::Null, "s").err().unwrap(), p.list().err().unwrap()];
        for e in &errs {
            assert!(e.starts_with("Idle-time tasks are unavailable in this build"), "{e}");
            assert!(!e.contains("OffPeakPort"), "an internal port name reached a sentence a user reads: {e}");
            assert!(!e.contains("Tell the user"), "an instruction to the model rode inside an error a user reads: {e}");
        }
    }
}

/// One row of the host's live model catalog (TS `ModelCatalogEntry`).
#[derive(Debug, Clone, PartialEq)]
pub struct ModelCatalogEntry {
    pub provider_id: String,
    pub model_id: String,
    pub provider_label: Option<String>,
    pub reasoning_levels: Vec<String>,
    pub default_reasoning_level: Option<String>,
    pub context_window: Option<u64>,
    pub disabled_reason: Option<String>,
    pub current: bool,
}

/// TS `ModelCatalogPort`. The tool reads it fresh on every call, never a frozen copy.
pub trait ModelCatalogPort: Send + Sync {
    fn list_models(&self) -> Vec<ModelCatalogEntry>;
}

/// `providerId/modelId` (TS `formatModelCatalogId`; the `$<level>` suffix is appended by the
/// caller writing a `subagent_model` reference, never by this formatter).
pub fn format_model_catalog_id(entry: &ModelCatalogEntry) -> String {
    format!("{}/{}", entry.provider_id, entry.model_id)
}

/// One catalog row for ToolSearch (TS `ToolSearchCandidate`).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSearchCandidate {
    pub name: String,
    pub description: Option<String>,
    pub search_hint: Option<String>,
    pub deferred: bool,
    pub aliases: Vec<String>,
    /// MCP origin `(serverName, toolName)` for MCP-backed tools.
    pub mcp: Option<(String, String)>,
}

/// Live view over the deferred/resident tool catalog (TS `context.toolSearch`).
pub trait ToolSearchCatalog: Send + Sync {
    fn enabled(&self) -> bool;
    fn catalog(&self) -> Vec<ToolSearchCandidate>;
    /// The tool's full input schema, when the host has one. Local mode has no provider-side
    /// `tool_reference` expansion, so the discovery result is the only place the model can read the
    /// parameters of a tool it was never sent. `None` keeps the names-and-descriptions result.
    fn schema(&self, _name: &str) -> Option<Value> {
        None
    }
    /// A deferred tool the model has now loaded (it went through `DeferredToolCall`). The catalog
    /// stops offering it, so a second discovery call in the same turn comes back empty instead of
    /// handing the model the same list again - the loop a discovery tool invites.
    fn mark_loaded(&self, _name: &str) {}
}

/// Persisted session history for ReadSessionContext (TS `SessionStorePort`). Sessions and
/// messages travel as contract-shaped JSON (`SessionInfo`, `MessageWithParts`): the host owns
/// persistence, the tool owns selection/formatting.
/// BrowserControlPort (contracts): the host's authoritative browser control surface.
/// The REPL broker delegates list/execute here after token auth; session resolution
/// (subagent sessions only via forChildSession registration) is the port's job.
pub trait BrowserControlPort: Send + Sync {
    fn list(&self, session_id: &str, turn_id: Option<&str>, trace: Option<&Value>) -> Result<Vec<Value>, String>;
    fn execute(
        &self,
        browser_id: &str,
        browser_generation: u64,
        session_id: &str,
        turn_id: Option<&str>,
        command: Value,
        trace: Option<&Value>,
    ) -> Result<Value, String>;
}

pub trait SessionStorePort: Send + Sync {
    /// `SessionInfo {id, title, directory, path?}` or None when no persisted session exists.
    fn get_session(&self, session_id: &str) -> Result<Option<Value>, String>;
    /// All persisted messages of the session, oldest first (`MessageWithParts[]`).
    fn messages(&self, session_id: &str) -> Result<Vec<Value>, String>;
}

/// The auxiliary ("lite") model used for transcript extraction (TS `context.model.generateText`
/// with `auxiliaryModelOptions`).
pub trait LiteModelPort: Send + Sync {
    /// Returns the generated text (untrimmed is fine; the tool trims). `max_output_tokens` is
    /// already clamped to the tool's own ceiling; the port clamps further to the model's limit.
    fn generate(&self, system: &str, user: &str, max_output_tokens: u64) -> Result<String, String>;
}

/// TS `topicResourcePort.read`: authorized fetch of one archived topic attachment.
pub trait TopicResourcePort: Send + Sync {
    /// Request: `{taskId, inputId, authorizationId, messageId, resourceIndex}`.
    /// Returns `{ref, mime, bytes, fileName}`.
    fn read(&self, request: Value) -> Result<Value, String>;
}

/// TS `artifactStore` (the two methods the topic-resource path uses).
pub trait ArtifactStorePort: Send + Sync {
    /// Returns the artifact content as a `data:<mime>;base64,...` URL.
    fn read_tool_result_artifact(&self, uri: &str) -> Result<String, String>;
    /// Request mirrors the TS call; response must carry `path` when materialized.
    #[allow(clippy::too_many_arguments)] // artifact write needs each field
    fn write_tool_result_binary_artifact(
        &self,
        session_id: &str,
        tool_call_id: &str,
        tool_name: &str,
        content: &[u8],
        content_type: &str,
        retention: &str,
        extension: &str,
    ) -> Result<Value, String>;
}

// ---------------------------------------------------------------------------
// Test fakes
// ---------------------------------------------------------------------------

/// File history (rewind) hook. The Write/Edit/MultiEdit/ApplyPatch tools call `before_edit` with the
/// absolute paths they are about to change (before any byte is written) and `after_edit` once the
/// write finished, so the store can record the after-state. Failures never block the edit.
pub trait FileHistoryPort: Send + Sync {
    fn before_edit(&self, session_id: &str, turn_id: &str, workspace_root: &std::path::Path, paths: &[std::path::PathBuf]) -> Result<(), String>;
    fn after_edit(&self, session_id: &str, turn_id: &str, workspace_root: &std::path::Path, paths: &[std::path::PathBuf]) -> Result<(), String>;
}

#[cfg(feature = "snapshots")]
pub mod snapshot_history {
    use super::FileHistoryPort;
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// Stock adapter over `reev_snapshots::SnapshotStore`.
    pub struct SnapshotHistory {
        store: Mutex<reev_snapshots::SnapshotStore>,
    }
    impl SnapshotHistory {
        pub fn new(store: reev_snapshots::SnapshotStore) -> Self {
            Self { store: Mutex::new(store) }
        }
        pub fn open(dir: &Path, cfg: reev_snapshots::Config) -> Result<Self, String> {
            reev_snapshots::SnapshotStore::open(dir, cfg).map(Self::new).map_err(|e| e.to_string())
        }
        /// Run `f` on the store (list/get/restore/prune for the engine and WS layers).
        pub fn with_store<R>(&self, f: impl FnOnce(&mut reev_snapshots::SnapshotStore) -> R) -> R {
            f(&mut crate::lock_recover(&self.store))
        }
    }
    impl FileHistoryPort for SnapshotHistory {
        fn before_edit(&self, session_id: &str, turn_id: &str, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
            let req = reev_snapshots::SnapshotRequest { session_id, turn_id, workspace_root: root, paths, label: None };
            crate::lock_recover(&self.store).snapshot_before_edit(&req).map(|_| ()).map_err(|e| e.to_string())
        }
        fn after_edit(&self, session_id: &str, turn_id: &str, root: &Path, paths: &[PathBuf]) -> Result<(), String> {
            crate::lock_recover(&self.store).record_after_edit(session_id, turn_id, root, paths).map(|_| ()).map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
pub mod fakes {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct FakeSubagent {
        pub launched: Mutex<Vec<Value>>,
        pub messaged: Mutex<Vec<Value>>,
        pub launch_result: Mutex<Option<Result<Value, String>>>,
        pub message_result: Mutex<Option<Result<Value, String>>>,
    }
    impl SubagentPort for FakeSubagent {
        fn launch(&self, request: Value, _o: &CallOptions) -> Result<Value, String> {
            self.launched.lock().unwrap().push(request);
            self.launch_result.lock().unwrap().take().unwrap_or_else(|| {
                Ok(serde_json::json!({
                    "status": "completed", "agentId": "agent_abc", "agentType": "general-purpose",
                    "prompt": "p", "content": [{"type": "text", "text": "done"}],
                    "totalToolUseCount": 1, "totalDurationMs": 5
                }))
            })
        }
        fn send_message(&self, request: Value, _o: &CallOptions) -> Result<Value, String> {
            self.messaged.lock().unwrap().push(request);
            self.message_result.lock().unwrap().take().unwrap_or_else(|| {
                Ok(serde_json::json!({"status": "success", "messageId": "m1", "agentId": "agent_abc", "delivery": "queued"}))
            })
        }
    }

    pub struct FakeCoordinator {
        pub responded: Mutex<Vec<Value>>,
    }
    impl CoordinatorResponsePort for FakeCoordinator {
        fn respond(&self, request: Value) -> Result<Value, String> {
            self.responded.lock().unwrap().push(request);
            Ok(serde_json::json!({"status": "success", "responseId": "r1"}))
        }
    }

    pub struct FakeSubmit(pub Mutex<SubmitVerdict>);
    impl WorkflowSubmitPort for FakeSubmit {
        fn respond(&self, _r: Value) -> Result<SubmitVerdict, String> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    pub struct FakeEscalate(pub Mutex<EscalateOutcome>);
    impl WorkflowEscalatePort for FakeEscalate {
        fn escalate(&self, _r: Value) -> Result<EscalateOutcome, String> {
            Ok(self.0.lock().unwrap().clone())
        }
    }

    pub struct FakeRunPort(pub Mutex<Result<ResolveQuestionResult, String>>);
    impl DynamicWorkflowRunPort for FakeRunPort {
        fn resolve_question(&self, question_id: &str, _a: &str) -> Result<ResolveQuestionResult, String> {
            let mut g = self.0.lock().unwrap();
            match &mut *g {
                Ok(r) => Ok(ResolveQuestionResult { qid: question_id.to_string(), ..r.clone() }),
                Err(e) => Err(e.clone()),
            }
        }
    }

    #[derive(Default)]
    pub struct FakeAutomation {
        pub automations: Mutex<Vec<Value>>,
        pub created_with: Mutex<Vec<(Value, String, Option<String>)>>,
    }
    impl AutomationPort for FakeAutomation {
        fn create(&self, input: Value, session_id: &str, model: Option<String>) -> Result<Value, String> {
            self.created_with.lock().unwrap().push((input.clone(), session_id.to_string(), model));
            let a = serde_json::json!({
                "automationId": "auto_1", "title": input["title"], "cronExpr": input["cron"],
                "prompt": input["prompt"], "enabled": true, "lifecycleStatus": "active",
                "nextRunAt": 1_700_000_000_000i64, "recurring": input["recurring"],
            });
            self.automations.lock().unwrap().push(a.clone());
            Ok(a)
        }
        fn list(&self) -> Result<Vec<Value>, String> {
            Ok(self.automations.lock().unwrap().clone())
        }
        fn update(&self, input: Value) -> Result<Value, String> {
            Ok(serde_json::json!({"automationId": input["id"], "title": input["title"], "enabled": true, "lifecycleStatus": "active", "recurring": false}))
        }
        fn delete(&self, id: &str) -> Result<bool, String> {
            let mut g = self.automations.lock().unwrap();
            let before = g.len();
            g.retain(|a| a["automationId"].as_str() != Some(id));
            Ok(g.len() != before)
        }
    }

    pub struct FakeOffPeak {
        pub outcome: Mutex<OffPeakCreateOutcome>,
    }
    impl OffPeakPort for FakeOffPeak {
        fn create(&self, _i: Value, _s: &str) -> Result<OffPeakCreateOutcome, String> {
            Ok(self.outcome.lock().unwrap().clone())
        }
        fn list(&self) -> Result<Vec<Value>, String> {
            Ok(vec![serde_json::json!({"offPeakTaskId": "op_1", "title": "t", "status": "queued", "queuePosition": 2})])
        }
    }

    pub struct FakeCatalog(pub Vec<ModelCatalogEntry>);
    impl ModelCatalogPort for FakeCatalog {
        fn list_models(&self) -> Vec<ModelCatalogEntry> {
            self.0.clone()
        }
    }

    pub struct FakeSearch {
        pub enabled: bool,
        pub tools: Vec<ToolSearchCandidate>,
    }
    impl ToolSearchCatalog for FakeSearch {
        fn enabled(&self) -> bool {
            self.enabled
        }
        fn catalog(&self) -> Vec<ToolSearchCandidate> {
            self.tools.clone()
        }
    }

    pub struct FakeSessionStore {
        pub session: Option<Value>,
        pub messages: Vec<Value>,
        pub err: Option<String>,
    }
    impl SessionStorePort for FakeSessionStore {
        fn get_session(&self, _session_id: &str) -> Result<Option<Value>, String> {
            if let Some(e) = &self.err {
                return Err(e.clone());
            }
            Ok(self.session.clone())
        }
        fn messages(&self, _session_id: &str) -> Result<Vec<Value>, String> {
            if let Some(e) = &self.err {
                return Err(e.clone());
            }
            Ok(self.messages.clone())
        }
    }

    pub struct FakeLite {
        pub result: Mutex<Result<String, String>>,
        pub calls: Mutex<Vec<(String, String, u64)>>,
    }
    impl FakeLite {
        pub fn ok(text: &str) -> Self {
            Self { result: Mutex::new(Ok(text.to_string())), calls: Mutex::new(vec![]) }
        }
        pub fn err(text: &str) -> Self {
            Self { result: Mutex::new(Err(text.to_string())), calls: Mutex::new(vec![]) }
        }
    }
    impl LiteModelPort for FakeLite {
        fn generate(&self, system: &str, user: &str, max_output_tokens: u64) -> Result<String, String> {
            self.calls.lock().unwrap().push((system.to_string(), user.to_string(), max_output_tokens));
            self.result.lock().unwrap().clone()
        }
    }

    pub struct FakeTopicResource(pub Mutex<Result<Value, String>>);
    impl TopicResourcePort for FakeTopicResource {
        fn read(&self, _request: Value) -> Result<Value, String> {
            self.0.lock().unwrap().clone()
        }
    }

    pub struct FakeArtifacts {
        pub artifact: Mutex<Result<String, String>>,
        pub write_result: Value,
        pub written: Mutex<Vec<Vec<u8>>>,
    }
    impl ArtifactStorePort for FakeArtifacts {
        fn read_tool_result_artifact(&self, _uri: &str) -> Result<String, String> {
            self.artifact.lock().unwrap().clone()
        }
        fn write_tool_result_binary_artifact(
            &self,
            _session_id: &str,
            _tool_call_id: &str,
            _tool_name: &str,
            content: &[u8],
            _content_type: &str,
            _retention: &str,
            _extension: &str,
        ) -> Result<Value, String> {
            self.written.lock().unwrap().push(content.to_vec());
            Ok(self.write_result.clone())
        }
    }

}

/// 2P mode (spec §34): remote database access. Same architecture as BrowserControlPort: the
/// tools (DbQuery/DbSchema/...) call the port; the connection and credentials never leave the
/// host process. Errors travel as (code, message) with the reference codes
/// (db_unavailable, db_profile_missing, read_only_violation, query_timeout, connection_failed,
/// query_failed) so the model can act on them.
/// Why the 2P database is, or is not, usable right now. The tools refuse with the real cause so the
/// model (and the user reading the transcript) gets the actual fix instead of "not available".
#[derive(Clone, PartialEq, Eq)]
pub enum DbPortState {
    /// No profile saved: Settings (2P Mode) has never been filled in.
    NotConfigured,
    /// Profile saved, password missing: the secret never reached the host, or was cleared.
    NoSecret,
    /// Profile saved, but the saved password could not be read from the encrypted credential store: the app
    /// key changed, or the store was damaged. Distinct from `NoSecret` because the fix is the same but the
    /// reason is not, and a user told "missing" would not know why it went missing.
    SecretUnreadable(String),
    /// Profile and secret present, but the connection the app opened at startup is not up.
    PoolDown(String),
    /// The startup connection is open and usable.
    Ready,
}

impl std::fmt::Debug for DbPortState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DbPortState::NotConfigured => write!(f, "NotConfigured"),
            DbPortState::NoSecret => write!(f, "NoSecret"),
            DbPortState::SecretUnreadable(w) => write!(f, "SecretUnreadable({w})"),
            DbPortState::PoolDown(w) => write!(f, "PoolDown({w})"),
            DbPortState::Ready => write!(f, "Ready"),
        }
    }
}

pub trait DbQueryPort: Send + Sync {
    /// availability.available: profile file valid + secret present (and, once the pool exists, the
    /// startup connection is up). Cheap enough to consult on every call.
    fn available(&self) -> bool;
    /// The named reason behind `available`. Default keeps every host that only answers `available`
    /// working, and never claims a pool it does not have.
    fn state(&self) -> DbPortState {
        if self.available() {
            DbPortState::Ready
        } else {
            DbPortState::NotConfigured
        }
    }
    /// Read-only SELECT. Caps (200 rows / 64KB) are enforced by the implementation; truncation
    /// is declared in the result ({columns, rows, truncated, rowCount, elapsedMs}).
    fn query(&self, sql: &str) -> Result<Value, (String, String)>;
    /// Schema summary from the catalogs: {schema (compact text), truncated, tableCount, elapsedMs}.
    fn schema(&self, scope: Option<&str>) -> Result<Value, (String, String)>;
    /// Normalized person search: {total, shown, truncated, rows[], searchedColumns, elapsedMs}.
    /// With no `entity_type` all five entity tables are searched and rows carry `entityType`.
    fn search_entities(&self, query: &str, limit: Option<i64>, entity_type: Option<&str>) -> Result<Value, (String, String)>;
    /// Full record: {entityId, display, fields, labels, children, elapsedMs}.
    fn read_entity_profile(&self, entity_id: i64, entity_type: Option<&str>) -> Result<Value, (String, String)>;
    /// Meta.BusinessRules: {rules, truncated, ruleCount, elapsedMs}. The rendered text is Arabic
    /// and budgeted at 60KB; `truncated` says the rule set is incomplete.
    fn read_rules(&self) -> Result<Value, (String, String)> {
        Err(("unsupported".into(), "readRules is not supported by this host".into()))
    }
    /// Id <-> reference name inside the entity's key-graph scope:
    /// {matches: [{id, display, table}], searchedTable, truncated, elapsedMs}.
    fn lookup_entities(&self, _entity_type: &str, _id: Option<i64>, _value: Option<&str>, _limit: Option<i64>) -> Result<Value, (String, String)> {
        Err(("unsupported".into(), "lookupEntities is not supported by this host".into()))
    }
    /// Ready JOIN path between two tables from the real FK graph:
    /// {path, viaTable, joinColumns, elapsedMs}.
    fn read_relation(&self, _from_table: &str, _to_table: &str) -> Result<Value, (String, String)> {
        Err(("unsupported".into(), "readRelation is not supported by this host".into()))
    }
    /// Status of many entities in one call:
    /// {date, rows: [{entityType, entityId, display, status, since, endDate}], truncated, elapsedMs}.
    fn read_status(&self, _entity_type: Option<&str>, _entity_ids: Option<&[i64]>) -> Result<Value, (String, String)> {
        Err(("unsupported".into(), "readStatus is not supported by this host".into()))
    }
}
